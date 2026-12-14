mod commands;
pub mod core;
mod state;

use state::AppState;
use tauri::Emitter;

fn file_args(args: &[String]) -> Vec<String> {
    args.iter()
        .skip(1)
        .filter(|arg| !arg.starts_with('-') && std::path::Path::new(arg).is_file())
        .cloned()
        .collect()
}

#[tauri::command]
fn get_startup_paths() -> Vec<String> {
    file_args(&std::env::args().collect::<Vec<_>>())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            let paths = file_args(&argv);
            if !paths.is_empty() {
                let _ = app.emit("datave-open-paths", paths);
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            get_startup_paths,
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

#[cfg(test)]
mod tests {
    use super::file_args;
    use std::fs;

    #[test]
    fn extracts_existing_file_arguments_and_ignores_flags() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("sample.jsonl");
        fs::write(&file, "{}\n").unwrap();
        let args = vec![
            "datave.exe".to_string(),
            "--flag".to_string(),
            file.to_string_lossy().into_owned(),
            "missing-file.jsonl".to_string(),
        ];
        assert_eq!(file_args(&args), vec![file.to_string_lossy().into_owned()]);
    }
}
