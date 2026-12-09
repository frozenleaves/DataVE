import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent,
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
  onSelectCell: (cell: ParquetCellEdit) => void;
  onEditCell: (cell: ParquetCellEdit) => void;
}

export function ParquetViewer({
  info,
  data,
  loading,
  visibleColumns,
  onColumnsChange,
  onRangeChange,
  onSelectCell,
  onEditCell,
}: ParquetViewerProps) {
  const rootRef = useRef<HTMLDivElement>(null);
  const hscrollRef = useRef<HTMLDivElement>(null);
  const pickerRef = useRef<HTMLDivElement>(null);
  const groupsRef = useRef<HTMLDivElement>(null);
  const resizeRef = useRef<{
    column: number;
    startX: number;
    startWidth: number;
  } | null>(null);
  const scrollbarDragRef = useRef<{
    startY: number;
    startScroll: number;
  } | null>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [height, setHeight] = useState(600);
  const [pickerOpen, setPickerOpen] = useState(false);
  const [groupsOpen, setGroupsOpen] = useState(false);
  const [columnWidths, setColumnWidths] = useState<Record<number, number>>({});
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
  const bodyHeight = Math.max(1, height - HEADER_HEIGHT);
  const totalHeight = totalRows * ROW_HEIGHT;
  const maxScroll = Math.max(0, totalHeight - bodyHeight);

  const widthFor = (globalColumn: number) =>
    columnWidths[globalColumn] ?? COLUMN_WIDTH;
  const gridTemplateColumns = `60px ${
    selectedColumns.length > 0
      ? selectedColumns
          .map((globalColumn) => `${widthFor(globalColumn)}px`)
          .join(" ")
      : `${COLUMN_WIDTH}px`
  }`;
  const contentWidth =
    60 +
    (selectedColumns.length > 0
      ? selectedColumns.reduce(
          (total, globalColumn) => total + widthFor(globalColumn),
          0,
        )
      : COLUMN_WIDTH);

  const visibleCount = Math.max(1, Math.ceil(bodyHeight / ROW_HEIGHT));
  const startRow = Math.max(
    1,
    Math.floor(scrollTop / ROW_HEIGHT) + 1 - OVERSCAN,
  );
  const count = Math.min(1_000, visibleCount + OVERSCAN * 2);

  const thumbHeight =
    totalHeight > bodyHeight
      ? Math.max(24, (bodyHeight / totalHeight) * bodyHeight)
      : bodyHeight;
  const thumbTravel = Math.max(0, bodyHeight - thumbHeight);
  const thumbTop =
    maxScroll > 0 && thumbTravel > 0
      ? (scrollTop / maxScroll) * thumbTravel
      : 0;

  useLayoutEffect(() => {
    const root = rootRef.current;
    if (!root) return;

    const updateHeight = () => setHeight(root.clientHeight);
    updateHeight();
    const observer = new ResizeObserver(updateHeight);
    observer.observe(root);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    setColumnWidths({});
    setSelected(null);
  }, [info.session_id]);

  useEffect(() => {
    const root = rootRef.current;
    if (!root) return;

    function handleWheel(event: WheelEvent) {
      if (event.ctrlKey) return;
      event.preventDefault();
      if (event.shiftKey) {
        const hscroll = hscrollRef.current;
        if (hscroll) hscroll.scrollLeft += event.deltaY;
        return;
      }
      const delta =
        event.deltaMode === 1 ? event.deltaY * ROW_HEIGHT : event.deltaY;
      setScrollTop((current) =>
        Math.max(0, Math.min(maxScroll, current + delta)),
      );
    }

    root.addEventListener("wheel", handleWheel, { passive: false });
    return () => root.removeEventListener("wheel", handleWheel);
  }, [maxScroll]);

  useEffect(() => {
    function handleMouseMove(event: MouseEvent) {
      const resize = resizeRef.current;
      if (resize) {
        const width = Math.min(
          600,
          Math.max(80, resize.startWidth + event.clientX - resize.startX),
        );
        setColumnWidths((current) => ({
          ...current,
          [resize.column]: width,
        }));
        return;
      }

      const drag = scrollbarDragRef.current;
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
      resizeRef.current = null;
      scrollbarDragRef.current = null;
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
    onRangeChange(startRow, count);
  }, [count, info.session_id, onRangeChange, startRow]);

  useEffect(() => {
    if (!pickerOpen && !groupsOpen) return;
    function handlePointerDown(event: MouseEvent) {
      const target = event.target as Node;
      if (!pickerRef.current?.contains(target)) setPickerOpen(false);
      if (!groupsRef.current?.contains(target)) setGroupsOpen(false);
    }
    document.addEventListener("mousedown", handlePointerDown);
    return () => document.removeEventListener("mousedown", handlePointerDown);
  }, [groupsOpen, pickerOpen]);

  function handleKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    let next: number | null = null;
    if (event.key === "ArrowDown") next = scrollTop + ROW_HEIGHT;
    else if (event.key === "ArrowUp") next = scrollTop - ROW_HEIGHT;
    else if (event.key === "PageDown")
      next = scrollTop + Math.max(ROW_HEIGHT, bodyHeight - ROW_HEIGHT);
    else if (event.key === "PageUp")
      next = scrollTop - Math.max(ROW_HEIGHT, bodyHeight - ROW_HEIGHT);
    else if (event.key === "Home") next = 0;
    else if (event.key === "End") next = maxScroll;

    if (next !== null) {
      event.preventDefault();
      setScrollTop(Math.max(0, Math.min(maxScroll, next)));
    }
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
      <div
        className="parquet-root"
        ref={rootRef}
        tabIndex={0}
        onKeyDown={handleKeyDown}
      >
        <div className="parquet-hscroll" ref={hscrollRef}>
          <div className="parquet-inner" style={{ width: contentWidth }}>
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
                  <span className="parquet-column-name">{column.name}</span>
                  <small>
                    {column.data_type}
                    {column.nullable ? " · nullable" : ""}
                  </small>
                  <span
                    className="parquet-column-resizer"
                    onMouseDown={(event) => {
                      event.preventDefault();
                      event.stopPropagation();
                      resizeRef.current = {
                        column: selectedColumns[columnIndex],
                        startX: event.clientX,
                        startWidth: widthFor(selectedColumns[columnIndex]),
                      };
                    }}
                  />
                </div>
              ))}
            </div>

            <div
              className="parquet-body"
              style={{ height: bodyHeight, width: contentWidth }}
            >
              {data?.rows.map((row, rowIndex) => {
                const rowNumber = data.start_row + rowIndex;
                const top =
                  (rowNumber - 1) * ROW_HEIGHT - scrollTop;
                return (
                  <div
                    className="parquet-row"
                    key={rowNumber}
                    style={{
                      gridTemplateColumns,
                      width: contentWidth,
                      height: ROW_HEIGHT,
                      transform: `translateY(${top}px)`,
                    }}
                  >
                    <div className="parquet-row-number">{rowNumber}</div>
                    {columns.map((column, columnIndex) => {
                      const cell = row[columnIndex] ?? null;
                      const isSelected =
                        selected?.row === rowNumber &&
                        selected.column === columnIndex;
                      const globalColumnIndex =
                        selectedColumns[columnIndex];
                      const cellEdit = {
                        rowNumber,
                        columnIndex: globalColumnIndex,
                        columnName: column.name,
                        dataType: column.data_type,
                        value: cell,
                      };
                      return (
                        <div
                          className={`parquet-cell ${
                            cell === null ? "is-null" : ""
                          } ${isSelected ? "is-selected" : ""}`}
                          key={`${rowNumber}-${globalColumnIndex}`}
                          onClick={() => {
                            setSelected({
                              row: rowNumber,
                              column: columnIndex,
                            });
                            onSelectCell(cellEdit);
                          }}
                          onDoubleClick={() => onEditCell(cellEdit)}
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
          </div>
        </div>

        {totalHeight > bodyHeight && (
          <div className="parquet-vscrollbar" aria-hidden="true">
            <div
              className="parquet-vscrollbar-thumb"
              style={{
                height: thumbHeight,
                transform: `translateY(${thumbTop}px)`,
              }}
              onMouseDown={(event) => {
                event.preventDefault();
                event.stopPropagation();
                scrollbarDragRef.current = {
                  startY: event.clientY,
                  startScroll: scrollTop,
                };
              }}
            />
          </div>
        )}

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
                  setScrollTop(
                    Math.min(
                      maxScroll,
                      (rowGroupStarts[index] - 1) * ROW_HEIGHT,
                    ),
                  );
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
