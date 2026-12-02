#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    std::panic::set_hook(Box::new(|info| {
        let home = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string());
        let log_path = std::path::PathBuf::from(home)
            .join(".founderos")
            .join("crash.log");
        let msg = format!("PANIC: {info}\n");
        let _ = std::fs::create_dir_all(log_path.parent().unwrap_or(std::path::Path::new(".")));
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .and_then(|mut f| std::io::Write::write_all(&mut f, msg.as_bytes()));
    }));
    founderos_tauri::run();
}
