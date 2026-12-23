use super::*;

async fn list(p: &PathBuf) -> Result<String, String> {
    git(p, &["stash", "list", "--format=%H%x09%gs"]).await
}

fn find(entries: &str, target: &str) -> Result<String, String> {
    let mut matches = entries
        .lines()
        .enumerate()
        .filter(|(_, line)| line.split_once('\t').is_some_and(|(sha, _)| sha == target));
    let (index, _) = matches
        .next()
        .ok_or("Stash introuvable, actualiser repo_stash_list")?;
    if matches.next().is_some() {
        return Err("Empreinte de stash ambiguë".into());
    }
    Ok(format!("stash@{{{index}}}"))
}

pub(super) async fn selector(p: &PathBuf, target: &str) -> Result<String, String> {
    find(&list(p).await?, target)
}

pub(super) async fn read(p: &PathBuf, id: i64, b: &Value) -> Result<Value, String> {
    if b["action"] == "repo_stash_show" {
        let target = b["target"].as_str().ok_or("Empreinte requise")?;
        selector(p, target).await?;
        let diff = git(
            p,
            &[
                "stash",
                "show",
                "--no-ext-diff",
                "--no-textconv",
                "-p",
                "--include-untracked",
                target,
            ],
        )
        .await?;
        return Ok(json!({"id":id,"diff":diff}));
    }
    let entries = list(p).await?;
    let stashes = entries
        .lines()
        .enumerate()
        .filter_map(|(i, line)| {
            let (sha, message) = line.split_once('\t')?;
            Some(json!({"sha":sha,"message":message,"selector":format!("stash@{{{i}}}")}))
        })
        .collect::<Vec<_>>();
    Ok(json!({"id":id,"stashes":stashes}))
}

pub(super) async fn perform(p: &PathBuf, v: &Value) -> Result<String, String> {
    let b = &v["request"];
    let mut cmd = command();
    let mut args = vec!["stash"];
    if b["operation"] == "stash_push" {
        for role in ["AUTHOR", "COMMITTER"] {
            cmd.env(format!("GIT_{role}_NAME"), v["author"].as_str().unwrap())
                .env(format!("GIT_{role}_EMAIL"), v["email"].as_str().unwrap());
        }
        args.push("push");
        if b["include_untracked"] == true {
            args.push("--include-untracked");
        }
        if let Some(msg) = b["message"].as_str() {
            args.extend(["-m", msg]);
        }
    } else {
        let target = b["target"].as_str().unwrap();
        let current = selector(p, target).await?;
        if v["selector"] != current {
            return Err("Liste des stash modifiée".into());
        }
        let action = match b["operation"].as_str() {
            Some("stash_pop") => "pop",
            Some("stash_apply") => "apply",
            Some("stash_drop") => "drop",
            _ => return Err("Action inconnue".into()),
        };
        args.push(action);
        if action != "drop" && b["restore_index"] == true {
            args.push("--index");
        }
        args.push(if action == "apply" {
            target
        } else {
            v["selector"].as_str().unwrap()
        });
    }
    run(cmd, p, &args, None).await
}

#[test]
fn exact_stash_only() {
    let entries = "abc\tnew\ndef\told";
    assert_eq!(find(entries, "def").unwrap(), "stash@{1}");
    for invalid in ["--all", "stash@{0}", "ab", ""] {
        assert!(find(entries, invalid).is_err());
    }
    assert!(find("abc\tone\nabc\ttwo", "abc").is_err());
}
