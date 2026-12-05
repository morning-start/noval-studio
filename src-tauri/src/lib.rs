// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/

// 批 1：数据层（Rust 库）。命令与 UI 在批 2 接线；在此之前允许未引用。
#[allow(dead_code)]
mod book;
#[allow(dead_code)]
mod store;
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![greet])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
