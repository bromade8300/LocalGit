use super::*;
mod decision;
mod noreply;
mod rebase;
pub use decision::desktop;
use rusqlite::params;

// Keep diffs out of the database. Only the display path reads this cache.
static PREVIEWS: std::sync::Mutex<std::collections::VecDeque<(i64, String, Value)>> =
    std::sync::Mutex::new(std::collections::VecDeque::new());

fn remember(id: i64, hash: &str, view: Value) {
    let mut entries = PREVIEWS.lock().unwrap();
    entries.retain(|entry| entry.0 != id);
    if entries.len() >= 4 {
        entries.pop_front();
    }
    entries.push_back((id, hash.to_owned(), view));
}

pub fn migrate(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS reviews(id INTEGER PRIMARY KEY,repo INTEGER NOT NULL,body TEXT NOT NULL,digest TEXT NOT NULL,state TEXT NOT NULL,created INTEGER DEFAULT(unixepoch()));
 CREATE UNIQUE INDEX IF NOT EXISTS one_review ON reviews(repo,digest) WHERE state='pending';
 UPDATE reviews SET state='interrupted' WHERE state='running';
 CREATE TABLE IF NOT EXISTS push_errors(review INTEGER PRIMARY KEY, message TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS authors(identity TEXT PRIMARY KEY,name TEXT NOT NULL,email TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS protections(repo INTEGER PRIMARY KEY,branches TEXT NOT NULL);")
}
pub fn pending(a: &App) -> Result<Value, String> {
    let db = a.db.lock().unwrap();
    let mut q=db.prepare("SELECT id,repo,json_extract(body,'$.operation'),created FROM reviews WHERE state='pending' ORDER BY id").map_err(storage)?;
    let rows=q.query_map([],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"repo":r.get::<_,i64>(1)?,"operation":r.get::<_,String>(2)?,"created":r.get::<_,i64>(3)?}))).map_err(storage)?;
    Ok(Value::Array(
        rows.collect::<Result<Vec<_>, _>>().map_err(storage)?,
    ))
}
pub fn status(a: &App, b: &Value) -> Result<Value, String> {
    let id = b["id"].as_i64().ok_or("Numéro requis")?;
    a.db.lock()
        .unwrap()
        .query_row("SELECT state,repo,message FROM reviews LEFT JOIN push_errors ON review=id WHERE id=?", [id], |r| {
            let mut out=json!({"id":id,"state":r.get::<_,String>(0)?,"repo":r.get::<_,i64>(1)?});
            if let Some(reason)=r.get::<_,Option<String>>(2)? { out["reason"]=json!(reason); }
            Ok(out)
        })
        .map_err(|_| "Demande inconnue".into())
}
pub async fn branch(p: &PathBuf, name: &str) -> Result<(), String> {
    if name.starts_with('-') || name.starts_with('@') || name == "HEAD" || name.len() > 200 {
        return Err("Branche invalide".into());
    }
    git(p, &["check-ref-format", &format!("refs/heads/{name}")]).await?;
    Ok(())
}
fn author(a: &App, identity: &str) -> Result<(String, String), String> {
    resolve_author(&a.db.lock().unwrap(), identity)
}

fn resolve_author(db: &Connection, identity: &str) -> Result<(String, String), String> {
    use rusqlite::OptionalExtension;
    let lookup = |key: &str| {
        db.query_row(
            "SELECT name,email FROM authors WHERE identity=?",
            [key],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(storage)
    };
    if let Some(author) = lookup(identity)? {
        return Ok(author);
    }
    if identity == "Personnel" {
        let account: Option<String> = db.query_row(
            "SELECT identity FROM accounts WHERE provider='GitHub' AND (SELECT count(*) FROM accounts)=1",
            [], |r| r.get(0)).optional().map_err(storage)?;
        if let Some(key) = account {
            if let Some(author) = lookup(&key)? {
                return Ok(author);
            }
        }
    }
    Err(format!(
        "Configurer un auteur ou associer un compte à {identity} dans le bureau"
    ))
}

#[test]
fn personal_author_fallback() {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(
        "CREATE TABLE authors(identity,name,email);
        CREATE TABLE accounts(identity,provider);
        INSERT INTO authors VALUES('gh','Alice','a@test');",
    )
    .unwrap();
    assert!(resolve_author(&db, "Personnel").is_err());
    db.execute("INSERT INTO accounts VALUES('gh','GitHub')", [])
        .unwrap();
    assert_eq!(resolve_author(&db, "Personnel").unwrap().0, "Alice");
    assert!(resolve_author(&db, "Travail").is_err());
    db.execute("INSERT INTO accounts VALUES('other','GitLab')", [])
        .unwrap();
    assert!(resolve_author(&db, "Personnel").is_err());
    db.execute("INSERT INTO authors VALUES('Personnel','Bob','b@test')", [])
        .unwrap();
    assert_eq!(resolve_author(&db, "Personnel").unwrap().0, "Bob");
}
fn protect(a: &App, id: i64, name: &str) -> Result<(), String> {
    let rules: String =
        a.db.lock()
            .unwrap()
            .query_row(
                "SELECT COALESCE((SELECT branches FROM protections WHERE repo=?),'main,master')",
                [id],
                |r| r.get(0),
            )
            .map_err(storage)?;
    if rules
        .split(',')
        .map(str::trim)
        .any(|s| s == name || s.strip_suffix('*').is_some_and(|p| name.starts_with(p)))
    {
        return Err("Branche protégée".into());
    }
    Ok(())
}
fn selected(diff: &str, blocks: &str) -> Result<String, String> {
    let mut pieces = diff.split("\n@@ ");
    let header = pieces.next().unwrap();
    if !header.starts_with("diff --git ")
        || diff.contains("\ndiff --git ")
        || header.contains("mode ")
        || header.contains("rename from ")
    {
        return Err("Sélection par bloc réservée à un fichier texte modifié".into());
    }
    let hunks = pieces.collect::<Vec<_>>();
    let mut out = header.to_owned();
    let mut prev = 0;
    for value in blocks.split(',') {
        let i = value
            .trim()
            .parse::<usize>()
            .map_err(|_| "Numéro de bloc invalide")?;
        if i <= prev || i > hunks.len() {
            return Err("Blocs hors limites ou non triés".into());
        }
        prev = i;
        out.push_str("\n@@ ");
        out.push_str(hunks[i - 1]);
    }
    if !out.ends_with('\n') {
        out.push('\n')
    }
    Ok(out)
}

async fn snapshot(a: &App, p: &PathBuf, identity: &str, b: &Value) -> Result<Value, String> {
    let id = b["id"].as_i64().ok_or("Dépôt requis")?;
    let field = |k: &str| b[k].as_str().unwrap_or_default();
    let op = field("operation");
    let target = field("target");
    let status = git(
        p,
        &[
            "status",
            "--porcelain=v2",
            "--branch",
            "--untracked-files=all",
        ],
    )
    .await?;
    let head = status
        .lines()
        .find_map(|s| s.strip_prefix("# branch.head "))
        .ok_or("Branche inconnue")?;
    branch(p, head).await?;
    if head == "(detached)" {
        return Err("HEAD détachée".into());
    }
    let mut v = json!({"repo":id,"path":p.file_name().unwrap().to_string_lossy(),"identity":identity,"branch":head,"status":status,"request":b});
    let clean = !status.lines().any(|s| !s.starts_with('#'));
    match op {
        "stash_push" => {
            if clean || (!b["include_untracked"].as_bool().unwrap_or(false)
                && status.lines().all(|l| l.starts_with('#') || l.starts_with("? "))) {
                return Err("Aucune modification à remiser".into());
            }
            if field("message").len() > 10000 || field("message").contains('\0') {
                return Err("Message de stash invalide".into());
            }
            let (name, email) = author(a, identity)?;
            v["author"] = json!(name);
            v["email"] = json!(email);
        }
        "stash_apply" | "stash_pop" | "stash_drop" => {
            v["selector"] = json!(stash::selector(p, target).await?);
        }
        "noreply" => {
            protect(a, id, head)?;
            let (name,email)=author(a,identity)?;
            if !identity.starts_with("GitHub:") || !email.ends_with("@users.noreply.github.com")
                || target != head || field("plan").is_empty() {
                return Err("Compte GitHub, branche et liste de commits requis".into());
            }
            v["author"]=json!(name);
            v["email"]=json!(email);
        }
        "rebase" => {
            protect(a, id, head)?;
            if !clean {
                return Err("Arbre de travail propre requis".into());
            }
            rebase::prepare(a, p, identity, &mut v).await?;
        }
        "push" => {
            protect(a, id, head)?;
            remote::preview(a, p, id, identity, head, &mut v).await?;
        }
        "commit" => {
            protect(a, id, head)?;
            let (name, email) = author(a, identity)?;
            let msg = field("message");
            let title = msg.lines().next().unwrap_or("");
            let (kind, description) = title
                .split_once(": ")
                .ok_or("Message Conventional Commits requis")?;
            let kind = kind.strip_suffix('!').unwrap_or(kind);
            let typ = kind.split('(').next().unwrap_or("");
            if description.trim().is_empty()
                || msg.len() > 10000
                || !matches!(
                    typ,
                    "feat"
                        | "fix"
                        | "docs"
                        | "style"
                        | "refactor"
                        | "perf"
                        | "test"
                        | "build"
                        | "ci"
                        | "chore"
                        | "revert"
                )
                || (kind != typ && !kind.ends_with(')'))
            {
                return Err("Message Conventional Commits invalide".into());
            }
            v["author"] = json!(name);
            v["email"] = json!(email);
            let staged = git(
                p,
                &[
                    "diff",
                    "--cached",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--raw",
                    "--no-abbrev",
                ],
            )
            .await?;
            let file = field("file");
            let diff = if file.is_empty() {
                staged
            } else {
                if !staged.is_empty() {
                    return Err(
                        "Index déjà rempli. Examiner le commit de l’index séparément.".into(),
                    );
                }
                if file.contains(':')
                    || file.starts_with(['/', '\\'])
                    || file
                        .split(['/', '\\'])
                        .any(|s| matches!(s, ".." | "." | ""))
                {
                    return Err("Fichier invalide".into());
                }
                let diff = git(
                    p,
                    &[
                        "--literal-pathspecs",
                        "diff",
                        "--no-ext-diff",
                        "--no-textconv",
                        "--binary",
                        "--",
                        file,
                    ],
                )
                .await?;
                if diff.is_empty() {
                    let untracked = git(
                        p,
                        &[
                            "--literal-pathspecs",
                            "ls-files",
                            "--others",
                            "--exclude-standard",
                            "-z",
                            "--",
                            file,
                        ],
                    )
                    .await?;
                    if untracked != format!("{}\0", file.replace('\\', "/")) {
                        return Err("Aucun changement".into());
                    }
                    let f = p.join(file);
                    if f.canonicalize().ok() != Some(f.clone())
                        || !f.is_file()
                        || f.metadata().map_err(|_| "Absent")?.len() > 500000
                    {
                        return Err("Fichier non pris en charge".into());
                    }
                    let text = std::fs::read_to_string(f).map_err(|_| "Fichier texte requis")?;
                    v["new"] = json!(true);
                    text
                } else if !field("blocks").is_empty() {
                    selected(&diff, field("blocks"))?
                } else {
                    diff
                }
            };
            if diff.is_empty() || (!file.is_empty() && (diff.contains("GIT binary patch") || diff.contains('\u{fffd}'))) {
                return Err("Diff vide ou non textuel".into());
            }
            v["diff"] = json!(diff);
        }
        "switch" | "rename" | "delete" | "merge_ff" | "merge" => {
            branch(p, target).await?;
            if !clean {
                return Err("Arbre de travail propre requis".into());
            }
            if op == "delete" {
                protect(a, id, target)?
            } else if op != "switch" {
                protect(a, id, head)?
            }
            if op != "rename" {
                if op == "merge" {
                    let (name, email) = author(a, identity)?;
                    v["author"] = json!(name);
                    v["email"] = json!(email);
                }
                let dest = format!("refs/heads/{target}");
                v["tip"] = json!(git(p, &["rev-parse", "--verify", &dest]).await?.trim());
                v["diff"] = json!(
                    git(
                        p,
                        &[
                            "diff",
                            "--no-ext-diff",
                            "--no-textconv",
                            "HEAD",
                            &dest,
                            "--"
                        ]
                    )
                    .await?
                );
            }
        }
        "reset" | "cherry_pick" | "revert" => {
            protect(a, id, head)?;
            if !clean {
                return Err("Arbre de travail propre requis".into());
            }
            inspect::revision(target)?;
            v["tip"] = json!(git(
                p,
                &["rev-parse", "--verify", &format!("{target}^{{commit}}")]
            )
            .await?
            .trim());
            v["diff"] = json!(
                git(
                    p,
                    &[
                        "diff",
                        "--no-ext-diff",
                        "--no-textconv",
                        "HEAD",
                        target,
                        "--"
                    ]
                )
                .await?
            );
            v["commits"] = json!(git(p, &["log", "--oneline", &format!("{target}..HEAD")]).await?);
        }
        _ => return Err("Opération non disponible".into()),
    }
    Ok(v)
}
async fn digest(p: &PathBuf, v: &Value) -> Result<String, String> {
    run(
        command(),
        p,
        &["hash-object", "--stdin"],
        Some(&v.to_string()),
    )
    .await
}
pub async fn request(a: &App, p: &PathBuf, identity: &str, b: Value) -> Result<Value, String> {
    if b.get("remaining").is_some() {
        return Err("Plan interne réservé au service".into());
    }
    let v = snapshot(a, p, identity, &b).await?;
    let hash = digest(p, &v).await?;
    let repo = b["id"].as_i64().unwrap();
    if b["operation"] != "push" {
        let id = {
            let db = a.db.lock().unwrap();
            db.execute(
                "INSERT INTO reviews(repo,body,digest,state) VALUES(?,?,?,'running')",
                params![repo, b.to_string(), hash],
            ).map_err(storage)?;
            db.last_insert_rowid()
        };
        return decision::execute_running(a, id, p, &v, false).await;
    }
    let db = a.db.lock().unwrap();
    db.execute(
        "INSERT OR IGNORE INTO reviews(repo,body,digest,state) VALUES(?,?,?,'pending')",
        params![repo, b.to_string(), hash],
    )
    .map_err(storage)?;
    let id: i64 = db
        .query_row(
            "SELECT id FROM reviews WHERE repo=? AND digest=? AND state='pending'",
            params![repo, hash],
            |r| r.get(0),
        )
        .map_err(storage)?;
    remember(id, &hash, v);
    a.events.send_modify(|n| *n += 1);
    Ok(json!({"id":id,"state":"pending"}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chunks() {
        let patch =
            "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1 +1 @@\n-a\n+b\n@@ -20 +20 @@\n-x\n+y\n";
        assert!(!selected(patch, "1").unwrap().contains("+y"));
        assert!(!selected(patch, "2").unwrap().contains("+b"));
        assert_eq!(selected(patch, "1,2").unwrap(), patch);
        assert!(selected(patch, "3").is_err());
    }
}
