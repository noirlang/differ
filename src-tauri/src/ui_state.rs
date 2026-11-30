//! Frontend preferences (settings, recent repositories, commit drafts).
//!
//! The webview flushes localStorage lazily and keeps it per origin, so it can
//! lose values when the app is closed or restarted. This file is the durable copy.

use crate::*;

fn ui_state_path() -> Result<std::path::PathBuf, String> {
    let dir = dirs::config_dir()
        .ok_or("Could not determine config directory")?
        .join("differ");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create config dir: {}", e))?;
    Ok(dir.join("ui-state.json"))
}

/// Writes next to the target and renames, so a crash never leaves half a file.
pub fn write_atomic(path: &Path, data: &str) -> Result<(), String> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, data)
        .and_then(|_| std::fs::rename(&tmp, path))
        .map_err(|e| format!("Could not write {}: {}", path.display(), e))
}

#[tauri::command]
pub async fn load_ui_state() -> Result<HashMap<String, String>, String> {
    Ok(std::fs::read_to_string(ui_state_path()?)
        .ok()
        .and_then(|d| serde_json::from_str(&d).ok())
        .unwrap_or_default())
}

#[tauri::command]
pub async fn save_ui_state(entries: HashMap<String, String>) -> Result<(), String> {
    // Saves may arrive concurrently; keep them from sharing the temp file.
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK.lock().map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(&entries).map_err(|e| e.to_string())?;
    write_atomic(&ui_state_path()?, &json)
}
