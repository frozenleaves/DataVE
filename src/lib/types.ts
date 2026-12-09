export interface FileInfo {
  session_id: string;
  path: string;
  format: "jsonl" | "json" | "parquet" | "text";
  file_size: number;
  version: number;
  indexed_lines: number;
  total_lines: number | null;
  visual_lines: number;
  folds_ready: boolean;
  index_complete: boolean;
  index_progress: number;
  dirty: boolean;
  undo_depth: number;
  redo_depth: number;
  cache_bytes: number;
  columns: ParquetColumn[] | null;
  row_groups: ParquetRowGroup[] | null;
}

export interface ParquetColumn {
  name: string;
  data_type: string;
  nullable: boolean;
}

export interface ParquetRowGroup {
  index: number;
  rows: number;
  compressed_size: number;
  total_byte_size: number;
}

export interface ParquetRows {
  session_id: string;
  start_row: number;
  total_rows: number;
  cache_bytes: number;
  rows: (string | null)[][];
}

export interface ViewportLine {
  line_number: number;
  visual_line: number;
  text: string;
  byte_start: number;
  byte_end: number;
  deleted: boolean;
  truncated: boolean;
  foldable: boolean;
  collapsed: boolean;
  fold_end_line: number | null;
  json_valid: boolean | null;
  json_error: string | null;
}

export interface Viewport {
  session_id: string;
  version: number;
  start_visual: number;
  lines: ViewportLine[];
  indexed_lines: number;
  total_lines: number | null;
  visual_lines: number;
  index_complete: boolean;
  index_progress: number;
}

export interface EditResult {
  session_id: string;
  version: number;
  line_number: number;
  line: ViewportLine;
}

export interface SaveResult {
  session_id: string;
  path: string;
  file_size: number;
  version: number;
}

export interface SearchHit {
  line_number: number;
  byte_start: number;
  preview: string;
}

export interface SearchResult {
  hits: SearchHit[];
  total_hits: number;
  limit_reached: boolean;
}
