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
const MAX_FOLD_DEPTH: usize = 8;
const MAX_FOLD_STACK: usize = 4_096;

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

#[derive(Debug, Default)]
struct FoldIndex {
    ranges: BTreeMap<u64, u64>,
    complete: bool,
}

impl FoldIndex {
    fn mark_complete_empty(&mut self) {
        self.ranges.clear();
        self.complete = true;
    }

    fn fold_end(&self, line: u64) -> Option<u64> {
        self.ranges.get(&line).copied()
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
    fold_index: Arc<RwLock<FoldIndex>>,
    index_cancel: Arc<AtomicBool>,
    collapsed: BTreeMap<u64, u64>,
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
        let fold_index = Arc::new(RwLock::new(FoldIndex::default()));
        let index_cancel = Arc::new(AtomicBool::new(false));

        if file_size == 0 {
            index.write().unwrap().mark_empty_complete();
            fold_index.write().unwrap().mark_complete_empty();
        } else {
            start_index_thread(
                kind,
                data.clone(),
                index.clone(),
                fold_index.clone(),
                index_cancel.clone(),
            );
        }

        Ok(Self {
            path,
            kind,
            data,
            index,
            fold_index,
            index_cancel,
            collapsed: BTreeMap::new(),
            overlay: BTreeMap::new(),
            appended: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            version: 0,
            dirty: false,
        })
    }

    fn hidden_line_count(&self) -> u64 {
        self.collapsed
            .iter()
            .map(|(&start, &end)| end.saturating_sub(start))
            .sum()
    }

    fn collapsed_containing(&self, line: u64) -> Option<(u64, u64)> {
        let (&start, &end) = self.collapsed.range(..=line).next_back()?;
        if line > start && line <= end {
            Some((start, end))
        } else {
            None
        }
    }

    fn logical_from_visual(&self, visual: u64, total: u64) -> u64 {
        let mut logical = visual;
        for (&start, &end) in &self.collapsed {
            let hidden = end.saturating_sub(start);
            if start < logical {
                logical = logical.saturating_add(hidden);
            } else {
                break;
            }
        }
        logical.min(total.max(1))
    }

    fn visual_from_logical(&self, logical: u64) -> Option<u64> {
        let mut visual = logical;
        for (&start, &end) in &self.collapsed {
            if end < logical {
                visual = visual.saturating_sub(end.saturating_sub(start));
            } else if start < logical && logical <= end {
                return None;
            } else {
                break;
            }
        }
        Some(visual)
    }

    fn folds_ready(&self) -> bool {
        self.kind == DocumentKind::Json && !self.dirty && self.fold_index.read().unwrap().complete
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

        let display_lines = indexed_lines
            + if index_complete {
                self.appended.len() as u64
            } else {
                0
            };
        let folds_ready = self.folds_ready();
        let visual_lines = if folds_ready {
            display_lines.saturating_sub(self.hidden_line_count())
        } else {
            display_lines
        };

        FileInfo {
            session_id,
            path: self.path.to_string_lossy().into_owned(),
            format: self.kind.as_str().to_string(),
            file_size: self.data.len(),
            version: self.version,
            indexed_lines: display_lines,
            total_lines,
            visual_lines,
            folds_ready,
            index_complete,
            index_progress,
            dirty: self.dirty,
            undo_depth: self.undo.len() as u64,
            redo_depth: self.redo.len() as u64,
            columns: None,
            row_groups: None,
        }
    }

    pub fn viewport(
        &self,
        session_id: String,
        start_visual: u64,
        count: u64,
    ) -> Result<Viewport, CoreError> {
        if start_visual == 0 {
            return Err(CoreError::LineOutOfRange(start_visual));
        }
        let count = count.clamp(1, 1_000) as usize;

        let index = self.index.read().unwrap();
        let indexed_original = if index.complete {
            index.offsets.len() as u64
        } else {
            (index.offsets.len() as u64).saturating_sub(1)
        };
        let index_complete = index.complete;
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

        let fold_index = if self.kind == DocumentKind::Json && !self.dirty {
            Some(self.fold_index.read().unwrap())
        } else {
            None
        };
        let folds_ready = fold_index.as_ref().is_some_and(|folds| folds.complete);
        let visual_lines = if folds_ready {
            indexed_lines.saturating_sub(self.hidden_line_count())
        } else {
            indexed_lines
        };
        let start_logical = if start_visual > visual_lines {
            indexed_lines.saturating_add(1)
        } else if folds_ready {
            self.logical_from_visual(start_visual, indexed_lines)
        } else {
            start_visual
        };

        let mut lines = Vec::with_capacity(count);
        let mut logical = start_logical;
        let mut visual = start_visual;

        while lines.len() < count && logical <= indexed_lines {
            if folds_ready && let Some((_, end)) = self.collapsed_containing(logical) {
                logical = end.saturating_add(1);
                continue;
            }

            let fold_end = if folds_ready {
                fold_index
                    .as_ref()
                    .and_then(|folds| folds.fold_end(logical))
            } else {
                None
            };
            let collapsed = folds_ready && self.collapsed.contains_key(&logical);
            let foldable = fold_end.is_some();

            let line = if logical <= indexed_original {
                let line_idx = (logical - 1) as usize;
                let byte_start = index.offsets[line_idx];
                let byte_end = if line_idx + 1 < index.offsets.len() {
                    index.offsets[line_idx + 1]
                } else {
                    self.data.len()
                };
                self.original_viewport_line(
                    logical, visual, byte_start, byte_end, foldable, collapsed, fold_end,
                )
            } else if index_complete {
                let appended_idx = (logical - indexed_original - 1) as usize;
                build_viewport_line(
                    logical,
                    visual,
                    self.appended[appended_idx].clone(),
                    0,
                    0,
                    false,
                    false,
                    false,
                    false,
                    None,
                    self.kind == DocumentKind::Jsonl,
                )
            } else {
                break;
            };

            lines.push(line);
            logical = if folds_ready {
                match fold_end {
                    Some(end) if collapsed => end.saturating_add(1),
                    _ => logical.saturating_add(1),
                }
            } else {
                logical.saturating_add(1)
            };
            visual = visual.saturating_add(1);
        }

        Ok(Viewport {
            session_id,
            version: self.version,
            start_visual,
            lines,
            indexed_lines,
            total_lines,
            visual_lines,
            index_complete,
            index_progress: index.progress,
        })
    }

    pub fn toggle_fold(&mut self, line_number: u64) -> Result<(), CoreError> {
        if self.kind != DocumentKind::Json {
            return Err(CoreError::Unsupported(
                "folding is only available for single JSON documents".to_string(),
            ));
        }
        if self.dirty {
            return Err(CoreError::Unsupported(
                "save or undo changes before folding".to_string(),
            ));
        }

        let fold_end = {
            let folds = self.fold_index.read().unwrap();
            if !folds.complete {
                return Err(CoreError::Indexing);
            }
            folds.fold_end(line_number).ok_or_else(|| {
                CoreError::Unsupported(format!("line {line_number} is not foldable"))
            })?
        };

        if self.collapsed.remove(&line_number).is_some() {
            return Ok(());
        }
        if self.collapsed_containing(line_number).is_some() {
            return Ok(());
        }

        let nested: Vec<u64> = self
            .collapsed
            .range(line_number.saturating_add(1)..=fold_end)
            .map(|(&start, _)| start)
            .collect();
        for start in nested {
            self.collapsed.remove(&start);
        }
        self.collapsed.insert(line_number, fold_end);
        Ok(())
    }

    pub fn reveal_line(&mut self, line_number: u64) -> Result<u64, CoreError> {
        let total = self.original_line_count()?;
        let line_number = line_number.clamp(1, total.max(1));

        if self.kind != DocumentKind::Json || self.dirty {
            return Ok(line_number);
        }

        while let Some((start, _)) = self.collapsed_containing(line_number) {
            self.collapsed.remove(&start);
        }

        self.visual_from_logical(line_number)
            .ok_or_else(|| CoreError::Unsupported(format!("line {line_number} is not visible")))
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
        self.fold_index = Arc::new(RwLock::new(FoldIndex::default()));
        self.index_cancel = Arc::new(AtomicBool::new(false));
        self.collapsed.clear();
        if self.data.len() == 0 {
            self.index.write().unwrap().mark_empty_complete();
            self.fold_index.write().unwrap().mark_complete_empty();
        } else {
            start_index_thread(
                self.kind,
                self.data.clone(),
                self.index.clone(),
                self.fold_index.clone(),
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

    #[allow(clippy::too_many_arguments)]
    fn original_viewport_line(
        &self,
        line_number: u64,
        visual_line: u64,
        byte_start: u64,
        byte_end: u64,
        foldable: bool,
        collapsed: bool,
        fold_end_line: Option<u64>,
    ) -> ViewportLine {
        match self.overlay.get(&line_number) {
            Some(LineOverlay::Deleted) => ViewportLine {
                line_number,
                visual_line,
                text: String::new(),
                byte_start,
                byte_end,
                deleted: true,
                truncated: false,
                foldable: false,
                collapsed: false,
                fold_end_line: None,
                json_valid: None,
                json_error: None,
            },
            Some(LineOverlay::Updated(text)) => build_viewport_line(
                line_number,
                visual_line,
                text.clone(),
                byte_start,
                byte_end,
                false,
                false,
                foldable,
                collapsed,
                fold_end_line,
                self.kind == DocumentKind::Jsonl,
            ),
            None => {
                let raw = strip_line_ending(
                    &self.data.as_slice()[byte_start as usize..byte_end as usize],
                );
                let (text, truncated) = preview_text(raw);
                build_viewport_line(
                    line_number,
                    visual_line,
                    text,
                    byte_start,
                    byte_end,
                    false,
                    truncated,
                    foldable,
                    collapsed,
                    fold_end_line,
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

    #[cfg(test)]
    fn wait_for_folds(&self, timeout: Duration) -> bool {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if self.folds_ready() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        self.folds_ready()
    }
}

impl Drop for JsonlDocument {
    fn drop(&mut self) {
        self.index_cancel.store(true, Ordering::Relaxed);
    }
}

fn start_index_thread(
    kind: DocumentKind,
    data: FileData,
    index: Arc<RwLock<LineIndex>>,
    fold_index: Arc<RwLock<FoldIndex>>,
    cancel: Arc<AtomicBool>,
) {
    let thread_data = data.clone();
    let thread_index = index.clone();
    let thread_fold_index = fold_index.clone();
    let thread_cancel = cancel.clone();
    let spawn_result = std::thread::Builder::new()
        .name("datave-index".to_string())
        .spawn(move || {
            build_index(
                kind,
                &thread_data,
                &thread_index,
                &thread_fold_index,
                &thread_cancel,
            )
        });

    if spawn_result.is_err() {
        build_index(kind, &data, &index, &fold_index, &cancel);
    }
}

fn build_index(
    kind: DocumentKind,
    data: &FileData,
    index: &RwLock<LineIndex>,
    fold_index: &RwLock<FoldIndex>,
    cancel: &AtomicBool,
) {
    let bytes = data.as_slice();
    if bytes.is_empty() {
        index.write().unwrap().mark_empty_complete();
        fold_index.write().unwrap().mark_complete_empty();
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

    {
        let mut guard = index.write().unwrap();
        guard.offsets = local_offsets;
        guard.progress = 1.0;
        guard.complete = true;
    }

    if kind == DocumentKind::Json {
        build_fold_index(bytes, fold_index, cancel);
    } else {
        fold_index.write().unwrap().mark_complete_empty();
    }
}

fn build_fold_index(bytes: &[u8], fold_index: &RwLock<FoldIndex>, cancel: &AtomicBool) {
    let mut ranges = BTreeMap::new();
    let mut stack: Vec<(u64, usize)> = Vec::new();
    let mut line = 1u64;
    let mut in_string = false;
    let mut escaped = false;

    for &byte in bytes {
        if cancel.load(Ordering::Relaxed) {
            return;
        }

        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
        } else {
            match byte {
                b'"' => in_string = true,
                b'{' | b'[' => {
                    if stack.len() < MAX_FOLD_STACK {
                        stack.push((line, stack.len()));
                    }
                }
                b'}' | b']' => {
                    if let Some((start_line, depth)) = stack.pop()
                        && line > start_line
                        && depth < MAX_FOLD_DEPTH
                    {
                        let end = ranges.entry(start_line).or_insert(line);
                        if line > *end {
                            *end = line;
                        }
                    }
                }
                _ => {}
            }
        }

        if byte == b'\n' {
            line = line.saturating_add(1);
        }
    }

    let mut guard = fold_index.write().unwrap();
    guard.ranges = ranges;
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

#[allow(clippy::too_many_arguments)]
fn build_viewport_line(
    line_number: u64,
    visual_line: u64,
    text: String,
    byte_start: u64,
    byte_end: u64,
    deleted: bool,
    truncated: bool,
    foldable: bool,
    collapsed: bool,
    fold_end_line: Option<u64>,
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
        visual_line,
        text,
        byte_start,
        byte_end,
        deleted,
        truncated,
        foldable,
        collapsed,
        fold_end_line,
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
    fn folds_json_containers_in_visual_space() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("fold.json");
        fs::write(
            &path,
            "{\n  \"items\": [\n    {\n      \"id\": 1\n    },\n    {\n      \"id\": 2\n    }\n  ]\n}\n",
        )
        .unwrap();

        let mut document = JsonlDocument::open_json(&path).unwrap();
        assert!(document.wait_for_index(Duration::from_secs(2)));
        assert!(document.wait_for_folds(Duration::from_secs(2)));

        let info = document.info("json".into());
        assert_eq!(info.visual_lines, 10);

        let viewport = document.viewport("json".into(), 1, 20).unwrap();
        assert_eq!(viewport.lines.len(), 10);
        assert!(viewport.lines[1].foldable);
        assert_eq!(viewport.lines[1].fold_end_line, Some(9));

        document.toggle_fold(2).unwrap();
        let info = document.info("json".into());
        assert_eq!(info.visual_lines, 3);

        let viewport = document.viewport("json".into(), 1, 20).unwrap();
        assert_eq!(
            viewport
                .lines
                .iter()
                .map(|line| line.line_number)
                .collect::<Vec<_>>(),
            vec![1, 2, 10]
        );
        assert!(viewport.lines[1].collapsed);
        assert_eq!(viewport.lines[2].visual_line, 3);

        let visual = document.reveal_line(5).unwrap();
        assert_eq!(visual, 5);
        assert_eq!(document.info("json".into()).visual_lines, 10);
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
