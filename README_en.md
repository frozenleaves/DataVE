# DataVE

[简体中文](README.md) | [English](README_en.md)

DataVE is a cross-platform, memory-bounded viewer/editor for large JSON,
JSONL and Parquet files.

The current release implements the first complete product slice:

- Tauri 2 desktop shell with a React + TypeScript UI
- Typora-like minimal layout: menu bar, file sidebar, full-width editor
- Multi-file sessions with per-file dirty state
- Rust core using read-only memory mapping
- Small JSON / JSONL files (≤ 2 MiB) open in the normal cursor-editable text editor
- Larger JSON / JSONL files use the mmap virtualized line index and viewport
- Background line-index construction for JSON and JSONL
- Virtualized JSON / JSONL viewport with line numbers and syntax colors
- Depth-limited JSON object/array folding with Rust-owned visual line mapping
- Streaming full-file search with result navigation
- Line edit/delete for JSON and JSONL; append for JSONL
- Streaming save to a temporary file followed by atomic replacement
- Parquet table view with footer, schema and row-group metadata loading
- Parquet virtual table with row-group navigation
- Parquet column projection, column picker and draggable column widths
- Bounded 64 MB LRU cache for decoded row-group batches
- Parquet cell edit overlay with undo/redo and streaming rewrite save
- Plain text / source editor: UTF-8, cursor editing, Tab indentation,
  virtualized line numbers and `Ctrl+S` atomic save
- Prism syntax highlighting for Python, C/C++, Rust, JS/TS, JSON, Shell, SQL,
  Java, Go, C#, TOML, YAML, CSS and more
- Markdown highlighting for headings, bold, italic, strikethrough, inline code,
  fenced code, links, lists and blockquotes
- Markdown source / preview / split views with live preview updates
- Unclosed code fences and temporary syntax mistakes do not invalidate the
  preview; the last successful render is kept on unexpected errors
- Supports files passed by Windows Explorer's "Open with DataVE" command
- A running instance receives new open requests instead of starting another window
- Create a new empty file; the save path is chosen by the user on first save
- New files default to the directory of the most recently opened file
- Drag files into the window to open them, including multiple files
- Draggable sidebar width
- Draggable height for the bottom record / cell editor panel
- Atomic replacement for JSON, JSONL, Parquet and text saves

Parquet predicate pushdown, untouched row-group byte passthrough and
finer-grained caching are the next optimization milestones.

## Release v0.1.4

Release page: <https://github.com/frozenleaves/DataVE/releases/tag/v0.1.4>

- Windows x64: `DataVE.exe`, NSIS installer and portable ZIP
- Linux x64: AppImage and DEB
- Adds Markdown source / preview / split views with live preview updates
- Adds New File; the first save asks for a path and defaults to the most
  recently opened file's directory
- Small JSON / JSONL files (≤ 2 MiB) open in the normal text editor
- No macOS artifact in this release; Apple Silicon users can keep the v0.1.1
  DMG

Artifacts are written to `release/v0.1.4/`. Packaging and signing notes are in
[docs/releasing.md](docs/releasing.md).

## UI

- Top menus: 文件 / 编辑 / 查找 (File / Edit / Find); the File menu contains New File (Ctrl+N)
- Left sidebar: open files with size, line count and dirty marker
- Main pane: virtualized JSON / JSONL lines with line numbers and syntax colors
- Small JSON / JSONL files switch to the normal cursor editor automatically
- Custom virtual scrollbar for multi-million-line files, avoiding browser height limits
- JSON fold arrows in the gutter collapse object/array ranges
- Double-click a line to edit or delete it
- TXT, Python, C/C++, Rust, JS/TS, Markdown and other source files open in a
  normal cursor-editable text editor
- The text editor has a virtualized line-number gutter that follows vertical
  scrolling
- Source highlighting is selected from the file extension; Markdown syntax is
  highlighted too
- Markdown files expose `源码 / 预览 / 对照` (Source / Preview / Split) at
  the top right; split view renders the preview live while editing on the left
- Dragging files over the window shows a drop overlay; releasing opens them
- The sidebar and bottom editor panel have drag handles for resizing
- Parquet files open as a virtualized table with schema type headers
- The `列` (Columns) control selects which Parquet columns are decoded and displayed
- Parquet column widths are draggable
- Click a Parquet cell to inspect its full content; copy or edit from the inspector
- The `行组` (Row groups) control jumps to any Parquet row group and shows its size
- Double-click a Parquet cell to edit it; blank input means `null`
- The Parquet status line reports the current row-group cache size
- `Ctrl+F` opens the find bar; `F3` / `Shift+F3` moves between hits

## Architecture

```text
WebView (React)
  └─ virtualized viewport / editing UI
        │ typed Tauri commands
Rust core
  ├─ mmap-backed JSON / JSONL document
  ├─ background line + fold index
  ├─ Rust-owned collapsed ranges and visual line mapping
  ├─ edit overlay + undo/redo
  ├─ viewport queries
  ├─ Parquet footer / schema / row-group index
  ├─ Parquet cell overlay + undo/redo
  ├─ plain text / source sessions
  └─ streaming atomic save
```

The UI never receives the whole file. Rust returns only the visible line/row
range.

## Prerequisites

- Rust stable (64-bit)
- Node.js LTS
- pnpm
- Tauri 2 platform prerequisites:
  - Windows: WebView2
  - macOS: Xcode command line tools
  - Linux: WebKitGTK 4.1 and related system libraries

## Development

```powershell
pnpm install
pnpm tauri dev
```

The repository includes exFAT-safe pnpm settings (`nodeLinker: hoisted`)
because the development drive does not support symlinks.

## Measured locally

These are development-machine observations, not guarantees:

- 1 GB JSONL, 6,225,008 lines: open 0 ms, first viewport 32 ms, full line index 1.82 s.
- 1 GB Parquet, 12,000,000 rows, 184 row groups: open 4 ms, first viewport 56 ms, middle jump 29 ms, cached repeat 0 ms, last jump 10 ms, row-group cache 15.5 MB.

## Checks

```powershell
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

Large-file benchmark harnesses are ignored by default:

```powershell
$env:DATAVE_BENCH_FILE='F:\DataVE\testdata\bench-1gb.jsonl'
cargo test --manifest-path src-tauri/Cargo.toml --test jsonl_bench -- --ignored --nocapture

$env:DATAVE_BENCH_PARQUET='F:\DataVE\testdata\bench-1gb.parquet'
cargo test --manifest-path src-tauri/Cargo.toml --test parquet_bench -- --ignored --nocapture
```

## Current limitations

- Line edits reject raw newline characters.
- JSON editing is line-level; a virtual structural view for minified single-line JSON is not implemented yet.
- JSON folding covers container depths up to 8 and is disabled while the document has unsaved edits.
- The small JSON / JSONL threshold is 2 MiB; below it the normal text editor is used, above it the mmap engine is used.
- Small JSON / JSONL files in text mode do not provide JSONL line validation, append-record or folding features.
- A new file exists only in the current session until its first save; closing it without saving loses its content.
- Lines longer than 64 KiB are shown as truncated previews and are not inline-editable yet.
- Parquet saves currently rewrite and re-encode the whole file; unmodified row-group byte passthrough is next.
- The Parquet reader projects selected columns and caches decoded row-group batches in a fixed 64 MB LRU; filtering and page-level caching are next.
- Parquet editing supports scalar cast-compatible column types; nested/list columns are not editable yet.
- The plain text / source editor currently accepts UTF-8 files up to 32 MiB; larger files are rejected.
- Syntax highlighting is enabled up to 300,000 characters; larger files remain editable as plain text.
- Markdown preview is also limited to 300,000 characters; preview HTML is sanitized with DOMPurify.

See [docs/architecture.md](docs/architecture.md) for the target design and
[docs/acceptance.md](docs/acceptance.md) for the delivered scope and known
limitations.
