use std::io::{Read, Seek, SeekFrom};

use super::{ParseError, ParseErrorCode};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionBoundary {
    section: String,
    start: u64,
    length: u64,
    end: u64,
}

impl SectionBoundary {
    pub fn new(section: impl Into<String>, start: u64, length: u64) -> Result<Self, ParseError> {
        let section = section.into();
        let end = checked_add(start, length, &section, start, "section end")?;

        Ok(Self {
            section,
            start,
            length,
            end,
        })
    }

    pub fn section(&self) -> &str {
        &self.section
    }

    pub fn start(&self) -> u64 {
        self.start
    }

    pub fn length(&self) -> u64 {
        self.length
    }

    pub fn end(&self) -> u64 {
        self.end
    }

    fn ensure_contains_range(
        &self,
        offset: u64,
        byte_count: u64,
        context: &str,
    ) -> Result<(), ParseError> {
        let requested_end = checked_add(offset, byte_count, &self.section, offset, context)?;

        if offset < self.start || requested_end > self.end {
            return Err(ParseError::new(
                ParseErrorCode::InvalidSectionLength,
                self.section.clone(),
                offset,
                format!(
                    "Section boundary exceeded while {context}: requested range {offset}..{requested_end}, section range {}..{}",
                    self.start, self.end
                ),
            ));
        }

        Ok(())
    }
}

#[derive(Debug)]
pub struct BinaryReader<R> {
    inner: R,
    offset: u64,
    stream_len: u64,
    section: String,
}

#[derive(Debug)]
pub struct SectionReader<'a, R> {
    reader: &'a mut BinaryReader<R>,
    boundary: SectionBoundary,
}

impl<R: Read + Seek> BinaryReader<R> {
    pub fn new(inner: R) -> Result<Self, ParseError> {
        Self::with_section(inner, "Document")
    }

    pub fn with_section(mut inner: R, section: impl Into<String>) -> Result<Self, ParseError> {
        let section = section.into();
        let offset = inner.stream_position().map_err(|source| {
            io_error(
                ParseErrorCode::IoSeekFailed,
                &section,
                0,
                format!("Failed to read current offset: {source}"),
            )
        })?;
        let stream_len = inner.seek(SeekFrom::End(0)).map_err(|source| {
            io_error(
                ParseErrorCode::IoSeekFailed,
                &section,
                offset,
                format!("Failed to determine stream length: {source}"),
            )
        })?;
        inner.seek(SeekFrom::Start(offset)).map_err(|source| {
            io_error(
                ParseErrorCode::IoSeekFailed,
                &section,
                offset,
                format!("Failed to restore stream offset: {source}"),
            )
        })?;

        Ok(Self {
            inner,
            offset,
            stream_len,
            section,
        })
    }

    pub fn offset(&self) -> u64 {
        self.offset
    }

    pub fn stream_len(&self) -> u64 {
        self.stream_len
    }

    pub fn section(&self) -> &str {
        &self.section
    }

    pub fn set_section(&mut self, section: impl Into<String>) {
        self.section = section.into();
    }

    pub fn section_boundary(
        &self,
        section: impl Into<String>,
        length: u64,
    ) -> Result<SectionBoundary, ParseError> {
        let boundary = SectionBoundary::new(section, self.offset, length)?;
        if boundary.end > self.stream_len {
            return Err(ParseError::new(
                ParseErrorCode::InvalidSectionLength,
                boundary.section.clone(),
                self.offset,
                format!(
                    "Section {} length {} at offset {} exceeds stream length {}",
                    boundary.section, boundary.length, boundary.start, self.stream_len
                ),
            ));
        }

        Ok(boundary)
    }

    pub fn section_reader(
        &mut self,
        section: impl Into<String>,
        length: u64,
    ) -> Result<SectionReader<'_, R>, ParseError> {
        let boundary = self.section_boundary(section, length)?;
        Ok(SectionReader {
            reader: self,
            boundary,
        })
    }

    pub fn ensure_section_remaining(
        &self,
        boundary: &SectionBoundary,
        byte_count: u64,
        context: &str,
    ) -> Result<(), ParseError> {
        boundary.ensure_contains_range(self.offset, byte_count, context)
    }

    pub fn read_u8(&mut self) -> Result<u8, ParseError> {
        let mut bytes = [0_u8; 1];
        self.read_exact_bytes(&mut bytes, "u8")?;
        Ok(bytes[0])
    }

    pub fn read_u16(&mut self) -> Result<u16, ParseError> {
        let mut bytes = [0_u8; 2];
        self.read_exact_bytes(&mut bytes, "u16")?;
        Ok(u16::from_be_bytes(bytes))
    }

    pub fn read_u32(&mut self) -> Result<u32, ParseError> {
        let mut bytes = [0_u8; 4];
        self.read_exact_bytes(&mut bytes, "u32")?;
        Ok(u32::from_be_bytes(bytes))
    }

    pub fn read_u64(&mut self) -> Result<u64, ParseError> {
        let mut bytes = [0_u8; 8];
        self.read_exact_bytes(&mut bytes, "u64")?;
        Ok(u64::from_be_bytes(bytes))
    }

    pub fn read_i16(&mut self) -> Result<i16, ParseError> {
        let mut bytes = [0_u8; 2];
        self.read_exact_bytes(&mut bytes, "i16")?;
        Ok(i16::from_be_bytes(bytes))
    }

    pub fn read_i32(&mut self) -> Result<i32, ParseError> {
        let mut bytes = [0_u8; 4];
        self.read_exact_bytes(&mut bytes, "i32")?;
        Ok(i32::from_be_bytes(bytes))
    }

    pub fn read_u8_in_section(&mut self, boundary: &SectionBoundary) -> Result<u8, ParseError> {
        self.ensure_section_remaining(boundary, 1, "reading u8")?;
        self.read_u8()
    }

    pub fn read_u16_in_section(&mut self, boundary: &SectionBoundary) -> Result<u16, ParseError> {
        self.ensure_section_remaining(boundary, 2, "reading u16")?;
        self.read_u16()
    }

    pub fn read_u32_in_section(&mut self, boundary: &SectionBoundary) -> Result<u32, ParseError> {
        self.ensure_section_remaining(boundary, 4, "reading u32")?;
        self.read_u32()
    }

    pub fn read_u64_in_section(&mut self, boundary: &SectionBoundary) -> Result<u64, ParseError> {
        self.ensure_section_remaining(boundary, 8, "reading u64")?;
        self.read_u64()
    }

    pub fn read_i16_in_section(&mut self, boundary: &SectionBoundary) -> Result<i16, ParseError> {
        self.ensure_section_remaining(boundary, 2, "reading i16")?;
        self.read_i16()
    }

    pub fn read_i32_in_section(&mut self, boundary: &SectionBoundary) -> Result<i32, ParseError> {
        self.ensure_section_remaining(boundary, 4, "reading i32")?;
        self.read_i32()
    }

    pub fn skip_exact(&mut self, byte_count: u64) -> Result<(), ParseError> {
        let target = checked_add(
            self.offset,
            byte_count,
            &self.section,
            self.offset,
            "skipping bytes",
        )?;

        if target > self.stream_len {
            return Err(ParseError::new(
                ParseErrorCode::UnexpectedEof,
                self.section.clone(),
                self.offset,
                format!(
                    "Unexpected end of file while skipping {byte_count} bytes from offset {}",
                    self.offset
                ),
            ));
        }

        self.inner.seek(SeekFrom::Start(target)).map_err(|source| {
            io_error(
                ParseErrorCode::IoSeekFailed,
                &self.section,
                self.offset,
                format!("Failed to skip {byte_count} bytes: {source}"),
            )
        })?;
        self.offset = target;

        Ok(())
    }

    pub fn skip_exact_in_section(
        &mut self,
        boundary: &SectionBoundary,
        byte_count: u64,
    ) -> Result<(), ParseError> {
        self.ensure_section_remaining(boundary, byte_count, "skipping bytes")?;
        self.skip_exact(byte_count)
    }

    pub fn seek_to_in_section(
        &mut self,
        boundary: &SectionBoundary,
        target: u64,
    ) -> Result<(), ParseError> {
        boundary.ensure_contains_range(target, 0, "seeking within section")?;
        self.inner.seek(SeekFrom::Start(target)).map_err(|source| {
            io_error(
                ParseErrorCode::IoSeekFailed,
                &self.section,
                self.offset,
                format!("Failed to seek to offset {target}: {source}"),
            )
        })?;
        self.offset = target;

        Ok(())
    }

    fn read_exact_bytes(&mut self, bytes: &mut [u8], value_type: &str) -> Result<(), ParseError> {
        let byte_count = bytes.len() as u64;
        let start = self.offset;
        let end = checked_add(start, byte_count, &self.section, start, value_type)?;

        if end > self.stream_len {
            return Err(ParseError::new(
                ParseErrorCode::UnexpectedEof,
                self.section.clone(),
                start,
                format!("Unexpected end of file while reading {value_type}"),
            ));
        }

        self.inner.read_exact(bytes).map_err(|source| {
            let code = if source.kind() == std::io::ErrorKind::UnexpectedEof {
                ParseErrorCode::UnexpectedEof
            } else {
                ParseErrorCode::IoReadFailed
            };

            io_error(
                code,
                &self.section,
                start,
                format!("Failed to read {value_type}: {source}"),
            )
        })?;
        self.offset = end;

        Ok(())
    }
}

impl<R: Read + Seek> SectionReader<'_, R> {
    pub fn section(&self) -> &str {
        self.boundary.section()
    }

    pub fn start(&self) -> u64 {
        self.boundary.start()
    }

    pub fn end(&self) -> u64 {
        self.boundary.end()
    }

    pub fn offset(&self) -> u64 {
        self.reader.offset()
    }

    pub fn remaining(&self) -> u64 {
        self.boundary.end().saturating_sub(self.reader.offset())
    }

    pub fn read_u8(&mut self) -> Result<u8, ParseError> {
        self.reader.read_u8_in_section(&self.boundary)
    }

    pub fn read_u16(&mut self) -> Result<u16, ParseError> {
        self.reader.read_u16_in_section(&self.boundary)
    }

    pub fn read_u32(&mut self) -> Result<u32, ParseError> {
        self.reader.read_u32_in_section(&self.boundary)
    }

    pub fn read_u64(&mut self) -> Result<u64, ParseError> {
        self.reader.read_u64_in_section(&self.boundary)
    }

    pub fn read_i16(&mut self) -> Result<i16, ParseError> {
        self.reader.read_i16_in_section(&self.boundary)
    }

    pub fn read_i32(&mut self) -> Result<i32, ParseError> {
        self.reader.read_i32_in_section(&self.boundary)
    }

    pub fn skip_exact(&mut self, byte_count: u64) -> Result<(), ParseError> {
        self.reader
            .skip_exact_in_section(&self.boundary, byte_count)
    }

    pub fn skip_to_end(&mut self) -> Result<(), ParseError> {
        self.skip_exact(self.remaining())
    }

    pub fn seek_to(&mut self, target: u64) -> Result<(), ParseError> {
        self.reader.seek_to_in_section(&self.boundary, target)
    }
}

fn checked_add(
    left: u64,
    right: u64,
    section: &str,
    offset: u64,
    context: &str,
) -> Result<u64, ParseError> {
    left.checked_add(right).ok_or_else(|| {
        ParseError::new(
            ParseErrorCode::IntegerOverflow,
            section,
            offset,
            format!("Integer overflow while {context}: {left} + {right}"),
        )
    })
}

fn io_error(
    code: ParseErrorCode,
    section: &str,
    offset: u64,
    message: impl Into<String>,
) -> ParseError {
    ParseError::new(code, section, offset, message)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    #[test]
    fn reads_big_endian_numbers_and_tracks_offset() {
        let data = [
            0x7f, 0x12, 0x34, 0xff, 0xfe, 0x12, 0x34, 0x56, 0x78, 0xff, 0xff, 0xff, 0xfe, 0x01,
            0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08,
        ];
        let mut reader = BinaryReader::new(Cursor::new(data)).expect("reader should initialize");

        assert_eq!(0, reader.offset());
        assert_eq!(0x7f, reader.read_u8().expect("u8 should read"));
        assert_eq!(1, reader.offset());
        assert_eq!(0x1234, reader.read_u16().expect("u16 should read"));
        assert_eq!(3, reader.offset());
        assert_eq!(-2, reader.read_i16().expect("i16 should read"));
        assert_eq!(5, reader.offset());
        assert_eq!(0x12345678, reader.read_u32().expect("u32 should read"));
        assert_eq!(9, reader.offset());
        assert_eq!(-2, reader.read_i32().expect("i32 should read"));
        assert_eq!(13, reader.offset());
        assert_eq!(
            0x0102030405060708,
            reader.read_u64().expect("u64 should read")
        );
        assert_eq!(21, reader.offset());
    }

    #[test]
    fn skip_exact_moves_offset_without_allocating_target_bytes() {
        let data = [0, 1, 2, 3, 4, 5, 6];
        let mut reader = BinaryReader::new(Cursor::new(data)).expect("reader should initialize");

        assert_eq!(0, reader.read_u8().expect("u8 should read"));
        reader.skip_exact(4).expect("skip should succeed");

        assert_eq!(5, reader.offset());
        assert_eq!(5, reader.read_u8().expect("u8 after skip should read"));
    }

    #[test]
    fn skip_beyond_eof_returns_structured_error() {
        let mut reader =
            BinaryReader::new(Cursor::new([1, 2, 3])).expect("reader should initialize");

        let error = reader
            .skip_exact(4)
            .expect_err("skip beyond EOF should fail");

        assert_eq!("UNEXPECTED_EOF", error.code);
        assert_eq!("Document", error.section);
        assert_eq!(0, error.offset);
        assert_eq!(0, reader.offset());
    }

    #[test]
    fn section_boundary_rejects_length_past_stream_end() {
        let mut reader =
            BinaryReader::new(Cursor::new([0_u8; 8])).expect("reader should initialize");
        reader.skip_exact(4).expect("skip should succeed");

        let error = reader
            .section_boundary("LayerAndMaskInfo", 5)
            .expect_err("section should exceed stream length");

        assert_eq!("INVALID_SECTION_LENGTH", error.code);
        assert_eq!("LayerAndMaskInfo", error.section);
        assert_eq!(4, error.offset);
    }

    #[test]
    fn section_boundary_detects_operation_overrun() {
        let mut reader =
            BinaryReader::new(Cursor::new([0_u8; 10])).expect("reader should initialize");
        let boundary = reader
            .section_boundary("ImageResources", 4)
            .expect("section should fit");

        let error = reader
            .skip_exact_in_section(&boundary, 5)
            .expect_err("operation should exceed section");

        assert_eq!("INVALID_SECTION_LENGTH", error.code);
        assert_eq!("ImageResources", error.section);
        assert_eq!(0, error.offset);
        assert_eq!(0, reader.offset());
    }

    #[test]
    fn section_boundary_detects_integer_overflow() {
        let error = SectionBoundary::new("OverflowSection", u64::MAX, 1)
            .expect_err("section end should overflow");

        assert_eq!("INTEGER_OVERFLOW", error.code);
        assert_eq!("OverflowSection", error.section);
        assert_eq!(u64::MAX, error.offset);
    }

    #[test]
    fn read_in_section_checks_boundary_before_reading() {
        let mut reader =
            BinaryReader::new(Cursor::new([0x12, 0x34])).expect("reader should initialize");
        let boundary = reader
            .section_boundary("TinySection", 2)
            .expect("section should fit");

        let error = reader
            .read_u32_in_section(&boundary)
            .expect_err("read should exceed section");

        assert_eq!("INVALID_SECTION_LENGTH", error.code);
        assert_eq!("TinySection", error.section);
        assert_eq!(0, error.offset);
        assert_eq!(0, reader.offset());
    }

    #[test]
    fn scoped_section_reader_checks_boundaries_by_default() {
        let mut reader = BinaryReader::new(Cursor::new([0x12, 0x34, 0x56, 0x78]))
            .expect("reader should initialize");

        {
            let mut section = reader
                .section_reader("ScopedSection", 2)
                .expect("section should fit");

            assert_eq!("ScopedSection", section.section());
            assert_eq!(0x1234, section.read_u16().expect("u16 should read"));
            assert_eq!(0, section.remaining());

            let error = section
                .read_u8()
                .expect_err("scoped read past section should fail");

            assert_eq!("INVALID_SECTION_LENGTH", error.code);
            assert_eq!("ScopedSection", error.section);
            assert_eq!(2, error.offset);
        }

        assert_eq!(2, reader.offset());
    }

    #[test]
    fn scoped_section_reader_skips_to_end() {
        let mut reader =
            BinaryReader::new(Cursor::new([0, 1, 2, 3, 4, 5])).expect("reader should initialize");

        {
            let mut section = reader
                .section_reader("SkipSection", 4)
                .expect("section should fit");

            section.read_u8().expect("u8 should read");
            section.skip_to_end().expect("skip to end should succeed");
        }

        assert_eq!(4, reader.offset());
        assert_eq!(4, reader.read_u8().expect("next byte should read"));
    }

    #[test]
    fn scoped_section_reader_seeks_within_boundary() {
        let mut reader =
            BinaryReader::new(Cursor::new([0, 1, 2, 3, 4, 5])).expect("reader should initialize");

        {
            let mut section = reader
                .section_reader("SeekSection", 4)
                .expect("section should fit");

            section.skip_exact(3).expect("skip should succeed");
            section.seek_to(1).expect("seek should succeed");

            assert_eq!(1, section.read_u8().expect("u8 should read"));
        }

        assert_eq!(2, reader.offset());
    }
}
