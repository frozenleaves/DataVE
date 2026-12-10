import { useMemo, useRef } from "react";
import {
  highlightCode,
  MAX_HIGHLIGHT_CHARS,
} from "../lib/highlight";

interface TextEditorProps {
  content: string | null;
  language: string | null;
  loading: boolean;
  onChange: (value: string) => void;
}

export function TextEditor({
  content,
  language,
  loading,
  onChange,
}: TextEditorProps) {
  const codeRef = useRef<HTMLElement>(null);
  const canHighlight =
    content !== null &&
    language !== null &&
    content.length <= MAX_HIGHLIGHT_CHARS;

  const highlighted = useMemo(() => {
    if (!canHighlight || content === null || language === null) return "";
    return highlightCode(content, language);
  }, [canHighlight, content, language]);

  return (
    <div className="text-editor">
      {content === null ? (
        <div className="viewer-empty">
          {loading ? "载入中…" : "暂无内容"}
        </div>
      ) : (
        <>
          {canHighlight && (
            <pre className="text-editor-highlight" aria-hidden="true">
              <code
                ref={codeRef}
                dangerouslySetInnerHTML={{ __html: highlighted }}
              />
            </pre>
          )}
          <textarea
            className={`text-editor-area ${
              canHighlight ? "is-highlighted" : "is-plain"
            }`}
            value={content}
            onChange={(event) => onChange(event.target.value)}
            onScroll={(event) => {
              const code = codeRef.current;
              if (!code) return;
              code.style.transform = `translate(${-event.currentTarget.scrollLeft}px, ${-event.currentTarget.scrollTop}px)`;
            }}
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
        </>
      )}
      {loading && content !== null && (
        <div className="viewer-loading">载入中…</div>
      )}
    </div>
  );
}
