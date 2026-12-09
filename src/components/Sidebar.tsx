import type { FileInfo } from "../lib/types";
import { filePathName, formatBytes, lineCountLabel } from "../lib/format";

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
  return (
    <aside className="sidebar">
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
            title={file.path}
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
                <span>{filePathName(file.path)}</span>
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
              aria-label={`关闭 ${filePathName(file.path)}`}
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
