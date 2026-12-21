use super::*;

// Only change the two identity headers and the link to the rewritten parent.
fn replace(
    raw: &str,
    name: &str,
    email: &str,
    parent: Option<(&str, &str)>,
) -> Result<String, String> {
    let (headers, body) = raw.split_once("\n\n").ok_or("Commit invalide")?;
    let mut lines = headers.lines();
    let tree = lines
        .next()
        .filter(|s| s.starts_with("tree "))
        .ok_or("Arbre absent")?;
    let mut out = format!("{tree}\n");
    if let Some((old, new)) = parent {
        if lines.next().and_then(|s| s.strip_prefix("parent ")) != Some(old) {
            return Err("Historique différent du plan".into());
        }
        out.push_str(&format!("parent {new}\n"));
    }
    let mut original = None;
    for role in ["author", "committer"] {
        let line = lines
            .next()
            .and_then(|s| s.strip_prefix(&format!("{role} {name} <")))
            .ok_or("Auteur différent ou historique non linéaire")?;
        let (addr, date) = line.split_once("> ").ok_or("Adresse absente")?;
        if original.is_some_and(|s| s != addr) {
            return Err("Identités différentes".into());
        }
        original = Some(addr);
        out.push_str(&format!("{role} {name} <{email}> {date}\n"));
    }
    if lines.next().is_some() {
        return Err("Signature ou en-têtes supplémentaires".into());
    }
    Ok(format!("{out}\n{body}"))
}

pub(super) async fn rewrite(p: &PathBuf, v: &Value) -> Result<String, String> {
    let branch = format!(
        "refs/heads/{}",
        v["branch"].as_str().ok_or("Branche absente")?
    );
    let plan = v["request"]["plan"].as_str().ok_or("Plan absent")?;
    let ids: Vec<_> = plan.split(',').collect();
    let tip = *ids.last().ok_or("Plan vide")?;
    if ids.len() > 100
        || ids
            .iter()
            .any(|id| !matches!(id.len(), 40 | 64) || inspect::revision(id).is_err())
        || git(p, &["rev-parse", "--verify", &branch]).await?.trim() != tip
    {
        return Err("Plan différent de la branche".into());
    }
    if !git(p, &["branch", "-r", "--contains", ids[0]])
        .await?
        .trim()
        .is_empty()
    {
        return Err("Commit déjà publié".into());
    }
    let mut previous = None;
    for id in ids {
        let raw_commit = String::from_utf8(
            raw(
                command(),
                p,
                &["--no-replace-objects", "cat-file", "commit", id],
                None,
            )
            .await?,
        )
        .map_err(|_| "Commit non UTF-8")?;
        let updated = replace(
            &raw_commit,
            v["author"].as_str().ok_or("Auteur requis")?,
            v["email"].as_str().ok_or("Adresse requise")?,
            previous
                .as_ref()
                .map(|(old, new): &(&str, String)| (*old, new.as_str())),
        )?;
        let hash = run(
            command(),
            p,
            &["hash-object", "-w", "-t", "commit", "--stdin"],
            Some(&updated),
        )
        .await?;
        let new = inspect::revision(hash.trim())?;
        if raw(
            command(),
            p,
            &["--no-replace-objects", "cat-file", "commit", new],
            None,
        )
        .await?
            != updated.as_bytes()
        {
            return Err("Vérification impossible".into());
        }
        previous = Some((id, new.to_owned()));
    }
    let (_, new) = previous.ok_or("Plan vide")?;
    git(
        p,
        &[
            "update-ref",
            "-m",
            "LocalGit: GitHub noreply",
            &branch,
            &new,
            tip,
        ],
    )
    .await
}

#[test]
fn preserves_tree_and_body() {
    let input = "tree abc\nparent old\nauthor A <old> 1 +0000\ncommitter A <old> 2 +0000\n\nmsg\n";
    assert_eq!(
        replace(input, "A", "new", Some(("old", "new"))).unwrap(),
        input.replace("old", "new")
    );
    assert!(replace(input, "B", "new", Some(("old", "new"))).is_err());
    assert!(replace(input, "A", "new", None).is_err());
}
