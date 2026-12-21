use super::*;

// Replay into unattached trees before moving the clean branch once.
async fn series(p: &PathBuf, base: &str) -> Result<Vec<String>, String> {
    let log = git(
        p,
        &[
            "rev-list",
            "--reverse",
            "--parents",
            &format!("{base}..HEAD"),
            "--",
        ],
    )
    .await?;
    let mut ids = Vec::new();
    for row in log.lines() {
        let parts = row.split_whitespace().collect::<Vec<_>>();
        if parts.len() != 2 {
            return Err("Rebase réservé aux historiques linéaires ayant un ancêtre commun".into());
        }
        ids.push(parts[0].to_owned())
    }
    if ids.is_empty() {
        return Err("Aucun commit à rejouer".into());
    }
    Ok(ids)
}
fn order(ids: Vec<String>, plan: &str) -> Result<Vec<String>, String> {
    if plan.trim().is_empty() {
        return Ok(ids);
    }
    let mut selected = vec![];
    for item in plan
        .split([',', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        inspect::revision(item)?;
        let candidates = ids
            .iter()
            .filter(|s| s.starts_with(item))
            .collect::<Vec<_>>();
        if candidates.len() != 1 || selected.contains(candidates[0]) {
            return Err("Empreinte absente, ambiguë ou dupliquée".into());
        }
        selected.push(candidates[0].clone())
    }
    if selected.is_empty() {
        return Err("Aucun commit choisi".into());
    }
    Ok(selected)
}
pub async fn prepare(a: &App, p: &PathBuf, identity: &str, v: &mut Value) -> Result<(), String> {
    let b = v["request"].clone();
    let target = inspect::revision(b["target"].as_str().ok_or("Base requise")?)?;
    let base = git(
        p,
        &["rev-parse", "--verify", &format!("{target}^{{commit}}")],
    )
    .await?
    .trim()
    .to_owned();
    let next = if let Some(items) = b["remaining"].as_array() {
        items
            .iter()
            .map(|x| inspect::revision(x.as_str().unwrap_or("")).map(String::from))
            .collect::<Result<Vec<_>, _>>()?
    } else {
        order(series(p, &base).await?, b["plan"].as_str().unwrap_or(""))?
    };
    v["base"] = json!(base);
    v["remaining"] = json!(next);
    let Some(first) = next.first() else {
        v["diff"] = json!(
            git(
                p,
                &[
                    "diff",
                    "--no-ext-diff",
                    "--no-textconv",
                    "HEAD",
                    &base,
                    "--"
                ]
            )
            .await?
        );
        v["commits"] = json!(git(p, &["log", "--oneline", &format!("{base}..HEAD"), "--"]).await?);
        v["phase"] = json!("Déplacer la branche vers le nouvel historique");
        return Ok(());
    };
    let (name, email) = author(a, identity)?;
    let meta = git(
        p,
        &[
            "show",
            "-s",
            "--format=%an%x00%ae%x00%aI%x00%B",
            first,
            "--",
        ],
    )
    .await?;
    let parts = meta.splitn(4, '\0').collect::<Vec<_>>();
    if parts.len() != 4 {
        return Err("Auteur du commit indisponible".into());
    }
    let result = git(
        p,
        &[
            "merge-tree",
            "--write-tree",
            &format!("--merge-base={first}^"),
            &base,
            first,
        ],
    )
    .await
    .map_err(|_| "Conflit de rebase ou version Git incompatible. Branche inchangée.")?;
    let tree = inspect::revision(result.lines().next().unwrap_or(""))?;
    v["tree"] = json!(tree);
    v["phase"] = json!(format!("Rejouer {} · {} restant(s)", first, next.len()));
    v["author"] = json!(parts[0]);
    v["email"] = json!(parts[1]);
    v["date"] = json!(parts[2]);
    v["committer"] = json!(name);
    v["committerEmail"] = json!(email);
    v["message"] = json!(parts[3].trim_end_matches('\n'));
    v["commits"] = json!(next.join("\n"));
    v["diff"] = json!(
        git(
            p,
            &["diff", "--no-ext-diff", "--no-textconv", &base, tree, "--"]
        )
        .await?
    );
    Ok(())
}
pub async fn apply(a: &App, p: &PathBuf, v: &Value) -> Result<String, String> {
    let mut current = v.clone();
    loop {
        let hash = step(p, &current).await?;
        let remaining = current["remaining"].as_array().ok_or("Plan invalide")?;
        if remaining.is_empty() {
            return Ok(hash);
        }
        let b = json!({"id":v["repo"],"operation":"rebase","target":hash.trim(),"remaining":&remaining[1..]});
        current = snapshot(a, p, v["identity"].as_str().ok_or("Identité absente")?, &b).await?;
        if current["status"] != v["status"] {
            return Err("Branche modifiée pendant le rebase".into());
        }
    }
}
async fn step(p: &PathBuf, v: &Value) -> Result<String, String> {
    let text = |k: &str| v[k].as_str().unwrap_or_default();
    let remaining = v["remaining"].as_array().ok_or("Plan invalide")?;
    if remaining.is_empty() {
        return git(p, &["reset", "--keep", text("base")]).await;
    }
    let mut cmd = command();
    for (env, key) in [
        ("GIT_AUTHOR_NAME", "author"),
        ("GIT_AUTHOR_EMAIL", "email"),
        ("GIT_AUTHOR_DATE", "date"),
        ("GIT_COMMITTER_NAME", "committer"),
        ("GIT_COMMITTER_EMAIL", "committerEmail"),
    ] {
        cmd.env(env, text(key));
    }
    let hash = run(
        cmd,
        p,
        &["commit-tree", text("tree"), "-p", text("base")],
        Some(&format!("{}\n", text("message"))),
    )
    .await?;
    Ok(hash)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interactive() {
        let ids = vec!["12345678".to_owned(), "abcdef12".to_owned()];
        assert_eq!(
            order(ids.clone(), "abcdef1,1234567").unwrap(),
            ["abcdef12", "12345678"]
        );
        assert!(order(ids.clone(), "abcdef1,abcdef1").is_err());
        assert_eq!(order(ids, "1234567").unwrap(), ["12345678"]);
    }
}
