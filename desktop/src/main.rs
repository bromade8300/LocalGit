#![windows_subsystem = "windows"]
#[tauri::command]
async fn browse(folder: bool, start: Option<String>) -> Option<String> {
    let mut d = rfd::AsyncFileDialog::new();
    if let Some(s) = start.filter(|s| std::path::Path::new(s).is_dir()) {
        d = d.set_directory(s);
    }
    let h = if folder { d.pick_folder().await } else { d.pick_file().await }?;
    Some(h.path().to_string_lossy().into_owned())
}
#[tauri::command]
fn requested_review() -> Option<i64> {
    let arg = std::env::args().nth(1)?;
    arg.strip_prefix("localgit://review/")?
        .trim_end_matches('/')
        .parse()
        .ok()
}
#[tauri::command]
async fn connect(provider: String, method: String) -> Result<(), String> {
    if !matches!(provider.as_str(), "GitHub" | "GitLab")
        || !matches!(method.as_str(), "oauth" | "pat")
    {
        return Err("Choix invalide".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        use std::os::windows::process::CommandExt;
        let exe = std::env::current_exe()
            .map_err(|_| "Bureau absent")?
            .with_file_name("localgit-service.exe");
        let status = std::process::Command::new(exe)
            .args(["--connect", &provider, &method])
            .creation_flags(0x10)
            .status()
            .map_err(|_| "Connexion indisponible")?;
        if status.success() {
            Ok(())
        } else {
            Err(
                "Connexion non établie. Vérifier les droits, le client OAuth et le coffre Windows."
                    .into(),
            )
        }
    })
    .await
    .map_err(|_| "Connexion interrompue")?
}
#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    if !(url.starts_with("https://github.com/") || url.starts_with("https://gitlab.com/"))
        || url.chars().any(|c| c.is_whitespace() || c == '"' || c == '^' || c == '&')
    {
        return Err("Adresse refusée".into());
    }
    std::process::Command::new("explorer.exe")
        .arg(url)
        .spawn()
        .map_err(|_| "Navigateur indisponible")?;
    Ok(())
}
#[tauri::command]
async fn repository(body: serde_json::Value) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let key = std::fs::read_to_string(
            localgit_client::directory()
                .map_err(|_| "Profil absent")?
                .join("desktop-session"),
        )
        .map_err(|_| "Session Bureau absente")?;
        localgit_client::desktop(body, key)
    })
    .await
    .map_err(|_| "Erreur interne")?
}
#[tauri::command]
async fn api(dark: Option<bool>) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || localgit_client::request(dark))
        .await
        .map_err(|_| "Erreur interne")?
}
fn subscribe(channel: &tauri::ipc::Channel<bool>) -> Result<(), Box<dyn std::error::Error>> {
    use tungstenite::client::IntoClientRequest;
    let (port, key) = localgit_client::endpoint()?;
    let mut request = format!("ws://127.0.0.1:{port}/v1/events").into_client_request()?;
    request.headers_mut().insert("authorization", key.parse()?);
    let stream = std::net::TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port))?;
    let (mut socket, _) = tungstenite::client(request, stream)?;
    channel.send(true)?;
    loop {
        if socket.read()?.is_text() {
            channel.send(true)?;
        }
    }
}
#[tauri::command]
fn watch(channel: tauri::ipc::Channel<bool>) {
    std::thread::spawn(move || loop {
        let _ = subscribe(&channel);
        if channel.send(false).is_err() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(2));
    });
}
fn restore(app: &tauri::AppHandle) {
    use tauri::Manager;
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn main() {
    use tauri::menu::MenuBuilder;
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    tauri::Builder::default()
        .setup(|app| {
            let menu = MenuBuilder::new(app)
                .text("open", "Ouvrir LocalGit")
                .separator()
                .text("quit", "Quitter LocalGit")
                .build()?;
            let Some(icon) = app.default_window_icon() else {
                return Ok(());
            };
            TrayIconBuilder::with_id("localgit")
                .icon(icon.clone())
                .tooltip("LocalGit")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "open" => restore(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event {
                        restore(tray.app_handle());
                    }
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            use tauri::Manager;
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main"
                    && window.app_handle().tray_by_id("localgit").is_some()
                    && window.hide().is_ok()
                {
                    api.prevent_close();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            api,
            watch,
            repository,
            connect,
            open_url,
            browse,
            requested_review
        ])
        .run(tauri::generate_context!())
        .expect("LocalGit");
}
