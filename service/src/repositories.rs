use super::*;
pub mod background;
mod discovery;
use discovery::scan;
mod inspect;
mod remote;
pub mod review;
mod stash;
mod workspace;
use rusqlite::Connection;
use std::{path::PathBuf, process::Stdio};

pub fn migrate(db: &Connection) -> rusqlite::Result<()> {
    workspace::migrate(db)?;
    background::migrate(db)?;
    review::migrate(db)?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS repositories(
 id INTEGER PRIMARY KEY, path TEXT UNIQUE NOT NULL, identity TEXT NOT NULL);",
    )
}

fn root() -> Result<PathBuf, String> {
    let p =
        PathBuf::from(std::env::var_os("LOCALGIT_ROOT").ok_or("LOCALGIT_ROOT absent du service")?);
    if !p.is_absolute() || !p.is_dir() {
        return Err("Racine invalide".into());
    }
    p.canonicalize().map_err(|_| "Racine inaccessible".into())
}

fn valid(name: &str) -> bool {
    name.trim() == name
        && !name.is_empty()
        && !name.starts_with('.')
        && !name.ends_with('.')
        && name.len() <= 120
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || " _-.".contains(c))
}

fn absolute(name: &str) -> Option<PathBuf> {
    let p = std::path::Path::new(name.trim_start_matches(r"\\?\"));
    p.is_absolute().then(|| p.to_path_buf())
}

fn directory_for(name: &str) -> Result<PathBuf, String> {
    let mut path = match absolute(name) {
        Some(p) => {
            let file = p.file_name().and_then(|f| f.to_str()).filter(|f| valid(f));
            let parent = p.parent().and_then(|d| d.canonicalize().ok());
            if p.components().any(|c| {
                matches!(
                    c,
                    std::path::Component::ParentDir | std::path::Component::CurDir
                )
            }) {
                return Err("Nom de dossier invalide".into());
            }
            return match (parent, file) {
                (Some(parent), Some(file)) => Ok(parent.join(file)),
                (None, _) => Err("Parent absent ou redirigé".into()),
                _ => Err("Nom de dossier invalide".into()),
            };
        }
        None => root()?,
    };
    for name in name.split(['/', '\\']) {
        if !valid(name) {
            return Err("Nom de dossier invalide".into());
        }
        path.push(name);
    }
    if path.parent().and_then(|p| p.canonicalize().ok()).as_deref() != path.parent() {
        return Err("Parent absent ou redirigé".into());
    }
    Ok(path)
}

/// Libellé d’un dossier : relatif sous la racine, absolu ailleurs.
fn label(path: &std::path::Path) -> String {
    match root()
        .ok()
        .and_then(|r| path.strip_prefix(r).ok().map(|p| p.to_path_buf()))
    {
        Some(rel) if !rel.as_os_str().is_empty() => rel.to_string_lossy().into_owned(),
        _ => path
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_string(),
    }
}

/// Dossier de scan demandé : relatif à la racine, absolu, ou la racine par défaut.
fn scan_folder(b: &Value) -> Result<PathBuf, String> {
    match b["folder"]
        .as_str()
        .map(str::trim)
        .filter(|f| !f.is_empty())
    {
        Some(f) => absolute(f)
            .map_or_else(|| directory_for(f), Ok)?
            .canonicalize()
            .ok()
            .filter(|c| c.is_dir())
            .ok_or_else(|| "Dossier inaccessible".into()),
        None => root(),
    }
}

/// Libellés des dépôts déjà enregistrés, pour les exclure des candidats.
fn registered(a: &Shared) -> Result<Vec<String>, String> {
    let db = a.db.lock().unwrap();
    let mut q = db
        .prepare("SELECT path FROM repositories")
        .map_err(storage)?;
    let rows = q
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(storage)?;
    rows.map(|r| r.map(|p| label(std::path::Path::new(&p))).map_err(storage))
        .collect()
}

fn check(path: &PathBuf) -> Result<(), String> {
    let dot = path.join(".git");
    if path.parent().is_none()
        || root().is_ok_and(|r| path == &r)
        || !dot.is_dir()
        || path.canonicalize().ok().as_ref() != Some(path)
        || dot.canonicalize().ok() != Some(dot)
    {
        return Err("Dépôt absent ou hors périmètre".into());
    }
    Ok(())
}

fn command() -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new("git.exe");
    for (key, _) in std::env::vars_os() {
        if key
            .to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("GIT_")
        {
            cmd.env_remove(key);
        }
    }
    cmd
}

async fn git(path: &PathBuf, args: &[&str]) -> Result<String, String> {
    run(command(), path, args, None).await
}
async fn run(
    cmd: tokio::process::Command,
    path: &PathBuf,
    args: &[&str],
    input: Option<&str>,
) -> Result<String, String> {
    let bytes = raw(cmd, path, args, input).await?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}
async fn raw(
    mut cmd: tokio::process::Command,
    path: &PathBuf,
    args: &[&str],
    input: Option<&str>,
) -> Result<Vec<u8>, String> {
    use tokio::io::AsyncWriteExt;
    cmd.creation_flags(0x08000000)
        .kill_on_drop(true)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .arg("-C")
        .arg(path)
        .args([
            "--no-pager",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.hooksPath=NUL",
            "-c",
            "color.ui=false",
        ])
        .args(args);
    let mut child = cmd.spawn().map_err(|_| "Git indisponible")?;
    let timeout = if matches!(
        args.first(),
        Some(&"clone" | &"fetch" | &"push" | &"ls-remote")
    ) {
        180
    } else {
        12
    };
    let out = tokio::time::timeout(Duration::from_secs(timeout), async {
        if let Some(data) = input {
            child
                .stdin
                .take()
                .unwrap()
                .write_all(data.as_bytes())
                .await?;
        }
        child.wait_with_output().await
    })
    .await
    .map_err(|_| "Délai Git dépassé")?
    .map_err(|_| "Git indisponible")?;
    if !out.status.success() {
        return Err(command_error(args, &out.stderr, out.status.code()));
    }
    if out.stdout.len() > 2_000_000 {
        return Err("Résultat supérieur à 2 Mo".into());
    }
    Ok(out.stdout)
}

// Never pass stderr through to the UI. It can contain credentials and URLs.
fn command_error(args: &[&str], stderr: &[u8], code: Option<i32>) -> String {
    let op = match args.first().copied() {
        Some(op @ ("ls-remote" | "push" | "fetch" | "clone" | "remote" |
            "diff" | "hash-object" | "log" | "rev-parse" | "commit" | "stash")) => op,
        _ => "opération locale",
    };
    let message = String::from_utf8_lossy(stderr).to_ascii_lowercase();
    let causes = [
        ("gh007", "GH007 · GitHub protège une adresse privée dans les commits. Vérifier les adresses des auteurs avant de republier."),
        ("gh013", "GH013 · Une règle du dépôt GitHub bloque cette branche. Consulter les règles du dépôt."),
        ("gh006", "GH006 · Branche protégée sur GitHub."),
        ("gh001", "GH001 · Un fichier dépasse la limite de taille de GitHub."),
        ("push protection", "Protection GitHub · un secret potentiel a été détecté dans les commits."),
        ("refusing to allow", "Le fournisseur refuse cette modification avec les autorisations du compte."),
        ("non-fast-forward", "Historique divergent. Vérifier la branche distante."),
        ("stale info", "La branche distante a changé depuis la préparation du push."),
        ("cannot lock ref", "Impossible de verrouiller la référence de branche."),
        ("pre-receive hook declined", "Le serveur a refusé la publication via son contrôle de réception."),
        ("remote rejected", "Le serveur a refusé la mise à jour de la référence distante."),
        ("rpc failed", "Échec du transfert HTTP. Vérifier la connexion et la branche distante."),
        ("unexpected disconnect", "Connexion interrompue pendant le transfert."),
        ("src refspec", "La référence source est introuvable."),
        ("error setting certificate", "fichier de certificats introuvable"),
        ("ca certificate", "autorités de certification indisponibles"),
        ("certificate", "certificat TLS non vérifié"),
        ("schannel", "échec TLS Windows"),
        ("ssl", "connexion TLS refusée"),
        ("could not resolve", "résolution DNS impossible"),
        ("failed to connect", "connexion impossible"),
        ("proxy", "connexion au proxy impossible"),
        ("repository not found", "dépôt introuvable ou inaccessible au compte"),
        ("authentication failed", "authentification refusée"),
        ("could not read username", "identifiants non acceptés"),
        ("terminal prompts disabled", "authentification interactive demandée"),
        ("403", "accès refusé par le serveur"),
        ("401", "identifiants refusés"),
        ("permission denied", "accès refusé"),
        ("config value", "valeur de configuration Git manquante"),
        ("config key", "clé de configuration Git invalide"),
        ("bad config", "configuration Git invalide"),
        ("not a git command", "composant Git manquant"),
        ("cannot spawn", "exécutable auxiliaire inaccessible"),
        ("not allowed", "protocole interdit"),
        ("redirect", "redirection refusée"),
        ("unknown option", "option Git inconnue"),
        ("usage:", "syntaxe Git non prise en charge"),
        ("http/2", "erreur de protocole HTTP/2"),
        ("unable to access", "accès HTTPS impossible"),
    ];
    let cause = causes.iter().find(|(key, _)| message.contains(key))
        .map(|pair| pair.1).unwrap_or(if op == "push" {
            "Échec du push sans motif reconnu. Vérifier la branche distante avant toute nouvelle demande."
        } else { "commande refusée ou dépôt invalide" });
    format!("Git {op} (code {}) : {cause}", code.unwrap_or(-1))
}

fn storage(_: rusqlite::Error) -> String {
    "Catalogue inaccessible".into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn push_diagnostic() {
        let e = command_error(&["push"], b"remote: GH007: private email x@example.org\n[remote rejected]", Some(1));
        assert!(e.contains("GH007") && !e.contains("example.org"));
        assert!(command_error(&["push"], b"[rejected] (stale info)", Some(1)).contains("changé"));
    }
    #[test]
    fn remote_errors_hide_credentials() {
        let error = command_error(&["ls-remote","secret"], b"fatal: https://secret@host: SSL certificate problem", Some(128));
        assert!(error.contains("certificat TLS"));
        assert!(!error.contains("secret"));
        assert!(!command_error(&["secret"], b"secret", None).contains("secret"));
    }
    async fn verify(name: &str, email: &str) {
        for role in ["AUTHOR", "COMMITTER"] {
            let mut cmd = command();
            for key in ["AUTHOR", "COMMITTER"] {
                cmd.env(format!("GIT_{key}_NAME"), name)
                    .env(format!("GIT_{key}_EMAIL"), email);
            }
            let out = cmd
                .current_dir(std::env::temp_dir())
                .args([
                    "-c",
                    "user.name=Autre",
                    "-c",
                    "user.email=autre@example.invalid",
                    "var",
                    &format!("GIT_{role}_IDENT"),
                ])
                .output()
                .await
                .unwrap();
            assert!(out.status.success());
            assert!(String::from_utf8_lossy(&out.stdout).starts_with(&format!("{name} <{email}> ")));
        }
    }
    #[tokio::test]
    async fn process_isolation() {
        tokio::join!(
            verify("Personnel", "perso@example.invalid"),
            verify("Travail", "pro@example.invalid")
        );
    }
}

async fn execute(a: Shared, b: Value) -> Result<Value, String> {
    let op = b["action"].as_str().ok_or("Action requise")?;
    if op == "watch_save" {
        return background::save(&a, &b);
    }
    if op == "account_list" {
        return accounts::list(&a);
    }
    if op == "remote_list" {
        let account = accounts::Account::load(&a, b["identity"].as_str().ok_or("Compte requis")?)?;
        return tokio::task::spawn_blocking(move || {
            account.projects(b["page"].as_u64().unwrap_or(1).max(1))
        })
        .await
        .map_err(|_| "Liste indisponible")?;
    }
    if op == "request_status" {
        return review::status(&a, &b);
    }
    if op == "space_save" {
        return workspace::save(&a, &b);
    }
    if op == "repo_scan_start" {
        let base = scan_folder(&b)?;
        let root = root()?;
        return Ok(json!({
            "job": discovery::start(base),
            "root": root.to_string_lossy().trim_start_matches(r"\\?\"),
        }));
    }
    if op == "repo_scan_poll" {
        let (mut found, done, error) = discovery::poll(b["job"].as_u64().ok_or("Scan requis")?)?;
        let known = registered(&a)?;
        found.retain(|f| !known.iter().any(|k| k.eq_ignore_ascii_case(f)));
        return Ok(json!({"candidates": found, "done": done, "error": error}));
    }
    if matches!(op, "repo_list" | "repo_scan") {
        let base = root()?;
        let scan_base = scan_folder(&b)?;
        let mut candidates = if op == "repo_scan" {
            tokio::task::spawn_blocking(move || scan(scan_base))
                .await
                .map_err(|_| "Scan interrompu")??
        } else {
            vec![]
        };
        let db = a.db.lock().unwrap();
        let mut q = db
            .prepare("SELECT id,path,identity FROM repositories ORDER BY path")
            .map_err(storage)?;
        let rows = q
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    PathBuf::from(r.get::<_, String>(1)?),
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(storage)?;
        let mut list = vec![];
        for row in rows {
            let (id, path, identity) = row.map_err(storage)?;
            let name = label(&path);
            candidates.retain(|v| !v.eq_ignore_ascii_case(&name));
            list.push(json!({"id":id,"name":name,"identity":identity}));
        }
        let mut out = workspace::catalog(&db, list, candidates)?;
        out["root"] = json!(base.to_string_lossy().trim_start_matches(r"\\?\"));
        return Ok(out);
    }
    if matches!(op, "repo_create" | "repo_import" | "repo_clone" | "repo_init") {
        let path = directory_for(b["name"].as_str().ok_or("Nom requis")?)?;
        let identity = b["identity"]
            .as_str()
            .filter(|v| !v.trim().is_empty() && v.len() <= 100 && !v.chars().any(char::is_control))
            .ok_or("Identité locale requise")?;
        let destination = if op == "repo_clone" {
            Some(remote::clone(&a, &path, identity, &b).await?)
        } else {
            None
        };
        if matches!(op, "repo_create" | "repo_init") {
            let branch = if op == "repo_init" {
                if !path.is_dir() || path.canonicalize().ok().as_ref() != Some(&path)
                    || path == root()? || path.ancestors().any(|dir|
                        dir.join(".git").symlink_metadata().map_or_else(
                            |e| e.kind() != std::io::ErrorKind::NotFound, |_| true)
                        || (dir.join("HEAD").exists() && dir.join("objects").is_dir()))
                {
                    return Err("Dossier inaccessible, redirigé ou déjà dans un dépôt".into());
                }
                b["branch"].as_str().ok_or("Branche initiale requise")?
            } else {
                b["branch"].as_str().unwrap_or("main")
            };
            review::branch(&root()?, branch).await?;
            if op == "repo_create" {
                std::fs::create_dir(&path).map_err(|_| "Dossier existant ou inaccessible")?;
            }
            git(&path, &["init", "--template=", "--initial-branch", branch]).await?;
        }
        if op == "repo_import" && path.is_dir() && !path.join(".git").try_exists().unwrap_or(true) {
            return Err("Dossier sans dépôt à sa racine. Utiliser repo_init pour initialiser un nouveau projet.".into());
        }
        check(&path)?;
        if git(&path, &["rev-parse", "--is-inside-work-tree"])
            .await?
            .trim()
            != "true"
        {
            return Err("Dépôt de travail requis".into());
        }
        let db = a.db.lock().unwrap();
        let p = path.to_str().ok_or("Chemin non Unicode")?;
        let id: i64 = db
            .query_row(
                "INSERT INTO repositories(path,identity) VALUES(?1,?2)
 ON CONFLICT(path) DO UPDATE SET path=excluded.path WHERE identity=excluded.identity RETURNING id",
                [p, identity],
                |r| r.get(0),
            )
            .map_err(|_| "Identité différente ou enregistrement impossible")?;
        drop(db);
        if let Some(dest) = destination {
            remote::remember(&a, id, identity, &dest)?
        }
        a.events.send_modify(|n| *n += 1);
        return Ok(json!({"id":id,"identity":identity}));
    }
    let id = if op == "repo_context" {
        let input = PathBuf::from(b["path"].as_str().ok_or("Chemin requis")?);
        if !input.is_absolute() {
            return Err("Chemin absolu requis".into());
        }
        let current = input.canonicalize().map_err(|_| "Chemin inaccessible")?;
        let db = a.db.lock().unwrap();
        let mut query = db
            .prepare("SELECT id,path FROM repositories")
            .map_err(storage)?;
        let rows = query
            .query_map([], |r| {
                Ok((r.get::<_, i64>(0)?, PathBuf::from(r.get::<_, String>(1)?)))
            })
            .map_err(storage)?;
        let mut best = None;
        for row in rows {
            let (id, path) = row.map_err(storage)?;
            if current.starts_with(&path) {
                best = best.max(Some((path.components().count(), id)));
            }
        }
        best.ok_or("Aucun dépôt enregistré pour ce chemin")?.1
    } else {
        b["id"].as_i64().ok_or("Identifiant requis")?
    };
    let (p, identity): (String, String) =
        a.db.lock()
            .unwrap()
            .query_row(
                "SELECT path,identity FROM repositories WHERE id=?",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|_| "Dépôt inconnu")?;
    let path = PathBuf::from(p);
    check(&path)?;
    if op == "repo_pr_create" {
        return remote::pull_request::create(&a, id, &path, &identity, &b).await;
    }
    if op == "repo_bind" {
        let args = json!({"project":b["project"],"ssh":b["ssh"] == true,
            "publish":b["create_private"] == true,"private":true});
        let result = remote::bind(&a, &path, id, &identity, &args).await?;
        a.events.send_modify(|n| *n += 1);
        return Ok(result);
    }
    if op == "repo_stage_all" {
        if !git(&path, &["ls-files","--unmerged"]).await?.is_empty() {
            return Err("Résoudre les conflits avant indexation".into());
        }
        git(&path, &["add","--all","--","."]).await?;
        a.events.send_modify(|n| *n += 1);
        return Ok(json!({"id":id,"staged":true}));
    }
    if op == "remote_bind" {
        return remote::bind(&a, &path, id, &identity, &b).await;
    }
    if op == "repo_fetch" || op == "repo_pull" {
        return remote::sync(&a, id, &path, &identity, op == "repo_pull").await;
    }
    if op == "repo_stash_list" || op == "repo_stash_show" {
        return stash::read(&path, id, &b).await;
    }
    if op == "request_operation" {
        return review::request(&a, &path, &identity, b).await;
    }
    if op == "repo_branch_create" {
        let name = b["branch"].as_str().ok_or("Branche requise")?;
        review::branch(&path, name).await?;
        git(&path, &["branch", "--", name]).await?;
        a.events.send_modify(|n| *n += 1);
        return Ok(json!({"branch":name}));
    }
    if op == "repo_settings" {
        return workspace::settings(&a, id, &b);
    }
    if matches!(
        op,
        "repo_compare"
            | "repo_blame"
            | "repo_history"
            | "repo_diff"
            | "repo_files"
            | "repo_changes"
            | "repo_timeline"
            | "repo_revision"
            | "repo_summary"
            | "repo_context"
    ) {
        return inspect::read(&path, &b, id, &identity).await;
    }
    let args: &[&str] = match op {
        "repo_status" => &[
            "status",
            "--porcelain=v2",
            "--branch",
            "--ignore-submodules=all",
        ],
        "repo_branches" => &["branch", "--all", "--format=%(HEAD) %(refname:short)"],
        _ => return Err("Action inconnue".into()),
    };
    Ok(json!({"id":id,"identity":identity,"output":git(&path,args).await?}))
}

pub async fn handle(
    State(a): State<Shared>,
    h: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    authorize(&a, &h)?;
    if matches!(
        body["action"].as_str(),
        Some(
            "review"
                | "author"
                | "protection"
                | "decide"
                | "remote_bind"
                | "ssh_key"
                | "associate"
                | "account_start"
                | "account_check"
                | "account_poll"
                | "account_confirm"
                | "account_cancel"
        )
    ) {
        if h.get("x-localgit-desktop").and_then(|v| v.to_str().ok()) != Some(a.desktop.as_str()) {
            return Err(StatusCode::FORBIDDEN);
        }
        if body["action"]
            .as_str()
            .is_some_and(|s| s.starts_with("account_"))
        {
            let app = a.clone();
            return Ok(Json(
                tokio::task::spawn_blocking(move || accounts::desktop(&app, &body))
                    .await
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
                    .unwrap_or_else(|error| json!({"error":error})),
            ));
        }
        let _guard = a.operations.lock().await;
        if body["action"] == "remote_bind" {
            return Ok(Json(
                execute(a.clone(), body)
                    .await
                    .unwrap_or_else(|error| json!({"error":error})),
            ));
        }
        if body["action"] == "ssh_key" {
            let app = a.clone();
            return Ok(Json(
                tokio::task::spawn_blocking(move || remote::ssh(&app, &body))
                    .await
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
                    .unwrap_or_else(|error| json!({"error":error})),
            ));
        }
        return Ok(Json(
            review::desktop(&a, body)
                .await
                .unwrap_or_else(|error| json!({"error":error})),
        ));
    }
    let _guard = if matches!(
        body["action"].as_str(),
        Some(
            "repo_create"
                | "repo_init"
                | "repo_pr_create"
                | "repo_bind"
                | "repo_stage_all"
                | "repo_import"
                | "request_operation"
                | "repo_branch_create"
                | "repo_clone"
                | "repo_fetch"
                | "repo_pull"
        )
    ) {
        Some(a.operations.lock().await)
    } else {
        None
    };
    Ok(Json(
        execute(a.clone(), body)
            .await
            .unwrap_or_else(|error| json!({"error":error})),
    ))
}
