//! Tauri 命令：书架、开书、切书、活动书。
//! 数据不变量在 shelf/book/store 里；命令只做参数透传。

use crate::book::BookError;
use crate::shelf::{ActiveInfo, AppState, BootInfo, ShelfBook};
use crate::state::Overview;
use tauri::State;

#[tauri::command]
pub fn app_boot(
    state: State<'_, AppState>,
    shelf_root: Option<String>,
) -> Result<BootInfo, BookError> {
    state.boot(shelf_root)
}

#[tauri::command]
pub fn shelf_scan(state: State<'_, AppState>) -> Result<Vec<ShelfBook>, BookError> {
    state.scan()
}

#[tauri::command]
pub fn book_switch(state: State<'_, AppState>, id: String) -> Result<ActiveInfo, BookError> {
    state.switch(&id)
}

#[tauri::command]
pub fn book_active(state: State<'_, AppState>) -> Option<ActiveInfo> {
    state.active()
}

#[tauri::command]
pub fn overview_load(state: State<'_, AppState>) -> Result<Overview, BookError> {
    state.overview()
}
