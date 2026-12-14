use crate::core::{
    DocumentKind, EditResult, FileInfo, JsonlDocument, ParquetDocument, ParquetRows, SaveResult,
    SearchResult, TextDocument, Viewport,
};
use crate::state::AppState;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::State;

static NEXT_SESSION_ID: AtomicU64 = AtomicU64::new(1);

/// Small JSON/JSONL files are opened as full-buffer text so they can be edited
/// with the normal cursor editor. A 2 MiB file loads and renders in about
/// 0.4 seconds locally, so this threshold keeps the first open below the
/// 0.5 second target; larger files use the mmap engine.
const SMALL_JSON_TEXT_LIMIT: u64 = 2 * 1024 * 1024;

fn next_session_id(prefix: &str) -> String {
    format!(
        "{prefix}-{}-{}",
        std::process::id(),
        NEXT_SESSION_ID.fetch_add(1, Ordering::Relaxed)
    )
}

type SharedDocument = Arc<Mutex<JsonlDocument>>;

fn get_document(state: &AppState, session_id: &str) -> Result<SharedDocument, String> {
    state
        .text_sessions
        .lock()
        .map_err(|_| "session manager poisoned".to_string())?
        .get(session_id)
        .cloned()
        .ok_or_else(|| format!("unknown text session: {session_id}"))
}

fn get_plain_document(
    state: &AppState,
    session_id: &str,
) -> Result<Arc<Mutex<TextDocument>>, String> {
    state
        .plain_sessions
        .lock()
        .map_err(|_| "session manager poisoned".to_string())?
        .get(session_id)
        .cloned()
        .ok_or_else(|| format!("unknown text file session: {session_id}"))
}

fn get_parquet_document(
    state: &AppState,
    session_id: &str,
) -> Result<Arc<Mutex<ParquetDocument>>, String> {
    state
        .parquet_sessions
        .lock()
        .map_err(|_| "session manager poisoned".to_string())?
        .get(session_id)
        .cloned()
        .ok_or_else(|| format!("unknown parquet session: {session_id}"))
}

async fn open_document(
    path: String,
    kind: DocumentKind,
    state: &AppState,
) -> Result<FileInfo, String> {
    let path = PathBuf::from(path);
    let file_size = fs::metadata(&path)
        .map_err(|error| error.to_string())?
        .len();

    if file_size <= SMALL_JSON_TEXT_LIMIT {
        let document = tauri::async_runtime::spawn_blocking(move || TextDocument::open(path))
            .await
            .map_err(|error| error.to_string())?
            .map_err(|error| error.to_string())?;

        let session_id = next_session_id("plain");
        let info = document.info(session_id.clone());
        let mut sessions = state
            .plain_sessions
            .lock()
            .map_err(|_| "session manager poisoned".to_string())?;
        sessions.insert(session_id, Arc::new(Mutex::new(document)));
        return Ok(info);
    }

    let document =
        tauri::async_runtime::spawn_blocking(move || JsonlDocument::open_with_kind(path, kind))
            .await
            .map_err(|error| error.to_string())?
            .map_err(|error| error.to_string())?;

    let session_id = next_session_id("doc");
    let info = document.info(session_id.clone());
    let mut sessions = state
        .text_sessions
        .lock()
        .map_err(|_| "session manager poisoned".to_string())?;
    sessions.insert(session_id, Arc::new(Mutex::new(document)));
    Ok(info)
}

#[tauri::command]
pub async fn create_text(
    path: String,
    content: String,
    state: State<'_, AppState>,
) -> Result<FileInfo, String> {
    let path = PathBuf::from(path);
    let document =
        tauri::async_runtime::spawn_blocking(move || TextDocument::create(path, content))
            .await
            .map_err(|error| error.to_string())?
            .map_err(|error| error.to_string())?;

    let session_id = next_session_id("plain");
    let info = document.info(session_id.clone());
    let mut sessions = state
        .plain_sessions
        .lock()
        .map_err(|_| "session manager poisoned".to_string())?;
    sessions.insert(session_id, Arc::new(Mutex::new(document)));
    Ok(info)
}

#[tauri::command]
pub async fn open_parquet(path: String, state: State<'_, AppState>) -> Result<FileInfo, String> {
    let path = PathBuf::from(path);
    let document = tauri::async_runtime::spawn_blocking(move || ParquetDocument::open(path))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())?;

    let session_id = next_session_id("parquet");
    let info = document.info(session_id.clone());
    let mut sessions = state
        .parquet_sessions
        .lock()
        .map_err(|_| "session manager poisoned".to_string())?;
    sessions.insert(session_id, Arc::new(Mutex::new(document)));
    Ok(info)
}

#[tauri::command]
pub async fn request_parquet_rows(
    session_id: String,
    start_row: u64,
    count: u64,
    columns: Option<Vec<usize>>,
    state: State<'_, AppState>,
) -> Result<ParquetRows, String> {
    let document = get_parquet_document(&state, &session_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut document = document
            .lock()
            .map_err(|_| "document lock poisoned".to_string())?;
        document
            .rows(session_id, start_row, count, columns)
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn edit_parquet_cell(
    session_id: String,
    row_number: u64,
    column: usize,
    value: Option<String>,
    state: State<'_, AppState>,
) -> Result<FileInfo, String> {
    let document = get_parquet_document(&state, &session_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut document = document
            .lock()
            .map_err(|_| "document lock poisoned".to_string())?;
        document
            .set_cell(row_number, column, value)
            .map_err(|error| error.to_string())?;
        Ok::<FileInfo, String>(document.info(session_id))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn undo_parquet(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<FileInfo, String> {
    let document = get_parquet_document(&state, &session_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut document = document
            .lock()
            .map_err(|_| "document lock poisoned".to_string())?;
        document.undo().map_err(|error| error.to_string())?;
        Ok::<FileInfo, String>(document.info(session_id))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn redo_parquet(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<FileInfo, String> {
    let document = get_parquet_document(&state, &session_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut document = document
            .lock()
            .map_err(|_| "document lock poisoned".to_string())?;
        document.redo().map_err(|error| error.to_string())?;
        Ok::<FileInfo, String>(document.info(session_id))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn save_parquet(
    session_id: String,
    target_path: Option<String>,
    state: State<'_, AppState>,
) -> Result<SaveResult, String> {
    let document = get_parquet_document(&state, &session_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut document = document
            .lock()
            .map_err(|_| "document lock poisoned".to_string())?;
        let mut result = document
            .save(target_path.map(PathBuf::from))
            .map_err(|error| error.to_string())?;
        result.session_id = session_id;
        Ok::<SaveResult, String>(result)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn open_jsonl(path: String, state: State<'_, AppState>) -> Result<FileInfo, String> {
    open_document(path, DocumentKind::Jsonl, &state).await
}

#[tauri::command]
pub async fn open_json(path: String, state: State<'_, AppState>) -> Result<FileInfo, String> {
    open_document(path, DocumentKind::Json, &state).await
}

#[tauri::command]
pub async fn open_text(path: String, state: State<'_, AppState>) -> Result<FileInfo, String> {
    let path = PathBuf::from(path);
    let document = tauri::async_runtime::spawn_blocking(move || TextDocument::open(path))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())?;

    let session_id = next_session_id("plain");
    let info = document.info(session_id.clone());
    let mut sessions = state
        .plain_sessions
        .lock()
        .map_err(|_| "session manager poisoned".to_string())?;
    sessions.insert(session_id, Arc::new(Mutex::new(document)));
    Ok(info)
}

#[tauri::command]
pub async fn get_session_info(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<FileInfo, String> {
    if let Ok(document) = get_document(&state, &session_id) {
        return tauri::async_runtime::spawn_blocking(move || {
            let document = document
                .lock()
                .map_err(|_| "document lock poisoned".to_string())?;
            Ok::<FileInfo, String>(document.info(session_id))
        })
        .await
        .map_err(|error| error.to_string())?;
    }

    if let Ok(document) = get_plain_document(&state, &session_id) {
        return tauri::async_runtime::spawn_blocking(move || {
            let document = document
                .lock()
                .map_err(|_| "document lock poisoned".to_string())?;
            Ok::<FileInfo, String>(document.info(session_id))
        })
        .await
        .map_err(|error| error.to_string())?;
    }

    if let Ok(document) = get_parquet_document(&state, &session_id) {
        return tauri::async_runtime::spawn_blocking(move || {
            let document = document
                .lock()
                .map_err(|_| "document lock poisoned".to_string())?;
            Ok::<FileInfo, String>(document.info(session_id))
        })
        .await
        .map_err(|error| error.to_string())?;
    }

    Err(format!("unknown session: {session_id}"))
}

#[tauri::command]
pub async fn request_viewport(
    session_id: String,
    start_visual: u64,
    count: u64,
    state: State<'_, AppState>,
) -> Result<Viewport, String> {
    let document = get_document(&state, &session_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let document = document
            .lock()
            .map_err(|_| "document lock poisoned".to_string())?;
        document
            .viewport(session_id, start_visual, count)
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn edit_line(
    session_id: String,
    line_number: u64,
    text: String,
    state: State<'_, AppState>,
) -> Result<EditResult, String> {
    let document = get_document(&state, &session_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut document = document
            .lock()
            .map_err(|_| "document lock poisoned".to_string())?;
        let mut result = document
            .set_line(line_number, text)
            .map_err(|error| error.to_string())?;
        result.session_id = session_id;
        Ok::<EditResult, String>(result)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn delete_line(
    session_id: String,
    line_number: u64,
    state: State<'_, AppState>,
) -> Result<EditResult, String> {
    let document = get_document(&state, &session_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut document = document
            .lock()
            .map_err(|_| "document lock poisoned".to_string())?;
        let mut result = document
            .delete_line(line_number)
            .map_err(|error| error.to_string())?;
        result.session_id = session_id;
        Ok::<EditResult, String>(result)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn append_lines(
    session_id: String,
    lines: Vec<String>,
    state: State<'_, AppState>,
) -> Result<u64, String> {
    let document = get_document(&state, &session_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut document = document
            .lock()
            .map_err(|_| "document lock poisoned".to_string())?;
        document
            .append_lines(lines)
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn undo(session_id: String, state: State<'_, AppState>) -> Result<u64, String> {
    let document = get_document(&state, &session_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut document = document
            .lock()
            .map_err(|_| "document lock poisoned".to_string())?;
        document.undo().map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn redo(session_id: String, state: State<'_, AppState>) -> Result<u64, String> {
    let document = get_document(&state, &session_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut document = document
            .lock()
            .map_err(|_| "document lock poisoned".to_string())?;
        document.redo().map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn get_text_content(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let document = get_plain_document(&state, &session_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let document = document
            .lock()
            .map_err(|_| "document lock poisoned".to_string())?;
        Ok::<String, String>(document.content())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn save_text(
    session_id: String,
    content: String,
    target_path: Option<String>,
    state: State<'_, AppState>,
) -> Result<SaveResult, String> {
    let document = get_plain_document(&state, &session_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut document = document
            .lock()
            .map_err(|_| "document lock poisoned".to_string())?;
        document.set_content(content);
        let mut result = document
            .save(target_path.map(PathBuf::from))
            .map_err(|error| error.to_string())?;
        result.session_id = session_id;
        Ok::<SaveResult, String>(result)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn save_session(
    session_id: String,
    target_path: Option<String>,
    state: State<'_, AppState>,
) -> Result<SaveResult, String> {
    let document = get_document(&state, &session_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut document = document
            .lock()
            .map_err(|_| "document lock poisoned".to_string())?;
        let mut result = document
            .save(target_path.map(PathBuf::from))
            .map_err(|error| error.to_string())?;
        result.session_id = session_id;
        Ok::<SaveResult, String>(result)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn toggle_fold(
    session_id: String,
    line_number: u64,
    state: State<'_, AppState>,
) -> Result<FileInfo, String> {
    let document = get_document(&state, &session_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut document = document
            .lock()
            .map_err(|_| "document lock poisoned".to_string())?;
        document
            .toggle_fold(line_number)
            .map_err(|error| error.to_string())?;
        Ok::<FileInfo, String>(document.info(session_id))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn reveal_line(
    session_id: String,
    line_number: u64,
    state: State<'_, AppState>,
) -> Result<u64, String> {
    let document = get_document(&state, &session_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut document = document
            .lock()
            .map_err(|_| "document lock poisoned".to_string())?;
        document
            .reveal_line(line_number)
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn search_jsonl(
    session_id: String,
    query: String,
    limit: Option<u32>,
    state: State<'_, AppState>,
) -> Result<SearchResult, String> {
    let document = get_document(&state, &session_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let document = document
            .lock()
            .map_err(|_| "document lock poisoned".to_string())?;
        document
            .search(&query, limit.unwrap_or(500))
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn close_session(session_id: String, state: State<'_, AppState>) -> Result<(), String> {
    let removed_text = state
        .text_sessions
        .lock()
        .map_err(|_| "session manager poisoned".to_string())?
        .remove(&session_id);
    let removed_plain = state
        .plain_sessions
        .lock()
        .map_err(|_| "session manager poisoned".to_string())?
        .remove(&session_id);
    let removed_parquet = state
        .parquet_sessions
        .lock()
        .map_err(|_| "session manager poisoned".to_string())?
        .remove(&session_id);

    if removed_text.is_some() || removed_plain.is_some() || removed_parquet.is_some() {
        Ok(())
    } else {
        Err(format!("unknown session: {session_id}"))
    }
}
