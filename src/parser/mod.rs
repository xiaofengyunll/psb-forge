use std::error::Error;
use std::fmt::{Display, Formatter};
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use self::binary_reader::BinaryReader;
use self::header::parse_header;
use self::sections::parse_top_level_sections;

pub mod binary_reader;
pub mod header;
pub mod layers;
pub mod sections;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ParseResult {
    pub version: u8,
    pub source: SourceInfo,
    pub document: DocumentInfo,
    pub layers: Vec<LayerNode>,
    pub warnings: Vec<ParseWarning>,
    pub errors: Vec<ParseError>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SourceInfo {
    pub path: String,
    pub file_size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DocumentInfo {
    pub format: String,
    pub width: u32,
    pub height: u32,
    pub depth: u16,
    pub color_mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LayerNode {
    pub id: String,
    pub name: String,
    pub visible: bool,
    pub opacity: u8,
    pub bbox: LayerBounds,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section_divider: Option<SectionDivider>,
    pub colors: LayerColors,
    pub shape: ShapeInfo,
    pub children: Vec<LayerNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LayerBounds {
    pub top: i32,
    pub left: i32,
    pub bottom: i32,
    pub right: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SectionDivider {
    pub divider_type: String,
    pub blend_mode: Option<String>,
    pub subtype: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LayerColors {
    pub label: Option<String>,
    pub fill: Option<ColorValue>,
    pub stroke: Option<ColorValue>,
    pub text: Option<ColorValue>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ColorValue {
    pub color_space: String,
    pub components: Vec<u16>,
    pub hex: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ShapeInfo {
    pub corner_radius: Option<CornerRadius>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum CornerRadius {
    Uniform(f64),
    PerCorner {
        top_left: f64,
        top_right: f64,
        bottom_right: f64,
        bottom_left: f64,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ParseWarning {
    pub code: String,
    pub section: String,
    pub offset: u64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ParseError {
    pub code: String,
    pub section: String,
    pub offset: u64,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseErrorCode {
    CliArgumentValueMissing,
    InputArgumentMissing,
    InputFileMissing,
    InputMetadataFailed,
    InputNotFile,
    InputOpenFailed,
    IntegerOverflow,
    InvalidCliArgument,
    InvalidHeader,
    InvalidLayerRecord,
    InvalidSectionLength,
    InvalidSignature,
    IoReadFailed,
    IoSeekFailed,
    JsonSerializationFailed,
    OutputWriteFailed,
    UnexpectedEof,
    UnsupportedVersion,
}

impl ParseErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CliArgumentValueMissing => "CLI_ARGUMENT_VALUE_MISSING",
            Self::InputArgumentMissing => "INPUT_ARGUMENT_MISSING",
            Self::InputFileMissing => "INPUT_FILE_MISSING",
            Self::InputMetadataFailed => "INPUT_METADATA_FAILED",
            Self::InputNotFile => "INPUT_NOT_FILE",
            Self::InputOpenFailed => "INPUT_OPEN_FAILED",
            Self::IntegerOverflow => "INTEGER_OVERFLOW",
            Self::InvalidCliArgument => "INVALID_CLI_ARGUMENT",
            Self::InvalidHeader => "INVALID_HEADER",
            Self::InvalidLayerRecord => "INVALID_LAYER_RECORD",
            Self::InvalidSectionLength => "INVALID_SECTION_LENGTH",
            Self::InvalidSignature => "INVALID_SIGNATURE",
            Self::IoReadFailed => "IO_READ_FAILED",
            Self::IoSeekFailed => "IO_SEEK_FAILED",
            Self::JsonSerializationFailed => "JSON_SERIALIZATION_FAILED",
            Self::OutputWriteFailed => "OUTPUT_WRITE_FAILED",
            Self::UnexpectedEof => "UNEXPECTED_EOF",
            Self::UnsupportedVersion => "UNSUPPORTED_VERSION",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseWarningCode {
    InvalidLayerInfoLength,
    InvalidLayerInfoSignature,
    LayerColorLabelParseFailed,
    LayerColorParseFailed,
    LayerDescriptorTooLarge,
    LayerIdParseFailed,
    LayerUnicodeNameParseFailed,
    NonPsbFormat,
    NonZeroHeaderReservedBytes,
    SectionDividerParseFailed,
    ShapeCornerRadiusParseFailed,
    TrailingLayerExtraData,
    UnclosedLayerGroup,
    UnknownColorMode,
    UnknownLayerColorLabel,
    UnmatchedLayerGroupBoundary,
    UnsupportedLayerInfoKey,
}

impl ParseWarningCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidLayerInfoLength => "INVALID_LAYER_INFO_LENGTH",
            Self::InvalidLayerInfoSignature => "INVALID_LAYER_INFO_SIGNATURE",
            Self::LayerColorLabelParseFailed => "LAYER_COLOR_LABEL_PARSE_FAILED",
            Self::LayerColorParseFailed => "LAYER_COLOR_PARSE_FAILED",
            Self::LayerDescriptorTooLarge => "LAYER_DESCRIPTOR_TOO_LARGE",
            Self::LayerIdParseFailed => "LAYER_ID_PARSE_FAILED",
            Self::LayerUnicodeNameParseFailed => "LAYER_UNICODE_NAME_PARSE_FAILED",
            Self::NonPsbFormat => "NON_PSB_FORMAT",
            Self::NonZeroHeaderReservedBytes => "NON_ZERO_HEADER_RESERVED_BYTES",
            Self::SectionDividerParseFailed => "SECTION_DIVIDER_PARSE_FAILED",
            Self::ShapeCornerRadiusParseFailed => "SHAPE_CORNER_RADIUS_PARSE_FAILED",
            Self::TrailingLayerExtraData => "TRAILING_LAYER_EXTRA_DATA",
            Self::UnclosedLayerGroup => "UNCLOSED_LAYER_GROUP",
            Self::UnknownColorMode => "UNKNOWN_COLOR_MODE",
            Self::UnknownLayerColorLabel => "UNKNOWN_LAYER_COLOR_LABEL",
            Self::UnmatchedLayerGroupBoundary => "UNMATCHED_LAYER_GROUP_BOUNDARY",
            Self::UnsupportedLayerInfoKey => "UNSUPPORTED_LAYER_INFO_KEY",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ParseErrorDto {
    pub code: String,
    pub section: String,
    pub offset: u64,
    pub message: String,
}

impl From<&ParseError> for ParseErrorDto {
    fn from(error: &ParseError) -> Self {
        Self {
            code: error.code.clone(),
            section: error.section.clone(),
            offset: error.offset,
            message: error.message.clone(),
        }
    }
}

impl From<ParseError> for ParseErrorDto {
    fn from(error: ParseError) -> Self {
        Self {
            code: error.code,
            section: error.section,
            offset: error.offset,
            message: error.message,
        }
    }
}

impl Display for ParseError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{} in {} at offset {}: {}",
            self.code, self.section, self.offset, self.message
        )
    }
}

impl Error for ParseError {}

impl ParseWarning {
    pub fn new(
        code: ParseWarningCode,
        section: impl Into<String>,
        offset: u64,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code: code.as_str().to_string(),
            section: section.into(),
            offset,
            message: message.into(),
        }
    }
}

impl ParseError {
    pub fn new(
        code: ParseErrorCode,
        section: impl Into<String>,
        offset: u64,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code: code.as_str().to_string(),
            section: section.into(),
            offset,
            message: message.into(),
        }
    }

    pub fn to_dto(&self) -> ParseErrorDto {
        ParseErrorDto::from(self)
    }

    pub fn input_missing(path: impl AsRef<Path>) -> Self {
        Self::new(
            ParseErrorCode::InputFileMissing,
            "Input",
            0,
            format!("Input file does not exist: {}", path.as_ref().display()),
        )
    }

    pub fn input_not_file(path: impl AsRef<Path>) -> Self {
        Self::new(
            ParseErrorCode::InputNotFile,
            "Input",
            0,
            format!("Input path is not a file: {}", path.as_ref().display()),
        )
    }

    pub fn input_metadata_failed(path: impl AsRef<Path>, source: std::io::Error) -> Self {
        Self::new(
            ParseErrorCode::InputMetadataFailed,
            "Input",
            0,
            format!(
                "Failed to read input file metadata for {}: {}",
                path.as_ref().display(),
                source
            ),
        )
    }

    pub fn input_open_failed(path: impl AsRef<Path>, source: std::io::Error) -> Self {
        Self::new(
            ParseErrorCode::InputOpenFailed,
            "Input",
            0,
            format!(
                "Failed to open input file {}: {}",
                path.as_ref().display(),
                source
            ),
        )
    }
}

pub fn parse_psb_file(path: impl AsRef<Path>) -> Result<ParseResult, ParseError> {
    let path = path.as_ref();

    if !path.exists() {
        return Err(ParseError::input_missing(path));
    }

    let metadata =
        fs::metadata(path).map_err(|source| ParseError::input_metadata_failed(path, source))?;
    if !metadata.is_file() {
        return Err(ParseError::input_not_file(path));
    }

    let file =
        fs::File::open(path).map_err(|source| ParseError::input_open_failed(path, source))?;
    let mut reader = BinaryReader::with_section(file, "Header")?;
    let header = parse_header(&mut reader)?;
    let sections = parse_top_level_sections(&mut reader, &header.document)?;
    let mut warnings = header.warnings;
    warnings.extend(sections.warnings);

    Ok(ParseResult {
        version: 1,
        source: SourceInfo {
            path: path.to_string_lossy().into_owned(),
            file_size: metadata.len(),
        },
        document: header.document,
        layers: sections.layers,
        warnings,
        errors: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    #[test]
    fn missing_input_returns_structured_error() {
        let result = parse_psb_file("fixtures/does-not-exist.psb");

        let error = result.expect_err("missing file should fail");
        assert_eq!("INPUT_FILE_MISSING", error.code);
        assert_eq!("Input", error.section);
        assert_eq!(0, error.offset);
    }

    #[test]
    fn parse_error_can_be_converted_to_serializable_dto() {
        let error = ParseError::new(
            ParseErrorCode::InvalidSignature,
            "Header",
            4,
            "bad signature",
        );
        let dto = error.to_dto();

        assert_eq!("INVALID_SIGNATURE", dto.code);
        assert_eq!("Header", dto.section);
        assert_eq!(4, dto.offset);
        assert_eq!("bad signature", dto.message);
        serde_json::to_string(&dto).expect("DTO should serialize");
    }

    #[test]
    fn parse_psb_file_reads_header_and_walks_sections_from_fixture() {
        let fixture = small_psb_fixture();
        let path = env::temp_dir().join(format!(
            "psb-forge-m4-fixture-{}-{}.psb",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system time should be after epoch")
                .as_nanos()
        ));
        fs::write(&path, &fixture).expect("fixture should be written");

        let result = parse_psb_file(&path).expect("fixture should parse");

        assert_eq!(1, result.version);
        assert_eq!(path.to_string_lossy(), result.source.path);
        assert_eq!(fixture.len() as u64, result.source.file_size);
        assert_eq!("PSB", result.document.format);
        assert_eq!(640, result.document.width);
        assert_eq!(480, result.document.height);
        assert_eq!(8, result.document.depth);
        assert_eq!("RGB", result.document.color_mode);
        assert!(result.layers.is_empty());
        assert!(result.warnings.is_empty());
        assert!(result.errors.is_empty());

        let _ = fs::remove_file(path);
    }

    fn small_psb_fixture() -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"8BPS");
        bytes.extend_from_slice(&2_u16.to_be_bytes());
        bytes.extend_from_slice(&[0; 6]);
        bytes.extend_from_slice(&3_u16.to_be_bytes());
        bytes.extend_from_slice(&480_u32.to_be_bytes());
        bytes.extend_from_slice(&640_u32.to_be_bytes());
        bytes.extend_from_slice(&8_u16.to_be_bytes());
        bytes.extend_from_slice(&3_u16.to_be_bytes());
        bytes.extend_from_slice(&2_u32.to_be_bytes());
        bytes.extend_from_slice(&[0xaa, 0xbb]);
        bytes.extend_from_slice(&3_u32.to_be_bytes());
        bytes.extend_from_slice(&[0x10, 0x11, 0x12]);
        bytes.extend_from_slice(&8_u64.to_be_bytes());
        bytes.extend_from_slice(&0_u64.to_be_bytes());
        bytes.extend_from_slice(&[0x30, 0x31]);
        bytes
    }
}
