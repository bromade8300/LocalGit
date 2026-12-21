use super::*;
pub fn migrate(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS spaces(name TEXT PRIMARY KEY,data TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS preferences(repo INTEGER PRIMARY KEY,data TEXT NOT NULL);",
    )
}
fn policy(v: &Value) -> Result<(), String> {
    if !matches!(
        v["mode"].as_str(),
        None | Some("inherit" | "manual" | "fetch" | "pull")
    ) || (v.get("minutes").is_some() && !matches!(v["minutes"].as_u64(), Some(1..=1440)))
    {
        return Err("Mode ou intervalle invalide".into());
    }
    if !matches!(v.get("label"), None | Some(Value::Null))
        && !v["label"].as_str().is_some_and(|s| s.chars().count() <= 128)
    {
        return Err("Nom affiché invalide".into());
    }
    Ok(())
}
pub fn save(a: &App, b: &Value) -> Result<Value, String> {
    let name = b["name"]
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() < 128)
        .ok_or("Nom requis")?;
    policy(b)?;
    a.db.lock()
        .unwrap()
        .execute(
            "INSERT INTO spaces VALUES(?,?) ON CONFLICT(name) DO UPDATE SET data=excluded.data",
            rusqlite::params![name, b.to_string()],
        )
        .map_err(storage)?;
    a.events.send_modify(|n| *n += 1);
    Ok(b.clone())
}
pub fn settings(a: &App, id: i64, b: &Value) -> Result<Value, String> {
    policy(b)?;
    let mut b = b.clone();
    if b["label"].as_str().is_some_and(|s| s.trim().is_empty()) {
        b["label"] = Value::Null;
    }
    let db = a.db.lock().unwrap();
    db.execute("INSERT INTO preferences VALUES(?,?) ON CONFLICT(repo) DO UPDATE SET data=json_patch(data,excluded.data)",rusqlite::params![id,b.to_string()]).map_err(storage)?;

    a.events.send_modify(|n| *n += 1);
    Ok(json!({"id":id}))
}
fn split(v: &Value) -> impl Iterator<Item = &str> {
    v.as_str()
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|x| !x.is_empty())
}
fn matches_space(s: &Value, r: &Value) -> bool {
    let p = &r["settings"];
    let name = r["name"].as_str().unwrap_or_default().replace('\\', "/");
    split(&p["spaces"]).any(|n| s["name"] == n)
        || s["identity"] == r["identity"]
        || split(&p["tags"]).any(|t| s["tag"] == t)
        || s["folder"].as_str().is_some_and(|f| {
            !f.is_empty() && name.starts_with(&format!("{}/", f.trim_end_matches('/')))
        })
        || s["organization"]
            .as_str()
            .is_some_and(|o| !o.is_empty() && p["organization"] == o)
}
fn sync(v: &Value) -> Option<(u8, u64)> {
    let rank = match v["mode"].as_str()? {
        "manual" => 3,
        "fetch" => 2,
        "pull" => 1,
        _ => return None,
    };
    Some((rank, v["minutes"].as_u64().unwrap_or(5)))
}
pub fn catalog(
    db: &Connection,
    mut list: Vec<Value>,
    candidates: Vec<String>,
) -> Result<Value, String> {
    let mut q = db
        .prepare("SELECT data FROM spaces ORDER BY name")
        .map_err(storage)?;
    let mut spaces = vec![];
    for row in q
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(storage)?
    {
        spaces.push(
            serde_json::from_str::<Value>(&row.map_err(storage)?)
                .map_err(|_| "Espace illisible")?,
        );
    }
    let mut pref = db
        .prepare("SELECT COALESCE((SELECT data FROM preferences WHERE repo=?),'{}')")
        .map_err(storage)?;
    for r in &mut list {
        let id = r["id"].as_i64().unwrap();
        let (destination,updated,detail,branches):(Option<String>,Option<i64>,Option<String>,String)=db.query_row("SELECT (SELECT url FROM destinations WHERE repo=?1),(SELECT updated FROM refresh WHERE repo=?1),(SELECT detail FROM refresh WHERE repo=?1),COALESCE((SELECT branches FROM protections WHERE repo=?1),'main,master')",[id],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?))).map_err(storage)?;
        r["destination"] = json!(destination);
        r["updated"] = json!(updated);
        r["detail"] = json!(detail);
        r["protected"] = json!(branches);
        let data: String = pref
            .query_row([r["id"].as_i64()], |r| r.get(0))
            .map_err(storage)?;
        r["settings"] = serde_json::from_str(&data).map_err(|_| "Préférences illisibles")?;
        let applicable: Vec<_> = spaces.iter().filter(|s| matches_space(s, r)).collect();
        let (rank, minutes) = sync(&r["settings"])
            .or_else(|| applicable.iter().filter_map(|s| sync(s)).max())
            .unwrap_or((2, 5));
        let mode = ["", "pull", "fetch", "manual"][rank as usize];
        r["sync"] = json!({"mode":mode,"minutes":minutes});
        r["spaces"] = json!(applicable.iter().map(|s| &s["name"]).collect::<Vec<_>>());
    }
    Ok(
        json!({"repositories":list,"spaces":spaces,"candidates":candidates,"watches":background::watches(db)?}),
    )
}
