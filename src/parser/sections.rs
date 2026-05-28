use std::io::{Read, Seek};

use super::binary_reader::BinaryReader;
use super::layers::parse_layer_and_mask_info;
use super::{DocumentInfo, LayerNode, ParseError, ParseWarning};

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedSections {
    pub color_mode_data: SectionInfo,
    pub image_resources: SectionInfo,
    pub layer_and_mask_info: SectionInfo,
    pub image_data: SectionInfo,
    pub layers: Vec<LayerNode>,
    pub warnings: Vec<ParseWarning>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionInfo {
    pub name: String,
    pub offset: u64,
    pub length: u64,
}

pub fn parse_top_level_sections<R: Read + Seek>(
    reader: &mut BinaryReader<R>,
    document: &DocumentInfo,
) -> Result<ParsedSections, ParseError> {
    let color_mode_data = read_length_prefixed_section_u32(reader, "ColorModeData")?;
    let image_resources = read_length_prefixed_section_u32(reader, "ImageResources")?;
    let (layer_and_mask_info, layer_parse) = if document.format == "PSB" {
        read_layer_and_mask_info_u64(reader, document)?
    } else {
        read_layer_and_mask_info_u32(reader, document)?
    };
    let image_data = skip_remaining_image_data(reader)?;

    Ok(ParsedSections {
        color_mode_data,
        image_resources,
        layer_and_mask_info,
        image_data,
        layers: layer_parse.layers,
        warnings: layer_parse.warnings,
    })
}

fn read_length_prefixed_section_u32<R: Read + Seek>(
    reader: &mut BinaryReader<R>,
    section_name: &str,
) -> Result<SectionInfo, ParseError> {
    reader.set_section(section_name);
    let length = u64::from(reader.read_u32()?);
    skip_section(reader, section_name, length)
}

fn read_layer_and_mask_info_u32<R: Read + Seek>(
    reader: &mut BinaryReader<R>,
    document: &DocumentInfo,
) -> Result<(SectionInfo, super::layers::LayerAndMaskParseResult), ParseError> {
    reader.set_section("LayerAndMaskInfo");
    let length = u64::from(reader.read_u32()?);
    parse_layer_and_mask_section(reader, document, length)
}

fn read_layer_and_mask_info_u64<R: Read + Seek>(
    reader: &mut BinaryReader<R>,
    document: &DocumentInfo,
) -> Result<(SectionInfo, super::layers::LayerAndMaskParseResult), ParseError> {
    reader.set_section("LayerAndMaskInfo");
    let length = reader.read_u64()?;
    parse_layer_and_mask_section(reader, document, length)
}

fn parse_layer_and_mask_section<R: Read + Seek>(
    reader: &mut BinaryReader<R>,
    document: &DocumentInfo,
    length: u64,
) -> Result<(SectionInfo, super::layers::LayerAndMaskParseResult), ParseError> {
    let offset = reader.offset();
    let layer_parse = {
        let mut section = reader.section_reader("LayerAndMaskInfo", length)?;
        parse_layer_and_mask_info(&mut section, document)?
    };

    Ok((
        SectionInfo {
            name: "LayerAndMaskInfo".to_string(),
            offset,
            length,
        },
        layer_parse,
    ))
}

fn skip_section<R: Read + Seek>(
    reader: &mut BinaryReader<R>,
    section_name: &str,
    length: u64,
) -> Result<SectionInfo, ParseError> {
    let offset = reader.offset();
    {
        let mut section = reader.section_reader(section_name, length)?;
        section.skip_to_end()?;
    }

    Ok(SectionInfo {
        name: section_name.to_string(),
        offset,
        length,
    })
}

fn skip_remaining_image_data<R: Read + Seek>(
    reader: &mut BinaryReader<R>,
) -> Result<SectionInfo, ParseError> {
    reader.set_section("ImageData");
    let offset = reader.offset();
    let length = reader.stream_len().saturating_sub(offset);
    {
        let mut section = reader.section_reader("ImageData", length)?;
        section.skip_to_end()?;
    }

    Ok(SectionInfo {
        name: "ImageData".to_string(),
        offset,
        length,
    })
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn document(format: &str) -> DocumentInfo {
        DocumentInfo {
            format: format.to_string(),
            width: 100,
            height: 200,
            depth: 8,
            color_mode: "RGB".to_string(),
        }
    }

    fn header(version: u16) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"8BPS");
        bytes.extend_from_slice(&version.to_be_bytes());
        bytes.extend_from_slice(&[0; 6]);
        bytes.extend_from_slice(&3_u16.to_be_bytes());
        bytes.extend_from_slice(&200_u32.to_be_bytes());
        bytes.extend_from_slice(&100_u32.to_be_bytes());
        bytes.extend_from_slice(&8_u16.to_be_bytes());
        bytes.extend_from_slice(&3_u16.to_be_bytes());
        bytes
    }

    fn psb_fixture() -> Vec<u8> {
        let mut bytes = header(2);
        bytes.extend_from_slice(&2_u32.to_be_bytes());
        bytes.extend_from_slice(&[0xaa, 0xbb]);
        bytes.extend_from_slice(&3_u32.to_be_bytes());
        bytes.extend_from_slice(&[0x10, 0x11, 0x12]);
        bytes.extend_from_slice(&8_u64.to_be_bytes());
        bytes.extend_from_slice(&0_u64.to_be_bytes());
        bytes.extend_from_slice(&[0x30, 0x31, 0x32, 0x33, 0x34]);
        bytes
    }

    fn psd_fixture() -> Vec<u8> {
        let mut bytes = header(1);
        bytes.extend_from_slice(&0_u32.to_be_bytes());
        bytes.extend_from_slice(&1_u32.to_be_bytes());
        bytes.push(0x10);
        bytes.extend_from_slice(&4_u32.to_be_bytes());
        bytes.extend_from_slice(&0_u32.to_be_bytes());
        bytes.extend_from_slice(&[0x30, 0x31]);
        bytes
    }

    #[test]
    fn parses_and_skips_psb_top_level_sections() {
        let mut reader =
            BinaryReader::with_section(Cursor::new(psb_fixture()), "Header").expect("reader");
        reader.skip_exact(26).expect("header skip should succeed");

        let sections =
            parse_top_level_sections(&mut reader, &document("PSB")).expect("sections parse");

        assert_eq!(30, sections.color_mode_data.offset);
        assert_eq!(2, sections.color_mode_data.length);
        assert_eq!(36, sections.image_resources.offset);
        assert_eq!(3, sections.image_resources.length);
        assert_eq!(47, sections.layer_and_mask_info.offset);
        assert_eq!(8, sections.layer_and_mask_info.length);
        assert_eq!(55, sections.image_data.offset);
        assert_eq!(5, sections.image_data.length);
        assert!(sections.layers.is_empty());
        assert!(sections.warnings.is_empty());
        assert_eq!(reader.stream_len(), reader.offset());
    }

    #[test]
    fn parses_psd_layer_and_mask_length_as_u32() {
        let mut reader =
            BinaryReader::with_section(Cursor::new(psd_fixture()), "Header").expect("reader");
        reader.skip_exact(26).expect("header skip should succeed");

        let sections =
            parse_top_level_sections(&mut reader, &document("PSD")).expect("sections parse");

        assert_eq!(39, sections.layer_and_mask_info.offset);
        assert_eq!(4, sections.layer_and_mask_info.length);
        assert_eq!(43, sections.image_data.offset);
        assert_eq!(2, sections.image_data.length);
        assert!(sections.layers.is_empty());
        assert!(sections.warnings.is_empty());
        assert_eq!(reader.stream_len(), reader.offset());
    }

    #[test]
    fn section_length_beyond_file_returns_structured_error() {
        let mut bytes = header(2);
        bytes.extend_from_slice(&10_u32.to_be_bytes());
        bytes.extend_from_slice(&[0xaa, 0xbb]);
        let mut reader = BinaryReader::with_section(Cursor::new(bytes), "Header").expect("reader");
        reader.skip_exact(26).expect("header skip should succeed");

        let error = parse_top_level_sections(&mut reader, &document("PSB"))
            .expect_err("invalid section length should fail");

        assert_eq!("INVALID_SECTION_LENGTH", error.code);
        assert_eq!("ColorModeData", error.section);
        assert_eq!(30, error.offset);
    }

    #[test]
    fn truncated_length_field_returns_eof() {
        let mut bytes = header(2);
        bytes.extend_from_slice(&[0x00, 0x00]);
        let mut reader = BinaryReader::with_section(Cursor::new(bytes), "Header").expect("reader");
        reader.skip_exact(26).expect("header skip should succeed");

        let error = parse_top_level_sections(&mut reader, &document("PSB"))
            .expect_err("truncated length should fail");

        assert_eq!("UNEXPECTED_EOF", error.code);
        assert_eq!("ColorModeData", error.section);
        assert_eq!(26, error.offset);
    }
}
