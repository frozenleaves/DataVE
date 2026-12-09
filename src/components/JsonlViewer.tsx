import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type UIEvent,
} from "react";
import type { FileInfo, Viewport, ViewportLine } from "../lib/types";
import { JsonLine } from "./JsonLine";

const ROW_HEIGHT = 28;
const OVERSCAN = 12;

interface JsonlViewerProps {
  info: FileInfo;
  viewport: Viewport | null;
  loading: boolean;
  scrollToLine: number | null;
  selectedLineNumber: number | null;
  highlightLineNumber: number | null;
  onRangeChange: (startLine: number, count: number) => void;
  onSelectLine: (line: ViewportLine) => void;
  onEditLine: (line: ViewportLine) => void;
}

export function JsonlViewer({
  info,
  viewport,
  loading,
  scrollToLine,
  selectedLineNumber,
  highlightLineNumber,
  onRangeChange,
  onSelectLine,
  onEditLine,
}: JsonlViewerProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const animationFrameRef = useRef<number | null>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [height, setHeight] = useState(600);

  useLayoutEffect(() => {
    const container = containerRef.current;
    if (!container) return;

    const updateHeight = () => setHeight(container.clientHeight);
    updateHeight();
    const observer = new ResizeObserver(updateHeight);
    observer.observe(container);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    return () => {
      if (animationFrameRef.current !== null) {
        cancelAnimationFrame(animationFrameRef.current);
      }
    };
  }, []);

  const totalLines = Math.max(1, info.total_lines ?? info.indexed_lines);
  const visibleCount = Math.max(1, Math.ceil(height / ROW_HEIGHT));
  const startLine = Math.max(
    1,
    Math.floor(scrollTop / ROW_HEIGHT) - OVERSCAN + 1,
  );
  const count = Math.min(1_000, visibleCount + OVERSCAN * 2);

  useEffect(() => {
    onRangeChange(startLine, count);
  }, [count, info.session_id, onRangeChange, startLine]);

  useEffect(() => {
    if (scrollToLine === null) return;
    const container = containerRef.current;
    if (!container) return;
    const top = Math.max(0, (scrollToLine - 1) * ROW_HEIGHT);
    container.scrollTo({ top, behavior: "auto" });
    setScrollTop(top);
  }, [scrollToLine]);

  function handleScroll(event: UIEvent<HTMLDivElement>) {
    const nextScrollTop = event.currentTarget.scrollTop;
    if (animationFrameRef.current !== null) {
      cancelAnimationFrame(animationFrameRef.current);
    }
    animationFrameRef.current = requestAnimationFrame(() => {
      setScrollTop(nextScrollTop);
      animationFrameRef.current = null;
    });
  }

  return (
    <div
      className="jsonl-viewer"
      ref={containerRef}
      onScroll={handleScroll}
      role="grid"
      aria-label="JSONL 记录"
      aria-rowcount={totalLines}
    >
      <div
        className="jsonl-spacer"
        style={{ height: totalLines * ROW_HEIGHT }}
      >
        {viewport?.lines.map((line) => {
          const stateClass = line.deleted
            ? "is-deleted"
            : line.json_valid === false
              ? "is-invalid"
              : "is-valid";
          const selectedClass =
            line.line_number === selectedLineNumber ? "is-selected" : "";
          const highlightClass =
            line.line_number === highlightLineNumber ? "is-search-hit" : "";

          return (
            <div
              className={`jsonl-row ${stateClass} ${selectedClass} ${highlightClass}`}
              data-line-number={line.line_number}
              key={line.line_number}
              onClick={() => onSelectLine(line)}
              onDoubleClick={() => {
                if (!line.deleted && !line.truncated && info.index_complete) {
                  onEditLine(line);
                }
              }}
              role="row"
              aria-selected={line.line_number === selectedLineNumber}
              style={{
                height: ROW_HEIGHT,
                transform: `translateY(${(line.line_number - 1) * ROW_HEIGHT}px)`,
              }}
              title={
                line.deleted
                  ? "已删除，撤销可恢复"
                  : line.truncated
                    ? "该行超过 64 KiB 预览上限"
                    : line.json_error ?? "双击编辑"
              }
            >
              <div className="jsonl-line-number" role="gridcell">
                {line.line_number}
              </div>
              <div className="jsonl-content" role="gridcell">
                {line.deleted ? (
                  <span className="deleted-line">已删除</span>
                ) : (
                  <JsonLine text={line.text} />
                )}
                {line.truncated && (
                  <span className="truncated-label">已截断</span>
                )}
              </div>
            </div>
          );
        })}
      </div>

      {loading && <div className="viewer-loading">载入中…</div>}
      {!viewport && !loading && (
        <div className="viewer-empty">暂无内容</div>
      )}
    </div>
  );
}
