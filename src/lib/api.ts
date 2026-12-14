import { invoke } from "@tauri-apps/api/core";
import type {
  EditResult,
  FileInfo,
  ParquetRows,
  SaveResult,
  SearchResult,
  Viewport,
} from "./types";

export const getStartupPaths = () => invoke<string[]>("get_startup_paths");

export const openJsonl = (path: string) =>
  invoke<FileInfo>("open_jsonl", { path });

export const openJson = (path: string) =>
  invoke<FileInfo>("open_json", { path });

export const openText = (path: string) =>
  invoke<FileInfo>("open_text", { path });

export const openParquet = (path: string) =>
  invoke<FileInfo>("open_parquet", { path });

export const getTextContent = (sessionId: string) =>
  invoke<string>("get_text_content", { sessionId });

export const createText = (path: string, content: string) =>
  invoke<FileInfo>("create_text", { path, content });

export const saveText = (
  sessionId: string,
  content: string,
  targetPath?: string,
) =>
  invoke<SaveResult>("save_text", {
    sessionId,
    content,
    targetPath: targetPath ?? null,
  });

export const getSessionInfo = (sessionId: string) =>
  invoke<FileInfo>("get_session_info", { sessionId });

export const requestViewport = (
  sessionId: string,
  startVisual: number,
  count: number,
) =>
  invoke<Viewport>("request_viewport", {
    sessionId,
    startVisual,
    count,
  });

export const requestParquetRows = (
  sessionId: string,
  startRow: number,
  count: number,
  columns?: number[],
) =>
  invoke<ParquetRows>("request_parquet_rows", {
    sessionId,
    startRow,
    count,
    columns: columns ?? null,
  });

export const editParquetCell = (
  sessionId: string,
  rowNumber: number,
  column: number,
  value: string | null,
) =>
  invoke<FileInfo>("edit_parquet_cell", {
    sessionId,
    rowNumber,
    column,
    value,
  });

export const undoParquet = (sessionId: string) =>
  invoke<FileInfo>("undo_parquet", { sessionId });

export const redoParquet = (sessionId: string) =>
  invoke<FileInfo>("redo_parquet", { sessionId });

export const saveParquet = (sessionId: string, targetPath?: string) =>
  invoke<SaveResult>("save_parquet", {
    sessionId,
    targetPath: targetPath ?? null,
  });

export const toggleFold = (sessionId: string, lineNumber: number) =>
  invoke<FileInfo>("toggle_fold", {
    sessionId,
    lineNumber,
  });

export const revealLine = (sessionId: string, lineNumber: number) =>
  invoke<number>("reveal_line", {
    sessionId,
    lineNumber,
  });

export const editLine = (
  sessionId: string,
  lineNumber: number,
  text: string,
) =>
  invoke<EditResult>("edit_line", {
    sessionId,
    lineNumber,
    text,
  });

export const deleteLine = (sessionId: string, lineNumber: number) =>
  invoke<EditResult>("delete_line", {
    sessionId,
    lineNumber,
  });

export const appendLines = (sessionId: string, lines: string[]) =>
  invoke<number>("append_lines", {
    sessionId,
    lines,
  });

export const undo = (sessionId: string) =>
  invoke<number>("undo", { sessionId });

export const redo = (sessionId: string) =>
  invoke<number>("redo", { sessionId });

export const saveSession = (sessionId: string, targetPath?: string) =>
  invoke<SaveResult>("save_session", {
    sessionId,
    targetPath: targetPath ?? null,
  });

export const searchJsonl = (
  sessionId: string,
  query: string,
  limit = 500,
) =>
  invoke<SearchResult>("search_jsonl", {
    sessionId,
    query,
    limit,
  });

export const closeSession = (sessionId: string) =>
  invoke<void>("close_session", { sessionId });
