# Tauri Integration

This parser crate keeps Tauri optional. The reusable adapter is in
`src/tauri_commands.rs`:

```rust
pub async fn parse_psb(input: String) -> Result<ParseResult, ParseErrorDto>
```

In a Tauri app, expose it with `#[tauri::command]` and register it in the
invoke handler.

## Rust Backend

```rust
use psb_forge::parser::{ParseErrorDto, ParseResult};

#[tauri::command]
async fn parse_psb(input: String) -> Result<ParseResult, ParseErrorDto> {
    psb_forge::tauri_commands::parse_psb(input).await
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![parse_psb])
        .run(tauri::generate_context!())
        .expect("failed to run tauri application");
}
```

The command accepts a local PSB/PSD path and returns the same JSON-compatible
`ParseResult` used by the CLI. On failure it returns `ParseErrorDto`:

```json
{
  "code": "INPUT_FILE_MISSING",
  "section": "Input",
  "offset": 0,
  "message": "Input file does not exist: missing.psb"
}
```

## Frontend Invoke

```ts
import { invoke } from "@tauri-apps/api/core";

export type ParseErrorDto = {
  code: string;
  section: string;
  offset: number;
  message: string;
};

export type LayerNode = {
  id: string;
  name: string;
  visible: boolean;
  opacity: number;
  bbox: { top: number; left: number; bottom: number; right: number };
  sectionDivider?: {
    dividerType: string;
    blendMode: string | null;
    subtype: number | null;
  };
  colors: {
    label: string | null;
    fill: unknown | null;
    stroke: unknown | null;
    text: unknown | null;
  };
  shape: { cornerRadius: number | Record<string, number> | null };
  children: LayerNode[];
};

export type ParseResult = {
  version: number;
  source: { path: string; fileSize: number };
  document: {
    format: string;
    width: number;
    height: number;
    depth: number;
    colorMode: string;
  };
  layers: LayerNode[];
  warnings: ParseErrorDto[];
  errors: ParseErrorDto[];
};

export async function parsePsb(path: string): Promise<ParseResult> {
  try {
    return await invoke<ParseResult>("parse_psb", { input: path });
  } catch (error) {
    const parseError = error as ParseErrorDto;
    throw new Error(
      `${parseError.code} in ${parseError.section} at ${parseError.offset}: ${parseError.message}`,
    );
  }
}
```

The frontend can treat a resolved promise as success. A rejected promise with a
`ParseErrorDto` is a fatal parse failure. Non-fatal parser issues are returned in
`result.warnings`.

## CLI Debugging

Use the CLI to reproduce backend parsing outside Tauri:

```bash
psb-forge parse --input "素材/周末展厅长图.psb" --output target/sample.json
```

For large-file validation and memory reporting:

```bash
psb-forge parse --input "素材/周末展厅长图.psb" --output target/sample.json --metrics-output target/sample-metrics.json
```
