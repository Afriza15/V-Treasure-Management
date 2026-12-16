#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

use std::path::PathBuf;

fn data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("VTM_DATA_DIR") {
        return PathBuf::from(d);
    }
    if let Some(a) = std::env::var_os("APPDATA") {
        return PathBuf::from(a).join("VTM"); // Windows
    }
    if let Some(h) = std::env::var_os("HOME") {
        let h = PathBuf::from(h);
        if cfg!(target_os = "macos") {
            return h.join("Library/Application Support/VTM");
        }
        return h.join(".local/share/vtm");
    }
    PathBuf::from(".")
}

fn main() {
    if let Err(e) = vtm_app::run(data_dir()) {
        eprintln!("VTM failed to start: {e}");
    }
}
