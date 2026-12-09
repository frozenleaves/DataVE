import type { ParquetCellEdit } from "./ParquetViewer";

interface CellInspectorProps {
  cell: ParquetCellEdit;
  onCopy: () => void;
  onEdit: () => void;
  onClose: () => void;
}

export function CellInspector({
  cell,
  onCopy,
  onEdit,
  onClose,
}: CellInspectorProps) {
  const value = cell.value ?? "null";

  return (
    <section className="cell-inspector" aria-label="单元格内容">
      <header className="record-editor-header">
        <div>
          <strong>
            第 {cell.rowNumber} 行 · {cell.columnName}
          </strong>
          <span>
            {cell.dataType} · {value.length.toLocaleString()} 字符
          </span>
        </div>
        <button
          type="button"
          className="icon-button"
          onClick={onClose}
          aria-label="关闭单元格内容"
        >
          ×
        </button>
      </header>

      <pre className="cell-inspector-content">{value}</pre>

      <footer className="record-editor-footer">
        <span className="record-editor-spacer" />
        <button type="button" className="text-button" onClick={onCopy}>
          复制
        </button>
        <button type="button" className="text-button is-primary" onClick={onEdit}>
          编辑
        </button>
      </footer>
    </section>
  );
}
