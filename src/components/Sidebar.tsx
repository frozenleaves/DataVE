import { useEffect, useRef, useState } from "react";
import type { FileInfo } from "../lib/types";
import { filePathName, formatBytes, lineCountLabel } from "../lib/format";

const SIDEBAR_KEY = "datave.sidebarWidth";
const MIN_SIDEBAR_WIDTH = 170;
const MAX_SIDEBAR_WIDTH = 460;

function clampSidebarWidth(value: number): number {
  return Math.min(MAX_SIDEBAR_WIDTH, Math.max(MIN_SIDEBAR_WIDTH, value));
}

interface SidebarProps {
  files: FileInfo[];
  activeId: string | null;
  onOpen: () => void;
  onSelect: (sessionId: string) => void;
  onClose: (sessionId: string) => void;
}

export function Sidebar({
  files,
  activeId,
  onOpen,
  onSelect,
  onClose,
}: SidebarProps) {
  const [width, setWidth] = useState(() => {
    const saved = Number(window.localStorage.getItem(SIDEBAR_KEY));
    return Number.isFinite(saved) && saved > 0
      ? clampSidebarWidth(saved)
      : 220;
  });
  const dragRef = useRef<{ startX: number; startWidth: number } | null>(null);

  useEffect(() => {
    window.localStorage.setItem(SIDEBAR_KEY, String(width));
  }, [width]);

  useEffect(() => {
    function handleMouseMove(event: MouseEvent) {
      const drag = dragRef.current;
      if (!drag) return;
      setWidth(clampSidebarWidth(drag.startWidth + event.clientX - drag.startX));
    }

    function handleMouseUp() {
      if (!dragRef.current) return;
      dragRef.current = null;
      document.body.classList.remove("is-resizing-x");
    }

    window.addEventListener("mousemove", handleMouseMove);
    window.addEventListener("mouseup", handleMouseUp);
    return () => {
      window.removeEventListener("mousemove", handleMouseMove);
      window.removeEventListener("mouseup", handleMouseUp);
    };
  }, []);

  return (
    <aside className="sidebar" style={{ width, flexBasis: width }}>
      <div
        className="sidebar-resizer"
        role="separator"
        aria-orientation="vertical"
        aria-label="调整文件列表宽度"
        title="拖拽调整文件列表宽度，双击复位"
        onMouseDown={(event) => {
          event.preventDefault();
          dragRef.current = { startX: event.clientX, startWidth: width };
          document.body.classList.add("is-resizing-x");
        }}
        onDoubleClick={() => setWidth(220)}
      />
      <div className="sidebar-heading">
        <span>打开的文件</span>
        <button
          type="button"
          className="icon-button"
          onClick={onOpen}
          title="打开文件 (Ctrl+O)"
          aria-label="打开文件"
        >
          +
        </button>
      </div>

      <div className="file-list">
        {files.map((file) => (
          <div
            className={`file-entry ${file.session_id === activeId ? "is-active" : ""}`}
            key={file.session_id}
            onClick={() => onSelect(file.session_id)}
            title={file.path || "未命名"}
            role="button"
            tabIndex={0}
            onKeyDown={(event) => {
              if (event.key === "Enter" || event.key === " ") {
                event.preventDefault();
                onSelect(file.session_id);
              }
            }}
          >
            <div className="file-entry-copy">
              <div className="file-entry-name">
                <span>{file.path ? filePathName(file.path) : "未命名"}</span>
                {file.dirty && <span className="dirty-dot" aria-label="已修改" />}
              </div>
              <div className="file-entry-meta">
                {file.format.toUpperCase()} · {formatBytes(file.file_size)} ·{" "}
                {lineCountLabel(
                  file.total_lines,
                  file.indexed_lines,
                  file.index_complete,
                )}
              </div>
            </div>

            <button
              type="button"
              className="file-entry-close"
              title="关闭文件"
              aria-label={`关闭 ${file.path ? filePathName(file.path) : "未命名"}`}
              onClick={(event) => {
                event.stopPropagation();
                onClose(file.session_id);
              }}
            >
              ×
            </button>
          </div>
        ))}

        {files.length === 0 && (
          <div className="sidebar-empty">
            <p>还没有打开文件</p>
            <button type="button" className="text-button" onClick={onOpen}>
              打开文件
            </button>
          </div>
        )}
      </div>

      <div className="sidebar-footer">
        {files.length > 0
          ? `${files.length} 个文件`
          : "JSON · JSONL · Parquet · 文本"}
      </div>
    </aside>
  );
}
