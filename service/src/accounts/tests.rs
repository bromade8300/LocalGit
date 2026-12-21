use super::*;
struct Fixture(String);
impl Drop for Fixture {
    fn drop(&mut self) {
        // Only test-created targets are removed.
        unsafe {
            CredDeleteW(wide(&self.0).as_ptr(), CRED_TYPE_GENERIC, 0);
        }
    }
}
#[test]
fn three_accounts() {
    let db = Connection::open_in_memory().unwrap();
    migrate(&db).unwrap();
    repositories::migrate(&db).unwrap();
    let app = App {
        db: Mutex::new(db),
        key: String::new(),
        desktop: String::new(),
        operations: tokio::sync::Mutex::new(()),
        events: watch::channel(0).0,
        git: None,
    };
    let mut fixtures = vec![];
    for (provider, user) in [("GitHub", 1), ("GitHub", 2), ("GitLab", 1)] {
        let identity = format!("{provider}:{user}");
        let target = Fixture(format!("LocalGit-Test/{:032x}", rand::random::<u128>()));
        write(&target.0, &format!("simulated-{identity}")).unwrap();
        let db = app.db.lock().unwrap();
        db.execute(
            "INSERT INTO accounts VALUES(?,?,?,?)",
            params![identity, provider, format!("test-{user}"), target.0],
        )
        .unwrap();
        db.execute(
            "INSERT INTO authors VALUES(?,?,?)",
            params![
                identity,
                format!("test-{user}"),
                format!("name-{user}@example.invalid")
            ],
        )
        .unwrap();
        fixtures.push(target)
    }
    for identity in ["GitHub:2", "GitLab:1", "GitHub:1", "GitHub:2"] {
        let account = Account::load(&app, identity).unwrap();
        assert_eq!(account.token, format!("simulated-{identity}"));
        assert_eq!(account.github, identity.starts_with("GitHub"))
    }
    migrate(&app.db.lock().unwrap()).unwrap();
    let exposed = list(&app).unwrap();
    assert!(exposed.to_string().contains("2+test-2@users.noreply.github.com"));
    assert!(exposed.to_string().contains("name-1@example.invalid"));
    assert_eq!(exposed["accounts"].as_array().unwrap().len(), 3);
    assert!(!exposed.to_string().contains("simulated-"));
    assert!(!exposed.to_string().contains("LocalGit-Test"));
    let first = fixtures.remove(0);
    let deleted = first.0.clone();
    drop(first);
    assert!(read(&deleted).is_err());
    assert!(Account::load(&app, "GitHub:1").is_err());
    assert!(Account::load(&app, "GitHub:2").is_ok());
}
