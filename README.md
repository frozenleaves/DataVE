# DataVE

[简体中文](README.md) | [English](README_en.md)

DataVE 是一个跨平台、内存可控的大文件 JSON / JSONL / Parquet 查看与编辑器。

当前版本已经完成第一条可用产品链路：

- Tauri 2 桌面外壳，React + TypeScript 前端
- Typora 风格极简布局：菜单栏、文件侧栏、全宽编辑区
- 多文件会话，按文件保存未保存状态
- Rust 核心使用只读内存映射读取大文件
- 小型 JSON / JSONL（≤ 2 MiB）以普通文本编辑器打开，可直接光标编辑
- 较大的 JSON / JSONL 使用 mmap 虚拟化行索引与视口
- JSON / JSONL 虚拟化行视图、行号与语法着色
- 有深度上限的 JSON 对象/数组折叠，Rust 维护折叠区间和可视行映射
- 流式全文件搜索与结果跳转
- JSON / JSONL 行编辑、删除；JSONL 追加记录
- 流式写入临时文件，fsync 后原子替换
- Parquet 表头、Schema、行组元数据读取
- Parquet 虚拟表格、行组导航
- Parquet 列投影、列选择器、可拖拽列宽
- 64 MB 有界 LRU 行组解码缓存
- Parquet 单元格编辑覆盖层、撤销/重做、流式重写保存
- 普通文本 / 源代码文件编辑器：UTF-8、光标编辑、Tab 缩进、虚拟化行号、`Ctrl+S` 原子保存
- Prism 语法着色，覆盖 Python、C/C++、Rust、JS/TS、JSON、Shell、SQL、Java、Go、C#、TOML、YAML、CSS 等
- Markdown 标题、粗体、斜体、删除线、行内代码、代码块、链接、列表、引用等语法着色
- Markdown 源码 / 预览 / 左右对照三种视图，编辑实时同步预览
- 未闭合代码块、临时语法错误不会让整个预览失效；渲染异常时保留上一次可用内容
- 支持资源管理器右键“以 DataVE 打开”传入的文件参数
- 已运行实例会接收新的文件打开请求，不会重复启动窗口
- 支持新建空白文件，首次保存时由用户选择路径
- 新建文件默认保存目录为最近打开文件所在目录
- 支持把文件直接拖拽到窗口中打开，支持多文件拖拽
- 左侧文件列表宽度可拖拽调整
- 下方记录 / 单元格编辑区高度可拖拽调整
- JSON / JSONL / Parquet / 文本保存均使用原子替换

Parquet 的过滤条件下推、未修改行组字节级透传和更细粒度缓存是后续优化方向。

## 发布 v0.1.4

发布页：<https://github.com/frozenleaves/DataVE/releases/tag/v0.1.4>

- Windows x64：`DataVE.exe`、NSIS 安装包、便携 ZIP
- Linux x64：AppImage、DEB
- 新增 Markdown 源码 / 预览 / 左右对照视图，编辑实时同步
- 新增新建文件功能，首次保存时选择路径，默认使用最近打开文件目录
- 小 JSON / JSONL（≤ 2 MiB）自动使用普通文本编辑器
- 本版本不包含 macOS 包；Apple Silicon 用户可继续使用 v0.1.1 的 DMG

产物默认输出到 `release/v0.1.4/`。打包和签名说明见 [docs/releasing.md](docs/releasing.md)。

## 界面

- 顶部只有 `文件 / 编辑 / 查找`，`文件` 菜单中提供 `新建文件`（Ctrl+N）
- 左侧显示打开的文件、大小、行数和未保存标记
- 主区域是虚拟化 JSON / JSONL 行视图，带行号和语法着色
- 小 JSON / JSONL 自动进入普通文本编辑器，可直接移动光标编辑
- 自定义虚拟滚动条，支持数百万行而不会触发浏览器原生高度上限
- JSON 折叠箭头位于左侧 gutter，可折叠对象/数组区间
- 双击行进行编辑或删除
- TXT、Python、C/C++、Rust、JS/TS、Markdown 等文本/源代码文件以普通编辑器打开，可直接用光标编辑
- 文本/源代码编辑器带左侧行号，行号随滚动虚拟化，不影响大文件性能
- 文本/源代码按扩展名自动选择语法着色；Markdown 标记也会着色
- Markdown 文件右上角提供 `源码 / 预览 / 对照` 切换；对照模式左侧编辑、右侧实时渲染
- 文件拖入窗口时显示“松开以打开文件”，松开后自动打开
- 左侧列表与下方编辑区都提供拖拽手柄，可调整宽度 / 高度
- Parquet 以虚拟化表格打开，表头显示 Schema 类型
- `列` 控制需要解码和显示的 Parquet 列
- Parquet 列宽可拖拽调整
- 单击 Parquet 单元格查看完整内容，可复制或继续编辑
- `行组` 可跳转到任意 Parquet 行组，并显示行数和压缩大小
- 双击 Parquet 单元格直接编辑；空输入表示 `null`
- Parquet 状态栏显示当前行组缓存大小
- `Ctrl+F` 打开查找栏；`F3` / `Shift+F3` 在命中项之间跳转

## 架构

```text
WebView (React)
  └─ 虚拟化视口 / 编辑 UI
        │ typed Tauri commands
Rust core
  ├─ mmap-backed JSON / JSONL document
  ├─ 后台行索引 + 折叠索引
  ├─ Rust 维护的折叠区间和可视行映射
  ├─ 编辑覆盖层 + 撤销/重做
  ├─ 视口查询
  ├─ Parquet footer / schema / row-group 索引
  ├─ Parquet 单元格覆盖层 + 撤销/重做
  ├─ 纯文本 / 源代码会话
  └─ 流式原子保存
```

前端不会接收整个文件。Rust 只返回当前可见行/行范围。

## 环境要求

- Rust stable（64 位）
- Node.js LTS
- pnpm
- Tauri 2 平台依赖：
  - Windows：WebView2
  - macOS：Xcode Command Line Tools
  - Linux：WebKitGTK 4.1 及相关系统库

## 开发

```powershell
pnpm install
pnpm tauri dev
```

仓库包含 exFAT 安全的 pnpm 配置（`nodeLinker: hoisted`），因为开发盘不支持符号链接。

## 本机实测

以下为开发机观测值，不构成性能保证：

- 1 GB JSONL，6,225,008 行：打开 0 ms，首屏 32 ms，完整行索引 1.82 s
- 1 GB Parquet，12,000,000 行，184 个行组：打开 4 ms，首屏 56 ms，中间跳转 29 ms，缓存命中 0 ms，末尾跳转 10 ms，行组缓存 15.5 MB

## 检查

```powershell
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

大文件基准默认被忽略：

```powershell
$env:DATAVE_BENCH_FILE='F:\DataVE\testdata\bench-1gb.jsonl'
cargo test --manifest-path src-tauri/Cargo.toml --test jsonl_bench -- --ignored --nocapture

$env:DATAVE_BENCH_PARQUET='F:\DataVE\testdata\bench-1gb.parquet'
cargo test --manifest-path src-tauri/Cargo.toml --test parquet_bench -- --ignored --nocapture
```

## 当前限制

- 行编辑会拒绝原始换行字符
- JSON 编辑目前是行级编辑；单行 minified JSON 的虚拟结构视图尚未实现
- JSON 折叠深度最多 8 层，文档有未保存修改时暂时禁用
- JSON / JSONL 小型文件阈值为 2 MiB；低于该值使用普通文本编辑器，超过后使用 mmap 引擎
- 小 JSON / JSONL 的文本模式不提供原 JSONL 行校验、追加记录和折叠功能
- 新建文件在首次保存前只存在于当前会话中；未保存关闭会丢失内容
- 超过 64 KiB 的行只显示截断预览，暂不支持行内编辑
- Parquet 保存目前会重写并重新编码整个文件；未修改行组字节级透传仍在后续计划中
- Parquet 当前按列投影，并使用固定 64 MB 的 LRU 缓存；过滤和页级缓存仍在后续计划中
- Parquet 编辑支持标量且可转换的列类型；嵌套/list 列暂不可编辑
- 普通文本 / 源代码编辑器目前限制 UTF-8 文件且最大 32 MiB；超过限制会拒绝打开
- 语法着色只对 300,000 字符以内的文本启用；更大文件仍可编辑，但显示为纯文本
- Markdown 预览同样限制为 300,000 字符；预览中的 HTML 会经过 DOMPurify 清理

架构设计见 [docs/architecture.md](docs/architecture.md)，交付范围和已知限制见 [docs/acceptance.md](docs/acceptance.md)。
