import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type UIEvent,
} from "react";
import type { FileInfo, ParquetRows } from "../lib/types";

const ROW_HEIGHT = 28;
const HEADER_HEIGHT = 44;
const OVERSCAN = 12;
const COLUMN_WIDTH = 160;

export interface ParquetCellEdit {
  rowNumber: number;
  columnIndex: number;
  columnName: string;
  dataType: string;
  value: string | null;
}

interface ParquetViewerProps {
  info: FileInfo;
  data: ParquetRows | null;
  loading: boolean;
  onRangeChange: (startRow: number, count: number) => void;
  onEditCell: (cell: ParquetCellEdit) => void;
}

export function ParquetViewer({
  info,
  data,
  loading,
  onRangeChange,
  onEditCell,
}: ParquetViewerProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const animationFrameRef = useRef<number | null>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [height, setHeight] = useState(600);
  const [selected, setSelected] = useState<{
    row: number;
    column: number;
  } | null>(null);

  const columns = info.columns ?? [];
  const totalRows = Math.max(1, info.total_lines ?? 0);
  const gridTemplateColumns = `60px repeat(${Math.max(columns.length, 1)}, ${COLUMN_WIDTH}px)`;
  const contentWidth = 60 + Math.max(columns.length, 1) * COLUMN_WIDTH;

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

  const visibleCount = Math.max(
    1,
    Math.ceil((height - HEADER_HEIGHT) / ROW_HEIGHT),
  );
  const startRow = Math.max(
    1,
    Math.floor(scrollTop / ROW_HEIGHT) + 1 - OVERSCAN,
  );
  const count = Math.min(1_000, visibleCount + OVERSCAN * 2);

  useEffect(() => {
    onRangeChange(startRow, count);
  }, [count, info.session_id, onRangeChange, startRow]);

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
    <div className="parquet-viewer" ref={containerRef} onScroll={handleScroll}>
      <div
        className="parquet-header"
        style={{
          gridTemplateColumns,
          width: contentWidth,
        }}
      >
        <div className="parquet-row-number parquet-header-number">#</div>
        {columns.map((column) => (
          <div className="parquet-column" key={column.name}>
            <span>{column.name}</span>
            <small>
              {column.data_type}
              {column.nullable ? " · nullable" : ""}
            </small>
          </div>
        ))}
      </div>

      <div
        className="parquet-spacer"
        style={{ height: totalRows * ROW_HEIGHT, width: contentWidth }}
      >
        {data?.rows.map((row, rowIndex) => {
          const rowNumber = data.start_row + rowIndex;
          return (
            <div
              className="parquet-row"
              key={rowNumber}
              style={{
                gridTemplateColumns,
                width: contentWidth,
                height: ROW_HEIGHT,
                transform: `translateY(${(rowNumber - 1) * ROW_HEIGHT}px)`,
              }}
            >
              <div className="parquet-row-number">{rowNumber}</div>
              {columns.map((column, columnIndex) => {
                const cell = row[columnIndex] ?? null;
                const isSelected =
                  selected?.row === rowNumber &&
                  selected.column === columnIndex;
                return (
                  <div
                    className={`parquet-cell ${cell === null ? "is-null" : ""} ${
                      isSelected ? "is-selected" : ""
                    }`}
                    key={`${rowNumber}-${column.name}`}
                    onClick={() =>
                      setSelected({ row: rowNumber, column: columnIndex })
                    }
                    onDoubleClick={() =>
                      onEditCell({
                        rowNumber,
                        columnIndex,
                        columnName: column.name,
                        dataType: column.data_type,
                        value: cell,
                      })
                    }
                    title={cell ?? "null"}
                  >
                    {cell ?? "—"}
                  </div>
                );
              })}
            </div>
          );
        })}
      </div>

      {loading && <div className="viewer-loading">载入中…</div>}
      {!data && !loading && <div className="viewer-empty">暂无数据</div>}
    </div>
  );
}
