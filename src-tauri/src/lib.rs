// 批 1：数据层（Rust 库）。
#[allow(dead_code)]
mod book;
#[allow(dead_code)]
mod store;
mod commands;
mod shelf;
mod state;
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(shelf::AppState::new())
        .invoke_handler(tauri::generate_handler![
            commands::app_boot,
            commands::shelf_scan,
            commands::book_switch,
            commands::book_active,
            commands::append_audit,
            commands::read_managed,
            commands::write_managed,
            commands::overview_load
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
