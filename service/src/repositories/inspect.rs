use super::*;
fn image(data: &[u8]) -> Option<String> {
    use base64::Engine;
    let mime = if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        "png"
    } else if data.starts_with(b"\xff\xd8\xff") {
        "jpeg"
    } else if data.starts_with(b"GIF89a") || data.starts_with(b"GIF87a") {
        "gif"
    } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
        "webp"
    } else {
        return None;
    };
    Some(format!(
        "data:image/{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(data)
    ))
}
async fn blob(path: &PathBuf, rev: &str, file: &str) -> Vec<u8> {
    raw(
        command(),
        path,
        &["cat-file", "blob", &format!("{rev}:{file}")],
        None,
    )
    .await
    .unwrap_or_default()
}
pub fn revision(s: &str) -> Result<&str, String> {
    if !(7..=64).contains(&s.len()) || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("Empreinte de commit invalide".into());
    }
    Ok(s)
}
pub async fn read(path: &PathBuf, b: &Value, id: i64, identity: &str) -> Result<Value, String> {
    let op = b["action"].as_str().unwrap();
    let field = |k: &str| b[k].as_str().unwrap_or_default();
    let file = field("file");
    if !file.is_empty()
        && (file.contains(':')
            || file.starts_with(['/', '\\'])
            || file
                .split(['/', '\\'])
                .any(|s| matches!(s, ".." | "." | "")))
    {
        return Err("Chemin de fichier invalide".into());
    }
    let mut args = vec!["--literal-pathspecs"];
    let offset = format!("--skip={}", b["offset"].as_u64().unwrap_or(0).min(10000000));
    let author = format!("--author={}", field("author"));
    let query = format!("--grep={}", field("query"));
    let since = format!("--since={}", field("since"));
    let count = format!("-{}", b["limit"].as_u64().unwrap_or(100).clamp(1, 100));
    let unified = format!("--unified={}", b["context"].as_u64().unwrap_or(3).min(100));
    match op {
        "repo_context" => args.extend([
            "status",
            "--porcelain=v2",
            "--branch",
            "--no-renames",
            "-z",
            "--untracked-files=all",
        ]),
        "repo_summary" => {
            let status = git(
                path,
                &[
                    "status",
                    "--porcelain=v2",
                    "--branch",
                    "--show-stash",
                    "--ignore-submodules=all",
                ],
            )
            .await?;
            let mut v = json!({"id":id,"identity":identity,"modified":0,"conflicts":0,"stash":0,"ahead":null,"behind":null,"updated":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs()});
            for line in status.lines() {
                if let Some(head) = line.strip_prefix("# branch.head ") {
                    v["branch"] = json!(head)
                }
                if let Some(s) = line.strip_prefix("# stash ") {
                    v["stash"] = json!(s.parse::<u64>().ok())
                }
                if let Some((a, z)) = line
                    .strip_prefix("# branch.ab +")
                    .and_then(|s| s.split_once(" -"))
                {
                    v["ahead"] = json!(a.parse::<u64>().ok());
                    v["behind"] = json!(z.parse::<u64>().ok())
                }
                for (key, yes) in [
                    ("modified", !line.starts_with('#')),
                    ("conflicts", line.starts_with("u ")),
                ] {
                    if yes {
                        v[key] = json!(v[key].as_u64().unwrap() + 1)
                    }
                }
            }
            return Ok(v);
        }
        "repo_revision" => {
            let rev = revision(field("from"))?;
            args.extend([
                "show",
                "--format=",
                "--first-parent",
                "--diff-merges=first-parent",
                "--no-ext-diff",
                "--no-textconv",
                "--no-renames",
            ]);
            if file.is_empty() {
                args.extend(["--name-only", "-z"])
            }
            args.push(rev);
        }
        "repo_history" | "repo_timeline" => {
            args.extend(["log", "--fixed-strings", &count, &offset]);
            if op == "repo_history" {
                args.extend(["--graph", "--oneline", "--decorate=short"])
            } else {
                args.extend(["--topo-order", "--format=%H%x00%ct%x00%P%x00%s%x00"])
            }
            if field("branch").is_empty() {
                args.push("--all")
            } else {
                let branch = field("branch");
                if !branch
                    .chars()
                    .all(|c| c.is_alphanumeric() || "/_-.".contains(c))
                    || branch.starts_with('-')
                    || branch.contains("..")
                {
                    return Err("Branche invalide".into());
                }
                args.push(branch)
            }
            for (k, v) in [
                ("author", author.as_str()),
                ("query", &query),
                ("since", &since),
            ] {
                if !field(k).is_empty() {
                    args.push(v)
                }
            }
        }
        "repo_files" => args.extend(["ls-files", "--cached", "--others", "--exclude-standard"]),
        "repo_changes" => args.extend([
            "-c",
            "core.quotepath=false",
            "status",
            "--porcelain=v1",
            "-z",
            "--no-renames",
            "--untracked-files=all",
        ]),
        "repo_blame" => {
            if file.is_empty() {
                return Err("Fichier requis".into());
            }
            args.extend(["blame", "--date=short"]);
            if !field("from").is_empty() {
                args.push(revision(field("from"))?)
            }
        }
        _ => {
            args.extend([
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--ignore-submodules=all",
            ]);
            if b["stat"] == true {
                args.push("--stat")
            } else if b["context"].is_u64() {
                args.push(&unified)
            }
            if b["stat"] != true && b["words"] == true {
                args.push("--word-diff=plain")
            }
            if op == "repo_compare" {
                args.extend([revision(field("from"))?, revision(field("to"))?])
            } else if b["staged"] == true {
                args.push("--cached")
            }
        }
    }
    args.push("--");
    if !file.is_empty() {
        args.push(file)
    }
    if let Some(files) = b["files"].as_array() {
        if !file.is_empty() || files.is_empty() || files.len() > 100 {
            return Err("Utiliser file ou files (1 à 100)".into());
        }
        for item in files {
            let f = item.as_str().ok_or("Fichier requis")?;
            if f.contains(':') || f.split(['/', '\\']).any(|s| matches!(s, ".." | "." | "")) {
                return Err("Chemin invalide".into());
            }
            args.push(f);
        }
    }
    let output = git(path, &args).await?;
    if op == "repo_timeline" {
        let fields = output.split('\0').collect::<Vec<_>>();
        let commits=fields.chunks_exact(4).map(|p|json!({"sha":p[0].trim(),"time":p[1].parse::<i64>().ok(),"parents":p[2].split_whitespace().collect::<Vec<_>>(),"subject":p[3]})).collect::<Vec<_>>();
        return Ok(json!({"id":id,"commits":commits}));
    }
    if b["stat"] == true || b["max_lines"].is_u64() {
        return Ok(json!({"id":id,"output":output}));
    }
    if !file.is_empty() && matches!(op, "repo_diff" | "repo_compare" | "repo_revision") {
        let is_image = matches!(
            file.rsplit('.')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase()
                .as_str(),
            "png" | "jpg" | "jpeg" | "gif" | "webp"
        );
        let binary = output.contains("Binary files ");
        if is_image || (op == "repo_diff" && output.is_empty() && b["staged"] != true) {
            let (before, after) = match op {
                "repo_compare" => (
                    blob(path, field("from"), file).await,
                    blob(path, field("to"), file).await,
                ),
                "repo_revision" => (
                    blob(path, &format!("{}^", field("from")), file).await,
                    blob(path, field("from"), file).await,
                ),
                _ if b["staged"] == true => {
                    (blob(path, "HEAD", file).await, blob(path, "", file).await)
                }
                _ => {
                    let tracked = git(
                        path,
                        &[
                            "--literal-pathspecs",
                            "ls-files",
                            "--cached",
                            "--others",
                            "--exclude-standard",
                            "-z",
                            "--",
                            file,
                        ],
                    )
                    .await?;
                    let p = path.join(file);
                    let bytes = if tracked == format!("{}\0", file.replace('\\', "/"))
                        && p.is_file()
                        && p.canonicalize().ok() == Some(p.clone())
                        && p.metadata().map_err(|_| "Fichier absent")?.len() <= 2_000_000
                    {
                        std::fs::read(&p).map_err(|_| "Lecture impossible")?
                    } else {
                        vec![]
                    };
                    (blob(path, "", file).await, bytes)
                }
            };
            if is_image {
                return Ok(
                    json!({"id":id,"identity":identity,"output":output,"images":[image(&before),image(&after)],"binary":true}),
                );
            }
            if before.is_empty() && !after.is_empty() {
                if after.contains(&0) {
                    return Ok(json!({"id":id,"binary":true,"output":"Fichier binaire"}));
                }
                let preview = String::from_utf8_lossy(&after);
                let text = format!(
                    "Nouveau fichier\n@@ -0,0 +1,{} @@\n{}",
                    preview.lines().count(),
                    preview
                        .lines()
                        .map(|s| format!("+{s}\n"))
                        .collect::<String>()
                );
                return Ok(json!({"id":id,"identity":identity,"output":text}));
            }
        }
        return Ok(json!({"id":id,"identity":identity,"output":output,"binary":binary}));
    }
    Ok(json!({"id":id,"identity":identity,"output":output}))
}

#[cfg(test)]
#[tokio::test]
async fn compact_inspection() {
    let dir = std::env::temp_dir().join(format!("localgit-inspect-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let p = dir.canonicalize().unwrap();
    git(&p, &["init", "-b", "main"]).await.unwrap();
    std::fs::write(p.join("a b"), "one\ntwo\n").unwrap();
    git(&p, &["add", "--", "a b"]).await.unwrap();
    std::fs::write(p.join("a b"), "one\nthree\n").unwrap();
    let status = read(&p, &json!({"action":"repo_context"}), 1, "test")
        .await
        .unwrap();
    let out = status["output"].as_str().unwrap();
    assert!(
        out.contains("# branch.head main\0") && out.contains("1 AM ") && out.contains(" a b\0")
    );
    let mut b = json!({"action":"repo_diff","files":["a b"],"context":0,"max_lines":200});
    let diff = read(&p, &b, 1, "test").await.unwrap();
    assert!(diff["output"].as_str().unwrap().contains("+three"));
    b["stat"] = json!(true);
    let stat = read(&p, &b, 1, "test").await.unwrap();
    assert!(!stat["output"].as_str().unwrap().contains("+three"));
    b["files"] = json!(["../outside"]);
    assert!(read(&p, &b, 1, "test").await.is_err());
    std::fs::remove_dir_all(&p).unwrap();
}
