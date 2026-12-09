import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent,
} from "react";
import type { FileInfo, Viewport, ViewportLine } from "../lib/types";
import { JsonLine } from "./JsonLine";

const ROW_HEIGHT = 28;
const OVERSCAN = 12;

interface JsonlViewerProps {
  info: FileInfo;
  viewport: Viewport | null;
  loading: boolean;
  scrollToVisual: number | null;
  selectedLineNumber: number | null;
  highlightLineNumber: number | null;
  onRangeChange: (startVisual: number, count: number) => void;
  onSelectLine: (line: ViewportLine) => void;
  onEditLine: (line: ViewportLine) => void;
  onToggleFold: (line: ViewportLine) => void;
}

export function JsonlViewer({
  info,
  viewport,
  loading,
  scrollToVisual,
  selectedLineNumber,
  highlightLineNumber,
  onRangeChange,
  onSelectLine,
  onEditLine,
  onToggleFold,
}: JsonlViewerProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const maxScrollRef = useRef(0);
  const dragRef = useRef<{
    startY: number;
    startScroll: number;
  } | null>(null);
  const appliedScrollRef = useRef<number | null>(null);
  const scrollSessionRef = useRef(info.session_id);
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

  const totalLines = Math.max(
    1,
    info.visual_lines || info.total_lines || info.indexed_lines,
  );
  const totalHeight = totalLines * ROW_HEIGHT;
  const maxScroll = Math.max(0, totalHeight - height);
  maxScrollRef.current = maxScroll;

  const thumbHeight =
    totalHeight > height
      ? Math.max(24, (height / totalHeight) * height)
      : height;
  const thumbTravel = Math.max(0, height - thumbHeight);
  const thumbTop =
    maxScroll > 0 && thumbTravel > 0
      ? (scrollTop / maxScroll) * thumbTravel
      : 0;

  const visibleCount = Math.max(1, Math.ceil(height / ROW_HEIGHT));
  const startVisual = Math.max(
    1,
    Math.floor(scrollTop / ROW_HEIGHT) - OVERSCAN + 1,
  );
  const count = Math.min(1_000, visibleCount + OVERSCAN * 2);

  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;
    const viewer = container;

    function handleWheel(event: WheelEvent) {
      if (event.ctrlKey) return;
      event.preventDefault();
      if (event.shiftKey) {
        viewer.scrollLeft += event.deltaY;
        return;
      }
      const delta =
        event.deltaMode === 1 ? event.deltaY * ROW_HEIGHT : event.deltaY;
      setScrollTop((current) =>
        Math.max(0, Math.min(maxScrollRef.current, current + delta)),
      );
    }

    viewer.addEventListener("wheel", handleWheel, { passive: false });
    return () => viewer.removeEventListener("wheel", handleWheel);
  }, []);

  useEffect(() => {
    function handleMouseMove(event: MouseEvent) {
      const drag = dragRef.current;
      if (!drag || thumbTravel <= 0) return;
      const delta = event.clientY - drag.startY;
      setScrollTop(
        Math.max(
          0,
          Math.min(
            maxScroll,
            drag.startScroll + delta * (maxScroll / thumbTravel),
          ),
        ),
      );
    }

    function handleMouseUp() {
      dragRef.current = null;
    }

    window.addEventListener("mousemove", handleMouseMove);
    window.addEventListener("mouseup", handleMouseUp);
    return () => {
      window.removeEventListener("mousemove", handleMouseMove);
      window.removeEventListener("mouseup", handleMouseUp);
    };
  }, [maxScroll, thumbTravel]);

  useEffect(() => {
    setScrollTop((current) => Math.min(current, maxScroll));
  }, [maxScroll]);

  useEffect(() => {
    if (scrollSessionRef.current !== info.session_id) {
      scrollSessionRef.current = info.session_id;
      appliedScrollRef.current = null;
      setScrollTop(0);
    }
    if (scrollToVisual === null) return;
    if (appliedScrollRef.current === scrollToVisual) return;
    if (scrollToVisual > totalLines) return;

    const target = Math.min(
      Math.max(0, (scrollToVisual - 1) * ROW_HEIGHT),
      maxScroll,
    );
    setScrollTop(target);
    appliedScrollRef.current = scrollToVisual;
  }, [info.session_id, maxScroll, scrollToVisual, totalLines]);

  useEffect(() => {
    onRangeChange(startVisual, count);
  }, [count, info.session_id, onRangeChange, startVisual]);

  function handleKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    let next: number | null = null;
    if (event.key === "ArrowDown") next = scrollTop + ROW_HEIGHT;
    else if (event.key === "ArrowUp") next = scrollTop - ROW_HEIGHT;
    else if (event.key === "PageDown")
      next = scrollTop + Math.max(ROW_HEIGHT, height - ROW_HEIGHT);
    else if (event.key === "PageUp")
      next = scrollTop - Math.max(ROW_HEIGHT, height - ROW_HEIGHT);
    else if (event.key === "Home") next = 0;
    else if (event.key === "End") next = maxScroll;

    if (next !== null) {
      event.preventDefault();
      setScrollTop(Math.max(0, Math.min(maxScroll, next)));
    }
  }

  return (
    <div
      className="jsonl-viewer"
      ref={containerRef}
      tabIndex={0}
      onKeyDown={handleKeyDown}
      role="grid"
      aria-label="JSON 行"
      aria-rowcount={totalLines}
    >
      <div className="jsonl-layer">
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
          const top = (line.visual_line - 1) * ROW_HEIGHT - scrollTop;

          return (
            <div
              className={`jsonl-row ${stateClass} ${selectedClass} ${highlightClass}`}
              data-line-number={line.line_number}
              data-visual-line={line.visual_line}
              key={`${line.line_number}-${line.visual_line}`}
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
                transform: `translateY(${top}px)`,
              }}
              title={
                line.deleted
                  ? "已删除，撤销可恢复"
                  : line.truncated
                    ? "该行超过 64 KiB 预览上限"
                    : line.json_error ?? "双击编辑"
              }
            >
              <div className="fold-gutter" role="gridcell">
                {line.foldable && (
                  <button
                    type="button"
                    className="fold-toggle"
                    title={
                      line.collapsed
                        ? `展开到第 ${line.fold_end_line} 行`
                        : `折叠到第 ${line.fold_end_line} 行`
                    }
                    aria-label={
                      line.collapsed ? "展开折叠" : "折叠当前结构"
                    }
                    onClick={(event) => {
                      event.stopPropagation();
                      onToggleFold(line);
                    }}
                  >
                    {line.collapsed ? "▸" : "▾"}
                  </button>
                )}
              </div>
              <div className="jsonl-line-number" role="gridcell">
                {line.line_number}
              </div>
              <div className="jsonl-content" role="gridcell">
                {line.deleted ? (
                  <span className="deleted-line">已删除</span>
                ) : (
                  <JsonLine text={line.text} />
                )}
                {line.collapsed && (
                  <span className="folded-label">
                    … 已折叠 {line.fold_end_line! - line.line_number} 行
                  </span>
                )}
                {line.truncated && (
                  <span className="truncated-label">已截断</span>
                )}
              </div>
            </div>
          );
        })}
      </div>

      {totalHeight > height && (
        <div className="virtual-scrollbar" aria-hidden="true">
          <div
            className="virtual-scrollbar-thumb"
            style={{
              height: thumbHeight,
              transform: `translateY(${thumbTop}px)`,
            }}
            onMouseDown={(event) => {
              event.preventDefault();
              event.stopPropagation();
              dragRef.current = {
                startY: event.clientY,
                startScroll: scrollTop,
              };
            }}
          />
        </div>
      )}

      {loading && <div className="viewer-loading">载入中…</div>}
      {!viewport && !loading && <div className="viewer-empty">暂无内容</div>}
    </div>
  );
}
