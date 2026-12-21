use super::*;
use accounts::Account;
use rusqlite::params;

fn valid_project(project: &str) -> bool {
    project.len() <= 250
        && project.contains('/')
        && project.split('/').all(|part| {
            !part.is_empty()
                && !part.starts_with(['.', '-'])
                && !part.ends_with('.')
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
        })
}
fn url(account: &Account, project: &str, ssh: bool) -> Result<String, String> {
    if !valid_project(project) || account.github && project.matches('/').count() != 1 {
        return Err("Projet attendu sous la forme propriétaire/nom".into());
    }
    Ok(if ssh {
        format!("git@{}:{project}.git", account.host())
    } else {
        format!("https://{}/{project}.git", account.host())
    })
}
fn transport(a: &App, identity: &str, url: &str) -> Result<tokio::process::Command, String> {
    let mut cmd = command();
    cmd.env("GIT_CONFIG_GLOBAL", "NUL")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_ASKPASS", "")
        .env("SSH_ASKPASS", "");
    if url.starts_with("git@") {
        let (path, fp): (String, String) =
            a.db.lock()
                .unwrap()
                .query_row(
                    "SELECT path,fingerprint FROM keys WHERE identity=?",
                    [identity],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .map_err(|_| "Clé SSH du compte absente")?;
        if path.contains('\'') || fingerprint(&path)? != fp {
            return Err("Clé SSH modifiée".into());
        }
        cmd.env("GIT_ALLOW_PROTOCOL","ssh").env("GIT_SSH_COMMAND",format!("ssh -F none -o IdentitiesOnly=yes -o IdentityAgent=none -o BatchMode=yes -o StrictHostKeyChecking=yes -i '{}'",path.replace('\\',"/")));
    } else {
        let account = Account::load(a, identity)?;
        if !url.starts_with(&format!("https://{}/", account.host())) {
            return Err("Hôte incompatible".into());
        }
        cmd.env("GIT_ALLOW_PROTOCOL", "https");
        let config = [
            ("credential.helper".to_owned(), String::new()),
            ("http.followRedirects".into(), "false".into()),
            ("http.sslVerify".into(), "true".into()),
            ("http.extraHeader".into(), String::new()),
            (format!("http.{url}.extraHeader"), account.header()),
        ];
        cmd.env("GIT_CONFIG_COUNT", config.len().to_string());
        for (i, (k, v)) in config.into_iter().enumerate() {
            cmd.env(format!("GIT_CONFIG_KEY_{i}"), k)
                .env(format!("GIT_CONFIG_VALUE_{i}"), v);
        }
    }
    Ok(cmd)
}
pub fn fingerprint(path: &str) -> Result<String, String> {
    let result = Command::new("ssh-keygen.exe")
        .args(["-l", "-E", "sha256", "-f", path])
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .output()
        .map_err(|_| "OpenSSH requis")?;
    if !result.status.success() {
        return Err("Clé illisible".into());
    }
    String::from_utf8_lossy(&result.stdout)
        .split_whitespace()
        .nth(1)
        .map(String::from)
        .ok_or("Empreinte invalide".into())
}
pub fn ssh(a: &App, b: &Value) -> Result<Value, String> {
    let identity = b["identity"].as_str().ok_or("Compte requis")?;
    let account = Account::load(a, identity)?;
    let path = if b["generate"] == true {
        let dir = localgit_client::directory()
            .map_err(|_| "Profil absent")?
            .join("keys");
        std::fs::create_dir_all(&dir).map_err(|_| "Dossier SSH inaccessible")?;
        let file = dir.join(format!("{:032x}", rand::random::<u128>()));
        let result = Command::new("ssh-keygen.exe")
            .args(["-t", "ed25519", "-N", "", "-C", "LocalGit", "-f"])
            .arg(&file)
            .creation_flags(0x08000000)
            .stdin(Stdio::null())
            .output()
            .map_err(|_| "OpenSSH requis")?;
        if !result.status.success() {
            return Err("Génération impossible".into());
        }
        file.to_string_lossy().to_string()
    } else {
        b["path"].as_str().ok_or("Chemin requis")?.to_owned()
    };
    if !std::path::Path::new(&path).is_absolute() || path.ends_with(".pub") || path.contains('\'') {
        return Err("Chemin absolu vers la clé privée requis".into());
    }
    let fp = fingerprint(&path)?;
    let public = format!("{path}.pub");
    if fingerprint(&public)? != fp {
        return Err("La clé publique ne correspond pas".into());
    }
    if b["confirm"] == true {
        if b["fingerprint"] != fp {
            return Err("Empreinte modifiée".into());
        }
        if b["upload"] == true {
            let text = std::fs::read_to_string(public).map_err(|_| "Clé publique absente")?;
            let parts = text.split_whitespace().collect::<Vec<_>>();
            if parts.len() < 2
                || !matches!(parts[0], "ssh-ed25519" | "ssh-rsa" | "ecdsa-sha2-nistp256")
            {
                return Err("Format public non pris en charge".into());
            }
            account.api(
                "user/keys",
                Some(json!({"title":"LocalGit","key":format!("{} {}",parts[0],parts[1])})),
            )?;
        }
        a.db.lock()
            .unwrap()
            .execute(
                "INSERT OR REPLACE INTO keys VALUES(?,?,?)",
                params![identity, path, fp],
            )
            .map_err(storage)?;
    }
    Ok(json!({"identity":identity,"login":account.login,"path":path,"fingerprint":fp}))
}
pub async fn clone(a: &App, p: &PathBuf, identity: &str, b: &Value) -> Result<String, String> {
    let account = Account::load(a, identity)?;
    let url = url(
        &account,
        b["project"].as_str().ok_or("Projet requis")?,
        b["ssh"] == true,
    )?;
    let parent = p.parent().ok_or("Parent absent")?.to_path_buf();
    let mut args = vec![
        "clone",
        "--template=",
        "--no-local",
        "--no-recurse-submodules",
    ];
    if let Some(name) = b["branch"].as_str().filter(|s| !s.is_empty()) {
        review::branch(&parent, name).await?;
        args.extend(["--branch", name]);
    }
    if p.exists() {
        return Err("Destination existante".into());
    }
    std::fs::create_dir(p).map_err(|_| "Création impossible")?;
    args.extend(["--", &url, "."]);
    run(transport(a, identity, &url)?, p, &args, None).await?;
    Ok(url)
}
pub fn remember(a: &App, id: i64, identity: &str, url: &str) -> Result<(), String> {
    a.db.lock()
        .unwrap()
        .execute(
            "INSERT OR REPLACE INTO destinations VALUES(?,?,?)",
            params![id, identity, url],
        )
        .map_err(storage)?;
    Ok(())
}
pub async fn bind(
    a: &App,
    p: &PathBuf,
    id: i64,
    identity: &str,
    b: &Value,
) -> Result<Value, String> {
    let account = Account::load(a, identity)?;
    let project = b["project"].as_str().ok_or("Projet requis")?.to_owned();
    let dest = url(&account, &project, b["ssh"] == true)?;
    let has_origin = git(p, &["remote"]).await?.lines().any(|s| s == "origin");
    if has_origin {
        verify(p, &dest).await?
    }
    if b["publish"] == true {
        if has_origin {
            return Err("Remote déjà présent. Utiliser Associer.".into());
        }
        let description = b["description"].as_str().unwrap_or("").to_owned();
        let private = b["private"] != false;
        tokio::task::spawn_blocking(move||{
 let (owner,name)=project.rsplit_once('/').unwrap();
 let created=if account.github{
 let endpoint=if owner.eq_ignore_ascii_case(&account.login){"user/repos".into()}else{format!("orgs/{owner}/repos")};
 account.api(&endpoint,Some(json!({"name":name,"description":description,"private":private,"auto_init":false})))?
 }else{
 let ns=account.api(&format!("namespaces/{}",owner.replace('/',"%2F")),None)?;
 let namespace=ns["id"].as_u64().ok_or("Groupe absent")?;
 account.api("projects",Some(json!({"name":name,"path":name,"namespace_id":namespace,"description":description,"visibility":if private{"private"}else{"public"},"initialize_with_readme":false})))?
 };
 if !created[if account.github{"full_name"}else{"path_with_namespace"}].as_str().is_some_and(|s|s.eq_ignore_ascii_case(&project)){return Err("Projet distant à vérifier avant association".to_string())}
 Ok(())
 }).await.map_err(|_|"Création interrompue")??;
    }
    if !has_origin {
        git(p, &["remote", "add", "origin", &dest]).await?;
    }
    verify(p, &dest).await?;
    remember(a, id, identity, &dest)?;
    Ok(json!({"destination":dest}))
}
async fn verify(p: &PathBuf, dest: &str) -> Result<(), String> {
    for args in [
        vec!["remote", "get-url", "--all", "origin"],
        vec!["remote", "get-url", "--push", "--all", "origin"],
        vec!["ls-remote", "--get-url", dest],
    ] {
        if git(p, &args).await?.trim() != dest {
            return Err("Destination modifiée ou multiple. Revoir l’association.".into());
        }
    }
    Ok(())
}
pub async fn destination(a: &App, id: i64, p: &PathBuf, identity: &str) -> Result<String, String> {
    let dest: String =
        a.db.lock()
            .unwrap()
            .query_row(
                "SELECT url FROM destinations WHERE repo=? AND identity=?",
                params![id, identity],
                |r| r.get(0),
            )
            .map_err(|_| "Associer la destination depuis le bureau")?;
    verify(p, &dest).await?;
    Ok(dest)
}
pub async fn sync(
    a: &App,
    id: i64,
    p: &PathBuf,
    identity: &str,
    pull: bool,
) -> Result<Value, String> {
    let dest = destination(a, id, p, identity).await?;
    run(
        transport(a, identity, &dest)?,
        p,
        &[
            "fetch",
            "--no-recurse-submodules",
            "--no-tags",
            "--",
            &dest,
            "+refs/heads/*:refs/remotes/origin/*",
        ],
        None,
    )
    .await?;
    if pull {
        if !git(p, &["status", "--porcelain"]).await?.is_empty() {
            return Err("Pull suspendu. Modifications locales.".into());
        }
        let upstream = git(p, &["rev-parse", "--symbolic-full-name", "@{upstream}"]).await?;
        if !upstream.starts_with("refs/remotes/origin/") {
            return Err("Branche non suivie sur origin".into());
        }
        git(p, &["merge", "--ff-only", "--no-edit", upstream.trim()]).await?;
    }
    a.events.send_modify(|n| *n += 1);
    Ok(json!({"destination":dest,"mode":if pull{"pull"}else{"fetch"}}))
}
pub async fn preview(
    a: &App,
    p: &PathBuf,
    id: i64,
    identity: &str,
    head: &str,
    v: &mut Value,
) -> Result<(), String> {
    let dest = destination(a, id, p, identity).await?;
    let target = format!("refs/heads/{head}");
    let tip = git(p, &["rev-parse", "--verify", "HEAD"])
        .await?
        .trim()
        .to_owned();
    let remote = run(
        transport(a, identity, &dest)?,
        p,
        &["ls-remote", "--refs", "--", &dest, &target],
        None,
    )
    .await?;
    let base = remote.split_whitespace().next().unwrap_or_default();
    let range = if base.is_empty() {
        tip.clone()
    } else {
        inspect::revision(base)?;
        git(p, &["merge-base", "--is-ancestor", base, &tip])
            .await
            .map_err(|_| "Faire un fetch et vérifier la divergence")?;
        format!("{base}..{tip}")
    };
    let empty = run(
        command(),
        p,
        &["hash-object", "-w", "-t", "tree", "--stdin"],
        Some(""),
    )
    .await?;
    v["commits"] = json!(git(p, &["log", "--oneline", &range, "--"]).await?);
    if v["commits"] == "" {
        return Err("Aucun commit à envoyer".into());
    }
    v["diff"] = json!(
        git(
            p,
            &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                if base.is_empty() { empty.trim() } else { base },
                &tip,
                "--"
            ]
        )
        .await?
    );
    v["destination"] = json!(dest);
    v["tip"] = json!(tip);
    v["base"] = json!(base);
    v["target"] = json!(target);
    Ok(())
}
pub async fn push(a: &App, p: &PathBuf, v: &Value) -> Result<String, String> {
    let identity = v["identity"].as_str().unwrap();
    let dest = destination(a, v["repo"].as_i64().unwrap(), p, identity).await?;
    if v["destination"] != dest {
        return Err("Destination modifiée".into());
    }
    let target = v["target"].as_str().unwrap();
    let tip = v["tip"].as_str().unwrap();
    let base = v["base"].as_str().unwrap();
    let result = run(
        transport(a, identity, &dest)?,
        p,
        &[
            "push",
            "--no-follow-tags",
            "--recurse-submodules=no",
            &format!("--force-with-lease={target}:{base}"),
            "--",
            &dest,
            &format!("{tip}:{target}"),
        ],
        None,
    )
    .await?;
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projects() {
        for s in ["a/b", "a/b/c-12"] {
            assert!(valid_project(s))
        }
        for s in [
            "a/b?x",
            "a/../b",
            "x:y/z",
            "https://github.com/x/y",
            "-flag/x",
            "a/user@host",
        ] {
            assert!(!valid_project(s))
        }
    }
}
