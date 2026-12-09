# DataVE

DataVE is a cross-platform, memory-bounded viewer/editor for large JSON, JSONL and Parquet files.

The current milestone implements the first vertical slice:

- Tauri 2 desktop shell with React + TypeScript UI
- Typora-like minimal layout: menu bar, open-file sidebar, full-width editor
- Multi-file sessions with per-file dirty state
- Rust core using read-only memory mapping
- Background line-index construction for JSON and JSONL
- Virtualized JSON / JSONL viewport with line numbers and syntax colors
- Streaming full-file search with result navigation
- Line edit/delete for both formats; append for JSONL
- Streaming save to a temporary file followed by atomic replacement

JSON structural folding and Parquet support are planned for subsequent milestones.

## UI

- Top menus: 文件 / 编辑 / 查找
- Left sidebar: open files with size, line count and dirty marker
- Main pane: virtualized JSON / JSONL lines with line numbers and syntax colors
- Double-click a line to edit or delete it
- `Ctrl+F` opens the find bar; `F3` / `Shift+F3` moves between hits

## Architecture

```text
WebView (React)
  └─ virtualized viewport / editing UI
        │ typed Tauri commands
Rust core
  ├─ mmap-backed JSON / JSONL document
  ├─ background line index
  ├─ edit overlay + undo/redo
  ├─ viewport queries
  └─ streaming atomic save
```

The UI never receives the whole file. Rust returns only the visible line range.

## Prerequisites

- Rust stable (64-bit)
- Node.js LTS
- pnpm
- Tauri 2 platform prerequisites:
  - Windows: WebView2
  - macOS: Xcode command line tools
  - Linux: WebKitGTK and related system libraries

## Development

```powershell
pnpm install
pnpm tauri dev
```

The repository includes exFAT-safe pnpm settings (`nodeLinker: hoisted`) because the development drive does not support symlinks.

## Checks

```powershell
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

## Current limitations

- Line edits reject raw newline characters.
- JSON editing is currently line-level; structural folding and minified-JSON virtualization are not implemented yet.
- Lines longer than 64 KiB are shown as truncated previews and are not inline-editable yet.
- Parquet saving will be a copy-on-write rewrite, not an in-place update.

See [docs/architecture.md](docs/architecture.md) for the target design.
