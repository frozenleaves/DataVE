import { useRef } from "react";

interface TextEditorProps {
  content: string | null;
  loading: boolean;
  onChange: (value: string) => void;
}

export function TextEditor({ content, loading, onChange }: TextEditorProps) {
  const textareaRef = useRef<HTMLTextAreaElement>(null);

  return (
    <div className="text-editor">
      {content === null ? (
        <div className="viewer-empty">
          {loading ? "载入中…" : "暂无内容"}
        </div>
      ) : (
        <textarea
          ref={textareaRef}
          className="text-editor-area"
          value={content}
          onChange={(event) => onChange(event.target.value)}
          onKeyDown={(event) => {
            if (event.key !== "Tab") return;
            event.preventDefault();
            const textarea = event.currentTarget;
            const start = textarea.selectionStart;
            const end = textarea.selectionEnd;
            textarea.setRangeText("\t", start, end, "end");
            onChange(textarea.value);
          }}
          autoFocus
          spellCheck={false}
          autoCapitalize="off"
          autoCorrect="off"
          wrap="off"
          aria-label="文本编辑器"
          placeholder="开始输入…"
        />
      )}
      {loading && content !== null && (
        <div className="viewer-loading">载入中…</div>
      )}
    </div>
  );
}
