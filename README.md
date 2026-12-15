# DataVE

[简体中文](README.md) | [English](README_en.md)

DataVE 是一个面向大文件的跨平台桌面查看与编辑器。它把 JSON / JSONL、Parquet、普通文本、源代码和 Markdown 放在同一个极简界面中：文件内容留在 Rust 侧或磁盘上，前端只接收当前可见的片段，因此可以流畅打开、搜索和编辑远超浏览器内存舒适区的数据文件。

最新版本：[v0.1.5](https://github.com/frozenleaves/DataVE/releases/tag/v0.1.5)  
下载页面：[GitHub Releases](https://github.com/frozenleaves/DataVE/releases)

## 界面截图

| 大文件 JSONL | Markdown 源码 / 预览对照 |
| --- | --- |
| ![1 GB JSONL 虚拟化视图](docs/screenshots/jsonl.jpg) | ![Markdown 对照视图](docs/screenshots/markdown.jpg) |
| 1 GB、6,225,008 行文件：虚拟滚动、行号和 JSON 语法着色；侧栏可查看多个已打开文件。 | 左侧编辑源码，右侧实时渲染；标题、强调、引用、列表、表格和代码块同步更新。 |

| 源代码 / 文本编辑器 | Parquet 表格 |
| --- | --- |
| ![Python 源代码编辑器](docs/screenshots/python.jpg) | ![Parquet 表格与单元格检查器](docs/screenshots/parquet.jpg) |
| 普通光标编辑、虚拟化行号、Prism 语法着色；Tab 缩进和原生撤销/重做。 | Schema 表头、列投影、列宽拖拽、行组导航；单击单元格查看完整内容并复制或编辑。 |

## 性能实测

> 以下是开发机在本机 SSD / exFAT 卷上的实测观察，不是所有机器上的性能保证。  
> “打开”指元数据读取和窗口进入可操作状态；“首屏”指第一次返回可见行/行范围；全量索引与解码在后台完成。

### 实测环境

| 项目 | 配置 |
| --- | --- |
| 操作系统 | Windows 11 专业版，版本 10.0.26200，x64 |
| CPU | AMD Ryzen 9 9900X，12 核 24 线程 |
| 内存 | 31.1 GiB |
| 数据盘 | F:，exFAT |
| 运行时 | WebView2 158.0.4370.61 |
| 构建环境 | Rust 1.100.1，Tauri 2.13.0，Node.js 26.14.0，pnpm 12.26.0 |

### 实测结果

| 场景 | 数据规模 | 结果 |
| --- | --- | --- |
| 大 JSONL 首次打开 | 1 GB，6,225,008 行 | 打开 0 ms，首屏 32 ms，全量行索引 1.82 s |
| Parquet 首次打开 | 1.09 GB，12,000,000 行，184 个行组 | 打开 4 ms，首屏 56 ms |
| Parquet 中间跳转 | 同一文件 | 29 ms |
| Parquet 重复读取同一区域 | 同一文件 | 0 ms（命中 row-group 缓存） |
| Parquet 跳转文件末尾 | 同一文件 | 10 ms，缓存占用 15.5 MB |
| 小 JSONL 进入文本编辑器 | 2.0 MB，32,796 行 | 约 415 ms |

小型 JSON / JSONL 的普通文本编辑阈值为 **2 MiB**；超过阈值后自动回退到 mmap 虚拟化引擎。

## 已支持

### 数据格式

| 格式 | 能力 |
| --- | --- |
| JSONL | 大文件 mmap、后台行索引、虚拟化行视图、搜索、行编辑/删除/追加、撤销/重做、原子保存 |
| JSON 单文档 | 行级查看与编辑、后台折叠索引、对象/数组折叠、搜索结果定位；小文件可直接作为普通文本编辑 |
| Parquet | footer/schema/row-group 读取、列投影、虚拟表格、行组导航、列宽调整、单元格检查/复制/编辑、撤销/重做、原子保存 |
| 文本 / 源代码 | 光标编辑、虚拟化行号、Tab 缩进、原生撤销/重做、UTF-8 原子保存 |
| Markdown | 源码 / 预览 / 左右对照、实时渲染、标题/强调/引用/列表/表格/代码块、未闭合代码块提示、DOMPurify 清理 |

### 编辑器与界面

- Typora 风格的极简布局：顶部 `文件 / 编辑 / 查找`，左侧文件列表，中间全宽工作区。
- 多文件会话；每个文件独立保存脏状态、路径和编辑内容。
- 文件拖拽到窗口打开；支持多文件拖拽。
- 新建文件（`Ctrl+N`）：首次保存时选择路径；默认使用最近打开文件所在目录。
- 资源管理器右键“以 DataVE 打开”：启动参数直接打开文件；已有实例时转发给现有窗口。
- 左侧文件列表宽度、下方记录/单元格编辑区高度可拖拽，并记住上次设置。
- Parquet 单元格单击打开检查器，可复制完整内容或继续编辑；双击直接编辑。
- Markdown 对照模式左侧编辑、右侧即时预览。
- 自定义虚拟滚动条，避免超大行数触发浏览器原生高度限制。
- 流式全文件搜索（JSON / JSONL）。
- JSON / JSONL / Parquet / 文本保存均通过临时文件 + 原子替换完成。
- 源代码语法着色：Python、C/C++、Rust、JS/TS/JSX/TSX、JSON/JSONC、Shell/Bash、PowerShell、SQL、Java、Go、C#、TOML、YAML、INI、HTML/XML、CSS/SCSS/LESS 等。
- Markdown 代码围栏使用 Prism 进行内部语法着色。

## 即将支持

| 计划 | 目标 |
| --- | --- |
| Parquet 过滤 | 条件过滤与 predicate pushdown，减少无效 row group 解码 |
| Parquet 行组透传 | 保存时直接复制未修改 row group 的压缩字节，避免全文件重编码 |
| Minified JSON 视图 | 单行 JSON 的虚拟结构视图与可折叠树 |
| 文本编辑器增强 | 更长的着色/预览范围、文本内查找与更多语言扩展 |
| macOS 构建补齐 | 通用二进制、签名与 notarization |

## 暂不支持

| 限制 | 说明 |
| --- | --- |
| 文本编辑器大小 | 仅支持 UTF-8，最大 32 MiB |
| 语法着色 / Markdown 预览 | 启用上限为 300,000 字符；超出后仍可编辑，但显示为纯文本 |
| 小 JSON / JSONL 文本模式 | 不提供 JSONL 行级校验、追加记录和折叠；这些能力保留给 mmap 路径 |
| JSON 折叠 | 最大深度 8；文件有未保存修改时暂时禁用 |
| Parquet 保存 | 当前重写并重新编码整个文件 |
| Parquet 嵌套列 | 嵌套 / list 列不可编辑 |
| Parquet 缓存 | 当前固定 64 MB 预算 |
| macOS | v0.1.5 未包含 macOS 包；Apple Silicon 用户可继续使用 v0.1.1 的 arm64 DMG，Intel/universal 构建未提供 |
| 二进制签名 | Windows / Linux 发布包未做代码签名，Windows SmartScreen 可能提示未知发布者 |
| 新建文件 | 首次保存前仅存在于当前会话；未保存关闭会丢失 |

## 技术简介

DataVE 使用 **Tauri 2** 构建桌面外壳，UI 是 **React + TypeScript + Vite**，核心数据处理、文件索引、Parquet 读取和保存全部位于 **Rust** 侧。WebView 不接收完整文件，只接收当前视口需要的行、行范围或单元格。

```text
WebView (React)
  └─ 虚拟化视口 / 编辑器 / Parquet 表格
        │ typed Tauri commands
Rust core
  ├─ mmap-backed JSON / JSONL document
  ├─ 后台行索引 + 折叠索引
  ├─ Rust-owned 折叠区间和可视行映射
  ├─ 编辑覆盖层 + 撤销 / 重做
  ├─ 视口查询与流式搜索
  ├─ Parquet footer / schema / row-group 索引
  ├─ Arrow 列投影 + 64 MB LRU row-group 缓存
  ├─ Parquet 单元格覆盖层 + 重写保存
  ├─ 文本 / 源代码会话
  └─ 临时文件 + fsync + 原子替换
```

### 关键实现

- **Rust 核心**：JSON / JSONL 使用只读 mmap 和后台换行扫描；Parquet 使用 Arrow / Parquet 60 读取 schema、row group 和列投影。
- **虚拟化**：JSONL 行和 Parquet 行都只查询可见范围；自定义滚动条用 JS 数字记录滚动位置，绕开浏览器 DOM 高度上限。
- **编辑模型**：JSON / JSONL 使用行覆盖层和追加记录；Parquet 使用 copy-on-write 单元格覆盖层；文本文件使用普通 textarea 直接编辑。
- **保存安全**：所有格式先写同目录临时文件、flush 并 fsync，再用原子替换覆盖目标文件；文本保存额外处理 Windows 共享占用重试。
- **Markdown**：`marked` 负责 GFM 解析，Prism 负责代码围栏着色，DOMPurify 负责预览 HTML 清理；预览异常时保留最后一次成功内容。
- **单实例**：`tauri-plugin-single-instance` 让第二次启动把文件路径转发给已有窗口。
- **构建配置**：Rust 1.100.1，`profile.release` 开启 LTO、单 codegen unit 和 strip。

### 构建与运行

```powershell
pnpm install
pnpm tauri dev
```

```powershell
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

大文件基准默认忽略，运行方式：

```powershell
$env:DATAVE_BENCH_FILE='F:\DataVE\testdata\bench-1gb.jsonl'
cargo test --manifest-path src-tauri/Cargo.toml --test jsonl_bench -- --ignored --nocapture

$env:DATAVE_BENCH_PARQUET='F:\DataVE\testdata\bench-1gb.parquet'
cargo test --manifest-path src-tauri/Cargo.toml --test parquet_bench -- --ignored --nocapture
```

架构设计与验收记录：

- [架构设计](docs/architecture.md)
- [验收记录](docs/acceptance.md)
- [发布与打包说明](docs/releasing.md)
