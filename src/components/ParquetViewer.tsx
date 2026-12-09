import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type UIEvent,
} from "react";
import type { FileInfo, ParquetRows } from "../lib/types";
import { formatBytes } from "../lib/format";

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
  visibleColumns: number[];
  onColumnsChange: (next: number[]) => void;
  onRangeChange: (startRow: number, count: number) => void;
  onEditCell: (cell: ParquetCellEdit) => void;
}

export function ParquetViewer({
  info,
  data,
  loading,
  visibleColumns,
  onColumnsChange,
  onRangeChange,
  onEditCell,
}: ParquetViewerProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const pickerRef = useRef<HTMLDivElement>(null);
  const groupsRef = useRef<HTMLDivElement>(null);
  const animationFrameRef = useRef<number | null>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [height, setHeight] = useState(600);
  const [pickerOpen, setPickerOpen] = useState(false);
  const [groupsOpen, setGroupsOpen] = useState(false);
  const [selected, setSelected] = useState<{
    row: number;
    column: number;
  } | null>(null);

  const allColumns = info.columns ?? [];
  const rowGroups = info.row_groups ?? [];
  const rowGroupStarts: number[] = [];
  let rowGroupStart = 1;
  for (const group of rowGroups) {
    rowGroupStarts.push(rowGroupStart);
    rowGroupStart += group.rows;
  }
  const selectedColumns =
    visibleColumns.length > 0
      ? visibleColumns
      : allColumns.map((_, index) => index);
  const columns = selectedColumns.flatMap((index) => {
    const column = allColumns[index];
    return column ? [column] : [];
  });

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

  useEffect(() => {
    if (!pickerOpen && !groupsOpen) return;

    function handlePointerDown(event: MouseEvent) {
      const target = event.target as Node;
      if (!pickerRef.current?.contains(target)) {
        setPickerOpen(false);
      }
      if (!groupsRef.current?.contains(target)) {
        setGroupsOpen(false);
      }
    }

    document.addEventListener("mousedown", handlePointerDown);
    return () => document.removeEventListener("mousedown", handlePointerDown);
  }, [groupsOpen, pickerOpen]);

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

  function toggleColumn(index: number) {
    const isVisible = selectedColumns.includes(index);
    if (isVisible && selectedColumns.length === 1) return;
    const next = isVisible
      ? selectedColumns.filter((item) => item !== index)
      : [...selectedColumns, index].sort((left, right) => left - right);
    onColumnsChange(next);
  }

  return (
    <>
      <div className="parquet-viewer" ref={containerRef} onScroll={handleScroll}>
        <div
          className="parquet-header"
          style={{
            gridTemplateColumns,
            width: contentWidth,
          }}
        >
          <div className="parquet-row-number parquet-header-number">#</div>
          {columns.map((column, columnIndex) => (
            <div
              className="parquet-column"
              key={selectedColumns[columnIndex]}
            >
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
                  const globalColumnIndex = selectedColumns[columnIndex];
                  return (
                    <div
                      className={`parquet-cell ${cell === null ? "is-null" : ""} ${
                        isSelected ? "is-selected" : ""
                      }`}
                      key={`${rowNumber}-${globalColumnIndex}`}
                      onClick={() =>
                        setSelected({ row: rowNumber, column: columnIndex })
                      }
                      onDoubleClick={() =>
                        onEditCell({
                          rowNumber,
                          columnIndex: globalColumnIndex,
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

      <div className="parquet-rowgroup-picker" ref={groupsRef}>
        <button
          type="button"
          className="parquet-columns-button"
          onClick={() => setGroupsOpen((current) => !current)}
          aria-expanded={groupsOpen}
        >
          行组 {rowGroups.length}
        </button>

        {groupsOpen && (
          <div className="parquet-groups-popover">
            {rowGroups.map((group, index) => (
              <button
                type="button"
                className="parquet-group-option"
                key={group.index}
                onClick={() => {
                  const viewer = containerRef.current;
                  if (viewer) {
                    viewer.scrollTop =
                      (rowGroupStarts[index] - 1) * ROW_HEIGHT;
                  }
                  setGroupsOpen(false);
                }}
              >
                <span>#{index}</span>
                <span>{group.rows.toLocaleString()} 行</span>
                <small>{formatBytes(group.compressed_size)}</small>
              </button>
            ))}
          </div>
        )}
      </div>

      <div className="parquet-column-picker" ref={pickerRef}>
        <button
          type="button"
          className="parquet-columns-button"
          onClick={() => setPickerOpen((current) => !current)}
          aria-expanded={pickerOpen}
        >
          列 {selectedColumns.length}/{allColumns.length}
        </button>

        {pickerOpen && (
          <div className="parquet-columns-popover">
            {allColumns.map((column, index) => {
              const checked = selectedColumns.includes(index);
              return (
                <label className="parquet-column-option" key={column.name}>
                  <input
                    type="checkbox"
                    checked={checked}
                    disabled={checked && selectedColumns.length === 1}
                    onChange={() => toggleColumn(index)}
                  />
                  <span>{column.name}</span>
                  <small>{column.data_type}</small>
                </label>
              );
            })}
          </div>
        )}
      </div>
    </>
  );
}
