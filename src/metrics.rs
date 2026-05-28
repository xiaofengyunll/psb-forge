use std::path::Path;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::parser::{LayerNode, ParseError, ParseResult, parse_psb_file};

pub const MEMORY_TARGET_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MeasuredParseResult {
    pub result: ParseResult,
    pub metrics: ParseMetricsReport,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ParseMetricsReport {
    pub source: MetricsSource,
    pub elapsed_ms: u128,
    pub peak_working_set_bytes: Option<u64>,
    pub memory_target_bytes: u64,
    pub memory_target_met: Option<bool>,
    pub document: MetricsDocument,
    pub layers: MetricsLayerSummary,
    pub warnings: usize,
    pub errors: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MetricsSource {
    pub path: String,
    pub file_size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MetricsDocument {
    pub format: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MetricsLayerSummary {
    pub top_level_count: usize,
    pub total_count: usize,
    pub max_depth: usize,
}

pub fn parse_psb_file_measured(path: impl AsRef<Path>) -> Result<MeasuredParseResult, ParseError> {
    let started_at = Instant::now();
    let result = parse_psb_file(path)?;
    let elapsed_ms = started_at.elapsed().as_millis();
    let peak_working_set_bytes = peak_working_set_bytes();
    let metrics = ParseMetricsReport::from_result(&result, elapsed_ms, peak_working_set_bytes);

    Ok(MeasuredParseResult { result, metrics })
}

impl ParseMetricsReport {
    pub fn from_result(
        result: &ParseResult,
        elapsed_ms: u128,
        peak_working_set_bytes: Option<u64>,
    ) -> Self {
        Self {
            source: MetricsSource {
                path: result.source.path.clone(),
                file_size: result.source.file_size,
            },
            elapsed_ms,
            peak_working_set_bytes,
            memory_target_bytes: MEMORY_TARGET_BYTES,
            memory_target_met: peak_working_set_bytes
                .map(|peak_working_set_bytes| peak_working_set_bytes <= MEMORY_TARGET_BYTES),
            document: MetricsDocument {
                format: result.document.format.clone(),
                width: result.document.width,
                height: result.document.height,
            },
            layers: MetricsLayerSummary {
                top_level_count: result.layers.len(),
                total_count: total_layer_count(&result.layers),
                max_depth: max_layer_depth(&result.layers),
            },
            warnings: result.warnings.len(),
            errors: result.errors.len(),
        }
    }
}

fn total_layer_count(layers: &[LayerNode]) -> usize {
    layers
        .iter()
        .map(|layer| 1 + total_layer_count(&layer.children))
        .sum()
}

fn max_layer_depth(layers: &[LayerNode]) -> usize {
    layers
        .iter()
        .map(|layer| 1 + max_layer_depth(&layer.children))
        .max()
        .unwrap_or(0)
}

#[cfg(windows)]
fn peak_working_set_bytes() -> Option<u64> {
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};

    type Bool = i32;
    type Dword = u32;
    type Handle = *mut c_void;

    #[repr(C)]
    #[allow(non_snake_case)]
    struct ProcessMemoryCounters {
        cb: Dword,
        PageFaultCount: Dword,
        PeakWorkingSetSize: usize,
        WorkingSetSize: usize,
        QuotaPeakPagedPoolUsage: usize,
        QuotaPagedPoolUsage: usize,
        QuotaPeakNonPagedPoolUsage: usize,
        QuotaNonPagedPoolUsage: usize,
        PagefileUsage: usize,
        PeakPagefileUsage: usize,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> Handle;
    }

    #[link(name = "psapi")]
    unsafe extern "system" {
        fn GetProcessMemoryInfo(
            process: Handle,
            counters: *mut ProcessMemoryCounters,
            size: Dword,
        ) -> Bool;
    }

    let mut counters: ProcessMemoryCounters = unsafe { zeroed() };
    counters.cb = size_of::<ProcessMemoryCounters>() as Dword;
    let ok = unsafe {
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut counters,
            size_of::<ProcessMemoryCounters>() as Dword,
        )
    };

    if ok == 0 {
        None
    } else {
        Some(counters.PeakWorkingSetSize as u64)
    }
}

#[cfg(not(windows))]
fn peak_working_set_bytes() -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::{
        DocumentInfo, LayerBounds, LayerColors, ParseResult, ShapeInfo, SourceInfo,
    };

    #[test]
    fn metrics_report_summarizes_layer_tree_and_memory_target() {
        let result = ParseResult {
            version: 1,
            source: SourceInfo {
                path: "fixture.psb".to_string(),
                file_size: 1024,
            },
            document: DocumentInfo {
                format: "PSB".to_string(),
                width: 100,
                height: 200,
                depth: 8,
                color_mode: "RGB".to_string(),
            },
            layers: vec![layer("root", vec![layer("child", Vec::new())])],
            warnings: Vec::new(),
            errors: Vec::new(),
        };

        let report = ParseMetricsReport::from_result(&result, 12, Some(64 * 1024 * 1024));

        assert_eq!(12, report.elapsed_ms);
        assert_eq!(Some(true), report.memory_target_met);
        assert_eq!(1, report.layers.top_level_count);
        assert_eq!(2, report.layers.total_count);
        assert_eq!(2, report.layers.max_depth);
        serde_json::to_string(&report).expect("metrics report should serialize");
    }

    fn layer(name: &str, children: Vec<LayerNode>) -> LayerNode {
        LayerNode {
            id: name.to_string(),
            name: name.to_string(),
            visible: true,
            opacity: 255,
            bbox: LayerBounds {
                top: 0,
                left: 0,
                bottom: 1,
                right: 1,
            },
            section_divider: None,
            colors: LayerColors {
                label: None,
                fill: None,
                stroke: None,
                text: None,
            },
            shape: ShapeInfo {
                corner_radius: None,
            },
            children,
        }
    }
}
