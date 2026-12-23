use super::*;

fn project_from_url<'a>(dest: &'a str, host: &str, github: bool) -> Result<&'a str, String> {
    let path = dest
        .strip_prefix(&format!("https://{host}/"))
        .or_else(|| dest.strip_prefix(&format!("git@{host}:")))
        .ok_or("Destination incompatible avec le compte")?;
    let project = path.strip_suffix(".git").unwrap_or(path);
    if !valid_project(project) || github && project.matches('/').count() != 1 {
        return Err("Projet distant invalide".into());
    }
    Ok(project)
}

fn payload(github: bool, project: &str, b: &Value) -> Result<(String, Value), String> {
    let title = b["title"].as_str().unwrap_or_default().trim();
    let source = b["source"].as_str().ok_or("Branche source requise")?;
    let target = b["target"].as_str().ok_or("Branche cible requise")?;
    if source == target || source.is_empty() || target.is_empty() {
        return Err("Deux branches distinctes sont requises".into());
    }
    if title.is_empty() || title.chars().any(char::is_control) {
        return Err("Titre requis sur une ligne".into());
    }
    let body = match b.get("body") {
        None => "",
        Some(v) => v.as_str().ok_or("Description invalide")?,
    };
    let draft = match b.get("draft") {
        None => false,
        Some(v) => v.as_bool().ok_or("Option draft invalide")?,
    };
    if github {
        Ok((
            format!("repos/{project}/pulls"),
            json!({"title":title,"head":source,"base":target,"body":body,"draft":draft}),
        ))
    } else {
        let title = if draft && !title.to_ascii_lowercase().starts_with("draft:") {
            format!("Draft: {title}")
        } else {
            title.to_owned()
        };
        Ok((
            format!("projects/{}/merge_requests", project.replace('/', "%2F")),
            json!({"title":title,"source_branch":source,"target_branch":target,"description":body}),
        ))
    }
}

fn result(github: bool, data: &Value) -> Result<Value, String> {
    let (number, url) = if github {
        ("number", "html_url")
    } else {
        ("iid", "web_url")
    };
    match (data[number].as_u64(), data[url].as_str()) {
        (Some(n), Some(link)) => Ok(json!({"number":n,"url":link})),
        _ => Err("Réponse inattendue. Vérifier les demandes distantes avant de réessayer.".into()),
    }
}

pub async fn create(
    a: &App,
    id: i64,
    p: &PathBuf,
    identity: &str,
    b: &Value,
) -> Result<Value, String> {
    for field in ["source", "target"] {
        review::branch(p, b[field].as_str().ok_or("Branche requise")?).await?;
    }
    let dest = destination(a, id, p, identity).await?;
    let account = Account::load(a, identity)?;
    let project = project_from_url(&dest, account.host(), account.github)?;
    let (path, body) = payload(account.github, project, b)?;
    tokio::task::spawn_blocking(move || {
        let data = account.api(&path, Some(body))?;
        result(account.github, &data)
    })
    .await
    .map_err(|_| "Création interrompue, vérifier le projet distant")?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn providers() {
        let b =
            json!({"source":"feat/a","target":"main","title":"Test","body":"Texte","draft":true});
        let gh = project_from_url("git@github.com:a/b.git", "github.com", true).unwrap();
        assert_eq!(
            payload(true, gh, &b).unwrap(),
            (
                "repos/a/b/pulls".into(),
                json!({"title":"Test","head":"feat/a","base":"main","body":"Texte","draft":true})
            )
        );
        let gl = project_from_url("https://gitlab.com/a/b/c.git", "gitlab.com", false).unwrap();
        assert_eq!(
            payload(false, gl, &b).unwrap(),
            (
                "projects/a%2Fb%2Fc/merge_requests".into(),
                json!({"title":"Draft: Test","source_branch":"feat/a","target_branch":"main","description":"Texte"})
            )
        );
        assert_eq!(
            result(false, &json!({"id":33,"iid":2,"web_url":"link"})).unwrap(),
            json!({"number":2,"url":"link"})
        );
        assert_eq!(
            result(true, &json!({"number":4,"html_url":"link"})).unwrap()["number"],
            4
        );
    }
    #[test]
    fn invalid_requests() {
        for dest in [
            "https://github.com.evil/a/b",
            "https://github.com/a/../b",
            "git@github.com:a/b?x",
        ] {
            assert!(project_from_url(dest, "github.com", true).is_err());
        }
        assert!(payload(
            true,
            "a/b",
            &json!({"source":"a","target":"a","title":"Test"})
        )
        .is_err());
        assert!(payload(
            false,
            "a/b",
            &json!({"source":"a","target":"b","title":" "})
        )
        .is_err());
    }
}
