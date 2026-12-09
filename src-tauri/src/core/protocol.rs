use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct FileInfo {
    pub session_id: String,
    pub path: String,
    pub format: String,
    pub file_size: u64,
    pub version: u64,
    pub indexed_lines: u64,
    pub total_lines: Option<u64>,
    pub visual_lines: u64,
    pub folds_ready: bool,
    pub index_complete: bool,
    pub index_progress: f32,
    pub dirty: bool,
    pub undo_depth: u64,
    pub redo_depth: u64,
    pub cache_bytes: u64,
    pub columns: Option<Vec<ParquetColumn>>,
    pub row_groups: Option<Vec<ParquetRowGroup>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ViewportLine {
    pub line_number: u64,
    pub visual_line: u64,
    pub text: String,
    pub byte_start: u64,
    pub byte_end: u64,
    pub deleted: bool,
    pub truncated: bool,
    pub foldable: bool,
    pub collapsed: bool,
    pub fold_end_line: Option<u64>,
    pub json_valid: Option<bool>,
    pub json_error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Viewport {
    pub session_id: String,
    pub version: u64,
    pub start_visual: u64,
    pub lines: Vec<ViewportLine>,
    pub indexed_lines: u64,
    pub total_lines: Option<u64>,
    pub visual_lines: u64,
    pub index_complete: bool,
    pub index_progress: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct EditResult {
    pub session_id: String,
    pub version: u64,
    pub line_number: u64,
    pub line: ViewportLine,
}

#[derive(Debug, Clone, Serialize)]
pub struct SaveResult {
    pub session_id: String,
    pub path: String,
    pub file_size: u64,
    pub version: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ParquetColumn {
    pub name: String,
    pub data_type: String,
    pub nullable: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ParquetRowGroup {
    pub index: usize,
    pub rows: u64,
    pub compressed_size: u64,
    pub total_byte_size: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ParquetRows {
    pub session_id: String,
    pub start_row: u64,
    pub total_rows: u64,
    pub cache_bytes: u64,
    pub rows: Vec<Vec<Option<String>>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchHit {
    pub line_number: u64,
    pub byte_start: u64,
    pub preview: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchResult {
    pub hits: Vec<SearchHit>,
    pub total_hits: u64,
    pub limit_reached: bool,
}
