# DataVE acceptance snapshot

Date: 2026-12-09

## Delivered scope

DataVE is a Tauri 2 desktop application with a Rust core and a React/TypeScript
thin WebView UI. The UI is intentionally minimal: `文件 / 编辑 / 查找`, an open
file list on the left, and a virtualized editor or table in the center.

### JSONL

- Files up to 2 MiB are routed to the plain text editor for direct cursor
  editing; larger files use the mmap/indexed viewport.

- mmap-backed view; the file is never copied into the WebView.
- Background line index.
- Virtualized line rendering with line numbers and JSON syntax colors.
- Custom virtual scrollbar, so multi-million-line files are not limited by the
  browser's maximum native scroll height.
- Per-line validity marker.
- Inline record editor (double-click a line).
- Line edit/delete, record append.
- Undo/redo with bounded operation history.
- Streaming search over the original file plus the edit overlay.
- Streaming save to a same-directory temporary file, fsync, then atomic replace.

### JSON single document

- Same mmap/line-index engine as JSONL.
- No false per-line validation errors.
- Object/array fold index up to depth 8, built in the background.
- Rust-owned collapsed ranges and logical-to-visual row mapping.
- Fold gutter, collapsed row summaries, search `reveal_line`.
- Folding disabled while the document has unsaved edits.
- Line-level editing and streaming save.

### Plain text and source code

- TXT, Python, C/C++, Rust, JS/TS, Markdown and other extensions open in a
  cursor-editable text editor.
- UTF-8 input, 32 MiB limit, binary files rejected.
- Tab inserts an indentation character; native textarea undo/redo works.
- A virtualized line-number gutter stays aligned while scrolling.
- `Ctrl+S` saves the full buffer through a temporary file and atomic replace.
- Prism syntax highlighting is selected from the file extension, including
  Markdown headings, emphasis, code, links, lists and quotes.
- Command-line file paths from Explorer's "Open with DataVE" are opened at
  startup; a second launch forwards the path to the existing instance.
- New File (Ctrl+N) creates an in-memory draft; the first save asks for a path,
  defaulting to the directory of the most recently opened file.
- Files can be dropped onto the window; multiple dropped paths are opened.
- The sidebar width and bottom editor panel height are draggable and persisted.
- Markdown files expose Source / Preview / Split views. Split view updates the
  rendered preview live from the left editor.
- Unclosed code fences show a hint without dropping the preview; parse failures
  keep the last successful HTML and preview HTML is sanitized with DOMPurify.

### Parquet

- Footer/schema/row-group metadata loaded first.
- Row-group cumulative row index; visual row to row-group mapping.
- Column projection via `ProjectionMask`.
- 64 MB byte-budget LRU cache for decoded Arrow batches.
- Virtualized read-only table plus cell editing overlay.
- Scalar cell validation through Arrow casts.
- Undo/redo for cell edits.
- Streaming full-file rewrite save with overlay application, fsync and atomic
  replace.
- Column picker, draggable column widths and row-group navigation.
- Row-group cache usage reported in the status bar.
- Click a cell to inspect its full content; copy or edit from the inspector.

### UI

- Typora-like light theme.
- Native window title reflects the active file and dirty state.
- Multi-file sessions, per-file dirty marker and close action.
- Inline find bar with result navigation.
- Minimal status bar: path, size, rows/columns, cache and dirty state.
- Parquet cell editor and JSONL/JSON record editor share the same quiet visual
  language.

## Verification

- `cargo test`: 15 tests pass.
- `cargo clippy --all-targets -- -D warnings`: pass.
- `cargo fmt --check`: pass.
- `pnpm build`: pass.
- Manual UI checks for JSON folding, JSONL editing, Parquet editing, find,
  column projection, row-group navigation and the plain text editor.

### Measured locally

- 1 GB JSONL, 6,225,008 lines: open 0 ms, first viewport 32 ms, full index
  1.82 s.
- 1 GB Parquet, 12,000,000 rows, 184 row groups: open 4 ms, first viewport
  56 ms, middle jump 29 ms, cached repeat 0 ms, last jump 10 ms, row-group
  cache 15.5 MB.

These are development-machine observations, not guarantees.

## Known limitations

- JSON editing is line-level. Minified single-line JSON still needs a virtual
  structural/pretty view before it is fully usable at GB scale.
- JSON folding is depth-limited and disabled while dirty.
- Parquet filtering/predicate pushdown is not implemented yet.
- Parquet save re-encodes the whole file; untouched row-group byte passthrough
  is a future optimization.
- Nested/list Parquet columns are not editable.
- The Parquet cache budget is currently a compile-time constant.
- No CRDT collaboration, cloud sync, or remote-file protocol.

## Development commands

```powershell
pnpm install
pnpm tauri dev
pnpm build

cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

Large benchmark fixtures are generated with the Rust examples and are ignored:

```powershell
cargo run --manifest-path src-tauri/Cargo.toml --example make_parquet -- testdata/bench-1gb.parquet 12000000 65536
```
