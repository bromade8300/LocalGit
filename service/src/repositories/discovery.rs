//! Recherche parallèle des dépôts Git et scans progressifs pour le Bureau.
use super::*;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex};

/// Dossiers volumineux qui ne contiennent jamais de dépôt à importer.
const SKIP: [&str; 4] = ["node_modules", "bin", "obj", "__pycache__"];
const LIMIT: usize = 200_000;

/// Lit un dossier en une passe : présence d’un `.git` et sous-dossiers à parcourir.
/// Les liens et jonctions ne sont jamais suivis (`file_type` ne les voit pas comme dossiers).
fn read(dir: &PathBuf) -> (bool, Vec<PathBuf>) {
    let mut repo = false;
    let mut children = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (false, children);
    };
    for item in entries.flatten() {
        if !item.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let name = item.file_name();
        let Some(name) = name.to_str() else { continue };
        if name == ".git" {
            repo = true;
        } else if valid(name) && !SKIP.iter().any(|s| name.eq_ignore_ascii_case(s)) {
            children.push(item.path());
        }
    }
    (repo, children)
}

/// Parcourt `base` avec plusieurs threads ; chaque dépôt trouvé est ajouté à `found`
/// dès sa découverte. Le contenu d’un dépôt n’est pas parcouru.
pub fn walk(base: PathBuf, found: &Mutex<Vec<String>>, cancel: &AtomicBool) -> Result<(), String> {
    let queue = Mutex::new((vec![base], 0usize));
    let ready = Condvar::new();
    let count = AtomicUsize::new(0);
    let over = AtomicBool::new(false);
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 8);
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| loop {
                let dir = {
                    let mut q = queue.lock().unwrap();
                    loop {
                        if cancel.load(Relaxed) || over.load(Relaxed) {
                            q.0.clear();
                        }
                        if let Some(d) = q.0.pop() {
                            q.1 += 1;
                            break Some(d);
                        }
                        if q.1 == 0 {
                            break None;
                        }
                        q = ready.wait(q).unwrap();
                    }
                };
                let Some(dir) = dir else {
                    ready.notify_all();
                    return;
                };
                let (repo, mut children) = read(&dir);
                if repo && check(&dir).is_ok() {
                    found.lock().unwrap().push(label(&dir));
                    children.clear();
                }
                if count.fetch_add(children.len(), Relaxed) + children.len() > LIMIT {
                    over.store(true, Relaxed);
                }
                let mut q = queue.lock().unwrap();
                q.0.extend(children);
                q.1 -= 1;
                drop(q);
                ready.notify_all();
            });
        }
    });
    if over.load(Relaxed) {
        return Err("Scan limité à 200 000 dossiers".into());
    }
    Ok(())
}

pub fn scan(base: PathBuf) -> Result<Vec<String>, String> {
    let found = Mutex::new(Vec::new());
    walk(base, &found, &AtomicBool::new(false))?;
    let mut found = found.into_inner().unwrap();
    found.sort();
    Ok(found)
}

struct Job {
    id: u64,
    found: Mutex<Vec<String>>,
    done: AtomicBool,
    cancel: AtomicBool,
    error: Mutex<Option<String>>,
}

static NEXT: AtomicU64 = AtomicU64::new(1);
static CURRENT: Mutex<Option<Arc<Job>>> = Mutex::new(None);

/// Démarre un scan en arrière-plan ; le précédent est annulé.
pub fn start(base: PathBuf) -> u64 {
    let job = Arc::new(Job {
        id: NEXT.fetch_add(1, Relaxed),
        found: Mutex::new(Vec::new()),
        done: AtomicBool::new(false),
        cancel: AtomicBool::new(false),
        error: Mutex::new(None),
    });
    if let Some(old) = CURRENT.lock().unwrap().replace(job.clone()) {
        old.cancel.store(true, Relaxed);
    }
    let id = job.id;
    std::thread::spawn(move || {
        if let Err(e) = walk(base, &job.found, &job.cancel) {
            *job.error.lock().unwrap() = Some(e);
        }
        job.done.store(true, Relaxed);
    });
    id
}

/// Découvertes du scan `id` dans leur ordre d’arrivée, et son état.
pub fn poll(id: u64) -> Result<(Vec<String>, bool, Option<String>), String> {
    let job = CURRENT
        .lock()
        .unwrap()
        .clone()
        .filter(|j| j.id == id)
        .ok_or("Scan remplacé ou expiré")?;
    let done = job.done.load(Relaxed);
    let found = job.found.lock().unwrap().clone();
    let error = job.error.lock().unwrap().clone();
    Ok((found, done, error))
}
