// 批 1：数据层（Rust 库）。
#[allow(dead_code)]
mod book;
#[allow(dead_code)]
mod store;
mod commands;
mod gate;
mod gate_engine;
mod readiness;
mod tools;
mod agent_gateway;
mod stream;
mod context;
mod agent_loop;
mod agent_env;
mod validators;
mod orchestration;
mod perf;
mod agent_http_tests;
mod config;
mod phase;
mod review;
mod shelf;
mod state;
mod search;
mod pack;
mod recovery;
mod worker;
mod sandbox;
mod llm;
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
            commands::book_create,
            commands::book_search,
            commands::sandbox_prepare,
            commands::worker_prepare,
            commands::book_versions,
            commands::book_rollback,
            commands::book_recover,
            commands::pack_export,
            commands::pack_import,
            commands::pack_inspect,
            commands::book_active,
            commands::agent_cancel,
            commands::config_load,
            commands::config_save,
            commands::append_audit,
            commands::gate_save,
            commands::phase_state,
            commands::phase_submit,
            commands::phase_approve,
            commands::review_save,
            commands::read_managed,
            commands::write_managed,
            commands::overview_load,
            commands::orchestration_step,
            commands::review_parse,
            commands::validators_run,
            commands::gate_compute,
            commands::readiness_check,
            commands::readiness_finalize,
            commands::agent_run_chat,
            commands::agent_run,
            commands::context_assemble,
            commands::agent_decide,
            commands::llm_stream,
            commands::llm_chat
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
