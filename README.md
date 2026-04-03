# PDFBMMK: 多模态 PDF 章节提取与书签写入工具

`pdfbmmk` 是一个基于 Rust 开发的智能 PDF 工具，结合多模态大模型（如 gemini-3-flash-preview）能力，能够精准识别 PDF 中的目录结构，并自动计算物理页码偏移量，最终将层级书签写入 PDF 文件中。

## 核心特性

- **多模态视觉解析**：不再依赖脆弱的纯文本提取，通过 `pdftoppm` 将页面渲染为图像，让大模型“看见”排版、缩进和页码，彻底解决乱码和结构混淆问题。
- **自动偏移计算**：通过识别正文页面的逻辑页码，自动计算物理页码与目录页码之间的偏移量（Offset）。
- **层级书签写入**：支持無限层级的书签嵌套，并自动更新 PDF 的 Catalog 以便在打开时默认显示书签栏。
- **Unicode 支持**：采用 UTF-16BE + BOM 编码写入书签，确保中文及特殊字符在所有 PDF 阅读器中均能正常显示。
- **高分辨率渲染**：默认 400 DPI 高清采样，并在图片过大时自动降级至 150 DPI 以适配 API 限制。

## 环境要求

1. **System**: Linux (建议使用 Ubuntu/Debian)
2. **Dependencies**:
   - `pdftoppm`: 属于 `poppler-utils` 包，用于 PDF 页面渲染。
   - `Rust`: 用于运行宿主程序。
   - `Bun`: 用于运行多模态 API 后端。
3. **API Backend**: 需配置 Vercel AI SDK 并接入支持 Vision 的模型（如 gemini-3-flash-preview）。

## 快速开始

### 1. 启动 API 后端
进入 `ai_api` 目录，配置 API Key，并启动后端服务：

#### 配置 API Key
在 `ai_api` 目录下创建 `.env` 文件，并填写你的 Google API Key：
```bash
GOOGLE_GENERATIVE_AI_API_KEY=你的_API_KEY
```
或者在启动前通过环境变量设置：
```bash
export GOOGLE_GENERATIVE_AI_API_KEY=你的_API_KEY
```

#### 启动服务
默认服务运行在 `http://localhost:6000`：
```bash
bun index.ts
```

### 2. 提取章节信息 (Extract)
使用多模态能力分析 PDF 目录并生成中继 JSON 文件：
```bash
cargo run -- extract --input "path/to/book.pdf" --output "chapters.json"
```

### 3. 写入书签 (Write)
根据 JSON 文件中的信息，将层级书签正式写入 PDF：
```bash
cargo run -- write --input "path/to/book.pdf" --chapters "chapters.json" --output "book_with_bookmarks.pdf"
```

## JSON 数据格式说明

`chapters.json` 示例：
```json
[
  {
    "level": 1,
    "chapterNumber": "第一章",
    "title": "复分析基础",
    "logicalPage": 10,
    "physicalPage": 18
  },
  {
    "level": 2,
    "chapterNumber": "1.1",
    "title": "复数与极坐标",
    "logicalPage": 12,
    "physicalPage": 20
  }
]
```

## 命令行参数

### `extract` 子命令
- `-i, --input`: 输入 PDF 路径
- `-o, --output`: 输出 JSON 路径 (默认 `chapters.json`)
- `-a, --api-base`: API 服务器地址 (默认 `http://localhost:6000`)

### `write` 子命令
- `-i, --input`: 输入 PDF 路径
- `-c, --chapters`: 输入 JSON 路径 (默认 `chapters.json`)
- `-o, --output`: 输出带书签的 PDF 路径

## 开发说明

- 本项目使用 `lopdf` 进行 PDF 结构操作。
- 书签编码逻辑位于 `utf8_to_pdf_utf16be` 函数中，确保了跨平台兼容性。
