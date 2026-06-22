//! HWP 파일 파서
//!
//! HWP 5.0 파일은 OLE2 Compound Document 컨테이너로 구성됩니다.
//! 주요 스트림:
//!   - `FileHeader`   : 문서 전역 속성
//!   - `BodyText/Section0` ~ `Section{N}` : 본문 단락 데이터
//!   - `DocInfo`      : 문서 정보 (스타일, 폰트 등)

use std::io::Read;
use std::path::Path;

use byteorder::{LittleEndian, ReadBytesExt};
use cfb::CompoundFile;
use log::debug;

use athat2_core::{AppError, Result};

use crate::record::{extract_para_text, parse_records};
use crate::types::{
    HwpDocument, HwpFileHeader, HwpParagraph, HwpSection, HwpTag, HwpVersion,
    InlineControl, InlineControlKind, HWP_SIGNATURE,
};

// ──────────────────────────────────────────────
// 퍼블릭 진입점
// ──────────────────────────────────────────────

/// HWP 파일을 파싱하여 [`HwpDocument`]를 반환합니다.
///
/// # Errors
/// - 파일이 존재하지 않거나 읽기 권한이 없을 때
/// - OLE 컨테이너 파싱 실패
/// - 헤더 매직 바이트 불일치
pub fn parse_hwp_file(path: &Path) -> Result<HwpDocument> {
    let file = std::fs::File::open(path)
        .map_err(|e| AppError::Io(e))?;

    let mut cfb = CompoundFile::open(file)
        .map_err(|e| AppError::ole(format!("OLE open failed: {e}")))?;

    // 1. FileHeader 스트림 파싱
    let header = parse_file_header(&mut cfb)?;

    debug!("HWP version: {}", header.version);
    debug!("compressed: {}", header.compressed);

    // 2. BodyText 섹션 파싱
    let sections = parse_body_text(&mut cfb, &header)?;

    Ok(HwpDocument {
        path: path.to_string_lossy().into_owned(),
        header,
        sections,
    })
}

// ──────────────────────────────────────────────
// FileHeader 파싱
// ──────────────────────────────────────────────

fn parse_file_header<F>(cfb: &mut CompoundFile<F>) -> Result<HwpFileHeader>
where
    F: Read + std::io::Seek,
{
    let mut stream = cfb.open_stream("/FileHeader")
        .map_err(|e| AppError::ole(format!("FileHeader stream not found: {e}")))?;

    let mut buf = Vec::new();
    stream.read_to_end(&mut buf)
        .map_err(|e| AppError::Io(e))?;

    // 매직 바이트 검증 (첫 24 bytes)
    if buf.len() < 256 {
        return Err(AppError::hwp("FileHeader too short"));
    }

    if !buf.starts_with(&HWP_SIGNATURE[..16]) {
        return Err(AppError::hwp("Invalid HWP signature"));
    }

    // 버전 (offset 32, 4 bytes, little-endian)
    // build.micro.minor.major 순서
    let version = HwpVersion {
        build: buf[32],
        micro: buf[33],
        minor: buf[34],
        major: buf[35],
    };

    // 속성 플래그 (offset 36, 4 bytes)
    let flags = u32::from_le_bytes([buf[36], buf[37], buf[38], buf[39]]);

    Ok(HwpFileHeader {
        version,
        compressed:       (flags & 0x01) != 0,
        encrypted:        (flags & 0x02) != 0,
        distributed:      (flags & 0x04) != 0,
        script:           (flags & 0x08) != 0,
        drm:              (flags & 0x10) != 0,
        has_xml_template: (flags & 0x20) != 0,
        track_change:     (flags & 0x100) != 0,
    })
}

// ──────────────────────────────────────────────
// BodyText 파싱
// ──────────────────────────────────────────────

fn parse_body_text<F>(cfb: &mut CompoundFile<F>, header: &HwpFileHeader) -> Result<Vec<HwpSection>>
where
    F: Read + std::io::Seek,
{
    let mut sections = Vec::new();
    let mut section_idx = 0usize;

    loop {
        let stream_path = format!("/BodyText/Section{section_idx}");

        if !cfb.is_stream(&stream_path) {
            break;
        }

        let mut stream = cfb.open_stream(&stream_path)
            .map_err(|e| AppError::ole(format!("Section{section_idx} open failed: {e}")))?;

        let mut raw = Vec::new();
        stream.read_to_end(&mut raw)
            .map_err(|e| AppError::Io(e))?;

        // 압축된 경우 zlib 디컴프레션
        let data = if header.compressed {
            decompress_zlib(&raw)?
        } else {
            raw
        };

        let paragraphs = parse_section_data(&data)?;
        sections.push(HwpSection {
            index: section_idx,
            paragraphs,
        });

        section_idx += 1;
    }

    if sections.is_empty() {
        debug!("No BodyText sections found — possibly empty document");
    }

    Ok(sections)
}

/// zlib 압축 해제 (deflate, no header)
fn decompress_zlib(data: &[u8]) -> Result<Vec<u8>> {
    use std::io::Read;

    // HWP의 zlib 압축은 raw deflate (no zlib header, window bits = -15)
    // 표준 라이브러리만으로는 처리하기 어려우므로 flate2를 이후 추가 예정.
    // 현재는 cfb 크레이트가 스트림을 이미 원시 바이트로 노출하므로
    // 압축 플래그가 있을 경우 경고 후 원본 반환 (추후 구현)
    log::warn!("zlib decompression not yet implemented — returning raw bytes");
    Ok(data.to_vec())
}

/// 섹션 데이터(레코드 스트림)에서 단락 목록 추출
fn parse_section_data(data: &[u8]) -> Result<Vec<HwpParagraph>> {
    let records = parse_records(data)?;
    let mut paragraphs = Vec::new();
    let mut para_idx = 0usize;
    let mut current_text = String::new();
    let mut current_controls: Vec<InlineControl> = Vec::new();

    for record in &records {
        match record.tag {
            HwpTag::ParaHeader => {
                // 이전 단락 저장
                if para_idx > 0 || !current_text.is_empty() {
                    paragraphs.push(HwpParagraph {
                        index: para_idx,
                        text: current_text.clone(),
                        controls: current_controls.clone(),
                    });
                    para_idx += 1;
                    current_text.clear();
                    current_controls.clear();
                }
            }
            HwpTag::ParaText => {
                let text = extract_para_text(record)?;
                current_text.push_str(&text);
            }
            HwpTag::Control => {
                if record.data.len() >= 4 {
                    let ctrl_id = u32::from_le_bytes([
                        record.data[0],
                        record.data[1],
                        record.data[2],
                        record.data[3],
                    ]);
                    let kind = classify_control(ctrl_id);
                    current_controls.push(InlineControl { ctrl_id, kind });
                }
            }
            _ => {}
        }
    }

    // 마지막 단락
    if !current_text.is_empty() || !current_controls.is_empty() {
        paragraphs.push(HwpParagraph {
            index: para_idx,
            text: current_text,
            controls: current_controls,
        });
    }

    Ok(paragraphs)
}

/// 제어 ID로 제어 유형 분류
fn classify_control(ctrl_id: u32) -> InlineControlKind {
    // HWP 제어 문자 ID (4-byte ASCII, little-endian)
    // 예: 'tbl\x00' = 표, 'gso\x00' = 그림/도형
    match ctrl_id {
        0x006C6274 => InlineControlKind::Table,     // "tbl"
        0x006F7367 => InlineControlKind::Image,     // "gso"
        0x00717365 => InlineControlKind::Equation,  // "esq"
        0x25000000 => InlineControlKind::FieldBegin,
        0x27000000 => InlineControlKind::FieldEnd,
        _ => InlineControlKind::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_table_control() {
        assert!(matches!(
            classify_control(0x006C6274),
            InlineControlKind::Table
        ));
    }

    #[test]
    fn classify_unknown_control() {
        assert!(matches!(
            classify_control(0xDEADBEEF),
            InlineControlKind::Other
        ));
    }
}
