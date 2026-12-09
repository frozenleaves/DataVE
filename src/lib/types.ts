export interface FileInfo {
  session_id: string;
  path: string;
  format: "jsonl" | "json" | "parquet";
  file_size: number;
  version: number;
  indexed_lines: number;
  total_lines: number | null;
  index_complete: boolean;
  index_progress: number;
  dirty: boolean;
  undo_depth: number;
  redo_depth: number;
}

export interface ViewportLine {
  line_number: number;
  text: string;
  byte_start: number;
  byte_end: number;
  deleted: boolean;
  truncated: boolean;
  json_valid: boolean | null;
  json_error: string | null;
}

export interface Viewport {
  session_id: string;
  version: number;
  start_line: number;
  lines: ViewportLine[];
  indexed_lines: number;
  total_lines: number | null;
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
