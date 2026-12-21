use super::*;
use rusqlite::params;

pub fn migrate(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS watches(folder TEXT PRIMARY KEY,mode TEXT NOT NULL,identity TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS refresh(repo INTEGER PRIMARY KEY,updated INTEGER NOT NULL,detail TEXT NOT NULL);")
}
pub fn watches(db: &Connection) -> Result<Vec<Value>, String> {
    let mut q = db
        .prepare("SELECT folder,mode,identity FROM watches ORDER BY length(folder) DESC")
        .map_err(storage)?;
    let rows=q.query_map([],|r|Ok(json!({"folder":r.get::<_,String>(0)?,"mode":r.get::<_,String>(1)?,"identity":r.get::<_,String>(2)?}))).map_err(storage)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(storage)
}
pub fn save(a: &App, b: &Value) -> Result<Value, String> {
    let folder = b["folder"].as_str().unwrap_or("").replace('/', "\\");
    if !folder.is_empty() {
        let path = directory_for(&folder)?;
        if !path.is_dir() || path.canonicalize().ok() != Some(path) {
            return Err("Dossier inaccessible".into());
        }
    }
    let mode = b["mode"].as_str().ok_or("Mode requis")?;
    let identity = b["identity"].as_str().unwrap_or("").trim();
    let db = a.db.lock().unwrap();
    match mode {
        "manual" | "automatic" | "smart" => db.execute(
            "INSERT OR REPLACE INTO watches VALUES(?,?,?)",
            params![folder, mode, identity],
        ),
        "off" => db.execute("DELETE FROM watches WHERE folder=?", [&folder]),
        _ => return Err("Mode de surveillance invalide".into()),
    }
    .map_err(storage)?;
    a.events.send_modify(|n| *n += 1);
    Ok(json!({"watches":watches(&db)?}))
}
fn rule<'a>(rules: &'a [Value], name: &str) -> Option<&'a Value> {
    let name = name.to_lowercase();
    rules.iter().find(|r| {
        let folder = r["folder"].as_str().unwrap_or("").to_lowercase();
        folder.is_empty() || name.starts_with(&format!("{folder}\\")) || name == folder
    })
}
async fn discover(a: &Shared, rules: &[Value]) -> Result<(), String> {
    if rules.is_empty() {
        return Ok(());
    }
    let base = root()?;
    let items = tokio::task::spawn_blocking(move || scan(base))
        .await
        .map_err(|_| "Scan arrêté")??;
    for name in items {
        let Some(r) = rule(rules, &name) else {
            continue;
        };
        let identity = r["identity"].as_str().unwrap_or("");
        let folder = directory_for(&name)?;
        let path = folder.to_str().ok_or("Chemin non Unicode")?;
        let db = a.db.lock().unwrap();
        let exists: bool = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM repositories WHERE path=?)",
                [path],
                |r| r.get(0),
            )
            .map_err(storage)?;
        if exists {
            continue;
        }
        let valid: bool = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM authors WHERE identity=?)",
                [identity],
                |r| r.get(0),
            )
            .map_err(storage)?;
        if r["mode"] == "manual" || (r["mode"] == "smart" && !valid) {
            continue;
        }
        let selected = if valid { identity } else { "" };
        db.execute(
            "INSERT OR IGNORE INTO repositories(path,identity) VALUES(?,?)",
            params![path, selected],
        )
        .map_err(storage)?;
        a.events.send_modify(|n| *n += 1);
    }
    Ok(())
}

pub async fn cycle(a: &Shared) -> Result<(), String> {
    let rules = watches(&a.db.lock().unwrap())?;
    discover(a, &rules).await?;
    let catalog = execute(a.clone(), json!({"action":"repo_list"})).await?;
    for r in catalog["repositories"]
        .as_array()
        .ok_or("Catalogue absent")?
    {
        let mode = r["sync"]["mode"].as_str().unwrap_or("manual");
        if mode == "manual" || r["destination"].is_null() {
            continue;
        }
        let id = r["id"].as_i64().unwrap();
        let interval = r["sync"]["minutes"].as_i64().unwrap_or(5) * 60;
        let due: bool =
            a.db.lock()
                .unwrap()
                .query_row(
                    "SELECT COALESCE((SELECT updated FROM refresh WHERE repo=?),0)+?<=unixepoch()",
                    params![id, interval],
                    |r| r.get(0),
                )
                .map_err(storage)?;
        if !due {
            continue;
        }
        let _guard = a.operations.lock().await;
        let result = execute(
            a.clone(),
            json!({"action":if mode=="pull"{"repo_pull"}else{"repo_fetch"},"id":id}),
        )
        .await;
        let detail = match result {
            Ok(_) => "OK".to_owned(),
            Err(e) => e,
        };
        a.db.lock()
            .unwrap()
            .execute(
                "INSERT OR REPLACE INTO refresh VALUES(?,unixepoch(),?)",
                params![id, detail],
            )
            .map_err(storage)?;
    }
    Ok(())
}
pub async fn worker(a: Shared) {
    loop {
        if let Err(e) = cycle(&a).await {
            eprintln!("Actualisation : {e}")
        }
        tokio::time::sleep(Duration::from_secs(30)).await;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nearest() {
        let rules = [
            json!({"folder":"a\\b","mode":"manual"}),
            json!({"folder":"a","mode":"smart"}),
        ];
        assert_eq!(rule(&rules, "a\\B\\repo").unwrap()["mode"], "manual");
        assert_eq!(rule(&rules, "a\\bc\\repo").unwrap()["mode"], "smart");
        assert!(rule(&rules, "archive\\repo").is_none())
    }
}
