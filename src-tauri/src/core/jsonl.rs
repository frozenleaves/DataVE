use crate::core::protocol::{
    EditResult, FileInfo, SaveResult, SearchHit, SearchResult, Viewport, ViewportLine,
};
use memchr::{memchr_iter, memmem};
use memmap2::Mmap;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;

#[cfg(test)]
use std::time::{Duration, Instant};

const INDEX_CHUNK_SIZE: usize = 16 * 1024 * 1024;
const MAX_PREVIEW_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentKind {
    Jsonl,
    Json,
}

impl DocumentKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Jsonl => "jsonl",
            Self::Json => "json",
        }
    }
}

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),
    #[error("line index is still building")]
    Indexing,
    #[error("line number out of range: {0}")]
    LineOutOfRange(u64),
    #[error("line text must not contain raw newline characters")]
    InvalidLine,
    #[error("{0}")]
    Unsupported(String),
    #[error("nothing to undo")]
    NoUndo,
    #[error("nothing to redo")]
    NoRedo,
}

#[derive(Clone)]
enum FileData {
    Empty,
    Mapped(Arc<Mmap>),
}

impl FileData {
    fn from_path(path: &Path) -> Result<Self, CoreError> {
        let file = File::open(path)?;
        let metadata = file.metadata()?;
        if !metadata.is_file() {
            return Err(CoreError::Io(io::Error::new(
                io::ErrorKind::InvalidInput,
                "path is not a regular file",
            )));
        }
        if metadata.len() == 0 {
            return Ok(Self::Empty);
        }

        // SAFETY: the mapping is read-only and the file is not modified in place.
        let mmap = unsafe { Mmap::map(&file)? };
        Ok(Self::Mapped(Arc::new(mmap)))
    }

    fn as_slice(&self) -> &[u8] {
        match self {
            Self::Empty => &[],
            Self::Mapped(mmap) => &mmap[..],
        }
    }

    fn len(&self) -> u64 {
        self.as_slice().len() as u64
    }
}

#[derive(Debug)]
struct LineIndex {
    offsets: Vec<u64>,
    progress: f32,
    complete: bool,
}

impl LineIndex {
    fn new() -> Self {
        Self {
            offsets: vec![0],
            progress: 0.0,
            complete: false,
        }
    }

    fn mark_empty_complete(&mut self) {
        self.progress = 1.0;
        self.complete = true;
    }
}

#[derive(Debug, Clone)]
enum LineOverlay {
    Updated(String),
    Deleted,
}

#[derive(Debug, Clone)]
enum EditCommand {
    SetLine {
        line: u64,
        previous: Option<String>,
        next: Option<String>,
    },
    Append {
        lines: Vec<String>,
    },
}

pub struct JsonlDocument {
    path: PathBuf,
    kind: DocumentKind,
    data: FileData,
    index: Arc<RwLock<LineIndex>>,
    index_cancel: Arc<AtomicBool>,
    overlay: BTreeMap<u64, LineOverlay>,
    appended: Vec<String>,
    undo: Vec<EditCommand>,
    redo: Vec<EditCommand>,
    version: u64,
    dirty: bool,
}

impl JsonlDocument {
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, CoreError> {
        Self::open_with_kind(path, DocumentKind::Jsonl)
    }

    pub fn open_json(path: impl Into<PathBuf>) -> Result<Self, CoreError> {
        Self::open_with_kind(path, DocumentKind::Json)
    }

    pub fn open_with_kind(path: impl Into<PathBuf>, kind: DocumentKind) -> Result<Self, CoreError> {
        let path = path.into();
        let data = FileData::from_path(&path)?;
        let file_size = data.len();
        let index = Arc::new(RwLock::new(LineIndex::new()));
        let index_cancel = Arc::new(AtomicBool::new(false));

        if file_size == 0 {
            index.write().unwrap().mark_empty_complete();
        } else {
            start_index_thread(data.clone(), index.clone(), index_cancel.clone());
        }

        Ok(Self {
            path,
            kind,
            data,
            index,
            index_cancel,
            overlay: BTreeMap::new(),
            appended: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            version: 0,
            dirty: false,
        })
    }

    pub fn info(&self, session_id: String) -> FileInfo {
        let (indexed_lines, total_lines, index_complete, index_progress) = {
            let index = self.index.read().unwrap();
            let indexed_lines = if index.complete {
                index.offsets.len() as u64
            } else {
                (index.offsets.len() as u64).saturating_sub(1)
            };
            let total_lines = if index.complete {
                Some(indexed_lines + self.appended.len() as u64)
            } else {
                None
            };
            (indexed_lines, total_lines, index.complete, index.progress)
        };

        FileInfo {
            session_id,
            path: self.path.to_string_lossy().into_owned(),
            format: self.kind.as_str().to_string(),
            file_size: self.data.len(),
            version: self.version,
            indexed_lines: indexed_lines
                + if index_complete {
                    self.appended.len() as u64
                } else {
                    0
                },
            total_lines,
            index_complete,
            index_progress,
            dirty: self.dirty,
            undo_depth: self.undo.len() as u64,
            redo_depth: self.redo.len() as u64,
        }
    }

    pub fn viewport(
        &self,
        session_id: String,
        start_line: u64,
        count: u64,
    ) -> Result<Viewport, CoreError> {
        if start_line == 0 {
            return Err(CoreError::LineOutOfRange(start_line));
        }
        let count = count.clamp(1, 1_000);

        let (ranges, indexed_original, index_complete, index_progress) = {
            let index = self.index.read().unwrap();
            let indexed_original = if index.complete {
                index.offsets.len() as u64
            } else {
                (index.offsets.len() as u64).saturating_sub(1)
            };
            let start_idx = (start_line - 1) as usize;
            let end_idx = start_idx
                .saturating_add(count as usize)
                .min(indexed_original as usize);
            let mut ranges = Vec::with_capacity(end_idx.saturating_sub(start_idx));

            if start_idx < indexed_original as usize {
                for line_idx in start_idx..end_idx {
                    let byte_start = index.offsets[line_idx];
                    let byte_end = if line_idx + 1 < index.offsets.len() {
                        index.offsets[line_idx + 1]
                    } else {
                        self.data.len()
                    };
                    ranges.push((line_idx as u64 + 1, byte_start, byte_end));
                }
            }

            (ranges, indexed_original, index.complete, index.progress)
        };

        let mut lines = Vec::with_capacity(ranges.len());
        for (line_number, byte_start, byte_end) in ranges {
            lines.push(self.original_viewport_line(line_number, byte_start, byte_end));
        }

        if index_complete {
            let first_appended = indexed_original + 1;
            let last_appended = indexed_original + self.appended.len() as u64;
            let from = start_line.max(first_appended);
            let to = start_line.saturating_add(count - 1).min(last_appended);

            if from <= to {
                for line_number in from..=to {
                    let appended_idx = (line_number - indexed_original - 1) as usize;
                    lines.push(build_viewport_line(
                        line_number,
                        self.appended[appended_idx].clone(),
                        0,
                        0,
                        false,
                        false,
                        self.kind == DocumentKind::Jsonl,
                    ));
                }
            }
        }

        let indexed_lines = indexed_original
            + if index_complete {
                self.appended.len() as u64
            } else {
                0
            };
        let total_lines = if index_complete {
            Some(indexed_lines)
        } else {
            None
        };

        Ok(Viewport {
            session_id,
            version: self.version,
            start_line,
            lines,
            indexed_lines,
            total_lines,
            index_complete,
            index_progress,
        })
    }

    pub fn search(&self, query: &str, limit: u32) -> Result<SearchResult, CoreError> {
        if query.is_empty() {
            return Ok(SearchResult {
                hits: Vec::new(),
                total_hits: 0,
                limit_reached: false,
            });
        }

        let index = self.index.read().unwrap();
        if !index.complete {
            return Err(CoreError::Indexing);
        }

        let limit = limit.clamp(1, 1_000) as usize;
        let bytes = self.data.as_slice();
        let mut hits = Vec::new();
        let mut total_hits = 0u64;
        let mut limit_reached = false;

        for match_offset in memmem::find_iter(bytes, query.as_bytes()) {
            let line_idx = index
                .offsets
                .partition_point(|&start| start <= match_offset as u64)
                .saturating_sub(1);
            let line_number = line_idx as u64 + 1;
            if self.overlay.contains_key(&line_number) {
                continue;
            }

            total_hits += 1;
            if hits.len() < limit {
                let start = index.offsets[line_idx] as usize;
                let end = if line_idx + 1 < index.offsets.len() {
                    index.offsets[line_idx + 1] as usize
                } else {
                    bytes.len()
                };
                let line = strip_line_ending(&bytes[start..end]);
                hits.push(SearchHit {
                    line_number,
                    byte_start: match_offset as u64,
                    preview: search_preview(line, match_offset - start),
                });
            } else {
                limit_reached = true;
            }
        }

        for (line_number, overlay) in &self.overlay {
            if let LineOverlay::Updated(text) = overlay {
                collect_text_hits(
                    *line_number,
                    text,
                    query,
                    limit,
                    &mut hits,
                    &mut total_hits,
                    &mut limit_reached,
                );
            }
        }

        let first_appended_line = index.offsets.len() as u64 + 1;
        for (index, text) in self.appended.iter().enumerate() {
            collect_text_hits(
                first_appended_line + index as u64,
                text,
                query,
                limit,
                &mut hits,
                &mut total_hits,
                &mut limit_reached,
            );
        }

        hits.sort_by_key(|hit| hit.line_number);
        Ok(SearchResult {
            hits,
            total_hits,
            limit_reached,
        })
    }

    pub fn set_line(&mut self, line_number: u64, text: String) -> Result<EditResult, CoreError> {
        validate_line_text(&text)?;
        let previous = self.current_line_state(line_number)?;
        let next = Some(text.clone());
        self.apply_line_state(line_number, next.clone())?;

        self.undo.push(EditCommand::SetLine {
            line: line_number,
            previous,
            next,
        });
        self.redo.clear();
        self.version += 1;
        self.dirty = true;
        self.edit_result(line_number)
    }

    pub fn delete_line(&mut self, line_number: u64) -> Result<EditResult, CoreError> {
        let original_count = self.original_line_count()?;
        if line_number == 0 || line_number > original_count {
            return Err(CoreError::LineOutOfRange(line_number));
        }

        let previous = self.current_line_state(line_number)?;
        self.apply_line_state(line_number, None)?;
        self.undo.push(EditCommand::SetLine {
            line: line_number,
            previous,
            next: None,
        });
        self.redo.clear();
        self.version += 1;
        self.dirty = true;
        self.edit_result(line_number)
    }

    pub fn append_lines(&mut self, lines: Vec<String>) -> Result<u64, CoreError> {
        if self.kind == DocumentKind::Json {
            return Err(CoreError::Unsupported(
                "cannot append a record to a single JSON document".to_string(),
            ));
        }
        if lines.is_empty() {
            return Ok(self.version);
        }
        for line in &lines {
            validate_line_text(line)?;
        }
        self.original_line_count()?;
        self.appended.extend(lines.iter().cloned());
        self.undo.push(EditCommand::Append { lines });
        self.redo.clear();
        self.version += 1;
        self.dirty = true;
        Ok(self.version)
    }

    pub fn undo(&mut self) -> Result<u64, CoreError> {
        let command = self.undo.pop().ok_or(CoreError::NoUndo)?;
        match &command {
            EditCommand::SetLine { line, previous, .. } => {
                self.apply_line_state(*line, previous.clone())?;
            }
            EditCommand::Append { lines } => {
                self.appended
                    .truncate(self.appended.len().saturating_sub(lines.len()));
            }
        }
        self.redo.push(command);
        self.version += 1;
        self.dirty = !self.overlay.is_empty() || !self.appended.is_empty();
        Ok(self.version)
    }

    pub fn redo(&mut self) -> Result<u64, CoreError> {
        let command = self.redo.pop().ok_or(CoreError::NoRedo)?;
        match &command {
            EditCommand::SetLine { line, next, .. } => {
                self.apply_line_state(*line, next.clone())?;
            }
            EditCommand::Append { lines } => {
                self.appended.extend(lines.iter().cloned());
            }
        }
        self.undo.push(command);
        self.version += 1;
        self.dirty = !self.overlay.is_empty() || !self.appended.is_empty();
        Ok(self.version)
    }

    pub fn save(&mut self, target: Option<PathBuf>) -> Result<SaveResult, CoreError> {
        let target = target.unwrap_or_else(|| self.path.clone());
        let parent = target.parent().ok_or_else(|| {
            CoreError::Io(io::Error::new(
                io::ErrorKind::InvalidInput,
                "target path has no parent directory",
            ))
        })?;
        let file_name = target
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("datave");
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let temp_path = parent.join(format!(
            ".{}.datave-{}-{}.tmp",
            file_name,
            std::process::id(),
            nonce
        ));

        let data = self.data.clone();
        let saved_file_size;
        {
            let index = self.index.read().unwrap();
            if !index.complete {
                return Err(CoreError::Indexing);
            }

            let temp_file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp_path)?;
            let mut writer = BufWriter::with_capacity(1024 * 1024, temp_file);
            let mut wrote_any = false;
            let mut ends_with_newline = false;

            for line_idx in 0..index.offsets.len() {
                let line_number = line_idx as u64 + 1;
                let byte_start = index.offsets[line_idx];
                let byte_end = if line_idx + 1 < index.offsets.len() {
                    index.offsets[line_idx + 1]
                } else {
                    data.len()
                };

                match self.overlay.get(&line_number) {
                    Some(LineOverlay::Deleted) => continue,
                    Some(LineOverlay::Updated(text)) => {
                        writer.write_all(text.as_bytes())?;
                        writer.write_all(b"\n")?;
                        wrote_any = true;
                        ends_with_newline = true;
                    }
                    None => {
                        let raw = &data.as_slice()[byte_start as usize..byte_end as usize];
                        if !raw.is_empty() {
                            writer.write_all(raw)?;
                            wrote_any = true;
                            ends_with_newline = raw.ends_with(b"\n");
                        }
                    }
                }
            }

            if !self.appended.is_empty() {
                if wrote_any && !ends_with_newline {
                    writer.write_all(b"\n")?;
                }
                for line in &self.appended {
                    writer.write_all(line.as_bytes())?;
                    writer.write_all(b"\n")?;
                }
            }

            writer.flush()?;
            writer.get_ref().sync_all()?;
            saved_file_size = writer.get_ref().metadata()?.len();
        }

        atomic_replace(&temp_path, &target)?;

        let new_data = FileData::from_path(&target)?;
        self.path = target.clone();
        self.data = new_data;
        self.index = Arc::new(RwLock::new(LineIndex::new()));
        self.index_cancel = Arc::new(AtomicBool::new(false));
        if self.data.len() == 0 {
            self.index.write().unwrap().mark_empty_complete();
        } else {
            start_index_thread(
                self.data.clone(),
                self.index.clone(),
                self.index_cancel.clone(),
            );
        }
        self.overlay.clear();
        self.appended.clear();
        self.undo.clear();
        self.redo.clear();
        self.dirty = false;

        Ok(SaveResult {
            session_id: String::new(),
            path: target.to_string_lossy().into_owned(),
            file_size: saved_file_size,
            version: self.version,
        })
    }

    fn original_viewport_line(
        &self,
        line_number: u64,
        byte_start: u64,
        byte_end: u64,
    ) -> ViewportLine {
        match self.overlay.get(&line_number) {
            Some(LineOverlay::Deleted) => ViewportLine {
                line_number,
                text: String::new(),
                byte_start,
                byte_end,
                deleted: true,
                truncated: false,
                json_valid: None,
                json_error: None,
            },
            Some(LineOverlay::Updated(text)) => build_viewport_line(
                line_number,
                text.clone(),
                byte_start,
                byte_end,
                false,
                false,
                self.kind == DocumentKind::Jsonl,
            ),
            None => {
                let raw = strip_line_ending(
                    &self.data.as_slice()[byte_start as usize..byte_end as usize],
                );
                let (text, truncated) = preview_text(raw);
                build_viewport_line(
                    line_number,
                    text,
                    byte_start,
                    byte_end,
                    false,
                    truncated,
                    self.kind == DocumentKind::Jsonl,
                )
            }
        }
    }

    fn original_line_count(&self) -> Result<u64, CoreError> {
        let index = self.index.read().unwrap();
        if index.complete {
            Ok(index.offsets.len() as u64)
        } else {
            Err(CoreError::Indexing)
        }
    }

    fn current_line_state(&self, line_number: u64) -> Result<Option<String>, CoreError> {
        if line_number == 0 {
            return Err(CoreError::LineOutOfRange(line_number));
        }
        let original_count = self.original_line_count()?;

        if line_number <= original_count {
            if let Some(overlay) = self.overlay.get(&line_number) {
                return Ok(match overlay {
                    LineOverlay::Updated(text) => Some(text.clone()),
                    LineOverlay::Deleted => None,
                });
            }

            let index = self.index.read().unwrap();
            let line_idx = (line_number - 1) as usize;
            let byte_start = index.offsets[line_idx];
            let byte_end = if line_idx + 1 < index.offsets.len() {
                index.offsets[line_idx + 1]
            } else {
                self.data.len()
            };
            let raw =
                strip_line_ending(&self.data.as_slice()[byte_start as usize..byte_end as usize]);
            Ok(Some(String::from_utf8_lossy(raw).into_owned()))
        } else {
            let appended_idx = (line_number - original_count - 1) as usize;
            self.appended
                .get(appended_idx)
                .cloned()
                .map(Some)
                .ok_or(CoreError::LineOutOfRange(line_number))
        }
    }

    fn apply_line_state(
        &mut self,
        line_number: u64,
        state: Option<String>,
    ) -> Result<(), CoreError> {
        let original_count = self.original_line_count()?;
        if line_number <= original_count {
            match state {
                Some(text) => {
                    let index = self.index.read().unwrap();
                    let line_idx = (line_number - 1) as usize;
                    let byte_start = index.offsets[line_idx];
                    let byte_end = if line_idx + 1 < index.offsets.len() {
                        index.offsets[line_idx + 1]
                    } else {
                        self.data.len()
                    };
                    let raw = strip_line_ending(
                        &self.data.as_slice()[byte_start as usize..byte_end as usize],
                    );
                    let original = String::from_utf8_lossy(raw);
                    if original.as_ref() == text.as_str() {
                        self.overlay.remove(&line_number);
                    } else {
                        self.overlay.insert(line_number, LineOverlay::Updated(text));
                    }
                }
                None => {
                    self.overlay.insert(line_number, LineOverlay::Deleted);
                }
            }
        } else {
            let appended_idx = (line_number - original_count - 1) as usize;
            let current = self
                .appended
                .get_mut(appended_idx)
                .ok_or(CoreError::LineOutOfRange(line_number))?;
            *current = state.ok_or(CoreError::InvalidLine)?;
        }
        Ok(())
    }

    fn edit_result(&self, line_number: u64) -> Result<EditResult, CoreError> {
        let mut viewport = self.viewport(String::new(), line_number, 1)?;
        let line = viewport
            .lines
            .pop()
            .ok_or(CoreError::LineOutOfRange(line_number))?;
        Ok(EditResult {
            session_id: String::new(),
            version: self.version,
            line_number,
            line,
        })
    }

    #[cfg(test)]
    fn wait_for_index(&self, timeout: Duration) -> bool {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if self.index.read().unwrap().complete {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        self.index.read().unwrap().complete
    }
}

impl Drop for JsonlDocument {
    fn drop(&mut self) {
        self.index_cancel.store(true, Ordering::Relaxed);
    }
}

fn start_index_thread(data: FileData, index: Arc<RwLock<LineIndex>>, cancel: Arc<AtomicBool>) {
    let thread_data = data.clone();
    let thread_index = index.clone();
    let thread_cancel = cancel.clone();
    let spawn_result = std::thread::Builder::new()
        .name("datave-jsonl-index".to_string())
        .spawn(move || build_index(&thread_data, &thread_index, &thread_cancel));

    if spawn_result.is_err() {
        build_index(&data, &index, &cancel);
    }
}

fn build_index(data: &FileData, index: &RwLock<LineIndex>, cancel: &AtomicBool) {
    let bytes = data.as_slice();
    if bytes.is_empty() {
        index.write().unwrap().mark_empty_complete();
        return;
    }

    let mut local_offsets = Vec::with_capacity(1_024);
    local_offsets.push(0u64);
    let mut scanned = 0u64;

    for (chunk_idx, chunk) in bytes.chunks(INDEX_CHUNK_SIZE).enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let base = (chunk_idx * INDEX_CHUNK_SIZE) as u64;
        for newline_pos in memchr_iter(b'\n', chunk) {
            local_offsets.push(base + newline_pos as u64 + 1);
        }
        scanned += chunk.len() as u64;

        let mut guard = index.write().unwrap();
        let published_len = guard.offsets.len();
        if published_len < local_offsets.len() {
            guard
                .offsets
                .extend_from_slice(&local_offsets[published_len..]);
        }
        guard.progress = scanned as f32 / bytes.len() as f32;
    }

    if local_offsets.len() > 1 && local_offsets.last().copied() == Some(bytes.len() as u64) {
        // A final newline terminates the last record; it does not create an
        // additional empty record. Consecutive newlines still produce a real
        // empty line.
        local_offsets.pop();
    }

    let mut guard = index.write().unwrap();
    guard.offsets = local_offsets;
    guard.progress = 1.0;
    guard.complete = true;
}

fn validate_line_text(text: &str) -> Result<(), CoreError> {
    if text.contains('\n') || text.contains('\r') {
        Err(CoreError::InvalidLine)
    } else {
        Ok(())
    }
}

fn strip_line_ending(bytes: &[u8]) -> &[u8] {
    let bytes = if bytes.last() == Some(&b'\n') {
        &bytes[..bytes.len() - 1]
    } else {
        bytes
    };
    if bytes.last() == Some(&b'\r') {
        &bytes[..bytes.len() - 1]
    } else {
        bytes
    }
}

fn preview_text(bytes: &[u8]) -> (String, bool) {
    if bytes.len() <= MAX_PREVIEW_BYTES {
        return (String::from_utf8_lossy(bytes).into_owned(), false);
    }

    let valid_len = match std::str::from_utf8(&bytes[..MAX_PREVIEW_BYTES]) {
        Ok(_) => MAX_PREVIEW_BYTES,
        Err(error) => error.valid_up_to(),
    };
    (
        String::from_utf8_lossy(&bytes[..valid_len]).into_owned(),
        true,
    )
}

fn collect_text_hits(
    line_number: u64,
    text: &str,
    query: &str,
    limit: usize,
    hits: &mut Vec<SearchHit>,
    total_hits: &mut u64,
    limit_reached: &mut bool,
) {
    for match_offset in memmem::find_iter(text.as_bytes(), query.as_bytes()) {
        *total_hits += 1;
        if hits.len() < limit {
            hits.push(SearchHit {
                line_number,
                byte_start: 0,
                preview: search_preview(text.as_bytes(), match_offset),
            });
        } else {
            *limit_reached = true;
        }
    }
}

fn search_preview(bytes: &[u8], match_offset: usize) -> String {
    const MAX_PREVIEW_CHARS: usize = 240;
    let start = match_offset.saturating_sub(60);
    let end = (start + MAX_PREVIEW_CHARS).min(bytes.len());
    let preview = String::from_utf8_lossy(&bytes[start..end]);

    if start > 0 {
        format!("…{preview}")
    } else if end < bytes.len() {
        format!("{preview}…")
    } else {
        preview.into_owned()
    }
}

fn build_viewport_line(
    line_number: u64,
    text: String,
    byte_start: u64,
    byte_end: u64,
    deleted: bool,
    truncated: bool,
    validate_json: bool,
) -> ViewportLine {
    let (json_valid, json_error) = if deleted || truncated || !validate_json {
        (None, None)
    } else {
        match serde_json::from_str::<Value>(&text) {
            Ok(_) => (Some(true), None),
            Err(error) => (Some(false), Some(error.to_string())),
        }
    };

    ViewportLine {
        line_number,
        text,
        byte_start,
        byte_end,
        deleted,
        truncated,
        json_valid,
        json_error,
    }
}

#[cfg(unix)]
fn atomic_replace(temp_path: &Path, target_path: &Path) -> io::Result<()> {
    fs::rename(temp_path, target_path)
}

#[cfg(windows)]
fn atomic_replace(temp_path: &Path, target_path: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{REPLACEFILE_IGNORE_MERGE_ERRORS, ReplaceFileW};

    if !target_path.exists() {
        return fs::rename(temp_path, target_path);
    }

    let temp_wide: Vec<u16> = temp_path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let target_wide: Vec<u16> = target_path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    // SAFETY: both strings are valid, null-terminated UTF-16 paths for the call.
    let replaced = unsafe {
        ReplaceFileW(
            target_wide.as_ptr(),
            temp_wide.as_ptr(),
            std::ptr::null(),
            REPLACEFILE_IGNORE_MERGE_ERRORS,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };

    if replaced == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan_offsets(bytes: &[u8]) -> Vec<u64> {
        let mut offsets = vec![0u64];
        for (idx, byte) in bytes.iter().enumerate() {
            if *byte == b'\n' {
                offsets.push(idx as u64 + 1);
            }
        }
        offsets
    }

    #[test]
    fn scans_expected_line_offsets() {
        assert_eq!(scan_offsets(b""), vec![0]);
        assert_eq!(scan_offsets(b"a\nb\n"), vec![0, 2, 4]);
        assert_eq!(scan_offsets(b"a\r\nb"), vec![0, 3]);
    }

    #[test]
    fn edits_undo_redo_and_save_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sample.jsonl");
        fs::write(&path, "{\"a\":1}\n{\"b\":2}\n").unwrap();

        let mut document = JsonlDocument::open(&path).unwrap();
        assert!(document.wait_for_index(Duration::from_secs(2)));
        assert_eq!(
            document.viewport("test".into(), 1, 10).unwrap().lines.len(),
            2
        );

        document.set_line(2, "{\"b\":3}".to_string()).unwrap();
        assert!(document.info("test".into()).dirty);
        document.undo().unwrap();
        assert!(!document.info("test".into()).dirty);
        document.redo().unwrap();
        assert!(document.info("test".into()).dirty);

        let output = dir.path().join("output.jsonl");
        document.save(Some(output.clone())).unwrap();
        assert_eq!(
            fs::read_to_string(output).unwrap(),
            "{\"a\":1}\n{\"b\":3}\n"
        );
    }

    #[test]
    fn rejects_raw_newlines_in_line_edits() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sample.jsonl");
        fs::write(&path, "{}\n").unwrap();
        let mut document = JsonlDocument::open(&path).unwrap();
        assert!(document.wait_for_index(Duration::from_secs(2)));
        assert!(matches!(
            document.set_line(1, "{}\n{}".to_string()),
            Err(CoreError::InvalidLine)
        ));
    }

    #[test]
    fn saves_in_place_with_atomic_replace() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("in-place.jsonl");
        fs::write(&path, "{\"a\":1}\n").unwrap();

        let mut document = JsonlDocument::open(&path).unwrap();
        assert!(document.wait_for_index(Duration::from_secs(2)));
        document.set_line(1, "{\"a\":2}".to_string()).unwrap();
        document.save(None).unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"a\":2}\n");
        assert!(!document.info("test".into()).dirty);
    }

    #[test]
    fn delete_and_append_are_saved() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sample.jsonl");
        fs::write(&path, "{\"a\":1}\n{\"b\":2}\n").unwrap();

        let mut document = JsonlDocument::open(&path).unwrap();
        assert!(document.wait_for_index(Duration::from_secs(2)));
        document.delete_line(1).unwrap();
        document
            .append_lines(vec!["{\"c\":3}".to_string()])
            .unwrap();

        let output = dir.path().join("output.jsonl");
        document.save(Some(output.clone())).unwrap();
        assert_eq!(
            fs::read_to_string(output).unwrap(),
            "{\"b\":2}\n{\"c\":3}\n"
        );
    }

    #[test]
    fn truncates_oversized_line_previews() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("long.jsonl");
        let long_line = format!("\"{}\"", "x".repeat(MAX_PREVIEW_BYTES + 128));
        fs::write(&path, format!("{long_line}\n")).unwrap();

        let document = JsonlDocument::open(&path).unwrap();
        assert!(document.wait_for_index(Duration::from_secs(2)));
        let viewport = document.viewport("test".into(), 1, 1).unwrap();
        assert_eq!(viewport.lines.len(), 1);
        assert!(viewport.lines[0].truncated);
        assert_eq!(viewport.lines[0].json_valid, None);
    }

    #[test]
    fn opens_json_document_without_per_line_validation() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("document.json");
        fs::write(&path, "{\n  \"name\": \"alpha\",\n  \"items\": [1, 2]\n}\n").unwrap();

        let mut document = JsonlDocument::open_json(&path).unwrap();
        assert!(document.wait_for_index(Duration::from_secs(2)));
        assert_eq!(document.info("json".into()).format, "json");

        let viewport = document.viewport("json".into(), 1, 10).unwrap();
        assert_eq!(viewport.lines.len(), 4);
        assert_eq!(viewport.lines[0].json_valid, None);
        assert_eq!(viewport.lines[1].json_valid, None);

        let result = document.search("alpha", 10).unwrap();
        assert_eq!(result.total_hits, 1);
        assert_eq!(result.hits[0].line_number, 2);

        assert!(document.append_lines(vec!["{}".to_string()]).is_err());

        document
            .set_line(2, "  \"name\": \"beta\",".to_string())
            .unwrap();
        let output = dir.path().join("edited.json");
        document.save(Some(output.clone())).unwrap();
        assert!(fs::read_to_string(output).unwrap().contains("\"beta\""));
    }

    #[test]
    fn searches_original_and_overlay_lines() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("search.jsonl");
        fs::write(&path, "{\"name\":\"alpha\"}\n{\"name\":\"beta\"}\n").unwrap();

        let mut document = JsonlDocument::open(&path).unwrap();
        assert!(document.wait_for_index(Duration::from_secs(2)));

        let result = document.search("beta", 10).unwrap();
        assert_eq!(result.total_hits, 1);
        assert_eq!(result.hits[0].line_number, 2);

        document
            .set_line(2, "{\"name\":\"gamma\"}".to_string())
            .unwrap();
        assert_eq!(document.search("beta", 10).unwrap().total_hits, 0);

        let result = document.search("gamma", 10).unwrap();
        assert_eq!(result.total_hits, 1);
        assert_eq!(result.hits[0].line_number, 2);

        document
            .append_lines(vec!["{\"name\":\"gamma appended\"}".to_string()])
            .unwrap();
        let result = document.search("gamma", 10).unwrap();
        assert_eq!(result.total_hits, 2);
        assert_eq!(result.hits[1].line_number, 3);
    }
}
