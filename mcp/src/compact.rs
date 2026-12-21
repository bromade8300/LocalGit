use serde_json::{json, Value};
use std::time::{Duration, Instant};

pub fn execute(name: &str, mut b: Value) -> Result<Value, String> {
    let wait = b["wait"] == true;
    if matches!(name, "repo_history" | "repo_timeline") && b["limit"].is_null() {
        b["limit"] = json!(10)
    }
    if name == "repo_diff" && b["max_lines"].is_null() {
        b["max_lines"] = json!(200)
    }
    let until = Instant::now() + Duration::from_secs(20);
    let mut v = localgit_client::repository(b.clone())?;
    while name == "request_status"
        && wait
        && matches!(v["state"].as_str(), Some("pending" | "running"))
        && Instant::now() < until
    {
        std::thread::sleep(Duration::from_millis(750));
        v = localgit_client::repository(b.clone())?;
    }
    let start = b["offset"].as_u64().unwrap_or(0) as usize;
    let out = v["output"].as_str().unwrap_or("");
    match name {
        "repo_context" | "repo_changes" if b["raw"] != true => changes(
            out,
            &v["id"],
            name == "repo_context",
            start,
            b["limit"].as_u64().unwrap_or(100).clamp(1, 500) as usize,
        ),
        "repo_diff" => Ok(page(
            out,
            start,
            b["max_lines"].as_u64().unwrap_or(200).clamp(1, 2000) as usize,
        )),
        _ => Ok(v),
    }
}
fn page(out: &str, start: usize, limit: usize) -> Value {
    let mut lines = out.lines().skip(start);
    let mut text = String::new();
    let mut clipped = false;
    let mut n = 0;
    while n < limit && text.len() < 32000 {
        let Some(line) = lines.next() else { break };
        if line.len() > 4096 {
            text.push_str(&line[..line.floor_char_boundary(4096)]);
            clipped = true;
        } else {
            text.push_str(line)
        }
        text.push('\n');
        n += 1;
    }
    let mut v = json!({"output":text});
    if lines.next().is_some() {
        v["next_offset"] = json!(start + n)
    }
    if clipped {
        v["long_lines_truncated"] = json!(true)
    }
    v
}
fn changes(out: &str, id: &Value, v2: bool, start: usize, limit: usize) -> Result<Value, String> {
    let mut v = json!({"id":id,"modified":[],"staged":[],"untracked":[],"conflicts":[]});
    let mut total = 0;
    for line in out.split_terminator('\0') {
        if v2 {
            if let Some(head) = line.strip_prefix("# branch.head ") {
                v["branch"] = json!(head);
                continue;
            }
            if let Some(ab) = line.strip_prefix("# branch.ab ") {
                if let Some((a, b)) = ab.split_once(" -") {
                    v["ahead"] = json!(a.parse::<u64>().ok());
                    v["behind"] = json!(b.parse::<u64>().ok());
                }
                continue;
            }
            if line.starts_with("# ") {
                continue;
            }
        }
        total += 1;
        if total <= start || total - start > limit {
            continue;
        }
        let invalid = "Statut Git invalide";
        let (xy, path) = if !v2 {
            (line.get(..2).ok_or(invalid)?, line.get(3..).ok_or(invalid)?)
        } else if let Some(p) = line.strip_prefix("? ") {
            ("??", p)
        } else if line.starts_with("u ") {
            ("UU", line.splitn(11, ' ').nth(10).ok_or(invalid)?)
        } else if line.starts_with("1 ") {
            (
                line.get(2..4).ok_or(invalid)?,
                line.splitn(9, ' ').nth(8).ok_or(invalid)?,
            )
        } else {
            return Err(invalid.into());
        };
        let mut add = |key: &str| v[key].as_array_mut().unwrap().push(json!(path));
        match xy {
            "??" => add("untracked"),
            "DD" | "AU" | "UD" | "UA" | "DU" | "AA" | "UU" => add("conflicts"),
            _ => {
                if !xy.starts_with([' ', '.']) {
                    add("staged")
                }
                if !xy.ends_with([' ', '.']) {
                    add("modified")
                }
            }
        }
    }
    v["total"] = json!(total);
    if total > start.saturating_add(limit) {
        v["next_offset"] = json!(start + limit)
    }
    Ok(v)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn status() {
        let v=changes("# branch.head main\0# branch.ab +3 -2\01 MM N... a b c d e a b\0u UU N... a b c d e f g conflict\0? new\0",&json!(1),true,0,2).unwrap();
        assert_eq!(
            v,
            json!({"id":1,"branch":"main","ahead":3,"behind":2,"staged":["a b"],"modified":["a b"],"conflicts":["conflict"],"untracked":[],"total":3,"next_offset":2})
        );
        let v = changes(" M x\0?? a b\0AA c\0", &json!(2), false, 1, 2).unwrap();
        assert_eq!(v["untracked"], json!(["a b"]));
        assert_eq!(v["conflicts"], json!(["c"]));
    }
    #[test]
    fn pages() {
        assert_eq!(
            page("a\nb\nc", 1, 1),
            json!({"output":"b\n","next_offset":2})
        );
        assert_eq!(page("a\nb\nc", 2, 1), json!({"output":"c\n"}));
        assert_eq!(page(&"€".repeat(3000), 0, 1)["long_lines_truncated"], true);
    }
}
