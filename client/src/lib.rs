use serde_json::{json, Value};
use std::{path::PathBuf, time::Duration};
pub fn directory() -> std::io::Result<PathBuf> {
    let existing_profile = std::env::current_exe()
        .is_ok_and(|exe| exe.with_file_name("use-portable-profile").is_file());
    if (existing_profile || (std::env::var_os("LOCALGIT_PORTABLE").is_some()
        && cfg!(debug_assertions)))
        && std::env::var_os("LOCALGIT_PROFILE").is_none()
    {
        return Ok(PathBuf::from(
            std::env::var_os("LOCALAPPDATA").ok_or(std::io::ErrorKind::NotFound)?,
        )
        .join("LocalGit-Portable"));
    }
    let root = std::env::var_os("LOCALGIT_PROFILE")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("LocalGit")))
        .ok_or(std::io::ErrorKind::NotFound)?;
    Ok(root)
}
pub fn endpoint() -> Result<(u16, String), String> {
    let session =
        std::fs::read_to_string(directory().map_err(|_| "Profil absent")?.join("session"))
            .map_err(|_| "Session absente")?;
    let (port, key) = session.split_once('\n').ok_or("Session invalide")?;
    Ok((port.parse().map_err(|_| "Port invalide")?, key.into()))
}
pub fn request(theme: Option<bool>) -> Result<Value, String> {
    send(theme, None, None)
}
pub fn repository(body: Value) -> Result<Value, String> {
    checked(send(None, Some(body), None)?)
}
pub fn desktop(body: Value, key: String) -> Result<Value, String> {
    checked(send(None, Some(body), Some(key))?)
}
fn checked(result: Value) -> Result<Value, String> {
    if let Some(error) = result["error"].as_str() {
        return Err(error.into());
    }
    Ok(result)
}
fn send(
    theme: Option<bool>,
    body: Option<Value>,
    desktop: Option<String>,
) -> Result<Value, String> {
    let (port, key) = endpoint()?;
    let url = format!("http://127.0.0.1:{port}/v1");
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(if body.is_some() {
            210
        } else {
            2
        })))
        .build()
        .into();
    let response = match theme {
        None if body.is_some() => agent
            .post(format!("{url}/repositories"))
            .header("x-localgit-desktop", desktop.unwrap_or_default())
            .header("Authorization", key)
            .send_json(body.unwrap()),
        None => agent
            .get(format!("{url}/state"))
            .header("Authorization", key)
            .call(),
        Some(dark) => agent
            .put(format!("{url}/theme"))
            .header("Authorization", key)
            .send_json(json!({"dark":dark})),
    };
    response
        .map_err(|_| "Service indisponible")?
        .body_mut()
        .read_json()
        .map_err(|_| "Réponse invalide".into())
}
