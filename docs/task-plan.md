# PSB 解析器第一版任务规划

## 1. 规划目标

基于第一版需求，实现一个可被 Tauri 桌面应用调用的 Rust PSB 元数据解析器。第一版优先交付稳定的文档元数据、图层基础信息、图层父子结构和结构化错误输出。

## 2. 技术边界

- 语言：Rust。
- 调用方式：Tauri 通过 Rust 后端命令调用解析核心。
- 可选入口：保留 CLI 用于调试、自动化测试和批处理验收。
- 输出：JSON 文件或 stdout。
- 解析策略：流式读取、按 section 定位、跳过像素数据。
- 内存目标：512MB 以内。
- 样例验收文件：`周末展厅长图.psb`。

## 3. 总体模块设计

```mermaid
flowchart TD
    A[Tauri Frontend] --> B[Tauri Command]
    B --> C[Parser Core]
    O[Optional Rust CLI] --> C
    C --> P[Parse Command]
    P --> D[Binary Reader]
    D --> E[Header Parser]
    D --> F[Color Mode Data Skipper]
    D --> G[Image Resources Parser]
    D --> H[Layer And Mask Parser]
    H --> I[Layer Record Parser]
    I --> J[Additional Layer Info Parser]
    J --> K[Layer Tree Builder]
    K --> L[JSON Serializer]
    J --> M[Warning Collector]
    D --> N[Error Context]
```

## 4. 数据流

```mermaid
sequenceDiagram
    participant Frontend as Tauri Frontend
    participant Command as Tauri Command
    participant Parser as PSB Parser
    participant File as PSB File

    Frontend->>Command: invoke parse_psb(file_path)
    Command->>Parser: parse(file_path)
    Parser->>File: read header
    Parser->>File: skip color mode data
    Parser->>File: read image resources
    Parser->>File: read layer and mask info
    Parser->>File: skip channel pixel data
    Parser->>Parser: build layer tree
    Parser-->>Command: ParseResult
    Command-->>Frontend: JSON or structured error
```

## 5. 里程碑计划

### M1：解析核心与数据模型

目标：建立可被 Tauri 命令和可选 CLI 复用的解析核心，以及 JSON 输出骨架。

任务：

1. 建立 `parser` library 模块。
2. 定义 `ParseResult`、`DocumentInfo`、`LayerNode`、`LayerColors`、`ShapeInfo`。
3. 定义 `ParseWarning` 和 `ParseError`。
4. 提供 `parse_psb_file(path)` 核心函数。
5. 提供可选 CLI 参数解析，支持 `--input`、`--output`。
6. 支持 stdout 输出。

验收：

- Tauri 命令或 CLI 可以读取输入路径。
- 可以输出固定结构的 JSON。
- 缺少输入文件时返回结构化错误。

### M2：二进制读取基础设施

目标：建立适合 PSB 大文件的读取能力。

任务：

1. 实现 big-endian 读取工具。
2. 支持 `u8`、`u16`、`u32`、`i16`、`i32`、`u64` 读取。
3. 实现 offset 跟踪。
4. 实现 `skip_exact` 和 section 边界校验。
5. 为读取错误附加 `offset` 和 `section`。
6. 添加整数溢出检查。

验收：

- 读取器可以准确报告当前位置。
- section 长度越界时返回明确错误。
- 跳过大块数据时不分配对应大小内存。

### M3：PSB Header 解析

目标：完成文件格式和画布元数据解析。

任务：

1. 校验文件签名 `8BPS`。
2. 校验版本，识别 PSB。
3. 读取通道数、画布高度、画布宽度、位深、颜色模式。
4. 将颜色模式映射为可读字符串。
5. 输出 `document` JSON。

验收：

- 能从样例 PSB 读取画布尺寸。
- 非 PSD/PSB 文件返回 `INVALID_SIGNATURE`。
- 非 PSB 文件可以返回 warning 或明确格式字段。

### M4：基础 Section 定位

目标：按 PSD/PSB 文件结构定位主要 section。

任务：

1. 读取并跳过 Color Mode Data。
2. 读取 Image Resources 长度。
3. 读取 Layer and Mask Info 长度。
4. 跳过 Image Data。
5. 针对 PSB 使用 8 字节长度字段。

验收：

- 可以完整走过样例文件的主要 section。
- 未解析的大块数据通过 seek/skip 跳过。
- section 长度异常时返回 `INVALID_SECTION_LENGTH`。

### M5：Layer Record 基础解析

目标：读取图层基础记录。

任务：

1. 读取 layer count。
2. 读取每个 layer record 的 bbox。
3. 读取 channel 信息和 channel data 长度。
4. 读取 blend mode signature 和 blend mode key。
5. 读取 opacity。
6. 读取 clipping、flags、extra data length。
7. 从 flags 解析 visible。
8. 读取基础 Pascal 图层名。
9. 跳过 channel image data。

验收：

- 可以得到样例文件中的图层数量。
- 每个图层至少包含 name、visible、opacity、bbox。
- 不读取 channel pixel data 到内存。

### M6：Additional Layer Info 解析

目标：解析第一版需要的关键图层扩展信息。

任务：

1. 实现 Additional Layer Info 循环读取。
2. 识别 Unicode 图层名。
3. 识别图层 ID。
4. 识别 section divider，用于还原父子层级。
5. 识别图层颜色标签。
6. 尝试解析形状填充和描边颜色。
7. 尝试解析文本颜色。
8. 尝试解析圆角矩形属性。
9. 对未知 key 记录 warning。

验收：

- Unicode 图层名优先于 Pascal 名称。
- 父子层级信息可以用于构建树。
- 颜色和圆角无法解析时返回 `null`，并给出 warning。
- 未知 key 不导致解析失败。

### M7：图层树构建

目标：将 Photoshop 图层记录还原为父子层级。

任务：

1. 分析 layer record 顺序和 section divider 语义。
2. 构建栈式图层树还原逻辑。
3. 标记普通图层和层级边界记录。
4. 过滤或保留 section boundary，根据 JSON 输出策略统一处理。
5. 保证输出 `children` 数组稳定存在。

验收：

- 输出层次化 `layers`。
- 图层面板中的组能作为父节点。
- 普通图层出现在正确父级下。
- 空组输出空 `children`。

### M8：错误码与 Warning 规范化

目标：统一错误和 warning 的结构。

任务：

1. 定义错误码枚举。
2. 定义 warning 码枚举。
3. 所有 parser 错误附加 section。
4. 所有 parser 错误附加 offset。
5. Tauri 命令将错误转换为可序列化 DTO。
6. 可选 CLI 根据结果设置进程退出码。

实现边界：M8 提供可编译的 Rust command adapter，签名为 `parse_psb(input: String) -> Result<ParseResult, ParseErrorDto>`，负责把 parser 错误转换为 DTO；完整 Tauri 宏注册和前端 `invoke("parse_psb")` 示例在 M10 完成。

验收：

- 致命错误 JSON 包含 `code`、`section`、`offset`、`message`。
- warning JSON 包含 `code`、`section`、`offset`、`message`。
- Tauri 前端可以根据返回结果判断成功或失败。
- CLI 使用方可以根据退出码判断成功或失败。

### M9：大文件验证

目标：验证 3GB+ 样例和 5GB 目标下的解析策略。

任务：

1. 使用 `周末展厅长图.psb` 执行解析。
2. 记录解析耗时。
3. 记录峰值内存。
4. 检查输出 JSON 是否完整。
5. 针对性能瓶颈优化 skip 和 buffer 策略。

验收：

- 样例文件可以完成解析。
- 内存目标控制在 512MB 以内。
- 不出现因大文件长度导致的整数溢出。

可重复验证命令：

```bash
psb-forge parse --input "素材/周末展厅长图.psb" --output target/sample-m9.json --metrics-output target/sample-m9-metrics.json
```

`--metrics-output` 会输出耗时、峰值工作集内存、512MB 目标是否达标、图层树统计、warning/error 数量。

### M10：Tauri 调用示例

目标：提供 Tauri 侧最小集成方式。

任务：

1. 编写 Tauri `#[tauri::command]` 调用示例。
2. 支持传入 PSB 路径。
3. 支持返回 `ParseResult` JSON。
4. 支持返回结构化错误 DTO。
5. 前端提供 `invoke("parse_psb")` 示例。
6. 可选保留 CLI stdout/output 文件示例。

验收：

- Tauri 前端能调用解析器。
- 成功时拿到 JSON。
- 失败时拿到结构化错误。

实现产物：

- `src/tauri_commands.rs` 提供可复用的 `parse_psb(input: String) -> Result<ParseResult, ParseErrorDto>` adapter。
- `docs/tauri-integration.md` 提供后端 `#[tauri::command]` 注册示例、前端 `invoke("parse_psb")` 示例、结构化错误处理示例和 CLI 调试命令。

## 6. 当前实现进度

更新时间：2026-05-28。

总体状态：第一版解析核心、CLI 调试入口、结构化错误/warning、真实大文件验证能力和 Tauri 最小集成示例均已完成。当前剩余风险主要是 M10 仍停留在集成示例层面，尚未在真实 Tauri 应用中执行端到端 `invoke("parse_psb")` 冒烟测试。

| 里程碑 | 状态 | 实现与验证摘要 |
| --- | --- | --- |
| M1 解析核心与数据模型 | 已完成 | 已建立 `parser` library 模块、JSON 输出模型、`parse_psb_file(path)` 核心函数和 CLI `--input`/`--output` 输出能力。 |
| M2 二进制读取基础设施 | 已完成 | 已实现 big-endian 读取、offset 跟踪、section 边界校验、`skip_exact` 和整数溢出检查；单元测试覆盖读取、跳过、越界和 EOF 场景。 |
| M3 PSB Header 解析 | 已完成 | 已校验签名与版本，读取画布尺寸、位深和颜色模式；支持 PSD 非 PSB warning。 |
| M4 基础 Section 定位 | 已完成 | 已按 PSD/PSB section 顺序读取或跳过 Color Mode Data、Image Resources、Layer and Mask Info 和 Image Data；PSB 使用 8 字节长度字段。 |
| M5 Layer Record 基础解析 | 已完成 | 已解析 layer count、bbox、channel 信息、opacity、visible、Pascal 名称，并跳过 channel image data。 |
| M6 Additional Layer Info 解析 | 已完成 | 已解析 Unicode 名称、图层 ID、section divider、颜色标签，并对颜色、文本颜色、圆角 descriptor 做尽力解析；未知 key 写入 warning。 |
| M7 图层树构建 | 已完成 | 已基于 section divider 用栈式逻辑还原父子层级，过滤边界记录，保证所有节点稳定输出 `children`；测试覆盖普通组、嵌套组、空组和异常边界。 |
| M8 错误码与 Warning 规范化 | 已完成 | `ParseError`、`ParseWarning` 和 `ParseErrorDto` 均包含 `code`、`section`、`offset`、`message`；CLI 失败返回非 0 退出码并输出结构化 JSON。 |
| M9 大文件验证 | 已完成 | 已使用 `素材/周末展厅长图.psb` 重新执行解析，文件大小 3,117,166,531 bytes，输出 JSON 合法，`errors = 0`，峰值工作集 6,148,096 bytes，低于 512MB 目标。 |
| M10 Tauri 调用示例 | 已完成示例 | `src/tauri_commands.rs` 提供可复用 adapter，`docs/tauri-integration.md` 提供后端 `#[tauri::command]` 注册、前端 `invoke("parse_psb")`、错误处理和 CLI 调试示例；真实 Tauri app 端到端联调待后续集成阶段执行。 |

最新验证记录：

```bash
cargo test
cargo run -- parse --input "素材/周末展厅长图.psb" --output target/review-m9.json --metrics-output target/review-m9-metrics.json
```

验证结果：

- `cargo test`：43 个测试通过。
- M9 样例解析：退出码 0，输出 `target/review-m9.json` 和 `target/review-m9-metrics.json`。
- M9 指标：耗时 279ms，峰值工作集 6,148,096 bytes，`memoryTargetMet = true`，图层总数 201，最大层级深度 4，warnings 1994，errors 0。

## 7. 建议实现顺序

1. M1 解析核心与数据模型。
2. M2 二进制读取基础设施。
3. M3 Header 解析。
4. M4 Section 定位。
5. M5 Layer Record 基础解析。
6. M7 图层树构建。
7. M6 Additional Layer Info 增强解析。
8. M8 错误与 warning 规范化。
9. M9 大文件验证。
10. M10 Tauri 示例。

说明：建议先完成基础图层树，再补颜色、圆角等复杂扩展字段。这样可以尽早拿到可验收的 JSON 主干。

## 8. 测试计划

### 8.1 单元测试

- big-endian 读取。
- offset 跟踪。
- section 跳过。
- header 解析。
- layer record 字段解析。
- Additional Layer Info key 跳过。
- 图层树构建。

### 8.2 集成测试

- 使用小型构造 PSD/PSB fixture 测试基本结构。
- 使用 `周末展厅长图.psb` 测试真实大文件。
- 使用更多真实 PSB fixture 固化 Additional Layer Info 的 4 字节/8 字节长度兼容路径，详见 `docs/parser-compatibility.md`。
- 使用错误文件测试错误码：
  - 空文件。
  - 非 PSB 文件。
  - 截断文件。
  - section 长度异常文件。

### 8.3 性能测试

- 记录解析耗时。
- 记录峰值内存。
- 验证 channel image data 未被整体读入内存。

## 9. 风险与应对

| 风险 | 影响 | 应对 |
| --- | --- | --- |
| Additional Layer Info descriptor 复杂 | 颜色、圆角可能无法完整解析 | 第一版使用尽力解析，失败返回 `null` 和 warning |
| 第三方 PSB 结构差异 | 图层树可能不完整 | 优先 Photoshop PSB，兼容成本低的变体后续补充 |
| Additional Layer Info 长度字段存在 4 字节/8 字节变体 | block 边界误判可能导致后续 key 错位 | PSB 下同时评估 4 字节和 8 字节候选边界，并用更多真实 fixture 固化 |
| 大文件导致内存峰值过高 | Tauri 桌面应用调用不稳定 | 严格使用 seek/skip，避免读取像素数据 |
| PSB 长度字段处理错误 | 解析 offset 错乱 | 所有长度使用 `u64`，并做边界校验 |
| 图层顺序与层级边界语义复杂 | 树结构错误 | 为图层树构建单独做 fixture 和快照测试 |

## 10. 第一版完成定义

- Rust 解析核心可以被 Tauri 后端命令调用。
- 可以解析 `周末展厅长图.psb`。
- 可以输出合法 JSON。
- JSON 包含文档元数据和层次化图层树。
- 图层基础字段满足第一版需求。
- 可选复杂字段无法解析时有 `null` 和 warning。
- 致命错误有结构化错误信息。
- 大文件解析不读取完整文件，内存目标满足 512MB。
