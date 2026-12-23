#![windows_subsystem = "windows"]
// Prototype de refonte : interface seule, données simulées, aucun service ni commande Git.
fn main() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("LocalGit Prototype n'a pas pu démarrer");
}
