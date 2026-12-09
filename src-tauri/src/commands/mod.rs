use crate::core::{
    DocumentKind, EditResult, FileInfo, JsonlDocument, SaveResult, SearchResult, Viewport,
};
use crate::state::AppState;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::State;

static NEXT_SESSION_ID: AtomicU64 = AtomicU64::new(1);

type SharedDocument = Arc<Mutex<JsonlDocument>>;

fn get_document(state: &AppState, session_id: &str) -> Result<SharedDocument, String> {
    state
        .sessions
        .lock()
        .map_err(|_| "session manager poisoned".to_string())?
        .get(session_id)
        .cloned()
        .ok_or_else(|| format!("unknown session: {session_id}"))
}

async fn open_document(
    path: String,
    kind: DocumentKind,
    state: &AppState,
) -> Result<FileInfo, String> {
    let path = PathBuf::from(path);
    let document =
        tauri::async_runtime::spawn_blocking(move || JsonlDocument::open_with_kind(path, kind))
            .await
            .map_err(|error| error.to_string())?
            .map_err(|error| error.to_string())?;

    let session_id = format!("doc-{}", NEXT_SESSION_ID.fetch_add(1, Ordering::Relaxed));
    let info = document.info(session_id.clone());
    let mut sessions = state
        .sessions
        .lock()
        .map_err(|_| "session manager poisoned".to_string())?;
    sessions.insert(session_id, Arc::new(Mutex::new(document)));
    Ok(info)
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
pub async fn get_session_info(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<FileInfo, String> {
    let document = get_document(&state, &session_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let document = document
            .lock()
            .map_err(|_| "document lock poisoned".to_string())?;
        Ok::<FileInfo, String>(document.info(session_id))
    })
    .await
    .map_err(|error| error.to_string())?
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
    let removed = state
        .sessions
        .lock()
        .map_err(|_| "session manager poisoned".to_string())?
        .remove(&session_id);
    removed
        .map(|_| ())
        .ok_or_else(|| format!("unknown session: {session_id}"))
}
