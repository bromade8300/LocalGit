use super::*;

fn store_author(a: &App, b: &Value) -> Result<Value, String> {
    let text = |k: &str| {
        b[k].as_str()
            .filter(|s| {
                !s.trim().is_empty()
                    && s.len() <= 150
                    && !s.contains(['<', '>'])
                    && !s.chars().any(char::is_control)
            })
            .ok_or("Identité invalide")
    };
    let (identity, name, email) = (text("identity")?, text("name")?, text("email")?);
    if identity.contains(':') {
        return Err("Adresse gérée par le fournisseur".into());
    }
    if !email.contains('@') || email.contains(' ') {
        return Err("Adresse invalide".into());
    }
    a.db.lock().unwrap().execute("INSERT INTO authors VALUES(?,?,?) ON CONFLICT(identity) DO UPDATE SET name=excluded.name,email=excluded.email",params![identity,name,email]).map_err(storage)?;
    Ok(json!({"identity":identity}))
}
fn transition(a: &App, id: i64, from: &str, to: &str) -> Result<Value, String> {
    let n =
        a.db.lock()
            .unwrap()
            .execute(
                "UPDATE reviews SET state=? WHERE id=? AND state=?",
                params![to, id, from],
            )
            .map_err(storage)?;
    if n != 1 {
        return Err("Demande déjà traitée".into());
    }
    PREVIEWS.lock().unwrap().retain(|entry| entry.0 != id);
    a.events.send_modify(|v| *v += 1);
    Ok(json!({"id":id,"state":to}))
}
pub async fn desktop(a: &App, b: Value) -> Result<Value, String> {
    if b["action"] == "author" {
        return store_author(a, &b);
    }
    let id = b["id"].as_i64().ok_or("Numéro requis")?;
    if b["action"] == "associate" {
        let identity = b["identity"].as_str().ok_or("Compte requis")?;
        accounts::Account::load(a, identity)?;
        let mut db = a.db.lock().unwrap();
        let tx = db.transaction().map_err(storage)?;
        if tx
            .execute(
                "UPDATE repositories SET identity=? WHERE id=?",
                params![identity, id],
            )
            .map_err(storage)?
            != 1
        {
            return Err("Dépôt absent".into());
        }
        tx.execute("DELETE FROM destinations WHERE repo=?", [id])
            .map_err(storage)?;
        tx.execute(
            "UPDATE reviews SET state='invalidated' WHERE repo=? AND state='pending'",
            [id],
        )
        .map_err(storage)?;
        tx.commit().map_err(storage)?;
        a.events.send_modify(|n| *n += 1);
        return Ok(json!({"id":id}));
    }
    if b["action"] == "protection" {
        let rules = b["branches"].as_str().ok_or("Règles requises")?;
        a.db.lock().unwrap().execute("INSERT INTO protections VALUES(?,?) ON CONFLICT(repo) DO UPDATE SET branches=excluded.branches",params![id,rules]).map_err(storage)?;
        return Ok(json!({"branches":rules}));
    }
    if b["action"] == "decide" && b["approve"] == false {
        return transition(a, id, "pending", "rejected");
    }
    let (body,hash,p,identity):(String,String,String,String)=a.db.lock().unwrap().query_row(
 "SELECT body,digest,path,identity FROM reviews JOIN repositories ON repo=repositories.id WHERE reviews.id=? AND state='pending'",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).map_err(|_|"Demande absente ou traitée")?;
    let p = PathBuf::from(p);
    check(&p)?;
    if b["action"] == "review" {
        let entries = PREVIEWS.lock().unwrap();
        if let Some((_, _, view)) = entries.iter().find(|(key, digest, _)| {
            *key == id && digest == &hash
        }) {
            return Ok(json!({"id":id,"view":view,"digest":hash}));
        }
    }
    let req = serde_json::from_str(&body).map_err(|_| "Requête illisible")?;
    let view = match snapshot(a, &p, &identity, &req).await {
        Ok(v) if digest(&p, &v).await? == hash => v,
        _ => {
            transition(a, id, "pending", "invalidated")?;
            return Err("Demande périmée. Refaire la demande.".into());
        }
    };
    if b["action"] == "review" {
        remember(id, &hash, view.clone());
        return Ok(json!({"id":id,"view":view,"digest":hash}));
    }
    if b["approve"] != true || b["digest"] != hash {
        return Err("Accord explicite sur cette version requis".into());
    }
    transition(a, id, "pending", "running")?;
    execute_running(a, id, &p, &view, true).await
}

pub(super) async fn execute_running(a: &App, id: i64, p: &PathBuf, view: &Value, reviewed: bool) -> Result<Value, String> {
    let result = perform(a, p, view, reviewed).await;
    if let Err(message) = &result {
        if reviewed && view["request"]["operation"] == "push" && message.starts_with("Git push (code ") {
            let _ = a.db.lock().unwrap().execute(
                "INSERT OR REPLACE INTO push_errors(review,message) VALUES(?,?)", params![id,message]);
        }
    }
    let result_state = transition(
        a,
        id,
        "running",
        if result.is_ok() {
            "completed"
        } else {
            "failed"
        },
    )?;
    result?;
    Ok(result_state)
}

async fn perform(a: &App, p: &PathBuf, v: &Value, reviewed: bool) -> Result<(), String> {
    let b = &v["request"];
    let target = b["target"].as_str().unwrap_or_default();
    let tip = v["tip"].as_str().unwrap_or_default();
    match b["operation"].as_str().unwrap_or_default() {
        "stash_push" | "stash_apply" | "stash_pop" | "stash_drop" => stash::perform(p, v).await?,
        "noreply" => noreply::rewrite(p,v).await?,
        "rebase" => rebase::apply(a, p, v).await?,
        "merge" => {
            let mut cmd = command();
            cmd.env("GIT_COMMITTER_NAME", v["author"].as_str().unwrap())
                .env("GIT_COMMITTER_EMAIL", v["email"].as_str().unwrap());
            run(
                cmd,
                p,
                &["merge", "--no-ff", "--no-commit", "--no-edit", tip],
                None,
            )
            .await?
        }
        "push" if reviewed => remote::push(a, p, v).await?,
        "switch" => git(p, &["switch", "--no-guess", "--", target]).await?,
        "rename" => git(p, &["branch", "-m", "--", target]).await?,
        "delete" => git(p, &["branch", "-d", "--", target]).await?,
        "merge_ff" => git(p, &["merge", "--ff-only", tip]).await?,
        "reset" => git(p, &["reset", "--hard", tip]).await?,
        "cherry_pick" => git(p, &["cherry-pick", "--no-commit", tip]).await?,
        "revert" => git(p, &["revert", "--no-commit", tip]).await?,
        "commit" => {
            let file = b["file"].as_str().unwrap_or_default();
            if !file.is_empty() {
                if v["new"] == true {
                    git(p, &["--literal-pathspecs", "add", "--", file]).await?;
                } else {
                    run(
                        command(),
                        p,
                        &["apply", "--cached", "--whitespace=nowarn", "-"],
                        v["diff"].as_str(),
                    )
                    .await?;
                }
            }
            let mut cmd = command();
            for role in ["AUTHOR", "COMMITTER"] {
                cmd.env(format!("GIT_{role}_NAME"), v["author"].as_str().unwrap())
                    .env(format!("GIT_{role}_EMAIL"), v["email"].as_str().unwrap());
            }
            run(
                cmd,
                p,
                &["commit", "--no-gpg-sign", "--cleanup=verbatim", "-F", "-"],
                b["message"].as_str(),
            )
            .await?
        }
        _ => return Err("Opération indisponible".into()),
    };
    Ok(())
}
