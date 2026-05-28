use std::io::{Read, Seek};

use super::binary_reader::BinaryReader;
use super::{DocumentInfo, ParseError, ParseErrorCode, ParseWarning, ParseWarningCode};

const PSD_SIGNATURE: u32 = 0x3842_5053;
const PSD_VERSION: u16 = 1;
const PSB_VERSION: u16 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedHeader {
    pub document: DocumentInfo,
    pub warnings: Vec<ParseWarning>,
}

pub fn parse_header<R: Read + Seek>(
    reader: &mut BinaryReader<R>,
) -> Result<ParsedHeader, ParseError> {
    reader.set_section("Header");

    let signature_offset = reader.offset();
    let signature = reader.read_u32()?;
    if signature != PSD_SIGNATURE {
        return Err(ParseError::new(
            ParseErrorCode::InvalidSignature,
            "Header",
            signature_offset,
            "Expected PSD/PSB signature 8BPS",
        ));
    }

    let version_offset = reader.offset();
    let version = reader.read_u16()?;
    let format = match version {
        PSD_VERSION => "PSD",
        PSB_VERSION => "PSB",
        _ => {
            return Err(ParseError::new(
                ParseErrorCode::UnsupportedVersion,
                "Header",
                version_offset,
                format!("Unsupported PSD/PSB version: {version}"),
            ));
        }
    };

    let mut warnings = Vec::new();
    if version == PSD_VERSION {
        warnings.push(ParseWarning::new(
            ParseWarningCode::NonPsbFormat,
            "Header",
            version_offset,
            "Input is a PSD file; PSB is the primary supported format",
        ));
    }

    let reserved_offset = reader.offset();
    let reserved_high = reader.read_u32()?;
    let reserved_low = reader.read_u16()?;
    if reserved_high != 0 || reserved_low != 0 {
        warnings.push(ParseWarning::new(
            ParseWarningCode::NonZeroHeaderReservedBytes,
            "Header",
            reserved_offset,
            "Header reserved bytes are not zero",
        ));
    }

    let channels_offset = reader.offset();
    let channels = reader.read_u16()?;
    if channels == 0 || channels > 56 {
        return Err(ParseError::new(
            ParseErrorCode::InvalidHeader,
            "Header",
            channels_offset,
            format!("Invalid channel count: {channels}"),
        ));
    }

    let height_offset = reader.offset();
    let height = reader.read_u32()?;
    if height == 0 {
        return Err(ParseError::new(
            ParseErrorCode::InvalidHeader,
            "Header",
            height_offset,
            "Canvas height must be greater than zero",
        ));
    }

    let width_offset = reader.offset();
    let width = reader.read_u32()?;
    if width == 0 {
        return Err(ParseError::new(
            ParseErrorCode::InvalidHeader,
            "Header",
            width_offset,
            "Canvas width must be greater than zero",
        ));
    }

    let depth_offset = reader.offset();
    let depth = reader.read_u16()?;
    if !matches!(depth, 1 | 8 | 16 | 32) {
        return Err(ParseError::new(
            ParseErrorCode::InvalidHeader,
            "Header",
            depth_offset,
            format!("Unsupported bit depth: {depth}"),
        ));
    }

    let color_mode_offset = reader.offset();
    let color_mode_id = reader.read_u16()?;
    let color_mode = match color_mode_id {
        0 => "Bitmap".to_string(),
        1 => "Grayscale".to_string(),
        2 => "Indexed".to_string(),
        3 => "RGB".to_string(),
        4 => "CMYK".to_string(),
        7 => "Multichannel".to_string(),
        8 => "Duotone".to_string(),
        9 => "Lab".to_string(),
        _ => {
            warnings.push(ParseWarning::new(
                ParseWarningCode::UnknownColorMode,
                "Header",
                color_mode_offset,
                format!("Unknown color mode id: {color_mode_id}"),
            ));
            format!("Unknown({color_mode_id})")
        }
    };

    Ok(ParsedHeader {
        document: DocumentInfo {
            format: format.to_string(),
            width,
            height,
            depth,
            color_mode,
        },
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn header(version: u16, width: u32, height: u32, depth: u16, color_mode: u16) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"8BPS");
        bytes.extend_from_slice(&version.to_be_bytes());
        bytes.extend_from_slice(&[0; 6]);
        bytes.extend_from_slice(&3_u16.to_be_bytes());
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&depth.to_be_bytes());
        bytes.extend_from_slice(&color_mode.to_be_bytes());
        bytes
    }

    fn parse(bytes: Vec<u8>) -> Result<ParsedHeader, ParseError> {
        let mut reader = BinaryReader::with_section(Cursor::new(bytes), "Header")
            .expect("reader should initialize");
        parse_header(&mut reader)
    }

    #[test]
    fn parses_psb_header_metadata() {
        let parsed = parse(header(PSB_VERSION, 4096, 2048, 8, 3)).expect("header should parse");

        assert_eq!("PSB", parsed.document.format);
        assert_eq!(4096, parsed.document.width);
        assert_eq!(2048, parsed.document.height);
        assert_eq!(8, parsed.document.depth);
        assert_eq!("RGB", parsed.document.color_mode);
        assert!(parsed.warnings.is_empty());
    }

    #[test]
    fn psd_header_is_supported_with_warning() {
        let parsed = parse(header(PSD_VERSION, 100, 200, 16, 4)).expect("header should parse");

        assert_eq!("PSD", parsed.document.format);
        assert_eq!("CMYK", parsed.document.color_mode);
        assert_eq!("NON_PSB_FORMAT", parsed.warnings[0].code);
    }

    #[test]
    fn invalid_signature_returns_structured_error() {
        let mut bytes = header(PSB_VERSION, 100, 200, 8, 3);
        bytes[0..4].copy_from_slice(b"NOPE");

        let error = parse(bytes).expect_err("invalid signature should fail");

        assert_eq!("INVALID_SIGNATURE", error.code);
        assert_eq!("Header", error.section);
        assert_eq!(0, error.offset);
    }

    #[test]
    fn unsupported_version_returns_structured_error() {
        let error = parse(header(3, 100, 200, 8, 3)).expect_err("version should fail");

        assert_eq!("UNSUPPORTED_VERSION", error.code);
        assert_eq!("Header", error.section);
        assert_eq!(4, error.offset);
    }

    #[test]
    fn unknown_color_mode_is_warning() {
        let parsed = parse(header(PSB_VERSION, 100, 200, 8, 42)).expect("header should parse");

        assert_eq!("Unknown(42)", parsed.document.color_mode);
        assert_eq!("UNKNOWN_COLOR_MODE", parsed.warnings[0].code);
        assert_eq!(24, parsed.warnings[0].offset);
    }

    #[test]
    fn invalid_dimensions_return_header_error() {
        let error = parse(header(PSB_VERSION, 0, 200, 8, 3)).expect_err("width should fail");

        assert_eq!("INVALID_HEADER", error.code);
        assert_eq!("Header", error.section);
        assert_eq!(18, error.offset);
    }

    #[test]
    fn invalid_depth_returns_header_error() {
        let error = parse(header(PSB_VERSION, 100, 200, 12, 3)).expect_err("depth should fail");

        assert_eq!("INVALID_HEADER", error.code);
        assert_eq!("Header", error.section);
        assert_eq!(22, error.offset);
    }
}
