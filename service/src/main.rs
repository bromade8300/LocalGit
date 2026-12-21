mod accounts;
mod repositories;
use axum::{
    extract::{
        ws::{Message, WebSocketUpgrade},
        State,
    },
    http::{HeaderMap, StatusCode},
    response::Response,
    routing::get,
    Json, Router,
};
use serde_json::{json, Value};
use std::{
    os::windows::process::CommandExt,
    process::Command,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::watch;
use windows_service::{
    define_windows_service,
    service::*,
    service_control_handler::{self, ServiceControlHandlerResult as Control},
    service_dispatcher,
};
type Error = Box<dyn std::error::Error>;
struct App {
    desktop: String,
    operations: tokio::sync::Mutex<()>,
    key: String,
    git: Option<String>,
    db: Mutex<rusqlite::Connection>,
    events: watch::Sender<u64>,
}
type Shared = Arc<App>;
fn authorize(app: &App, h: &HeaderMap) -> Result<(), StatusCode> {
    if h.contains_key("origin")
        || h.get("authorization").and_then(|v| v.to_str().ok()) != Some(&app.key)
    {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(())
}
async fn state(State(a): State<Shared>, h: HeaderMap) -> Result<Json<Value>, StatusCode> {
    authorize(&a, &h)?;
    let dark: bool =
        a.db.lock()
            .unwrap()
            .query_row("SELECT dark FROM settings WHERE id=1", [], |r| r.get(0))
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let pending =
        repositories::review::pending(&a).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mode = if std::env::var_os("LOCALGIT_ROOT").is_some() {
        "local"
    } else {
        "demo"
    };
    Ok(Json(
        json!({"api":1,"mode":mode,"git":a.git,"dark":dark,"pending":pending,"pid":std::process::id()}),
    ))
}
async fn theme(
    State(a): State<Shared>,
    h: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    authorize(&a, &h)?;
    let dark = body["dark"].as_bool().ok_or(StatusCode::BAD_REQUEST)?;
    a.db.lock()
        .unwrap()
        .execute("UPDATE settings SET dark=? WHERE id=1", [dark])
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    a.events.send_modify(|n| *n += 1);
    Ok(Json(json!({"dark":dark})))
}
async fn events(
    State(a): State<Shared>,
    h: HeaderMap,
    ws: WebSocketUpgrade,
) -> Result<Response, StatusCode> {
    authorize(&a, &h)?;
    let mut rx = a.events.subscribe();
    Ok(ws.on_upgrade(move |mut socket|async move{
 loop{
 tokio::select!{
 changed=rx.changed()=>if changed.is_err(){break},
 input=socket.recv()=>match input{Some(Ok(Message::Close(_)))|Some(Err(_))|None=>break,_=>continue}
 }
 if socket.send(Message::Text(r#"{"event":"settings.changed"}"#.into())).await.is_err(){break}
 }
 }))
}
fn serve(
    stop: tokio::sync::oneshot::Receiver<()>,
    ready: impl FnOnce() -> Result<(), Error>,
) -> Result<(), Error> {
    tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build()?.block_on(async {
 let dir=localgit_client::directory()?;
 std::fs::create_dir_all(&dir)?;
 let lock=std::fs::File::create(dir.join("instance.lock"))?;
 lock.try_lock()?;
 let db=rusqlite::Connection::open(dir.join("preferences.sqlite"))?;
 db.busy_timeout(Duration::from_secs(10))?;
 repositories::migrate(&db)?;
 accounts::migrate(&db)?;
 db.execute_batch("CREATE TABLE IF NOT EXISTS settings(id INTEGER PRIMARY KEY,dark INTEGER NOT NULL); INSERT OR IGNORE INTO settings VALUES(1,0);")?;
 let git=Command::new("git.exe").arg("--version").creation_flags(0x08000000).output().ok().filter(|o|o.status.success()).map(|o|String::from_utf8_lossy(&o.stdout).trim().to_owned());
 let listener=tokio::net::TcpListener::bind("127.0.0.1:0").await?;
 let port=listener.local_addr()?.port();
 let key=format!("Bearer {:032x}{:032x}",rand::random::<u128>(),rand::random::<u128>());
 let desktop=format!("Bearer {:032x}{:032x}",rand::random::<u128>(),rand::random::<u128>());
 std::fs::write(dir.join("desktop-session"),&desktop)?;
 let app=Arc::new(App{key:key.clone(),desktop,operations:tokio::sync::Mutex::new(()),git,db:Mutex::new(db),events:watch::channel(0).0});
 let background=if std::env::var_os("LOCALGIT_ROOT").is_some(){Some(tokio::spawn(repositories::background::worker(app.clone())))}else{None};
 let shutdown_app=app.clone();
 let router=Router::new().route("/v1/repositories",axum::routing::post(repositories::handle)).route("/v1/state",get(state)).route("/v1/theme",axum::routing::put(theme)).route("/v1/events",get(events)).with_state(app);
 let endpoint=dir.join("session");
 std::fs::write(&endpoint,format!("{port}\n{key}"))?;
 ready()?;
 let result=axum::serve(listener,router).with_graceful_shutdown(async move{
     tokio::select!{_=stop=>{},_=tokio::signal::ctrl_c()=>{}}
     let _idle=shutdown_app.operations.lock().await;
     if let Some(worker)=background{worker.abort()}
 }).await;
 let _=std::fs::remove_file(endpoint);
 let _=std::fs::remove_file(dir.join("desktop-session"));
 result?;
 Ok(())
 })
}
const NAME: &str = "LocalGit";
define_windows_service!(entry, service_main);
fn service_main(_: Vec<std::ffi::OsString>) {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut tx = Some(tx);
    let Ok(handle) = service_control_handler::register(NAME, move |c| match c {
        ServiceControl::Stop => {
            if let Some(tx) = tx.take() {
                let _ = tx.send(());
            }
            Control::NoError
        }
        ServiceControl::Interrogate => Control::NoError,
        _ => Control::NotImplemented,
    }) else {
        return;
    };
    let status = |current_state, code| {
        handle.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state,
            controls_accepted: if current_state == ServiceState::Running {
                ServiceControlAccept::STOP
            } else {
                ServiceControlAccept::empty()
            },
            exit_code: ServiceExitCode::Win32(code),
            checkpoint: 0,
            wait_hint: Duration::ZERO,
            process_id: None,
        })
    };
    let r = serve(rx, || {
        status(ServiceState::Running, 0)?;
        Ok(())
    });
    let _ = status(ServiceState::Stopped, u32::from(r.is_err()));
}
fn main() -> Result<(), Error> {
    if std::env::args().nth(1).as_deref() == Some("--root") {
        let root = std::env::args_os().nth(2).ok_or("Racine absente")?;
        std::env::set_var("LOCALGIT_ROOT", root);
    }
    let args: Vec<_> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--connect") {
        let result = accounts::connect(
            args.get(2).ok_or("Fournisseur requis")?,
            args.get(3).map_or("oauth", String::as_str),
        );
        if let Err(error) = &result {
            eprintln!("Échec : {error}");
            eprintln!("Appuyer sur Entrée pour fermer.");
            let _ = std::io::stdin().read_line(&mut String::new());
        }
        return result;
    }
    if std::env::args().nth(1).as_deref() == Some("--console") {
        let (_tx, rx) = tokio::sync::oneshot::channel();
        serve(rx, || {
            println!("LocalGit v1 prêt");
            Ok(())
        })
    } else {
        service_dispatcher::start(NAME, entry)?;
        Ok(())
    }
}
