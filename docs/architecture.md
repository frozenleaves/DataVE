# DataVE target architecture

## Principles

1. Large file content stays in `mmap` or on disk.
2. The Rust core is the source of truth; the WebView owns only viewport state.
3. Reads are windowed: visible byte/line/row ranges plus overscan.
4. Text edits use a piece table or line overlay; Parquet edits use a copy-on-write overlay.
5. Writes stream to a same-directory temporary file and atomically replace the target.
6. Caches, queues, undo history and logs are byte-bounded.

## Format strategy

### JSONL

- Files up to 2 MiB open through the full-buffer text path for direct cursor
  editing; larger files use the mmap engine below.
- Read-only `mmap`.
- Background newline scan using `memchr`.
- Dense line offsets for normal files; sparse checkpoints for extreme line counts.
- Per-line JSON validation only for visible lines.
- Overlay keyed by physical line number.
- Save streams original ranges and overlay changes.

### JSON

- Raw first paint while the line index and fold index are built.
- Fold index stores object/array ranges up to depth 8.
- Collapsed ranges and logical-to-visual line mapping live in Rust; the WebView
  only receives visible lines plus fold gutter flags.
- Editing disables folding until save/undo returns the document to a clean
  state, avoiding stale brace ranges.
- No full DOM and no full AST in the UI.
- Minified JSON still requires token/segment virtualization.

### Parquet

- Read footer, schema and row-group metadata first.
- The current MVP maps a visual row to a row group, decodes only the visible
  row groups, and formats Arrow columns into table cells.
- Selected columns are projected with `ProjectionMask`, so hidden columns are
  not decoded.
- Decoded row-group batches are cached in a 64 MB byte-budget LRU keyed by
  row group and projection.
- The next optimizations are predicate pushdown and page-level caching.
- The table is virtualized; rows outside the viewport are never sent to the
  WebView.
- Edit overlay keyed by global row and column; values are validated with Arrow
  casts before they enter the overlay.
- Undo/redo stores the previous overlay state and the replacement value.
- Save currently streams all batches through `ArrowWriter`, applies the overlay,
  fsyncs the temporary file and atomically replaces the target.
- Next: byte-level passthrough for untouched row groups, then column projection
  and predicate pushdown.

## Memory governance

- `mmap` virtual size is not process RSS.
- Decoded caches use a configurable byte budget. The current Parquet row-group
  cache uses a fixed 64 MB budget and reports its live byte usage to the status
  bar.
- IPC and worker queues are bounded and support cancellation.
- Session close cancels work, drops mappings and clears caches.
- Large inserted text may spill to temporary files.

## UI direction

The UI should feel close to Typora: quiet, light, and mostly text.

- Top: only `文件 / 编辑 / 查找` menus.
- Left: a narrow list of open files with size, line count, dirty marker and close action.
- Main: full-width virtualized editor or table; no permanent inspector or dashboard.
- Find: a slim inline bar, not a separate panel.
- Status: one 24 px line with path, size, line count and save state.
- Advanced tools such as schema, memory telemetry and fold outline are secondary and collapsible.

## Performance acceptance targets

Targets must be calibrated with generated 100 MB, 500 MB, 1 GB and 5 GB datasets.

- 1 GB JSONL first viewport: under 1 second after mapping.
- Full JSONL line index: under 10 seconds on a typical local SSD.
- Scroll: 60 FPS, P95 frame under 16 ms.
- Local edit acknowledgement: under 50 ms.
- 1 GB file process RSS: target under 500 MB excluding OS file cache.
- JS heap: target under 150 MB.
