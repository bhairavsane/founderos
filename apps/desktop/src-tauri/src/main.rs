#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    std::panic::set_hook(Box::new(|info| {
        let home = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string());
        let log_path = std::path::PathBuf::from(home).join(".founderos").join("crash.log");
        let msg = format!("PANIC: {info}\n");
        let _ = std::fs::write(log_path, &msg);
        eprintln!("{msg}");
    }));
    founderos_tauri::run();
}
