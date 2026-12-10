import { useLayoutEffect, useMemo, useRef, useState } from "react";
import { highlightCode, MAX_HIGHLIGHT_CHARS } from "../lib/highlight";

const LINE_HEIGHT = 21;
const PADDING_TOP = 16;
const GUTTER_OVERSCAN = 8;

interface TextEditorProps {
  content: string | null;
  language: string | null;
  loading: boolean;
  onChange: (value: string) => void;
}

function countLines(value: string): number {
  let count = 1;
  for (let index = 0; index < value.length; index += 1) {
    if (value.charCodeAt(index) === 10) count += 1;
  }
  return count;
}

export function TextEditor({
  content,
  language,
  loading,
  onChange,
}: TextEditorProps) {
  const codeRef = useRef<HTMLElement>(null);
  const mainRef = useRef<HTMLDivElement>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [viewportHeight, setViewportHeight] = useState(600);

  const lineCount = useMemo(
    () => (content === null ? 1 : countLines(content)),
    [content],
  );
  const canHighlight =
    content !== null &&
    language !== null &&
    content.length <= MAX_HIGHLIGHT_CHARS;

  const highlighted = useMemo(() => {
    if (!canHighlight || content === null || language === null) return "";
    return highlightCode(content, language);
  }, [canHighlight, content, language]);

  useLayoutEffect(() => {
    const main = mainRef.current;
    if (!main) return;
    const update = () => setViewportHeight(main.clientHeight);
    update();
    const observer = new ResizeObserver(update);
    observer.observe(main);
    return () => observer.disconnect();
  }, []);

  const firstVisibleLine = Math.max(
    1,
    Math.floor(scrollTop / LINE_HEIGHT) + 1 - GUTTER_OVERSCAN,
  );
  const lastVisibleLine = Math.min(
    lineCount,
    firstVisibleLine +
      Math.ceil(viewportHeight / LINE_HEIGHT) +
      GUTTER_OVERSCAN * 2,
  );
  const lineNumbers = [];
  for (let line = firstVisibleLine; line <= lastVisibleLine; line += 1) {
    lineNumbers.push(
      <span
        key={line}
        className="text-editor-line-number"
        style={{ top: PADDING_TOP + (line - 1) * LINE_HEIGHT - scrollTop }}
      >
        {line}
      </span>,
    );
  }

  const gutterWidth = `calc(${Math.max(3, String(lineCount).length)}ch + 24px)`;

  return (
    <div className="text-editor">
      <div className="text-editor-gutter" style={{ width: gutterWidth }}>
        {content !== null && lineNumbers}
      </div>

      <div className="text-editor-main" ref={mainRef}>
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
                const nextScrollTop = event.currentTarget.scrollTop;
                setScrollTop(nextScrollTop);
                const code = codeRef.current;
                if (code) {
                  code.style.transform = `translate(${-event.currentTarget.scrollLeft}px, ${-nextScrollTop}px)`;
                }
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
      </div>

      {loading && content !== null && (
        <div className="viewer-loading">载入中…</div>
      )}
    </div>
  );
}
