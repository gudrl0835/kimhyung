//! HWP 파일 파서
//!
//! HWP 5.0 파일은 OLE2 Compound Document 컨테이너로 구성됩니다.
//! 주요 스트림:
//!   - `FileHeader`   : 문서 전역 속성
//!   - `BodyText/Section0` ~ `Section{N}` : 본문 단락 데이터
//!   - `DocInfo`      : 문서 정보 (스타일, 폰트 등)

use std::io::Read;
use std::path::Path;

use cfb::CompoundFile;
use log::debug;

use athat2_core::{AppError, Result};

use crate::record::{extract_para_text, parse_records};
use crate::types::{
    CharShapeChange, HwpDocument, HwpFileHeader, HwpParagraph, HwpParseWarning,
    HwpSection, HwpTag, HwpVersion, InlineControl, InlineControlKind, HWP_SIGNATURE,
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
    let file = std::fs::File::open(path).map_err(AppError::Io)?;

    let mut cfb =
        CompoundFile::open(file).map_err(|e| AppError::ole(format!("OLE open failed: {e}")))?;

    // 1. FileHeader 스트림 파싱
    let header = parse_file_header(&mut cfb)?;

    debug!("HWP version: {}", header.version);
    debug!("compressed: {}", header.compressed);

    // 2. BodyText 섹션 파싱
    let (sections, warnings) = parse_body_text(&mut cfb, &header)?;

    Ok(HwpDocument {
        path: path.to_string_lossy().into_owned(),
        header,
        sections,
        char_shapes: Vec::new(), // TODO: DocInfo 파싱
        face_names: Vec::new(),  // TODO: DocInfo 파싱
        warnings,
    })
}

// ──────────────────────────────────────────────
// FileHeader 파싱
// ──────────────────────────────────────────────

fn parse_file_header<F>(cfb: &mut CompoundFile<F>) -> Result<HwpFileHeader>
where
    F: Read + std::io::Seek,
{
    let mut stream = cfb
        .open_stream("/FileHeader")
        .map_err(|e| AppError::ole(format!("FileHeader stream not found: {e}")))?;

    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).map_err(AppError::Io)?;

    // 최소 크기 검증
    if buf.len() < 40 {
        return Err(AppError::hwp("FileHeader too short"));
    }

    // 매직 바이트 검증 (첫 16 bytes)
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
        compressed: (flags & 0x01) != 0,
        encrypted: (flags & 0x02) != 0,
        distributed: (flags & 0x04) != 0,
        script: (flags & 0x08) != 0,
        drm: (flags & 0x10) != 0,
        has_xml_template: (flags & 0x20) != 0,
        track_change: (flags & 0x100) != 0,
    })
}

// ──────────────────────────────────────────────
// BodyText 파싱
// ──────────────────────────────────────────────

fn parse_body_text<F>(
    cfb: &mut CompoundFile<F>,
    header: &HwpFileHeader,
) -> Result<(Vec<HwpSection>, Vec<HwpParseWarning>)>
where
    F: Read + std::io::Seek,
{
    let mut sections = Vec::new();
    let mut warnings = Vec::new();
    let mut section_idx = 0usize;

    loop {
        let stream_path = format!("/BodyText/Section{section_idx}");

        if !cfb.is_stream(&stream_path) {
            break;
        }

        let mut stream = cfb
            .open_stream(&stream_path)
            .map_err(|e| AppError::ole(format!("Section{section_idx} open failed: {e}")))?;

        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).map_err(AppError::Io)?;

        // 압축된 경우 zlib 디컴프레션
        let data = if header.compressed {
            decompress_zlib(&raw)?
        } else {
            raw
        };

        let (paragraphs, section_warnings) = parse_section_data(&data)?;
        warnings.extend(section_warnings);

        sections.push(HwpSection {
            index: section_idx,
            paragraphs,
        });

        section_idx += 1;
    }

    if sections.is_empty() {
        debug!("No BodyText sections found — possibly empty document");
    }

    Ok((sections, warnings))
}

/// zlib 압축 해제 (zlib 헤더 있는 deflate)
fn decompress_zlib(data: &[u8]) -> Result<Vec<u8>> {
    use flate2::read::ZlibDecoder;

    if data.is_empty() {
        return Ok(Vec::new());
    }
    let mut decoder = ZlibDecoder::new(data);
    let mut decompressed = Vec::new();
    decoder.read_to_end(&mut decompressed)
        .map_err(|e| AppError::hwp(format!("zlib decompression failed: {e}")))?;
    Ok(decompressed)
}

/// 섹션 데이터(레코드 스트림)에서 단락 목록 추출
fn parse_section_data(data: &[u8]) -> Result<(Vec<HwpParagraph>, Vec<HwpParseWarning>)> {
    let records = parse_records(data)?;
    let mut paragraphs: Vec<HwpParagraph> = Vec::new();
    let mut warnings: Vec<HwpParseWarning> = Vec::new();

    let mut para_idx = 0usize;
    let mut current_text = String::new();
    let mut current_controls: Vec<InlineControl> = Vec::new();
    let mut current_char_shapes: Vec<CharShapeChange> = Vec::new();
    let mut in_paragraph = false;

    for record in &records {
        match record.tag {
            HwpTag::ParaHeader => {
                // 이전 단락 저장 (두 번째 ParaHeader부터)
                if in_paragraph {
                    paragraphs.push(HwpParagraph {
                        index: para_idx,
                        text: std::mem::take(&mut current_text),
                        controls: std::mem::take(&mut current_controls),
                        char_shape_changes: std::mem::take(&mut current_char_shapes),
                    });
                    para_idx += 1;
                }
                in_paragraph = true;
            }
            HwpTag::ParaText => {
                let text = extract_para_text(record)?;
                current_text.push_str(&text);
            }
            HwpTag::ParaCharShape => {
                if let Ok(changes) = parse_char_shape_changes(record) {
                    current_char_shapes.extend(changes);
                }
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
                    if matches!(kind, InlineControlKind::Other) {
                        warnings.push(HwpParseWarning::UnsupportedControl(ctrl_id));
                    }
                    current_controls.push(InlineControl { ctrl_id, kind });
                }
            }
            HwpTag::Unknown => {
                warnings.push(HwpParseWarning::UnknownTag(record.tag_id()));
            }
            _ => {}
        }
    }

    // 마지막 단락 저장
    if in_paragraph {
        paragraphs.push(HwpParagraph {
            index: para_idx,
            text: current_text,
            controls: current_controls,
            char_shape_changes: current_char_shapes,
        });
    }

    Ok((paragraphs, warnings))
}

/// ParaCharShape 레코드에서 글자 모양 변경 위치 파싱
fn parse_char_shape_changes(record: &crate::record::Record) -> Result<Vec<CharShapeChange>> {
    if record.data.len() < 8 {
        return Ok(Vec::new());
    }

    let count = u32::from_le_bytes([
        record.data[0],
        record.data[1],
        record.data[2],
        record.data[3],
    ]) as usize;

    let mut changes = Vec::with_capacity(count);
    let mut offset = 4usize;

    for _ in 0..count {
        if offset + 8 > record.data.len() {
            break;
        }
        let pos = u32::from_le_bytes([
            record.data[offset],
            record.data[offset + 1],
            record.data[offset + 2],
            record.data[offset + 3],
        ]);
        let char_shape_id = u32::from_le_bytes([
            record.data[offset + 4],
            record.data[offset + 5],
            record.data[offset + 6],
            record.data[offset + 7],
        ]);
        changes.push(CharShapeChange { pos, char_shape_id });
        offset += 8;
    }

    Ok(changes)
}

/// 제어 ID로 제어 유형 분류
fn classify_control(ctrl_id: u32) -> InlineControlKind {
    // HWP 제어 문자 ID (4-byte ASCII, little-endian)
    match ctrl_id {
        0x006C6274 => InlineControlKind::Other, // "tbl" — 표는 별도 파싱 필요
        0x006F7367 => InlineControlKind::Other, // "gso" — 그림
        0x25000000 => InlineControlKind::FieldBegin,
        0x27000000 => InlineControlKind::FieldEnd,
        0x00717365 => InlineControlKind::Equation,
        _ => InlineControlKind::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_field_begin() {
        assert!(matches!(
            classify_control(0x25000000),
            InlineControlKind::FieldBegin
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
