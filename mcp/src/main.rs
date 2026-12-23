mod compact;
use serde_json::{json, Value};
use std::io::{self, BufRead};
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};

const CREATE_NO_WINDOW: u32 = 0x08000000;

fn ensure_service() -> Result<Value, String> {
    if let Ok(state) = localgit_client::request(None) {
        return Ok(state);
    }
    let portable = cfg!(debug_assertions)
        && std::env::var_os("LOCALGIT_PORTABLE").is_some()
        && std::env::var_os("LOCALGIT_PROFILE").is_none();
    if std::env::var_os("LOCALGIT_PROFILE").is_some() {
        return Err("Service de test indisponible".into());
    }
    let system = std::env::var_os("SystemRoot").ok_or("SystemRoot absent")?;
    let status = if portable {
        Some(1060)
    } else {
        Command::new(std::path::PathBuf::from(system).join("System32/sc.exe"))
            .args(["start", "LocalGit"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Gestionnaire de services inaccessible : {e}"))?
            .status
            .code()
    };
    match status {
        Some(0 | 1056) => {}
        Some(1060) if cfg!(debug_assertions) => {
            let exe = std::env::current_exe()
                .map_err(|e| e.to_string())?
                .with_file_name("localgit-service.exe");
            let mut start = Command::new(exe);
            if portable && std::env::var_os("LOCALGIT_ROOT").is_none() {
                let path = std::path::PathBuf::from(
                    std::env::var_os("USERPROFILE").ok_or("Profil absent")?,
                )
                .join("LocalGit");
                std::fs::create_dir_all(&path).map_err(|_| "Création de la racine impossible")?;
                start.env("LOCALGIT_ROOT", path);
            }
            start
                .arg("--console")
                .creation_flags(CREATE_NO_WINDOW)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| format!("Lancement de localgit-service.exe impossible : {e}"))?;
        }
        Some(1060) => return Err("Service Windows LocalGit non installé (1060)".into()),
        _ => return Err(format!("Démarrage refusé ({status:?})")),
    }
    let start = std::time::Instant::now();
    loop {
        if let Ok(state) = localgit_client::request(None) {
            return Ok(state);
        }
        if start.elapsed().as_secs() >= 8 {
            return Err("API LocalGit indisponible après démarrage. Vérifiez le profil Windows et les journaux du service.".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
}
fn repository_tools() -> Vec<Value> {
    let mut tools = vec![];
    for (name, description) in [
        ("repo_list", "Catalogue local"),
        (
            "watch_save",
            "Surveiller un dossier relatif, mode smart, automatic, manual ou off",
        ),
        ("account_list", "Comptes connectés sans secrets"),
        ("remote_list", "Dépôts accessibles pour le compte choisi"),
        ("request_status", "Numéro de demande, wait=true attend environ 20 s"),
        (
            "request_operation",
            "Push soumis à validation humaine via request_status. Autres opérations immédiates, y compris reset dur. Commit Conventional Commits sur index ou file. stash_push accepte message et include_untracked. stash_apply, stash_pop et stash_drop exigent target = sha complète de repo_stash_list. restore_index facultatif pour apply/pop. drop supprime définitivement.",
        ),
        (
            "repo_branch_create",
            "Créer une branche sans changer les fichiers",
        ),
        (
            "repo_scan",
            "Lister les dépôts enregistrés et les candidats dans les sous-dossiers de folder (relatif à LOCALGIT_ROOT ou absolu, racine par défaut)",
        ),
        (
            "repo_create",
            "Créer un dépôt vide (nom relatif à LOCALGIT_ROOT ou chemin absolu), identité locale déclarative",
        ),
        (
            "repo_import",
            "Enregistrer un dépôt (nom relatif à LOCALGIT_ROOT ou chemin absolu) avec un libellé d’identité locale",
        ),
        ("repo_pr_create", "Publier immédiatement une PR GitHub ou MR GitLab entre deux branches déjà distantes du même projet. source, target et title requis, body et draft facultatifs. Aucun push."),
        ("repo_stash_list", "Lister les stash avec leur empreinte sha."),
        ("repo_stash_show", "Diff du stash, target = sha complète de repo_stash_list."),
        ("repo_status", "Statut porcelain v2"),
        ("repo_init", "Initialiser et enregistrer un dossier existant sans dépôt ni dépôt parent. Branche explicite obligatoire."),
        ("repo_bind", "Associer propriétaire/projet au compte du dépôt. create_private=true crée un projet privé vide. Aucun push."),
        ("repo_stage_all", "Indexer toutes les modifications et les nouveaux fichiers non ignorés sans commit."),
        (
            "repo_clone",
            "Cloner un projet accessible au compte indiqué avec historique complet",
        ),
        ("repo_fetch", "Actualiser les références distantes"),
        (
            "repo_pull",
            "Avance rapide sur branche suivie avec index et fichiers propres",
        ),
        ("repo_diff", "Fichiers suivis, file ou files, stat pour résumé, staged pour index. 200 lignes par page, offset en lignes"),
        ("repo_branches", "Branches locales et distantes connues"),
        ("repo_history", "Graphe filtré (10 par défaut, 100 max)"),
        (
            "repo_timeline",
            "Commits structurés et parents par pages de 100",
        ),
        (
            "repo_revision",
            "Fichiers du commit ou diff du fichier sélectionné",
        ),
        ("repo_summary", "Indicateurs locaux et suivi de branche"),
        ("repo_files", "Fichiers du dépôt"),
        ("repo_context","Chemin absolu du dépôt ou sous-dossier. Branche, suivi, changements paginés (100 par défaut)."),
("repo_changes","JSON paginé, raw=true pour le format NUL"),
        ("repo_compare", "Comparer deux commits par empreinte"),
        ("repo_blame", "Origine de chaque ligne"),
        ("space_save", "Enregistrer les règles d’un espace"),
        (
            "repo_settings",
            "Nom affiché (vide pour réinitialiser), tags et espaces séparés par des virgules, favori et synchronisation",
        ),
    ] {
        let (mut properties, required) = match name {
            "repo_context" => (json!({"path":{"type":"string"}}),json!(["path"])),
            "repo_init" => (json!({}), json!(["name","identity","branch"])),
            "repo_bind" => (json!({"id":{"type":"integer"}}), json!(["id","project"])),
            "watch_save" => (json!({}), json!(["folder", "mode"])),
            "repo_clone" => (json!({}), json!(["name", "identity", "project"])),
            "request_operation" => (json!({"id":{"type":"integer"}}), json!(["id", "operation"])),
            "repo_pr_create" => (json!({"id":{"type":"integer"},"draft":{"type":"boolean"}}), json!(["id","source","target","title"])),
            "repo_stash_show" => (json!({"id":{"type":"integer"},"target":{"type":"string"}}), json!(["id","target"])),
            "repo_branch_create" => (json!({"id":{"type":"integer"}}), json!(["id", "branch"])),
            "space_save" => (json!({"name":{"type":"string"}}), json!(["name"])),
            "repo_compare" => (
                json!({"id":{"type":"integer"}}),
                json!(["id", "from", "to"]),
            ),
            "repo_blame" => (json!({"id":{"type":"integer"}}), json!(["id", "file"])),
            "repo_list" | "repo_scan" | "account_list" => (json!({}), json!([])),
            "remote_list" => (
                json!({"identity":{"type":"string"},"page":{"type":"integer"}}),
                json!(["identity"]),
            ),
            "repo_create" | "repo_import" => (
                json!({"name":{"type":"string"},"identity":{"type":"string"}}),
                json!(["name", "identity"]),
            ),
            _ => (json!({"id":{"type":"integer"}}), json!(["id"])),
        };
        let fields = match name {
            "watch_save" => "folder mode identity",
            "repo_pr_create" => "source target title body",
            "repo_init" => "name identity branch",
            "repo_bind" => "project ssh create_private",
            "repo_clone" => "name identity project branch ssh",
            "repo_branch_create" => "branch",
            "request_operation" => "operation target message file blocks plan include_untracked restore_index",
            "space_save" => "identity folder tag organization mode minutes",
            "repo_settings" => "label tags favorite spaces organization mode minutes",
            "repo_history" | "repo_timeline" => "file author query branch offset since limit",
            "repo_revision" => "from file",
            "repo_blame" => "file from",
            "repo_compare" => "file from to words",
            "repo_diff" => "file words stat context max_lines offset",
            "repo_changes" => "raw offset limit",
            "repo_context" => "offset limit",
            "request_status" => "wait",
            "repo_scan" => "folder",
            _ => "",
        };
        for field in fields.split_whitespace() {
            let kind = match field {
                "context"|"limit"|"max_lines"|"minutes" | "offset" => "integer",
                "include_untracked"|"restore_index"|"create_private"|"raw"|"stat"|"wait"|"favorite" | "words" | "ssh" => "boolean",
                _ => "string",
            };
            properties[field] = json!({"type":kind});
        }
        if name == "repo_create" {
            properties["branch"] = json!({"type":"string"})
        }
        if name=="request_operation"{properties["operation"]["enum"]=json!(["commit","push","rebase","switch","rename","delete","merge_ff","merge","reset","cherry_pick","revert","noreply","stash_push","stash_apply","stash_pop","stash_drop"]);}
        if name == "repo_diff" {
            properties["files"]=json!({"type":"array","items":{"type":"string"},"minItems":1,"maxItems":100});
            properties["staged"] = json!({"type":"boolean"})
        }
        tools.push(json!({"name":name,"description":description,"inputSchema":{"type":"object","properties":properties,"required":required,"additionalProperties":false}}));
    }
    tools
}
fn call(name: &str, args: &Value) -> Result<Value, String> {
    if let Some(tool) = repository_tools().iter().find(|t| t["name"] == name) {
        let mut body = if args.is_null() {
            json!({})
        } else {
            args.clone()
        };
        for (k, v) in body.as_object().ok_or("Objet requis")? {
            match tool["inputSchema"]["properties"][k]["type"].as_str() {
                Some("boolean") if v.is_boolean() => (),
                Some("string") if v.is_string() => (),
                Some("array")
                    if v.as_array().is_some_and(|a| {
                        (1..=100).contains(&a.len()) && a.iter().all(Value::is_string)
                    }) =>
                {
                    ()
                }
                Some("integer") if v.is_i64() && v.is_u64() => (),
                _ => return Err("Paramètre invalide".into()),
            }
        }
        ensure_service()?;
        body["action"] = json!(name);
        return compact::execute(name, body);
    }
    let action = match name {
        "app_status" => None,
        "set_theme" => Some(args["dark"].as_bool().ok_or("Booléen requis")?),
        _ => return Err("Outil inconnu".into()),
    };
    let state = ensure_service()?;
    if action.is_none() {
        return Ok(state);
    }
    localgit_client::request(action)
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--ensure") {
        match ensure_service() {
            Ok(state) => println!("LocalGit prêt (PID {})", state["pid"]),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
        return;
    }
    for line in io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            println!(
                "{}",
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"JSON invalide"}})
            );
            continue;
        };
        let Some(id) = msg.get("id") else { continue };
        let result = match msg["method"].as_str().unwrap_or_default() {
            "initialize" => {
                json!({"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"localgit","version":"0.1.0"}})
            }
            "ping" => json!({}),
            "tools/list" => {
                let mut tools = repository_tools();
                tools.push(json!({"name":"app_status","description":"État du service LocalGit","inputSchema":{"type":"object","properties":{},"additionalProperties":false}}));
                tools.push(json!({"name":"set_theme","description":"Thème de LocalGit","inputSchema":{"type":"object","properties":{"dark":{"type":"boolean"}},"required":["dark"],"additionalProperties":false}}));
                json!({"tools":tools})
            }
            "tools/call" => match call(
                msg["params"]["name"].as_str().unwrap_or_default(),
                &msg["params"]["arguments"],
            ) {
                Ok(v) => {
                    json!({"content":[{"type":"text","text":v.to_string()}],"structuredContent":v})
                }
                Err(e) => json!({"isError":true,"content":[{"type":"text","text":e}]}),
            },
            _ => {
                println!(
                    "{}",
                    json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Méthode inconnue"}})
                );
                continue;
            }
        };
        println!("{}", json!({"jsonrpc":"2.0","id":id,"result":result}));
    }
}

#[test]
fn compact_contract() {
    let tools = repository_tools();
    let schema = |name: &str| &tools.iter().find(|t| t["name"] == name).unwrap()["inputSchema"];
    assert_eq!(schema("repo_pr_create")["required"], json!(["id","source","target","title"]));
    assert_eq!(schema("repo_pr_create")["properties"]["draft"]["type"], "boolean");
    assert_eq!(schema("repo_context")["required"], json!(["path"]));
    assert_eq!(schema("repo_diff")["properties"]["files"]["type"], "array");
    assert_eq!(
        schema("request_operation")["properties"]["operation"]["enum"]
            .as_array()
            .unwrap()
            .len(),
        16
    );
}
