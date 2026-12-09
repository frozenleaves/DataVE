import { useEffect, useRef } from "react";

interface RecordEditorProps {
  mode: "edit" | "append";
  lineNumber: number | null;
  value: string;
  busy: boolean;
  error: string | null;
  onValueChange: (value: string) => void;
  onSave: () => void;
  onDelete: () => void;
  onClose: () => void;
}

export function RecordEditor({
  mode,
  lineNumber,
  value,
  busy,
  error,
  onValueChange,
  onSave,
  onDelete,
  onClose,
}: RecordEditorProps) {
  const textareaRef = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    textareaRef.current?.focus();
    textareaRef.current?.setSelectionRange(value.length, value.length);
  }, [lineNumber, mode]);

  return (
    <section className="record-editor" aria-label="记录编辑器">
      <header className="record-editor-header">
        <div>
          <strong>
            {mode === "append" ? "追加记录" : `编辑第 ${lineNumber} 行`}
          </strong>
          <span>JSONL 记录必须保持单行</span>
        </div>
        <button
          type="button"
          className="icon-button"
          onClick={onClose}
          disabled={busy}
          aria-label="关闭编辑器"
        >
          ×
        </button>
      </header>

      <textarea
        ref={textareaRef}
        value={value}
        onChange={(event) => onValueChange(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Escape" && !busy) {
            event.preventDefault();
            onClose();
          } else if (
            event.key === "Enter" &&
            (event.ctrlKey || event.metaKey)
          ) {
            event.preventDefault();
            onSave();
          }
        }}
        spellCheck={false}
        placeholder='{"key":"value"}'
      />

      {error && <div className="record-editor-error">{error}</div>}

      <footer className="record-editor-footer">
        {mode === "edit" && (
          <button
            type="button"
            className="text-button is-danger"
            onClick={onDelete}
            disabled={busy}
          >
            删除行
          </button>
        )}
        <span className="record-editor-spacer" />
        <button type="button" className="text-button" onClick={onClose} disabled={busy}>
          取消
        </button>
        <button
          type="button"
          className="text-button is-primary"
          onClick={onSave}
          disabled={busy}
        >
          {busy ? "保存中…" : "保存 (Ctrl+Enter)"}
        </button>
      </footer>
    </section>
  );
}
