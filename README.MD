# PSB Forge

PSB Forge 是一个 Rust 编写的 Photoshop PSB/PSD 元数据解析器，当前第一版用于在 Tauri 桌面应用后端读取大文件 PSB 的文档信息和图层结构，并输出结构化 JSON。

第一版聚焦“大文件结构化读取”：解析文件头、基础 section、图层记录、Additional Layer Info、图层树、颜色与圆角的尽力识别；不解码像素、不渲染图片、不导出图层资源。

## 当前状态

- Rust 解析核心已完成。
- CLI 调试入口已完成，支持 JSON 输出和性能指标输出。
- Tauri 最小调用 adapter 已完成。
- 已使用样例 `素材/周末展厅长图.psb` 完成大文件验证。
- 当前 Tauri 集成仍为示例级，真实桌面应用端到端 `invoke("parse_psb")` 冒烟测试待后续集成阶段执行。

最新本地验证记录：

```bash
cargo test
cargo run -- parse --input "素材/周末展厅长图.psb" --output target/review-m9.json --metrics-output target/review-m9-metrics.json
```

验证结果摘要：

- 测试：43 个测试通过。
- 样例大小：3,117,166,531 bytes。
- 输出：合法 JSON，`errors = 0`。
- 文档尺寸：1701 x 21840。
- 图层统计：201 个图层，最大深度 4。
- 峰值工作集：6,148,096 bytes，低于 512MB 目标。

## 功能范围

已支持：

- PSB/PSD 文件签名与 header 解析。
- 文档元数据输出：格式、宽度、高度、位深、颜色模式。
- Color Mode Data、Image Resources、Layer and Mask Info、Image Data 的 section 定位与跳过。
- 图层基础字段解析：名称、ID、可见性、透明度、bbox。
- Additional Layer Info 解析：
  - Unicode 图层名。
  - 图层 ID。
  - section divider。
  - 图层颜色标签。
  - 形状填充色、描边色、文本颜色的轻量 descriptor 识别。
  - 形状圆角的轻量 descriptor 识别。
- 图层树还原，输出稳定 `children` 数组。
- 结构化 warning 和 fatal error。
- 大文件流式读取，跳过像素数据和未解析大块数据。

暂不支持：

- 像素解码。
- 图层图片、缩略图、预览图导出。
- PSD/PSB 渲染。
- PSB 编辑。
- 完整 Photoshop 私有 descriptor 覆盖。
- 对所有第三方类 PSD/PSB 文件的完整兼容保证。

## 项目结构

```text
src/
  lib.rs                  # library 入口
  main.rs                 # CLI 入口
  metrics.rs              # 解析耗时、内存和图层统计
  tauri_commands.rs       # Tauri command adapter
  parser/
    mod.rs                # 输出模型、错误模型、parse_psb_file
    binary_reader.rs      # big-endian 读取、offset、section 边界
    header.rs             # PSB/PSD header 解析
    sections.rs           # 顶层 section 定位
    layers.rs             # layer record、Additional Layer Info、图层树
docs/
  requirements.md         # 第一版需求
  task-plan.md            # 任务计划与当前进度
  tauri-integration.md    # Tauri 后端与前端调用示例
  parser-compatibility.md # 兼容性说明
```

## CLI 使用

解析 PSB 并输出到文件：

```bash
cargo run -- parse --input "素材/周末展厅长图.psb" --output target/sample.json
```

解析 PSB 并输出到 stdout：

```bash
cargo run -- parse --input "素材/周末展厅长图.psb"
```

解析并记录性能指标：

```bash
cargo run -- parse --input "素材/周末展厅长图.psb" --output target/sample.json --metrics-output target/sample-metrics.json
```

失败时 CLI 会返回非 0 退出码，并向 stderr 输出结构化错误 JSON：

```json
{
  "code": "INPUT_FILE_MISSING",
  "section": "Input",
  "offset": 0,
  "message": "Input file does not exist: missing.psb"
}
```

## 输出结构

解析成功时输出 `ParseResult`：

```json
{
  "version": 1,
  "source": {
    "path": "file.psb",
    "fileSize": 3117166531
  },
  "document": {
    "format": "PSB",
    "width": 1701,
    "height": 21840,
    "depth": 8,
    "colorMode": "RGB"
  },
  "layers": [],
  "warnings": [],
  "errors": []
}
```

每个图层节点会稳定包含：

- `id`
- `name`
- `visible`
- `opacity`
- `bbox`
- `colors`
- `shape`
- `children`

## Tauri 集成

核心 adapter 位于 `src/tauri_commands.rs`：

```rust
pub async fn parse_psb(input: String) -> Result<ParseResult, ParseErrorDto>
```

在 Tauri 应用中可包装为：

```rust
use psb_forge::parser::{ParseErrorDto, ParseResult};

#[tauri::command]
async fn parse_psb(input: String) -> Result<ParseResult, ParseErrorDto> {
    psb_forge::tauri_commands::parse_psb(input).await
}
```

前端调用示例：

```ts
import { invoke } from "@tauri-apps/api/core";

export async function parsePsb(path: string) {
  return await invoke("parse_psb", { input: path });
}
```

更多完整示例见 `docs/tauri-integration.md`。

## 开发与验证

运行全部测试：

```bash
cargo test
```

构建：

```bash
cargo build
```

大文件验收：

```bash
cargo run -- parse --input "素材/周末展厅长图.psb" --output target/review-m9.json --metrics-output target/review-m9-metrics.json
```

## 设计原则

- 不将完整 PSB 文件读入内存。
- 对像素数据和暂不支持的大块数据使用 seek/skip。
- 对未知或暂不支持的非关键数据记录 warning，而不是中断解析。
- 对致命结构错误返回带 `code`、`section`、`offset`、`message` 的结构化错误。
- 输出模型优先保持稳定，便于 Tauri 前端消费。

## 相关文档

- `docs/requirements.md`：需求说明。
- `docs/task-plan.md`：里程碑、任务拆解和当前进度。
- `docs/tauri-integration.md`：Tauri 调用示例。
- `docs/parser-compatibility.md`：Additional Layer Info 和兼容性说明。
