//! HWP 레코드 스트림 파싱
//!
//! HWP 5.0 본문 스트림은 가변 길이 레코드의 연속입니다.
//! 각 레코드는 32-bit 헤더(태그 16bit + 레벨 4bit + 크기 12bit)로 시작합니다.
//! 크기 필드가 0xFFF이면 다음 4 bytes가 실제 크기입니다.

use byteorder::{LittleEndian, ReadBytesExt};
use std::io::{Cursor, Read};

use athat2_core::Result;
use athat2_core::AppError;

use crate::types::HwpTag;

/// 파싱된 단일 레코드
#[derive(Debug)]
pub struct Record {
    pub tag: HwpTag,
    pub tag_raw: u16,
    pub level: u16,
    pub data: Vec<u8>,
}

impl Record {
    /// 레코드 태그
    pub fn tag_id(&self) -> u16 {
        self.tag_raw
    }
}

/// 바이트 슬라이스에서 레코드 스트림을 읽어 목록으로 반환
pub fn parse_records(data: &[u8]) -> Result<Vec<Record>> {
    let mut cursor = Cursor::new(data);
    let mut records = Vec::new();

    while (cursor.position() as usize) < data.len() {
        let header = match cursor.read_u32::<LittleEndian>() {
            Ok(h) => h,
            Err(_) => break, // EOF
        };

        let tag_raw = (header & 0xFFFF) as u16;
        let level = ((header >> 16) & 0x0F) as u16;
        let size_field = (header >> 20) & 0xFFF;

        let size = if size_field == 0xFFF {
            cursor.read_u32::<LittleEndian>()
                .map_err(|e| AppError::hwp(format!("record size read error: {e}")))? as usize
        } else {
            size_field as usize
        };

        const MAX_RECORD_SIZE: usize = 64 * 1024 * 1024; // 64MB
        if size > MAX_RECORD_SIZE {
            return Err(AppError::hwp(format!(
                "record size {size} exceeds maximum allowed size"
            )));
        }
        let mut record_data = vec![0u8; size];
        cursor.read_exact(&mut record_data)
            .map_err(|e| AppError::hwp(format!("record data read error: {e}")))?;

        records.push(Record {
            tag: HwpTag::from(tag_raw),
            tag_raw,
            level,
            data: record_data,
        });
    }

    Ok(records)
}

/// ParaText 레코드에서 유니코드 텍스트 추출
///
/// ParaText 레코드는 UTF-16LE 문자 쌍의 연속입니다.
/// 0x0000..=0x001F 범위의 제어 문자는 건너뜁니다 (단, \t, \n 제외).
pub fn extract_para_text(record: &Record) -> Result<String> {
    if !record.data.len().is_multiple_of(2) {
        return Err(AppError::hwp("ParaText record has odd byte count"));
    }

    let mut text = String::new();
    let mut cursor = Cursor::new(&record.data);

    while let Ok(ch) = cursor.read_u16::<LittleEndian>() {
        match ch {
            0x0000 => break,          // null terminator
            0x0009 | 0x000A | 0x000D => text.push(' '), // 탭/개행 → 공백
            0x0001..=0x001F => {}     // 제어 문자 (인라인 개체 등) 스킵
            c => {
                if let Some(unicode_char) = char::from_u32(c as u32) {
                    text.push(unicode_char);
                }
            }
        }
    }

    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_empty_stream() {
        let records = parse_records(&[]).unwrap();
        assert!(records.is_empty());
    }

    #[test]
    fn extract_empty_para_text() {
        let rec = Record {
            tag: HwpTag::ParaText,
            tag_raw: 0x0035,
            level: 0,
            data: vec![0x00, 0x00], // null terminator
        };
        let text = extract_para_text(&rec).unwrap();
        assert_eq!(text, "");
    }

    #[test]
    fn extract_ascii_para_text() {
        // "AB" in UTF-16LE
        let rec = Record {
            tag: HwpTag::ParaText,
            tag_raw: 0x0035,
            level: 0,
            data: vec![0x41, 0x00, 0x42, 0x00, 0x00, 0x00],
        };
        let text = extract_para_text(&rec).unwrap();
        assert_eq!(text, "AB");
    }
}
