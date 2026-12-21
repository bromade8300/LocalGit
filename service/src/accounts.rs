use super::*;
#[cfg(test)]
mod tests;
use rusqlite::{params, Connection};
use windows_sys::Win32::Security::Credentials::*;

pub fn migrate(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS accounts(identity TEXT PRIMARY KEY,provider TEXT NOT NULL,login TEXT NOT NULL,vault TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS destinations(repo INTEGER PRIMARY KEY,identity TEXT NOT NULL,url TEXT NOT NULL);
 CREATE TABLE IF NOT EXISTS keys(identity TEXT PRIMARY KEY,path TEXT NOT NULL,fingerprint TEXT NOT NULL);")
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn write(key: &str, token: &str) -> Result<(), String> {
    if token.is_empty() || token.len() > 2400 || token.chars().any(|c| c.is_control()) {
        return Err("Jeton invalide".into());
    }
    let mut target = wide(key);
    let mut bytes = token.as_bytes().to_vec();
    let cred = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: target.as_mut_ptr(),
        CredentialBlobSize: bytes.len() as u32,
        CredentialBlob: bytes.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    // Windows copies the bytes synchronously and never takes ownership.
    let ok = unsafe { CredWriteW(&cred, 0) };
    bytes.fill(0);
    if ok == 0 {
        return Err("Écriture dans le coffre Windows refusée".into());
    }
    if read(key)? != token {
        return Err("Le coffre Windows n’a pas conservé le jeton fourni".into());
    }
    Ok(())
}
fn read(key: &str) -> Result<String, String> {
    let mut ptr = std::ptr::null_mut();
    // CredReadW owns the returned buffer until CredFree. Copy before releasing it.
    unsafe {
        if CredReadW(wide(key).as_ptr(), CRED_TYPE_GENERIC, 0, &mut ptr) == 0 {
            return Err("Compte inaccessible dans ce profil Windows".into());
        }
        let size = (*ptr).CredentialBlobSize as usize;
        let data = if size == 0 {
            vec![]
        } else {
            std::slice::from_raw_parts((*ptr).CredentialBlob, size).to_vec()
        };
        CredFree(ptr.cast());
        String::from_utf8(data)
            .ok()
            .filter(|s| !s.is_empty())
            .ok_or("Jeton indisponible".into())
    }
}
fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(12)))
        .http_status_as_error(false)
        .build()
        .into()
}
fn response(r: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value, String> {
    let mut r = r.map_err(|_| "Fournisseur inaccessible")?;
    if r.status().as_u16() == 401 {
        return Err("HTTP 401 · Identifiant refusé. Reconnecter le compte dans LocalGit.".into());
    }
    if !r.status().is_success() {
        return Err(format!(
            "Fournisseur HTTP {}. Vérifier la connexion, les droits et la destination.",
            r.status().as_u16()
        ));
    }
    r.body_mut()
        .read_json()
        .map_err(|_| "Réponse fournisseur invalide".into())
}
pub struct Account {
    pub github: bool,
    pub login: String,
    token: String,
}
impl Account {
    pub fn load(a: &App, identity: &str) -> Result<Self, String> {
        let (provider, login, key): (String, String, String) =
            a.db.lock()
                .unwrap()
                .query_row(
                    "SELECT provider,login,vault FROM accounts WHERE identity=?",
                    [identity],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .map_err(|_| "Associer un compte GitHub ou GitLab vérifié")?;
        Ok(Self {
            github: provider == "GitHub",
            login,
            token: read(&key)?,
        })
    }
    pub fn host(&self) -> &'static str {
        if self.github {
            "github.com"
        } else {
            "gitlab.com"
        }
    }
    pub fn header(&self) -> String {
        use base64::Engine;
        let user = if self.github {
            "x-access-token"
        } else {
            "oauth2"
        };
        format!(
            "Authorization: Basic {}",
            base64::engine::general_purpose::STANDARD.encode(format!("{user}:{}", self.token))
        )
    }
    pub fn api(&self, path: &str, body: Option<Value>) -> Result<Value, String> {
        let base = if self.github {
            "https://api.github.com"
        } else {
            "https://gitlab.com/api/v4"
        };
        let url = format!("{base}/{path}");
        let auth = format!("Bearer {}", self.token);
        let agent = agent();
        response(if let Some(body) = body {
            agent
                .post(url)
                .header("Authorization", auth)
                .header("User-Agent", "LocalGit")
                .send_json(body)
        } else {
            agent
                .get(url)
                .header("Authorization", auth)
                .header("User-Agent", "LocalGit")
                .call()
        })
    }
    fn profile(&self) -> Result<Value, String> {
        let user = self.api("user", None)?;
        let id = user["id"].as_u64().ok_or("Identifiant de compte absent")?;
        let login = user[if self.github { "login" } else { "username" }]
            .as_str()
            .ok_or("Nom absent")?;
        let provider = if self.github { "GitHub" } else { "GitLab" };
        let email = if self.github {
            let emails = self.api("user/emails", None)?;
            emails
                .as_array()
                .and_then(|v| {
                    v.iter()
                        .find(|e| e["verified"] == true && e["primary"] == true)
                })
                .and_then(|e| e["email"].as_str())
                .map(String::from)
                .unwrap_or_else(|| format!("{id}+{login}@users.noreply.github.com"))
        } else {
            user["commit_email"]
                .as_str()
                .filter(|s| !s.is_empty())
                .or(user["email"].as_str())
                .ok_or("Adresse de commit indisponible")?
                .to_owned()
        };
        Ok(
            json!({"identity":format!("{provider}:{id}"),"provider":provider,"login":login,"name":user["name"].as_str().unwrap_or(login),"email":email}),
        )
    }
    pub fn projects(&self, page: u64) -> Result<Value, String> {
        let path = if self.github {
            "user/repos?per_page=100&sort=updated"
        } else {
            "projects?membership=true&simple=true&per_page=100&order_by=last_activity_at"
        };
        let data = self.api(&format!("{path}&page={page}"), None)?;
        let projects=data.as_array().ok_or("Liste indisponible")?.iter().map(|p|json!({"project":p[if self.github{"full_name"}else{"path_with_namespace"}],"branch":p["default_branch"]})).collect::<Vec<_>>();
        Ok(json!({"projects":projects,"page":page}))
    }
}
pub fn list(a: &App) -> Result<Value, String> {
    let db = a.db.lock().unwrap();
    let mut q = db
        .prepare(
            "SELECT identity,provider,login,name,email FROM accounts JOIN authors USING(identity)",
        )
        .map_err(|_| "Catalogue absent")?;
    let rows=q.query_map([],|r|Ok(json!({"identity":r.get::<_,String>(0)?,"provider":r.get::<_,String>(1)?,"login":r.get::<_,String>(2)?,"name":r.get::<_,String>(3)?,"email":r.get::<_,String>(4)?}))).map_err(|_|"Comptes indisponibles")?;
    Ok(json!({"accounts":rows.collect::<Result<Vec<_>,_>>().map_err(|_|"Compte illisible")?}))
}
fn oauth(github: bool) -> Result<String, String> {
    let (key, start, end, scope) = if github {
        (
            "LOCALGIT_GITHUB_CLIENT_ID",
            "https://github.com/login/device/code",
            "https://github.com/login/oauth/access_token",
            "repo user:email admin:public_key",
        )
    } else {
        (
            "LOCALGIT_GITLAB_CLIENT_ID",
            "https://gitlab.com/oauth/authorize_device",
            "https://gitlab.com/oauth/token",
            "api read_user write_repository",
        )
    };
    let id = std::env::var(key).map_err(|_| {
        format!("Configurer {key} avec l’identifiant public de l’application OAuth")
    })?;
    let device = response(
        agent()
            .post(start)
            .header("Accept", "application/json")
            .send_form([("client_id", id.as_str()), ("scope", scope)]),
    )?;
    let code = device["device_code"]
        .as_str()
        .ok_or("Code appareil indisponible")?;
    println!(
        "Ouvrez {} et saisissez {}",
        device["verification_uri"], device["user_code"]
    );
    let mut interval = device["interval"].as_u64().unwrap_or(5).max(5);
    let t = std::time::Instant::now();
    while t.elapsed().as_secs() < device["expires_in"].as_u64().unwrap_or(300) {
        std::thread::sleep(Duration::from_secs(interval));
        let mut res = agent()
            .post(end)
            .header("Accept", "application/json")
            .send_form([
                ("client_id", id.as_str()),
                ("device_code", code),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ])
            .map_err(|_| "OAuth indisponible")?;
        let data: Value = res
            .body_mut()
            .read_json()
            .map_err(|_| "Réponse OAuth invalide")?;
        match data["error"].as_str() {
            Some("authorization_pending") => continue,
            Some("slow_down") => interval += 5,
            None => {
                return data["access_token"]
                    .as_str()
                    .map(String::from)
                    .ok_or("Autorisation absente".into())
            }
            _ => return Err("Autorisation refusée ou expirée".into()),
        }
    }
    Err("Autorisation expirée".into())
}
fn pat() -> Result<String, String> {
    use windows_sys::Win32::System::Console::*;
    let mut token = String::new();
    println!("Jeton personnel (saisie masquée) :");
    unsafe {
        let h = GetStdHandle(STD_INPUT_HANDLE);
        let mut mode = 0;
        if GetConsoleMode(h, &mut mode) == 0 || SetConsoleMode(h, mode & !ENABLE_ECHO_INPUT) == 0 {
            return Err("Console interactive requise".into());
        }
        let result = std::io::stdin().read_line(&mut token);
        SetConsoleMode(h, mode);
        result.map_err(|_| "Saisie impossible")?;
    }
    Ok(token.trim().to_owned())
}
pub fn connect(provider: &str, method: &str) -> Result<(), Error> {
    let github = match provider {
        "GitHub" => true,
        "GitLab" => false,
        _ => return Err("GitHub ou GitLab requis".into()),
    };
    let token = match method {
        "pat" => pat()?,
        "oauth" => oauth(github)?,
        _ => return Err("oauth ou pat requis".into()),
    };
    let account = Account {
        github,
        login: String::new(),
        token,
    };
    let profile = account.profile()?;
    println!(
        "{} · {} · {}. Confirmer : taper la lettre O (ou oui), puis Entrée",
        provider, profile["login"], profile["email"]
    );
    let mut choice = String::new();
    std::io::stdin().read_line(&mut choice)?;
    if !matches!(choice.trim().to_lowercase().as_str(), "o" | "oui" | "y" | "yes") {
        return Err("Connexion annulée".into());
    }
    let dir = localgit_client::directory()?;
    std::fs::create_dir_all(&dir)?;
    let mut db = Connection::open(dir.join("preferences.sqlite"))?;
    db.busy_timeout(Duration::from_secs(10))?;
    migrate(&db)?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS authors(identity TEXT PRIMARY KEY,name TEXT NOT NULL,email TEXT NOT NULL);")?;
    let tx = db.transaction()?;
    let id = profile["identity"].as_str().unwrap();
    let vault = format!("LocalGit/{id}");
    tx.execute(
        "INSERT OR REPLACE INTO accounts VALUES(?,?,?,?)",
        params![id, provider, profile["login"].as_str(), vault],
    )?;
    tx.execute(
        "INSERT OR REPLACE INTO authors VALUES(?,?,?)",
        params![id, profile["name"].as_str(), profile["email"].as_str()],
    )?;
    write(&vault, &account.token)?;
    tx.commit()?;
    println!("Compte enregistré : {id}");
    Ok(())
}

// Connexion depuis le bureau : le jeton reste dans le service jusqu’à confirmation.
struct Flow {
    github: bool,
    client: String,
    device: String,
    interval: u64,
    next: std::time::Instant,
    deadline: std::time::Instant,
    token: Option<String>,
    profile: Option<Value>,
}
fn flows() -> &'static Mutex<std::collections::HashMap<String, Flow>> {
    static FLOWS: std::sync::OnceLock<Mutex<std::collections::HashMap<String, Flow>>> =
        std::sync::OnceLock::new();
    FLOWS.get_or_init(Default::default)
}
fn endpoints(github: bool) -> (&'static str, &'static str, &'static str, &'static str) {
    if github {
        (
            "LOCALGIT_GITHUB_CLIENT_ID",
            "https://github.com/login/device/code",
            "https://github.com/login/oauth/access_token",
            "repo user:email admin:public_key",
        )
    } else {
        (
            "LOCALGIT_GITLAB_CLIENT_ID",
            "https://gitlab.com/oauth/authorize_device",
            "https://gitlab.com/oauth/token",
            "api read_user write_repository",
        )
    }
}
fn client_id(a: &App, github: bool, given: Option<&str>) -> Result<Option<String>, String> {
    let provider = if github { "GitHub" } else { "GitLab" };
    let db = a.db.lock().unwrap();
    db.execute_batch("CREATE TABLE IF NOT EXISTS oauth_clients(provider TEXT PRIMARY KEY,client TEXT NOT NULL);")
        .map_err(|_| "Catalogue inaccessible")?;
    if let Some(id) = given.map(str::trim).filter(|s| !s.is_empty()) {
        if id.len() > 200 || !id.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) {
            return Err("Identifiant client invalide".into());
        }
        db.execute(
            "INSERT OR REPLACE INTO oauth_clients VALUES(?,?)",
            params![provider, id],
        )
        .map_err(|_| "Catalogue inaccessible")?;
        return Ok(Some(id.to_owned()));
    }
    if let Ok(id) = db.query_row(
        "SELECT client FROM oauth_clients WHERE provider=?",
        [provider],
        |r| r.get::<_, String>(0),
    ) {
        return Ok(Some(id));
    }
    Ok(std::env::var(endpoints(github).0).ok().filter(|s| !s.is_empty()))
}
fn summary(p: &Value) -> Value {
    json!({"provider":p["provider"],"login":p["login"],"name":p["name"],"email":p["email"],"identity":p["identity"]})
}
pub fn desktop(a: &App, b: &Value) -> Result<Value, String> {
    let op = b["action"].as_str().unwrap_or_default();
    let flow_id = b["flow"].as_str().unwrap_or_default().to_owned();
    match op {
        "account_check" => {
            let identity = b["identity"].as_str().ok_or("Compte requis")?;
            let account = Account::load(a, identity)?;
            let user = account.api("user", None)?;
            let id = user["id"].as_u64().ok_or("Réponse sans identifiant")?;
            let provider = if account.github { "GitHub" } else { "GitLab" };
            if identity != format!("{provider}:{id}") {
                return Err("Le jeton correspond à un autre compte".into());
            }
            Ok(json!({"identity":identity,"verified":true}))
        }
        "account_start" => {
            let github = match b["provider"].as_str() {
                Some("GitHub") => true,
                Some("GitLab") => false,
                _ => return Err("GitHub ou GitLab requis".into()),
            };
            let id = format!("{:032x}", rand::random::<u128>());
            let now = std::time::Instant::now();
            if b["method"] == "pat" {
                let token = b["token"].as_str().unwrap_or_default().trim().to_owned();
                if token.is_empty() || token.len() > 2400 || token.chars().any(char::is_control) {
                    return Err("Jeton invalide".into());
                }
                let account = Account { github, login: String::new(), token };
                let profile = account.profile()?;
                let out = json!({"flow":id,"state":"ready","profile":summary(&profile)});
                flows().lock().unwrap().insert(id, Flow { github, client: String::new(), device: String::new(), interval: 0, next: now, deadline: now + Duration::from_secs(600), token: Some(account.token), profile: Some(profile) });
                return Ok(out);
            }
            let Some(client) = client_id(a, github, b["client_id"].as_str())? else {
                return Ok(json!({"state":"client_missing"}));
            };
            let (_, start, _, scope) = endpoints(github);
            let device = response(
                agent()
                    .post(start)
                    .header("Accept", "application/json")
                    .send_form([("client_id", client.as_str()), ("scope", scope)]),
            )?;
            let code = device["device_code"].as_str().ok_or("Code appareil indisponible")?.to_owned();
            let interval = device["interval"].as_u64().unwrap_or(5).max(5);
            let expires = device["expires_in"].as_u64().unwrap_or(900);
            let uri = device["verification_uri"].as_str().unwrap_or_default();
            if !uri.starts_with(if github { "https://github.com/" } else { "https://gitlab.com/" }) {
                return Err("Adresse de vérification inattendue".into());
            }
            let out = json!({"flow":id,"state":"pending","uri":uri,"code":device["user_code"],"interval":interval,"expires":expires});
            flows().lock().unwrap().insert(id, Flow { github, client, device: code, interval, next: now + Duration::from_secs(interval), deadline: now + Duration::from_secs(expires), token: None, profile: None });
            Ok(out)
        }
        "account_poll" => {
            let (github, client, device) = {
                let mut all = flows().lock().unwrap();
                let f = all.get_mut(&flow_id).ok_or("Connexion expirée, recommencer")?;
                if let Some(p) = &f.profile {
                    return Ok(json!({"state":"ready","profile":summary(p)}));
                }
                let now = std::time::Instant::now();
                if now > f.deadline {
                    all.remove(&flow_id);
                    return Err("Code expiré, recommencer".into());
                }
                if now < f.next {
                    return Ok(json!({"state":"pending"}));
                }
                f.next = now + Duration::from_secs(f.interval);
                (f.github, f.client.clone(), f.device.clone())
            };
            let (_, _, end, _) = endpoints(github);
            let mut res = agent()
                .post(end)
                .header("Accept", "application/json")
                .send_form([
                    ("client_id", client.as_str()),
                    ("device_code", device.as_str()),
                    ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ])
                .map_err(|_| "Fournisseur inaccessible")?;
            let data: Value = res.body_mut().read_json().map_err(|_| "Réponse OAuth invalide")?;
            match data["error"].as_str() {
                Some("authorization_pending") => return Ok(json!({"state":"pending"})),
                Some("slow_down") => {
                    if let Some(f) = flows().lock().unwrap().get_mut(&flow_id) {
                        f.interval += 5;
                        f.next = std::time::Instant::now() + Duration::from_secs(f.interval);
                    }
                    return Ok(json!({"state":"pending"}));
                }
                Some("access_denied") => {
                    flows().lock().unwrap().remove(&flow_id);
                    return Err("Autorisation refusée sur le site du fournisseur".into());
                }
                Some(_) => {
                    flows().lock().unwrap().remove(&flow_id);
                    return Err("Code expiré ou invalide, recommencer".into());
                }
                None => {}
            }
            let token = data["access_token"].as_str().ok_or("Autorisation absente")?.to_owned();
            let account = Account { github, login: String::new(), token };
            let profile = account.profile()?;
            let out = json!({"state":"ready","profile":summary(&profile)});
            if let Some(f) = flows().lock().unwrap().get_mut(&flow_id) {
                f.token = Some(account.token);
                f.profile = Some(profile);
            }
            Ok(out)
        }
        "account_confirm" => {
            let f = flows().lock().unwrap().remove(&flow_id).ok_or("Connexion expirée, recommencer")?;
            let (Some(token), Some(profile)) = (f.token, f.profile) else {
                return Err("Autorisation pas encore reçue".into());
            };
            let provider = if f.github { "GitHub" } else { "GitLab" };
            let id = profile["identity"].as_str().ok_or("Profil invalide")?;
            if b["expected"].as_str().is_some_and(|expected| expected != id) {
                return Err("Compte différent. Recommencer avec le compte attendu.".into());
            }
            let vault = format!("LocalGit/{id}");
            let mut db = a.db.lock().unwrap();
            let tx = db.transaction().map_err(|e| format!("Catalogue inaccessible : {e}"))?;
            tx.execute(
                "INSERT OR REPLACE INTO accounts VALUES(?,?,?,?)",
                params![id, provider, profile["login"].as_str(), vault],
            )
            .map_err(|e| format!("Enregistrement du compte impossible : {e}"))?;
            tx.execute(
                "INSERT OR REPLACE INTO authors VALUES(?,?,?)",
                params![id, profile["name"].as_str(), profile["email"].as_str()],
            )
            .map_err(|e| format!("Enregistrement de l’auteur impossible : {e}"))?;
            write(&vault, &token)?;
            tx.commit().map_err(|e| format!("Catalogue inaccessible : {e}"))?;
            drop(db);
            a.events.send_modify(|n| *n += 1);
            Ok(json!({"identity":id}))
        }
        "account_cancel" => {
            flows().lock().unwrap().remove(&flow_id);
            Ok(json!({}))
        }
        _ => Err("Action inconnue".into()),
    }
}
