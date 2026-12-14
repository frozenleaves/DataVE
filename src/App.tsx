import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { documentDir, join } from "@tauri-apps/api/path";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open, save } from "@tauri-apps/plugin-dialog";
import { CellEditor } from "./components/CellEditor";
import { CellInspector } from "./components/CellInspector";
import { FindBar } from "./components/FindBar";
import { JsonlViewer } from "./components/JsonlViewer";
import { MarkdownPreview } from "./components/MarkdownPreview";
import {
  MarkdownViewToggle,
  type MarkdownViewMode,
} from "./components/MarkdownViewToggle";
import { MenuBar, type MenuDefinition } from "./components/MenuBar";
import {
  ParquetViewer,
  type ParquetCellEdit,
} from "./components/ParquetViewer";
import { RecordEditor } from "./components/RecordEditor";
import { ResizableBottomPanel } from "./components/ResizableBottomPanel";
import { Sidebar } from "./components/Sidebar";
import { TextEditor } from "./components/TextEditor";
import {
  appendLines,
  closeSession,
  createText,
  deleteLine,
  editLine,
  editParquetCell,
  getSessionInfo,
  getStartupPaths,
  getTextContent,
  openJson,
  openJsonl,
  openParquet,
  openText,
  redo,
  redoParquet,
  requestParquetRows,
  requestViewport,
  revealLine,
  saveParquet,
  saveSession,
  saveText,
  searchJsonl,
  toggleFold,
  undo,
  undoParquet,
} from "./lib/api";
import { filePathName, formatBytes, lineCountLabel } from "./lib/format";
import { languageForPath } from "./lib/highlight";
import type {
  FileInfo,
  ParquetRows,
  SearchHit,
  SearchResult,
  Viewport,
  ViewportLine,
} from "./lib/types";
import "./App.css";

function samePath(left: string, right: string): boolean {
  return left.replace(/\\/g, "/") === right.replace(/\\/g, "/");
}

function isJsonDocument(path: string): boolean {
  return path.toLowerCase().endsWith(".json");
}

function isJsonlDocument(path: string): boolean {
  const lower = path.toLowerCase();
  return lower.endsWith(".jsonl") || lower.endsWith(".ndjson");
}

function isParquetDocument(path: string): boolean {
  return path.toLowerCase().endsWith(".parquet");
}

function directoryOf(path: string): string {
  const index = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return index >= 0 ? path.slice(0, index) : "";
}

function joinDefaultPath(directory: string, fileName: string): string {
  if (!directory) return fileName;
  const separator = directory.includes("\\") ? "\\" : "/";
  return directory.endsWith("/") || directory.endsWith("\\")
    ? `${directory}${fileName}`
    : `${directory}${separator}${fileName}`;
}

function isMarkdownDocument(path: string): boolean {
  const lower = path.toLowerCase();
  return (
    lower.endsWith(".md") ||
    lower.endsWith(".markdown") ||
    lower.endsWith(".mdx")
  );
}

export default function App() {
  const [files, setFiles] = useState<FileInfo[]>([]);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [viewport, setViewport] = useState<Viewport | null>(null);
  const [textContent, setTextContent] = useState<string | null>(null);
  const [markdownView, setMarkdownView] =
    useState<MarkdownViewMode>("source");
  const [parquetRows, setParquetRows] = useState<ParquetRows | null>(null);
  const [parquetColumns, setParquetColumns] = useState<number[]>([]);
  const [loading, setLoading] = useState(false);
  const [opening, setOpening] = useState(false);
  const [dragActive, setDragActive] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [status, setStatus] = useState("就绪");
  const [selectedLine, setSelectedLine] = useState<ViewportLine | null>(null);
  const [editingLine, setEditingLine] = useState<ViewportLine | null>(null);
  const [editingCell, setEditingCell] = useState<ParquetCellEdit | null>(null);
  const [inspectingCell, setInspectingCell] = useState<ParquetCellEdit | null>(
    null,
  );
  const [cellText, setCellText] = useState("");
  const [cellError, setCellError] = useState<string | null>(null);
  const [editorMode, setEditorMode] = useState<"edit" | "append" | null>(null);
  const [editText, setEditText] = useState("");
  const [editorError, setEditorError] = useState<string | null>(null);
  const [scrollToVisual, setScrollToVisual] = useState<number | null>(null);
  const [findOpen, setFindOpen] = useState(false);
  const [findQuery, setFindQuery] = useState("");
  const [lastFindQuery, setLastFindQuery] = useState("");
  const [findResults, setFindResults] = useState<SearchResult | null>(null);
  const [findIndex, setFindIndex] = useState(0);
  const [finding, setFinding] = useState(false);

  const filesRef = useRef<FileInfo[]>([]);
  const activeIdRef = useRef<string | null>(null);
  const lastLineRef = useRef<Record<string, number>>({});
  const parquetColumnsRef = useRef<number[]>([]);
  const viewportRef = useRef<Viewport | null>(null);
  const viewportRequestRef = useRef(0);
  const textRequestRef = useRef(0);
  const lastDirectoryRef = useRef("");
  const draftContentsRef = useRef<Record<string, string>>({});
  const newFileCounterRef = useRef(0);
  const openPathsRef = useRef<(paths: string[]) => void>(() => undefined);

  const activeInfo =
    files.find((file) => file.session_id === activeId) ?? null;
  const isMarkdown =
    activeInfo?.format === "text" && isMarkdownDocument(activeInfo.path);
  const textEditor =
    activeInfo?.format === "text" ? (
      <TextEditor
        key={activeInfo.session_id}
        content={textContent}
        language={languageForPath(activeInfo.path)}
        loading={loading}
        onChange={handleTextChange}
      />
    ) : null;
  const markdownPreview = (
    <MarkdownPreview content={textContent} loading={loading} />
  );

  const updateFile = useCallback((info: FileInfo) => {
    setFiles((current) =>
      current.map((file) =>
        file.session_id === info.session_id ? info : file,
      ),
    );
  }, []);

  const loadViewport = useCallback(
    async (startVisual: number, count: number, targetSession?: string) => {
      const session = targetSession ?? activeIdRef.current;
      if (!session) return;

      lastLineRef.current[session] = startVisual;
      const requestId = ++viewportRequestRef.current;
      setLoading(true);
      try {
        const file = filesRef.current.find(
          (item) => item.session_id === session,
        );
        if (file?.format === "parquet") {
          const nextRows = await requestParquetRows(
            session,
            startVisual,
            count,
            parquetColumnsRef.current,
          );
          if (
            requestId === viewportRequestRef.current &&
            activeIdRef.current === session
          ) {
            if (file) {
              updateFile({ ...file, cache_bytes: nextRows.cache_bytes });
            }
            setParquetRows(nextRows);
          }
        } else {
          const nextViewport = await requestViewport(
            session,
            startVisual,
            count,
          );
          if (
            requestId === viewportRequestRef.current &&
            activeIdRef.current === session
          ) {
            viewportRef.current = nextViewport;
            setViewport(nextViewport);
          }
        }
      } catch (reason) {
        if (requestId === viewportRequestRef.current) {
          setError(String(reason));
        }
      } finally {
        if (requestId === viewportRequestRef.current) {
          setLoading(false);
        }
      }
    },
    [],
  );

  const loadTextContent = useCallback(async (session: string) => {
    const requestId = ++textRequestRef.current;
    setLoading(true);
    try {
      const content = await getTextContent(session);
      if (
        requestId === textRequestRef.current &&
        activeIdRef.current === session
      ) {
        setTextContent(content);
      }
    } catch (reason) {
      if (requestId === textRequestRef.current) {
        setError(String(reason));
      }
    } finally {
      if (requestId === textRequestRef.current) {
        setLoading(false);
      }
    }
  }, []);

  const handleRangeChange = useCallback(
    (startVisual: number, count: number) => {
      void loadViewport(startVisual, count);
    },
    [loadViewport],
  );

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;

    void getStartupPaths()
      .then((paths) => {
        if (!cancelled && paths.length > 0) {
          openPathsRef.current(paths);
        }
      })
      .catch(() => undefined);

    void listen<string[]>("datave-open-paths", (event) => {
      if (event.payload.length > 0) {
        openPathsRef.current(event.payload);
      }
    })
      .then((stop) => {
        if (cancelled) {
          stop();
        } else {
          unlisten = stop;
        }
      })
      .catch(() => undefined);

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    activeIdRef.current = activeId;
  }, [activeId]);

  useEffect(() => {
    filesRef.current = files;
  }, [files]);

  useEffect(() => {
    const title = activeInfo
      ? `${activeInfo.dirty ? "● " : ""}${
          activeInfo.path ? filePathName(activeInfo.path) : "未命名"
        } - DataVE`
      : "DataVE";
    void getCurrentWindow().setTitle(title).catch(() => undefined);
  }, [activeInfo?.dirty, activeInfo?.path]);

  useEffect(() => {
    return () => {
      for (const file of filesRef.current) {
        void closeSession(file.session_id).catch(() => undefined);
      }
    };
  }, []);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;

    void getCurrentWindow()
      .onDragDropEvent((event) => {
        const payload = event.payload;
        if (payload.type === "enter") {
          setDragActive(true);
        } else if (payload.type === "leave") {
          setDragActive(false);
        } else if (payload.type === "drop") {
          setDragActive(false);
          if (payload.paths.length > 0) {
            openPathsRef.current(payload.paths);
          }
        }
      })
      .then((stop) => {
        if (disposed) {
          stop();
        } else {
          unlisten = stop;
        }
      })
      .catch(() => undefined);

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    const info = activeInfo;
    if (!info || info.index_complete) return;

    let cancelled = false;
    const timer = window.setInterval(() => {
      void getSessionInfo(info.session_id)
        .then((latest) => {
          if (cancelled) return;
          updateFile(latest);
          const currentViewport = viewportRef.current;
          if (
            !currentViewport ||
            currentViewport.lines.length === 0 ||
            latest.index_complete
          ) {
            void loadViewport(
              lastLineRef.current[latest.session_id] ?? 1,
              120,
              latest.session_id,
            );
          }
        })
        .catch(() => undefined);
    }, 500);

    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [
    activeInfo?.index_complete,
    activeInfo?.session_id,
    loadViewport,
    updateFile,
  ]);

  function activateSession(sessionId: string) {
    const file = filesRef.current.find(
      (item) => item.session_id === sessionId,
    );
    const columns =
      file?.format === "parquet"
        ? (file.columns?.map((_, index) => index) ?? [])
        : [];
    parquetColumnsRef.current = columns;
    setParquetColumns(columns);

    activeIdRef.current = sessionId;
    setActiveId(sessionId);
    viewportRef.current = null;
    textRequestRef.current += 1;
    setViewport(null);
    setTextContent(null);
    setParquetRows(null);
    setSelectedLine(null);
    setEditingLine(null);
    setEditingCell(null);
    setInspectingCell(null);
    setEditorMode(null);
    setMarkdownView("source");
    setFindOpen(false);
    setFindResults(null);
    setLastFindQuery("");
    setFindIndex(0);

    if (file?.format === "text") {
      setScrollToVisual(null);
      if (file.path === "") {
        setTextContent(draftContentsRef.current[sessionId] ?? "");
        setLoading(false);
      } else {
        void loadTextContent(sessionId);
      }
    } else {
      setScrollToVisual(lastLineRef.current[sessionId] ?? 1);
      void loadViewport(lastLineRef.current[sessionId] ?? 1, 120, sessionId);
    }
  }

  async function openPaths(paths: string[]) {
    if (paths.length === 0) return;

    setOpening(true);
    setError(null);
    try {
      let last: FileInfo | null = null;

      for (const path of paths) {
        const existing = filesRef.current.find((file) =>
          samePath(file.path, path),
        );
        if (existing) {
          last = existing;
          lastDirectoryRef.current = directoryOf(existing.path);
          continue;
        }

        const info = isParquetDocument(path)
          ? await openParquet(path)
          : isJsonDocument(path)
            ? await openJson(path)
            : isJsonlDocument(path)
              ? await openJsonl(path)
              : await openText(path);
        filesRef.current = [...filesRef.current, info];
        setFiles((current) => [...current, info]);
        lastDirectoryRef.current = directoryOf(path);
        last = info;
      }

      if (last) {
        activateSession(last.session_id);
        setStatus(`已打开 ${paths.length} 个文件`);
      }
    } catch (reason) {
      setError(String(reason));
    } finally {
      setOpening(false);
    }
  }

  openPathsRef.current = (paths) => {
    void openPaths(paths);
  };

  function handleNewFile() {
    newFileCounterRef.current += 1;
    const sessionId = `new-${Date.now()}-${newFileCounterRef.current}`;
    const info: FileInfo = {
      session_id: sessionId,
      path: "",
      format: "text",
      file_size: 0,
      version: 1,
      indexed_lines: 1,
      total_lines: 1,
      visual_lines: 1,
      folds_ready: true,
      index_complete: true,
      index_progress: 1,
      dirty: true,
      undo_depth: 0,
      redo_depth: 0,
      cache_bytes: 0,
      columns: null,
      row_groups: null,
    };
    draftContentsRef.current[sessionId] = "";
    filesRef.current = [...filesRef.current, info];
    setFiles((current) => [...current, info]);
    activateSession(sessionId);
    setError(null);
    setStatus("已新建文件，保存时选择路径");
  }

  async function saveNewFile() {
    const info = activeInfo;
    if (!info || info.path !== "" || info.format !== "text") return;
    if (textContent === null) return;

    let defaultPath = joinDefaultPath(
      lastDirectoryRef.current,
      "untitled.txt",
    );
    if (!lastDirectoryRef.current) {
      try {
        defaultPath = await join(await documentDir(), "untitled.txt");
      } catch {
        // Keep the relative fallback if the platform document directory is unavailable.
      }
    }
    let target: string | null = null;
    try {
      target = await save({
        defaultPath,
        filters: [
        {
          name: "文本 / 源代码",
          extensions: [
            "txt",
            "py",
            "c",
            "h",
            "cpp",
            "hpp",
            "cc",
            "rs",
            "js",
            "jsx",
            "ts",
            "tsx",
            "md",
            "markdown",
            "toml",
            "yaml",
            "yml",
            "ini",
            "cfg",
            "sh",
            "ps1",
            "html",
            "css",
            "sql",
            "java",
            "go",
            "cs",
          ],
        },
        { name: "JSON 文件", extensions: ["json"] },
        { name: "JSONL 文件", extensions: ["jsonl", "ndjson"] },
        { name: "所有文件", extensions: ["*"] },
      ],
      });
    } catch (reason) {
      setError(String(reason));
      return;
    }
    if (!target || Array.isArray(target)) return;

    setBusy(true);
    setError(null);
    try {
      const created = await createText(target, textContent);
      const oldSessionId = info.session_id;
      filesRef.current = filesRef.current.map((file) =>
        file.session_id === oldSessionId ? created : file,
      );
      setFiles(filesRef.current);
      delete draftContentsRef.current[oldSessionId];
      lastDirectoryRef.current = directoryOf(created.path);
      activeIdRef.current = created.session_id;
      setActiveId(created.session_id);
      setTextContent(textContent);
      setStatus(`已保存 ${filePathName(created.path)}`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  }

  async function handleOpen() {
    try {
      const selected = await open({
        multiple: true,
        filters: [
          {
            name: "支持的文件",
            extensions: [
              "json",
              "jsonl",
              "ndjson",
              "parquet",
              "txt",
              "py",
              "c",
              "h",
              "cpp",
              "hpp",
              "cc",
              "rs",
              "js",
              "jsx",
              "ts",
              "tsx",
              "md",
              "toml",
              "yaml",
              "yml",
              "ini",
              "cfg",
              "sh",
              "ps1",
              "html",
              "css",
              "sql",
              "java",
              "go",
              "cs",
            ],
          },
          { name: "JSON 文件", extensions: ["json"] },
          { name: "JSONL 文件", extensions: ["jsonl", "ndjson"] },
          { name: "Parquet 文件", extensions: ["parquet"] },
          {
            name: "文本 / 源代码",
            extensions: [
              "txt",
              "py",
              "c",
              "h",
              "cpp",
              "hpp",
              "cc",
              "rs",
              "js",
              "jsx",
              "ts",
              "tsx",
              "md",
              "toml",
              "yaml",
              "yml",
              "ini",
              "cfg",
              "sh",
              "ps1",
              "html",
              "css",
              "sql",
              "java",
              "go",
              "cs",
            ],
          },
          { name: "所有文件", extensions: ["*"] },
        ],
      });
      if (!selected) return;

      const paths = Array.isArray(selected) ? selected : [selected];
      if (paths.length === 0) return;

      await openPaths(paths);
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function closeFile(sessionId: string) {
    const file = filesRef.current.find((item) => item.session_id === sessionId);
    if (!file) return;
    if (
      file.dirty &&
      !window.confirm(
        `“${file.path ? filePathName(file.path) : "未命名"}”有未保存的修改，仍要关闭吗？`,
      )
    ) {
      return;
    }

    try {
      await closeSession(sessionId);
    } catch {
      // The session may already be gone; removing it from the UI is still safe.
    }

    const index = filesRef.current.findIndex(
      (item) => item.session_id === sessionId,
    );
    const remaining = filesRef.current.filter(
      (item) => item.session_id !== sessionId,
    );
    filesRef.current = remaining;
    setFiles(remaining);
    delete lastLineRef.current[sessionId];
    delete draftContentsRef.current[sessionId];

    if (activeIdRef.current === sessionId) {
      const next = remaining[Math.min(index, remaining.length - 1)] ?? null;
      if (next) {
        activateSession(next.session_id);
      } else {
        activeIdRef.current = null;
        setActiveId(null);
        viewportRef.current = null;
        setViewport(null);
        setParquetRows(null);
        parquetColumnsRef.current = [];
        setParquetColumns([]);
        setSelectedLine(null);
        setEditingLine(null);
        setEditingCell(null);
        setInspectingCell(null);
        setEditorMode(null);
        setFindOpen(false);
        setFindResults(null);
        setScrollToVisual(null);
      }
    }
    setStatus("已关闭文件");
  }

  function openEditLine(line: ViewportLine) {
    if (activeInfo?.format === "parquet" || activeInfo?.format === "text") return;
    setSelectedLine(line);
    setEditingLine(line);
    setEditorMode("edit");
    setEditText(line.text);
    setEditorError(null);
  }

  function openAppend() {
    if (!activeInfo || !activeInfo.index_complete) return;
    if (activeInfo.format === "parquet") return;
    if (activeInfo.format === "text") {
      setError("文本/源代码文件请直接在编辑区输入。");
      return;
    }
    if (activeInfo.format === "json") {
      setError("单文档 JSON 不支持追加记录，请直接编辑现有行。");
      return;
    }
    setEditingLine(null);
    setEditorMode("append");
    setEditText("");
    setEditorError(null);
  }

  function handleTextChange(value: string) {
    setTextContent(value);
    const file = filesRef.current.find(
      (item) => item.session_id === activeIdRef.current,
    );
    if (file) {
      if (file.path === "") {
        draftContentsRef.current[file.session_id] = value;
      }
      if (!file.dirty) {
        updateFile({ ...file, dirty: true });
      }
    }
  }

  function openCellInspector(cell: ParquetCellEdit) {
    setInspectingCell(cell);
  }

  function openCellEditor(cell: ParquetCellEdit) {
    setInspectingCell(null);
    setEditingCell(cell);
    setCellText(cell.value ?? "");
    setCellError(null);
  }

  async function copyCellContent(value: string | null) {
    const text = value ?? "";
    try {
      if (!navigator.clipboard?.writeText) {
        throw new Error("clipboard api unavailable");
      }
      await navigator.clipboard.writeText(text);
      setStatus("已复制单元格内容");
    } catch {
      try {
        const textarea = document.createElement("textarea");
        textarea.value = text;
        textarea.style.position = "fixed";
        textarea.style.opacity = "0";
        document.body.appendChild(textarea);
        textarea.select();
        document.execCommand("copy");
        document.body.removeChild(textarea);
        setStatus("已复制单元格内容");
      } catch {
        setError("复制失败，请打开编辑器手动复制。");
      }
    }
  }

  async function saveCell() {
    const info = activeInfo;
    if (!info || !editingCell || info.format !== "parquet") return;
    setBusy(true);
    setCellError(null);
    try {
      const latest = await editParquetCell(
        info.session_id,
        editingCell.rowNumber,
        editingCell.columnIndex,
        cellText === "" ? null : cellText,
      );
      updateFile(latest);
      await loadViewport(parquetRows?.start_row ?? 1, 120, info.session_id);
      setStatus(
        `已更新第 ${editingCell.rowNumber} 行 · ${editingCell.columnName}`,
      );
      setEditingCell(null);
      setCellText("");
    } catch (reason) {
      setCellError(String(reason));
    } finally {
      setBusy(false);
    }
  }

  async function saveEditor() {
    const info = activeInfo;
    if (!info || !editorMode || info.format === "parquet" || info.format === "text") return;
    if (!editText.trim()) {
      setEditorError("记录不能为空。");
      return;
    }
    if (editText.includes("\n") || editText.includes("\r")) {
      setEditorError("内容必须保持单行。");
      return;
    }

    setBusy(true);
    setEditorError(null);
    try {
      if (editorMode === "append") {
        await appendLines(info.session_id, [editText]);
        const latest = await getSessionInfo(info.session_id);
        updateFile(latest);
        const lineNumber = latest.total_lines ?? latest.indexed_lines;
        await loadViewport(Math.max(1, lineNumber - 20), 120, info.session_id);
        setScrollToVisual(lineNumber);
        setStatus("已追加记录");
      } else if (editingLine) {
        const result = await editLine(
          info.session_id,
          editingLine.line_number,
          editText,
        );
        setViewport((current) =>
          current
            ? {
                ...current,
                version: result.version,
                lines: current.lines.map((line) =>
                  line.line_number === result.line.line_number
                    ? result.line
                    : line,
                ),
              }
            : current,
        );
        setFiles((current) =>
          current.map((file) =>
            file.session_id === info.session_id
              ? {
                  ...file,
                  version: result.version,
                  dirty: true,
                  undo_depth: file.undo_depth + 1,
                  redo_depth: 0,
                }
              : file,
          ),
        );
        setSelectedLine(result.line);
        setStatus(`已更新第 ${result.line_number} 行`);
      }

      setEditorMode(null);
      setEditingLine(null);
      setEditText("");
    } catch (reason) {
      setEditorError(String(reason));
    } finally {
      setBusy(false);
    }
  }

  async function deleteEditingLine() {
    const info = activeInfo;
    if (!info || !editingLine || info.format === "parquet" || info.format === "text") return;
    if (!window.confirm(`确定删除第 ${editingLine.line_number} 行吗？`)) {
      return;
    }

    setBusy(true);
    setEditorError(null);
    try {
      const result = await deleteLine(
        info.session_id,
        editingLine.line_number,
      );
      setViewport((current) =>
        current
          ? {
              ...current,
              version: result.version,
              lines: current.lines.map((line) =>
                line.line_number === result.line.line_number
                  ? result.line
                  : line,
              ),
            }
          : current,
      );
      setFiles((current) =>
        current.map((file) =>
          file.session_id === info.session_id
            ? {
                ...file,
                version: result.version,
                dirty: true,
                undo_depth: file.undo_depth + 1,
                redo_depth: 0,
              }
            : file,
        ),
      );
      setSelectedLine(result.line);
      setEditorMode(null);
      setEditingLine(null);
      setEditText("");
      setStatus(`已删除第 ${result.line_number} 行`);
    } catch (reason) {
      setEditorError(String(reason));
    } finally {
      setBusy(false);
    }
  }

  async function handleSave(targetPath?: string) {
    const info = filesRef.current.find(
      (file) => file.session_id === activeIdRef.current,
    );
    if (!info || !info.index_complete) return;
    const isParquet = info.format === "parquet";
    const isText = info.format === "text";

    if (isText && info.path === "") {
      await saveNewFile();
      return;
    }

    setBusy(true);
    setError(null);
    try {
      if (isText) {
        if (textContent === null) return;
        const result = await saveText(
          info.session_id,
          textContent,
          targetPath,
        );
        const latest = await getSessionInfo(info.session_id);
        updateFile(latest);
        lastDirectoryRef.current = directoryOf(result.path);
        setStatus(`已保存 ${filePathName(result.path)}`);
        return;
      }

      const result = isParquet
        ? await saveParquet(info.session_id, targetPath)
        : await saveSession(info.session_id, targetPath);
      const latest = await getSessionInfo(info.session_id);
      updateFile(latest);
      const start = isParquet
        ? (parquetRows?.start_row ?? 1)
        : (viewport?.start_visual ?? 1);
      await loadViewport(start, 120, info.session_id);
      lastDirectoryRef.current = directoryOf(result.path);
      setStatus(`已保存 ${filePathName(result.path)}`);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  }

  async function handleSaveAs() {
    const info = activeInfo;
    if (!info) return;
    if (info.format === "text" && info.path === "") {
      await saveNewFile();
      return;
    }
    try {
      const target = await save({
        defaultPath: info.path,
        filters: [
          {
            name: "支持的文件",
            extensions: [
              "json",
              "jsonl",
              "ndjson",
              "parquet",
              "txt",
              "py",
              "c",
              "h",
              "cpp",
              "hpp",
              "cc",
              "rs",
              "js",
              "jsx",
              "ts",
              "tsx",
              "md",
              "toml",
              "yaml",
              "yml",
              "ini",
              "cfg",
              "sh",
              "ps1",
              "html",
              "css",
              "sql",
              "java",
              "go",
              "cs",
            ],
          },
          { name: "JSON 文件", extensions: ["json"] },
          { name: "JSONL 文件", extensions: ["jsonl", "ndjson"] },
          { name: "Parquet 文件", extensions: ["parquet"] },
          {
            name: "文本 / 源代码",
            extensions: [
              "txt",
              "py",
              "c",
              "h",
              "cpp",
              "hpp",
              "cc",
              "rs",
              "js",
              "jsx",
              "ts",
              "tsx",
              "md",
              "toml",
              "yaml",
              "yml",
              "ini",
              "cfg",
              "sh",
              "ps1",
              "html",
              "css",
              "sql",
              "java",
              "go",
              "cs",
            ],
          },
          { name: "所有文件", extensions: ["*"] },
        ],
      });
      if (target && !Array.isArray(target)) {
        await handleSave(target);
      }
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function refreshAfterHistory() {
    const info = activeInfo;
    if (!info) return;
    const latest = await getSessionInfo(info.session_id);
    updateFile(latest);
    await loadViewport(viewport?.start_visual ?? 1, 120, info.session_id);
  }

  async function handleUndo() {
    const info = activeInfo;
    if (!info || !info.index_complete || info.format === "text") return;
    setBusy(true);
    setError(null);
    try {
      if (info.format === "parquet") {
        const latest = await undoParquet(info.session_id);
        updateFile(latest);
        await loadViewport(parquetRows?.start_row ?? 1, 120, info.session_id);
      } else {
        await undo(info.session_id);
        await refreshAfterHistory();
      }
      setStatus("已撤销");
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  }

  async function handleRedo() {
    const info = activeInfo;
    if (!info || !info.index_complete || info.format === "text") return;
    setBusy(true);
    setError(null);
    try {
      if (info.format === "parquet") {
        const latest = await redoParquet(info.session_id);
        updateFile(latest);
        await loadViewport(parquetRows?.start_row ?? 1, 120, info.session_id);
      } else {
        await redo(info.session_id);
        await refreshAfterHistory();
      }
      setStatus("已重做");
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  }

  async function handleToggleFold(line: ViewportLine) {
    const info = activeInfo;
    if (!info || info.format === "parquet" || info.format === "text") return;
    setBusy(true);
    setError(null);
    try {
      const latest = await toggleFold(info.session_id, line.line_number);
      updateFile(latest);
      setSelectedLine(null);
      const start = Math.max(
        1,
        Math.min(viewport?.start_visual ?? 1, latest.visual_lines),
      );
      await loadViewport(start, 120, info.session_id);
      setStatus(
        line.collapsed
          ? `已展开第 ${line.line_number} 行`
          : `已折叠第 ${line.line_number} 行`,
      );
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  }

  function handleParquetColumns(next: number[]) {
    if (next.length === 0) return;
    parquetColumnsRef.current = next;
    setParquetColumns(next);
    void loadViewport(
      parquetRows?.start_row ?? 1,
      120,
      activeIdRef.current ?? undefined,
    );
  }

  async function jumpToHit(hit: SearchHit) {
    const info = activeInfo;
    if (!info || info.format === "parquet") return;
    try {
      const visualLine = await revealLine(info.session_id, hit.line_number);
      const latest = await getSessionInfo(info.session_id);
      updateFile(latest);
      setSelectedLine(null);
      setScrollToVisual(visualLine);
      await loadViewport(Math.max(1, visualLine - 20), 120, info.session_id);
    } catch (reason) {
      setError(String(reason));
    }
  }

  async function runSearch(query: string) {
    const info = activeInfo;
    if (
      !info ||
      !info.index_complete ||
      info.format === "parquet" ||
      info.format === "text"
    )
      return;
    if (!query) {
      setFindResults(null);
      setFindIndex(0);
      setLastFindQuery("");
      return;
    }

    setFinding(true);
    setError(null);
    try {
      const result = await searchJsonl(info.session_id, query, 500);
      setFindResults(result);
      setLastFindQuery(query);
      setFindIndex(0);
      if (result.hits[0]) {
        void jumpToHit(result.hits[0]);
      }
      setStatus(
        result.total_hits > 0
          ? `找到 ${result.total_hits.toLocaleString()} 处`
          : "未找到匹配内容",
      );
    } catch (reason) {
      setError(String(reason));
    } finally {
      setFinding(false);
    }
  }

  function findNext() {
    if (activeInfo?.format === "parquet" || activeInfo?.format === "text") return;
    setFindOpen(true);
    if (!findQuery) return;
    if (!findResults || lastFindQuery !== findQuery) {
      void runSearch(findQuery);
      return;
    }
    if (findResults.hits.length === 0) return;
    const nextIndex = (findIndex + 1) % findResults.hits.length;
    setFindIndex(nextIndex);
    void jumpToHit(findResults.hits[nextIndex]);
  }

  function findPrev() {
    if (activeInfo?.format === "parquet" || activeInfo?.format === "text") return;
    setFindOpen(true);
    if (!findQuery) return;
    if (!findResults || lastFindQuery !== findQuery) {
      void runSearch(findQuery);
      return;
    }
    if (findResults.hits.length === 0) return;
    const prevIndex =
      (findIndex - 1 + findResults.hits.length) % findResults.hits.length;
    setFindIndex(prevIndex);
    void jumpToHit(findResults.hits[prevIndex]);
  }

  function submitFind() {
    if (!findResults || lastFindQuery !== findQuery) {
      void runSearch(findQuery);
    } else {
      findNext();
    }
  }

  function closeFind() {
    setFindOpen(false);
    setFindResults(null);
    setFindIndex(0);
  }

  useEffect(() => {
    function handleKeyDown(event: KeyboardEvent) {
      const modifier = event.ctrlKey || event.metaKey;
      const target = event.target;
      const isTyping =
        target instanceof HTMLInputElement ||
        target instanceof HTMLTextAreaElement;

      if (modifier && event.key.toLowerCase() === "n") {
        event.preventDefault();
        handleNewFile();
      } else if (modifier && event.key.toLowerCase() === "o") {
        event.preventDefault();
        void handleOpen();
      } else if (modifier && event.key.toLowerCase() === "s") {
        event.preventDefault();
        if (event.shiftKey) {
          void handleSaveAs();
        } else {
          void handleSave();
        }
      } else if (modifier && event.key.toLowerCase() === "f") {
        if (activeInfo?.format === "text") return;
        event.preventDefault();
        if (
          activeInfo?.index_complete &&
          activeInfo.format !== "parquet"
        ) {
          setFindOpen(true);
        }
      } else if (
        modifier &&
        !isTyping &&
        event.key.toLowerCase() === "z"
      ) {
        event.preventDefault();
        if (event.shiftKey) {
          void handleRedo();
        } else {
          void handleUndo();
        }
      } else if (
        modifier &&
        !isTyping &&
        event.key.toLowerCase() === "y"
      ) {
        event.preventDefault();
        void handleRedo();
      } else if (event.key === "F3") {
        if (activeInfo?.format === "text") return;
        event.preventDefault();
        if (event.shiftKey) {
          findPrev();
        } else {
          findNext();
        }
      } else if (event.key === "Escape") {
        if (editingCell) {
          setEditingCell(null);
          setCellText("");
          setCellError(null);
        } else if (inspectingCell) {
          setInspectingCell(null);
        } else if (editorMode) {
          setEditorMode(null);
          setEditingLine(null);
        } else if (findOpen) {
          closeFind();
        }
      }
    }

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  });

  const isParquet = activeInfo?.format === "parquet";
  const isText = activeInfo?.format === "text";
  const canSave =
    Boolean(activeInfo?.dirty) &&
    Boolean(activeInfo?.index_complete) &&
    !busy;
  const canUndo =
    Boolean(activeInfo?.index_complete) &&
    !isText &&
    (activeInfo?.undo_depth ?? 0) > 0 &&
    !busy;
  const canRedo =
    Boolean(activeInfo?.index_complete) &&
    !isText &&
    (activeInfo?.redo_depth ?? 0) > 0 &&
    !busy;
  const highlightLine =
    findOpen && findResults?.hits[findIndex]
      ? findResults.hits[findIndex].line_number
      : null;

  const menus: MenuDefinition[] = [
    {
      label: "文件",
      items: [
        {
          label: "新建文件",
          shortcut: "Ctrl+N",
          onSelect: handleNewFile,
          disabled: opening,
        },
        "separator",
        {
          label: "打开…",
          shortcut: "Ctrl+O",
          onSelect: () => void handleOpen(),
          disabled: opening,
        },
        {
          label: "保存",
          shortcut: "Ctrl+S",
          onSelect: () => void handleSave(),
          disabled: !canSave,
        },
        {
          label: "另存为…",
          shortcut: "Ctrl+Shift+S",
          onSelect: () => void handleSaveAs(),
          disabled: !activeInfo || !activeInfo.index_complete || busy,
        },
        "separator",
        {
          label: "关闭文件",
          onSelect: () => {
            if (activeInfo) void closeFile(activeInfo.session_id);
          },
          disabled: !activeInfo,
        },
      ],
    },
    {
      label: "编辑",
      items: [
        {
          label: "撤销",
          shortcut: "Ctrl+Z",
          onSelect: () => void handleUndo(),
          disabled: !canUndo,
        },
        {
          label: "重做",
          shortcut: "Ctrl+Shift+Z",
          onSelect: () => void handleRedo(),
          disabled: !canRedo,
        },
        "separator",
        {
          label: "编辑选中行…",
          onSelect: () => {
            if (selectedLine) openEditLine(selectedLine);
          },
          disabled:
            !selectedLine ||
            !activeInfo?.index_complete ||
            isParquet ||
            isText ||
            busy,
        },
        {
          label: "追加记录…",
          onSelect: openAppend,
          disabled:
            !activeInfo?.index_complete ||
            activeInfo?.format === "json" ||
            isParquet ||
            isText ||
            busy,
        },
      ],
    },
    {
      label: "查找",
      items: [
        {
          label: "查找…",
          shortcut: "Ctrl+F",
          onSelect: () => {
            if (
              activeInfo?.index_complete &&
              activeInfo.format !== "parquet" &&
              activeInfo.format !== "text"
            ) {
              setFindOpen(true);
            }
          },
          disabled: !activeInfo?.index_complete || isParquet || isText,
        },
        {
          label: "查找下一个",
          shortcut: "F3",
          onSelect: findNext,
          disabled: !activeInfo?.index_complete || isParquet || isText,
        },
        {
          label: "查找上一个",
          shortcut: "Shift+F3",
          onSelect: findPrev,
          disabled: !activeInfo?.index_complete || isParquet || isText,
        },
      ],
    },
  ];

  return (
    <div className="app">
      <MenuBar menus={menus} />

      <div className="app-body">
        <Sidebar
          files={files}
          activeId={activeId}
          onOpen={() => void handleOpen()}
          onSelect={activateSession}
          onClose={(sessionId) => void closeFile(sessionId)}
        />

        <main className="editor-pane">
          {findOpen && (
            <FindBar
              query={findQuery}
              result={findResults}
              currentIndex={findIndex}
              busy={finding}
              disabled={!activeInfo?.index_complete}
              onQueryChange={(value) => {
                setFindQuery(value);
                if (!value) {
                  setFindResults(null);
                  setFindIndex(0);
                }
              }}
              onSearch={submitFind}
              onNext={findNext}
              onPrev={findPrev}
              onClose={closeFind}
            />
          )}

          {error && (
            <div className="error-line" role="alert">
              <span>{error}</span>
              <button
                type="button"
                className="icon-button"
                onClick={() => setError(null)}
                aria-label="关闭错误提示"
              >
                ×
              </button>
            </div>
          )}

          {activeInfo ? (
            activeInfo.format === "text" ? (
              isMarkdown ? (
                <div className="markdown-workspace">
                  <div className="markdown-toolbar">
                    <span className="markdown-toolbar-title">Markdown</span>
                    <MarkdownViewToggle
                      mode={markdownView}
                      onChange={setMarkdownView}
                    />
                  </div>

                  {markdownView === "source" && (
                    <div className="markdown-pane">{textEditor}</div>
                  )}
                  {markdownView === "preview" && markdownPreview}
                  {markdownView === "split" && (
                    <div className="markdown-split">
                      <div className="markdown-split-source">{textEditor}</div>
                      <div className="markdown-split-preview">
                        {markdownPreview}
                      </div>
                    </div>
                  )}
                </div>
              ) : (
                <div className="viewer-container">{textEditor}</div>
              )
            ) : activeInfo.format === "parquet" ? (
              <>
                <div className="viewer-container">
                  <ParquetViewer
                    info={activeInfo}
                    data={parquetRows}
                    loading={loading}
                    visibleColumns={parquetColumns}
                    onColumnsChange={handleParquetColumns}
                    onRangeChange={handleRangeChange}
                    onSelectCell={openCellInspector}
                    onEditCell={openCellEditor}
                  />
                </div>

                {inspectingCell && !editingCell && (
                  <ResizableBottomPanel>
                    <CellInspector
                      cell={inspectingCell}
                      onCopy={() => void copyCellContent(inspectingCell.value)}
                      onEdit={() => openCellEditor(inspectingCell)}
                      onClose={() => setInspectingCell(null)}
                    />
                  </ResizableBottomPanel>
                )}

                {editingCell && (
                  <ResizableBottomPanel>
                    <CellEditor
                      rowNumber={editingCell.rowNumber}
                      columnName={editingCell.columnName}
                      dataType={editingCell.dataType}
                      value={cellText}
                      busy={busy}
                      error={cellError}
                      onValueChange={(value) => {
                        setCellText(value);
                        if (cellError) setCellError(null);
                      }}
                      onSave={() => void saveCell()}
                      onClose={() => {
                        setEditingCell(null);
                        setCellText("");
                        setCellError(null);
                      }}
                    />
                  </ResizableBottomPanel>
                )}
              </>
            ) : (
              <>
                <div className="viewer-container">
                  <JsonlViewer
                    info={activeInfo}
                    viewport={viewport}
                    loading={loading}
                    scrollToVisual={scrollToVisual}
                    selectedLineNumber={selectedLine?.line_number ?? null}
                    highlightLineNumber={highlightLine}
                    onRangeChange={handleRangeChange}
                    onSelectLine={setSelectedLine}
                    onEditLine={openEditLine}
                    onToggleFold={(line) => void handleToggleFold(line)}
                  />
                </div>

                {editorMode && (
                  <ResizableBottomPanel>
                    <RecordEditor
                      mode={editorMode}
                      lineNumber={editingLine?.line_number ?? null}
                      value={editText}
                      busy={busy}
                      error={editorError}
                      onValueChange={(value) => {
                        setEditText(value);
                        if (editorError) setEditorError(null);
                      }}
                      onSave={() => void saveEditor()}
                      onDelete={() => void deleteEditingLine()}
                      onClose={() => {
                        setEditorMode(null);
                        setEditingLine(null);
                        setEditText("");
                        setEditorError(null);
                      }}
                    />
                  </ResizableBottomPanel>
                )}
              </>
            )
          ) : (
            <div className="welcome">
              <p className="welcome-title">打开一个文件开始</p>
              <p className="welcome-sub">
                JSON、JSONL、Parquet、文本与源代码
              </p>
              <button
                type="button"
                className="text-button is-primary"
                onClick={() => void handleOpen()}
                disabled={opening}
              >
                {opening ? "正在打开…" : "打开文件"}
              </button>
            </div>
          )}
        </main>
      </div>

      {dragActive && (
        <div className="drop-overlay" aria-hidden="true">
          <div className="drop-card">松开以打开文件</div>
        </div>
      )}

      <footer className="statusbar">
        <span className="status-path">
          {activeInfo ? activeInfo.path || "未命名" : "未打开文件"}
        </span>
        <span className="status-meta">
          {activeInfo
            ? activeInfo.format === "parquet"
              ? `${formatBytes(activeInfo.file_size)} · ${(
                  activeInfo.total_lines ?? 0
                ).toLocaleString()} 行 · ${activeInfo.columns?.length ?? 0} 列 · 缓存 ${formatBytes(
                  activeInfo.cache_bytes,
                )}`
              : activeInfo.format === "text"
                ? `${formatBytes(activeInfo.file_size)} · ${(
                    textContent?.length ?? 0
                  ).toLocaleString()} 字符`
                : `${formatBytes(activeInfo.file_size)} · ${lineCountLabel(
                    activeInfo.total_lines,
                    activeInfo.indexed_lines,
                    activeInfo.index_complete,
                  )}`
            : ""}
        </span>
        <span className="status-spacer" />
        {loading && <span className="status-muted">载入中…</span>}
        {activeInfo && (
          <span
            className={activeInfo.dirty ? "status-dirty" : "status-saved"}
          >
            {activeInfo.dirty ? "已修改" : "已保存"}
          </span>
        )}
        <span className="status-muted">{status}</span>
      </footer>
    </div>
  );
}
