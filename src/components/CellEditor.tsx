import { useEffect, useRef } from "react";

interface CellEditorProps {
  rowNumber: number;
  columnName: string;
  dataType: string;
  value: string;
  busy: boolean;
  error: string | null;
  onValueChange: (value: string) => void;
  onSave: () => void;
  onClose: () => void;
}

export function CellEditor({
  rowNumber,
  columnName,
  dataType,
  value,
  busy,
  error,
  onValueChange,
  onSave,
  onClose,
}: CellEditorProps) {
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    inputRef.current?.focus();
    inputRef.current?.select();
  }, [rowNumber, columnName]);

  return (
    <section className="record-editor cell-editor" aria-label="单元格编辑器">
      <header className="record-editor-header">
        <div>
          <strong>
            编辑第 {rowNumber} 行 · {columnName}
          </strong>
          <span>
            {dataType} · 留空表示 null · Enter 保存
          </span>
        </div>
        <button
          type="button"
          className="icon-button"
          onClick={onClose}
          disabled={busy}
          aria-label="关闭单元格编辑器"
        >
          ×
        </button>
      </header>

      <div className="cell-editor-input-wrap">
        <input
          ref={inputRef}
          value={value}
          onChange={(event) => onValueChange(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Escape" && !busy) {
              event.preventDefault();
              onClose();
            } else if (event.key === "Enter" && !busy) {
              event.preventDefault();
              onSave();
            }
          }}
          spellCheck={false}
          placeholder="null"
        />
      </div>

      {error && <div className="record-editor-error">{error}</div>}

      <footer className="record-editor-footer">
        <span className="record-editor-spacer" />
        <button
          type="button"
          className="text-button"
          onClick={onClose}
          disabled={busy}
        >
          取消
        </button>
        <button
          type="button"
          className="text-button is-primary"
          onClick={onSave}
          disabled={busy}
        >
          {busy ? "保存中…" : "保存"}
        </button>
      </footer>
    </section>
  );
}
