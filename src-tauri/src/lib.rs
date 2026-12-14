mod commands;
pub mod core;
mod state;

use state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::open_jsonl,
            commands::open_json,
            commands::open_text,
            commands::create_text,
            commands::open_parquet,
            commands::get_text_content,
            commands::save_text,
            commands::request_parquet_rows,
            commands::edit_parquet_cell,
            commands::undo_parquet,
            commands::redo_parquet,
            commands::save_parquet,
            commands::get_session_info,
            commands::request_viewport,
            commands::edit_line,
            commands::delete_line,
            commands::append_lines,
            commands::undo,
            commands::redo,
            commands::save_session,
            commands::toggle_fold,
            commands::reveal_line,
            commands::search_jsonl,
            commands::close_session,
        ])
        .run(tauri::generate_context!())
        .expect("error while running DataVE");
}
