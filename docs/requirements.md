# PSB 解析器第一版需求文档

## 1. 项目背景

项目需要实现一个 PSB 文件解析器，用于 Tauri 桌面应用中解析 Photoshop 大文档格式文件，读取文档元数据和图层结构，并返回结构化 JSON 数据。

第一版重点解决“大文件 PSB 的结构化读取”问题，不进行像素解码，不导出图片资源。

## 2. 目标

- 支持 Tauri 通过 Rust 后端命令调用解析器。
- 输入 PSB 文件路径，输出 JSON。
- 支持最大 5GB 的 PSB 文件。
- 解析过程内存占用目标控制在 512MB 以内。
- 输出层次化图层树，保留 Photoshop 图层面板中的父子层级关系。
- 对未知或暂不支持的数据块跳过并返回 warning，避免因为非关键数据导致整体解析失败。

## 3. 用户与使用场景

### 3.1 主要用户

- Tauri 桌面应用。
- 应用开发者或后续业务模块，用于读取 PSB 的图层结构和基础元数据。

### 3.2 核心场景

1. Tauri 前端选择或接收一个 PSB 文件路径。
2. Tauri Rust 后端调用 PSB 解析核心。
3. 解析器按流式方式读取 PSB 文件。
4. 解析器输出 JSON。
5. Tauri 前端接收 JSON 并展示图层树、图层属性或用于后续业务处理。

## 4. 范围

### 4.1 第一版范围内

- PSB 文件头解析。
- 文档基础元数据解析：
  - 文件格式。
  - 画布宽度。
  - 画布高度。
  - 位深。
  - 颜色模式。
- 图层树解析：
  - 图层名。
  - 父子层级。
  - 是否可见。
  - 透明度。
  - 图层颜色信息。
  - 形状图层圆角信息。
- 颜色信息尽力解析：
  - 图层面板颜色标签。
  - 形状填充颜色。
  - 形状描边颜色。
  - 文本颜色。
- 圆角信息尽力解析：
  - 主要针对形状图层的圆角矩形属性。
  - 无法稳定识别时返回 `null`，并写入 warning。
- 错误和 warning 结构化返回。
- 使用提供的样例文件 `周末展厅长图.psb` 作为第一版验收样例之一。

### 4.2 第一版范围外

- 不解码像素数据。
- 不导出图层图片、缩略图或预览图。
- 不渲染 PSD/PSB。
- 不编辑 PSB 文件。
- 不保证完整解析所有 Photoshop 私有 descriptor。
- 不强制兼容所有第三方工具导出的类 PSD/PSB 文件。

## 5. 输入与输出

### 5.1 输入

Tauri Rust 后端命令接收本地 PSB 文件路径，并调用解析核心。解析核心也可以提供 CLI 入口，便于调试、自动化测试和批处理验收。

建议 Tauri 命令形式：

```rust
#[tauri::command]
async fn parse_psb(input: String) -> Result<ParseResult, ParseErrorDto>
```

可选 CLI 命令格式：

```bash
psb-forge parse --input "file.psb" --output "result.json"
```

如果使用 CLI 且未传入 `--output`，解析结果输出到 stdout。

### 5.2 输出

输出格式为 JSON，采用层次化结构。

示例结构：

```json
{
  "version": 1,
  "source": {
    "path": "file.psb",
    "fileSize": 3117166531
  },
  "document": {
    "format": "PSB",
    "width": 0,
    "height": 0,
    "depth": 8,
    "colorMode": "RGB"
  },
  "layers": [
    {
      "id": "1",
      "name": "VI",
      "visible": true,
      "opacity": 255,
      "colors": {
        "label": null,
        "fill": null,
        "stroke": null,
        "text": null
      },
      "shape": {
        "cornerRadius": null
      },
      "children": []
    }
  ],
  "warnings": [],
  "errors": []
}
```

## 6. 字段要求

### 6.1 文档字段

| 字段 | 类型 | 必填 | 说明 |
| --- | --- | --- | --- |
| `format` | string | 是 | 文件格式，第一版主要为 `PSB` |
| `width` | number | 是 | 画布宽度 |
| `height` | number | 是 | 画布高度 |
| `depth` | number | 是 | 位深 |
| `colorMode` | string | 是 | 颜色模式 |

### 6.2 图层字段

| 字段 | 类型 | 必填 | 说明 |
| --- | --- | --- | --- |
| `id` | string | 是 | 图层 ID，优先使用文件内图层 ID，否则生成稳定 ID |
| `name` | string | 是 | 图层名称 |
| `visible` | boolean | 是 | 图层是否可见 |
| `opacity` | number | 是 | 图层透明度，范围 0-255 |
| `colors.label` | string/null | 是 | 图层面板颜色标签 |
| `colors.fill` | object/null | 是 | 形状填充颜色 |
| `colors.stroke` | object/null | 是 | 形状描边颜色 |
| `colors.text` | object/null | 是 | 文本颜色 |
| `shape.cornerRadius` | number/object/null | 是 | 圆角信息，无法识别时为 `null` |
| `children` | array | 是 | 子图层列表 |

## 7. 错误与 Warning

### 7.1 Warning 策略

遇到以下情况时不终止解析，应记录 warning：

- 未知 section。
- 暂不支持的 Additional Layer Info key。
- 可选字段解析失败。
- 无法稳定识别的颜色、圆角、文本样式等 descriptor。
- 第三方导出文件存在非标准结构但可继续解析。

Warning 示例：

```json
{
  "code": "UNSUPPORTED_LAYER_INFO_KEY",
  "section": "AdditionalLayerInfo",
  "offset": 123456,
  "message": "Unsupported additional layer info key: vmsk"
}
```

### 7.2 Error 策略

遇到以下情况时可以终止解析并返回错误：

- 文件签名不是 PSD/PSB。
- PSB header 不合法。
- section 长度越界。
- 文件提前结束。
- 关键结构损坏，导致图层记录无法继续定位。

Error 示例：

```json
{
  "code": "UNEXPECTED_EOF",
  "section": "LayerAndMaskInfo",
  "offset": 123456,
  "message": "Unexpected end of file while reading layer record"
}
```

## 8. 非功能需求

### 8.1 性能与内存

- 最大文件大小目标：5GB。
- 内存占用目标：512MB 以内。
- 不允许将完整 PSB 文件读入内存。
- 像素数据和暂不解析的大块数据必须通过 seek 或分段跳过。

### 8.2 兼容性

- 优先兼容 Photoshop 原生 PSB。
- 如果实现成本较小，可以兼容 Photopea、Krita 等工具导出的 PSD/PSB 变体。
- 对兼容性差异采用 warning 机制记录。

### 8.3 可维护性

- 解析器应按 section 拆分模块。
- 二进制读取、错误上下文、JSON 输出模型应相互独立。
- Additional Layer Info 应按 key 注册解析逻辑，便于后续扩展。

## 9. 验收标准

- 能解析样例文件 `周末展厅长图.psb` 并输出合法 JSON。
- JSON 中包含文档画布尺寸。
- JSON 中包含层次化图层树。
- 图层名、父子层级、可见性、透明度字段可用。
- 颜色、圆角字段按支持情况返回真实值或 `null`。
- 无法解析的可选信息会写入 warning。
- 未知 section 不导致程序崩溃。
- 致命错误包含 `offset`、`section`、`code`、`message`。
- 解析 3GB 以上样例时不读取完整文件到内存，内存目标不超过 512MB。

## 10. 已知风险

- PSD/PSB 的颜色、文本样式、形状圆角信息可能位于复杂 descriptor 中，第一版只能尽力解析。
- 图层树还原依赖 section divider 等 Photoshop 图层记录，第三方导出文件可能存在差异。
- 大文件解析必须严格处理长度字段和 seek，避免整数溢出和内存峰值过高。
