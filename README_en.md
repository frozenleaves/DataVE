# DataVE

[简体中文](README.md) | [English](README_en.md)

DataVE is a cross-platform desktop viewer and editor for large files. It keeps JSON/JSONL, Parquet, plain text, source code and Markdown in one minimal interface. File content stays in Rust or on disk while the WebView receives only the visible window, so files far larger than a comfortable browser buffer remain responsive to open, search and edit.

Latest version: [v0.1.5](https://github.com/frozenleaves/DataVE/releases/tag/v0.1.5)  
Downloads: [GitHub Releases](https://github.com/frozenleaves/DataVE/releases)

## Screenshots

| Large JSONL | Markdown source / preview |
| --- | --- |
| ![1 GB JSONL virtualized view](docs/screenshots/jsonl.jpg) | ![Markdown split view](docs/screenshots/markdown.jpg) |
| A 1 GB, 6,225,008-line file: virtual scrolling, line numbers and JSON syntax colors; multiple open files in the sidebar. | Source on the left, live rendered preview on the right; headings, emphasis, quotes, lists, tables and code blocks update together. |

| Source-code editor | Parquet table |
| --- | --- |
| ![Python source editor](docs/screenshots/python.jpg) | ![Parquet table and cell inspector](docs/screenshots/parquet.jpg) |
| Cursor editing, virtualized line numbers and Prism syntax highlighting; Tab indentation and native undo/redo. | Schema headers, column projection, draggable widths and row-group navigation; click a cell to inspect, copy or edit its full value. |

## Measured performance

> These are observations from the development machine on its local SSD/exFAT volume, not guarantees on other machines.  
> “Open” means metadata loading and a responsive window; “first viewport” means the first visible line/row range. Full indexing and decoding happen in the background.

### Test environment

| Item | Configuration |
| --- | --- |
| OS | Windows 11 Pro, version 10.0.26200, x64 |
| CPU | AMD Ryzen 9 9900X, 12 cores / 24 threads |
| Memory | 31.1 GiB |
| Data volume | F:, exFAT |
| Runtime | WebView2 158.0.4370.61 |
| Build tools | Rust 1.100.1, Tauri 2.13.0, Node.js 26.14.0, pnpm 12.26.0 |

### Results

| Scenario | Data size | Result |
| --- | --- | --- |
| Large JSONL first open | 1 GB, 6,225,008 lines | open 0 ms, first viewport 32 ms, full line index 1.82 s |
| Parquet first open | 1.09 GB, 12,000,000 rows, 184 row groups | open 4 ms, first viewport 56 ms |
| Parquet middle jump | Same file | 29 ms |
| Repeat read of the same Parquet region | Same file | 0 ms (row-group cache hit) |
| Parquet jump to end | Same file | 10 ms, cache usage 15.5 MB |
| Small JSONL opens in text editor | 2.0 MB, 32,796 lines | about 415 ms |

The plain-text threshold for JSON/JSONL is **2 MiB**; above it DataVE automatically uses the mmap virtualized engine.

## Supported

### Formats

| Format | Capabilities |
| --- | --- |
| JSONL | mmap for large files, background line index, virtualized rows, search, line edit/delete/append, undo/redo, atomic save |
| JSON single document | Line-level view/edit, background fold index, object/array folding, search reveal; small files can use the normal text editor |
| Parquet | Footer/schema/row-group metadata, column projection, virtual table, row-group navigation, draggable widths, cell inspector/copy/edit, undo/redo, atomic save |
| Text / source | Cursor editing, virtualized line numbers, Tab indentation, native undo/redo, UTF-8 atomic save |
| Markdown | Source / preview / split views, live rendering, headings/emphasis/quotes/lists/tables/code fences, unclosed-fence hints, DOMPurify sanitization |

### Editor and desktop UI

- Typora-like minimal layout: `文件 / 编辑 / 查找` at the top, file list on the left, full-width workspace in the center.
- Multi-file sessions with independent dirty state, path and edit content.
- Drag files onto the window; multiple files are supported.
- New File (`Ctrl+N`): choose the path on first save; defaults to the most recently opened file's directory.
- Explorer "Open with DataVE": command-line paths open the file; a running instance receives the path instead of starting another window.
- Draggable sidebar width and bottom record/cell editor height, persisted between launches.
- Click a Parquet cell for an inspector with full content, copy and edit; double-click edits directly.
- Markdown split view updates the preview while typing.
- Custom virtual scrollbar avoids the browser's native scroll-height limit.
- Streaming full-file search for JSON / JSONL.
- JSON / JSONL / Parquet / text saves use a temporary file plus atomic replacement.
- Prism syntax highlighting for Python, C/C++, Rust, JS/TS/JSX/TSX, JSON/JSONC, Shell/Bash, PowerShell, SQL, Java, Go, C#, TOML, YAML, INI, HTML/XML, CSS/SCSS/LESS and more.
- Markdown code fences use Prism highlighting inside the preview.

## Upcoming

| Plan | Goal |
| --- | --- |
| Parquet filtering | Conditional filters and predicate pushdown to avoid decoding irrelevant row groups |
| Parquet row-group passthrough | Copy compressed bytes of untouched row groups during save instead of re-encoding the whole file |
| Minified JSON view | Virtual structural view and collapsible tree for single-line JSON |
| Text editor enhancements | Longer highlighting/preview range, in-text search and more language extensions |
| macOS builds | Universal binary, signing and notarization |

## Not supported yet

| Limitation | Details |
| --- | --- |
| Text editor size | UTF-8 only, maximum 32 MiB |
| Syntax highlighting / Markdown preview | Enabled up to 300,000 characters; larger files remain editable as plain text |
| Small JSON / JSONL text mode | No JSONL line validation, append-record or folding; those remain on the mmap path |
| JSON folding | Maximum depth 8; temporarily disabled while the file has unsaved edits |
| Parquet save | Currently rewrites and re-encodes the entire file |
| Parquet nested columns | Nested/list columns are not editable |
| Parquet cache | Fixed 64 MB budget for now |
| macOS | v0.1.5 has no macOS package; Apple Silicon users can keep the v0.1.1 arm64 DMG. Intel/universal builds are not provided |
| Binary signing | Windows/Linux builds are unsigned; Windows SmartScreen may warn about an unknown publisher |
| New files | Live only in the current session until first save; closing without saving loses content |

## Technical overview

DataVE uses a **Tauri 2** desktop shell, a **React + TypeScript + Vite** UI, and a **Rust** core for data processing, indexing, Parquet reading and saving. The WebView never receives the whole file; it receives only visible rows, line ranges or cells.

```text
WebView (React)
  └─ virtualized viewport / editor / Parquet table
        │ typed Tauri commands
Rust core
  ├─ mmap-backed JSON / JSONL document
  ├─ background line + fold index
  ├─ Rust-owned collapsed ranges and visual line mapping
  ├─ edit overlay + undo / redo
  ├─ viewport queries and streaming search
  ├─ Parquet footer / schema / row-group index
  ├─ Arrow column projection + 64 MB row-group LRU
  ├─ Parquet cell overlay + rewrite save
  ├─ text / source sessions
  └─ temporary file + fsync + atomic replace
```

### Key implementation

- **Rust core**: JSON/JSONL uses read-only mmap and background newline scanning; Parquet uses Arrow/Parquet 60 for schema, row groups and column projection.
- **Virtualization**: JSONL and Parquet rows query only the visible range. The custom scrollbar stores position as a JS number, bypassing the browser's DOM height limit.
- **Editing model**: JSON/JSONL uses line overlays and appended records; Parquet uses a copy-on-write cell overlay; text files use a normal textarea.
- **Save safety**: every format writes a same-directory temporary file, flushes and fsyncs it, then atomically replaces the target. Text saves retry transient Windows sharing errors.
- **Markdown**: `marked` parses GFM, Prism highlights code fences and DOMPurify sanitizes preview HTML; failed renders keep the last successful preview.
- **Single instance**: `tauri-plugin-single-instance` forwards file paths from a second launch to the existing window.
- **Build settings**: Rust 1.100.1; the release profile enables LTO, a single codegen unit and strip.

### Build and run

```powershell
pnpm install
pnpm tauri dev
```

```powershell
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

Large-file benchmarks are ignored by default:

```powershell
$env:DATAVE_BENCH_FILE='F:\DataVE\testdata\bench-1gb.jsonl'
cargo test --manifest-path src-tauri/Cargo.toml --test jsonl_bench -- --ignored --nocapture

$env:DATAVE_BENCH_PARQUET='F:\DataVE\testdata\bench-1gb.parquet'
cargo test --manifest-path src-tauri/Cargo.toml --test parquet_bench -- --ignored --nocapture
```

Design and release documents:

- [Architecture](docs/architecture.md)
- [Acceptance notes](docs/acceptance.md)
- [Release and packaging](docs/releasing.md)
