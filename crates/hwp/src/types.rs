//! HWP 파서에서 사용하는 도메인 타입
//!
//! # 지원 버전
//! HWP 5.0.x.x ~ 5.1.x.x
//!
//! # 파일 구조 개요
//! HWP 파일은 OLE Compound Document(CFB) 포맷입니다.
//! - FileHeader 스트림: 매직 문자열, 버전, 플래그
//! - DocInfo 스트림: 글꼴/글자 모양/문단 모양 등 메타 (zlib 압축)
//! - BodyText/SectionN 스트림: 실제 본문 레코드 (zlib 압축)
//!
//! # 레코드 헤더 (32비트 리틀 엔디안)
//! ```text
//! [31:20] size   — 12비트 데이터 크기 (0xFFF이면 뒤 4바이트에 실제 크기)
//! [19:16] level  — 4비트 계층 깊이
//! [15: 0] tag_id — 16비트 태그 ID
//! ```

use serde::{Deserialize, Serialize};

// ──────────────────────────────────────────────
// HWP 파일 헤더 (FileHeader 스트림)
// HWP 5.0 spec §2.1
// ──────────────────────────────────────────────

/// HWP 파일 헤더 매직 바이트 (24 bytes)
pub const HWP_SIGNATURE: &[u8] = b"HWP Document File\x00\x00\x00\x00\x00\x00\x00";

/// HWP 파일 헤더 구조체 (총 256 bytes)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HwpFileHeader {
    /// 파일 버전 (예: 5.1.0.0)
    pub version: HwpVersion,
    /// 압축 여부 (bit 0)
    pub compressed: bool,
    /// 암호화 여부 (bit 1)
    pub encrypted: bool,
    /// 분산 저장 여부 (bit 2)
    pub distributed: bool,
    /// 스크립트 저장 여부 (bit 3)
    pub script: bool,
    /// 개정추적 여부 (bit 4)
    pub drm: bool,
    /// XML 템플릿 여부 (bit 5)
    pub has_xml_template: bool,
    /// 변경 추적 여부 (bit 8)
    pub track_change: bool,
}

/// HWP 버전 정보
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HwpVersion {
    pub major: u8,
    pub minor: u8,
    pub micro: u8,
    pub build: u8,
}

impl std::fmt::Display for HwpVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}.{}", self.major, self.minor, self.micro, self.build)
    }
}

// ──────────────────────────────────────────────
// 레코드 / 태그 타입
// ──────────────────────────────────────────────

/// HWP 레코드 태그 ID (HWPTAG_*)
///
/// HWPTAG_BEGIN = 0x010 을 기준으로 순차 증가합니다.
/// DocInfo 및 BodyText/SectionN 스트림에서 공통으로 사용됩니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u16)]
pub enum HwpTag {
    // ── DocInfo 레코드 ────────────────────────────────────────────────────
    /// 문서 전체 속성 (용지 크기, 여백, 단 수 등)
    DocumentProperties = 0x0010,
    /// ID 매핑 테이블 (글꼴/테두리/글자 모양 등의 개수 선언)
    IdMappings = 0x0011,
    /// 바이너리 데이터 참조 (이미지, OLE 오브젝트)
    BinData = 0x0012,
    /// 글꼴 이름 (HWPTAG_FACE_NAME)
    FaceNameList = 0x0013,
    /// 테두리/채우기 정보
    BorderFillList = 0x0014,
    /// 글자 모양 (크기, 색상, 굵기, 기울기 등)
    CharShapeList = 0x0015,
    /// 탭 정의
    TabDefList = 0x0016,
    /// 번호 매기기 정보
    NumberingList = 0x0017,
    /// 글머리 기호 정보
    BulletList = 0x0018,
    /// 문단 모양 (들여쓰기, 줄 간격, 정렬 등)
    ParaShapeList = 0x0019,
    /// 스타일 정의
    StyleList = 0x001A,
    /// 문서 데이터 (부가 정보)
    DocData = 0x001B,
    /// 배포용 문서 보안 데이터
    DistributeDocData = 0x001C,
    /// 호환 문서 정보
    CompatibleDocument = 0x001E,
    /// 레이아웃 호환성
    LayoutCompatibility = 0x001F,
    /// 변경 추적 정보 (버전 5.0.3.2+)
    TrackChange = 0x0020,

    // ── BodyText 섹션 레코드 ──────────────────────────────────────────────
    /// 섹션 정의 (BodyText 시작)
    BodyText = 0x0031,
    /// 문단 헤더 (HWPTAG_PARA_HEADER) — 문단 속성, 글자 수
    ParaHeader = 0x0034,
    /// 문단 텍스트 (HWPTAG_PARA_TEXT) — 유니코드 글자 배열
    ParaText = 0x0035,
    /// 문단 내 글자 모양 변경 위치 (HWPTAG_PARA_CHAR_SHAPE)
    ParaCharShape = 0x0036,
    /// 문단 줄 세그먼트 (레이아웃 정보)
    ParaLineSeg = 0x0037,
    /// 문단 범위 태그 (하이퍼링크, 필드 등)
    ParaRangeTag = 0x0038,
    /// 컨트롤 헤더 (HWPTAG_CTRL_HEADER) — 표/그림/필드 시작
    Control = 0x003A,
    /// 리스트 헤더 (HWPTAG_LIST_HEADER) — 표 셀, 머리말/꼬리말 하위 문단
    ListHeader = 0x003B,
    /// 페이지 정의
    PageDef = 0x003C,
    /// 각주/미주 모양
    FootnoteShape = 0x003D,
    /// 페이지 테두리/배경
    PageBorderFill = 0x003E,
    /// 단 정의 (기존 ColumnDef)
    ColumnDef = 0x003A,
    /// 도형 컴포넌트 (HWPTAG_SHAPE_COMPONENT)
    ShapeComponent = 0x0045,
    /// 표 정보 (HWPTAG_TABLE)
    Table = 0x0047,
    /// 셀 주소 (행, 열, 행 병합, 열 병합)
    CellAddress = 0x004C,
    /// 그림 컴포넌트 (HWPTAG_SHAPE_COMPONENT_PICTURE)
    ShapeComponentPicture = 0x004E,
    /// OLE 오브젝트 컴포넌트
    ShapeComponentOle = 0x004F,
    /// 알 수 없는 태그 (관대한 파싱 시 건너뜀)
    Unknown,
}

impl From<u16> for HwpTag {
    fn from(v: u16) -> Self {
        match v {
            0x0010 => HwpTag::DocumentProperties,
            0x0011 => HwpTag::IdMappings,
            0x0012 => HwpTag::BinData,
            0x0013 => HwpTag::FaceNameList,
            0x0014 => HwpTag::BorderFillList,
            0x0015 => HwpTag::CharShapeList,
            0x0016 => HwpTag::TabDefList,
            0x0017 => HwpTag::NumberingList,
            0x0018 => HwpTag::BulletList,
            0x0019 => HwpTag::ParaShapeList,
            0x001A => HwpTag::StyleList,
            0x001B => HwpTag::DocData,
            0x001C => HwpTag::DistributeDocData,
            0x001E => HwpTag::CompatibleDocument,
            0x001F => HwpTag::LayoutCompatibility,
            0x0020 => HwpTag::TrackChange,
            0x0031 => HwpTag::BodyText,
            0x0034 => HwpTag::ParaHeader,
            0x0035 => HwpTag::ParaText,
            0x0036 => HwpTag::ParaCharShape,
            0x0037 => HwpTag::ParaLineSeg,
            0x0038 => HwpTag::ParaRangeTag,
            0x003A => HwpTag::Control,   // CtrlHeader (Control 필드 재사용)
            0x003B => HwpTag::ListHeader,
            0x003C => HwpTag::PageDef,
            0x003D => HwpTag::FootnoteShape,
            0x003E => HwpTag::PageBorderFill,
            0x0045 => HwpTag::ShapeComponent,
            0x0047 => HwpTag::Table,
            0x004C => HwpTag::CellAddress,
            0x004E => HwpTag::ShapeComponentPicture,
            0x004F => HwpTag::ShapeComponentOle,
            _ => HwpTag::Unknown,
        }
    }
}

// ──────────────────────────────────────────────
// 레코드 구조체
// ──────────────────────────────────────────────

/// HWP 스트림 내 단일 레코드
///
/// 레코드 헤더(32비트 리틀 엔디안):
/// ```text
/// [31:20] size   — 12비트 (0xFFF이면 헤더 뒤 4바이트에 실제 크기)
/// [19:16] level  — 4비트 (계층 깊이, 0 = 최상위)
/// [15: 0] tag_id — 16비트 태그 ID
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HwpRecord {
    /// 레코드 태그 ID
    pub tag_id: u16,
    /// 계층 레벨 (0 = 최상위)
    pub level: u8,
    /// 데이터 크기 (바이트)
    pub size: u32,
    /// 레코드 원시 데이터
    pub data: Vec<u8>,
}

impl HwpRecord {
    /// 32비트 헤더에서 (tag_id, level, size) 파싱
    /// size == 0xFFF이면 호출자가 뒤 4바이트를 추가로 읽어야 합니다.
    pub fn parse_header(header: u32) -> (u16, u8, u32) {
        let tag_id = (header & 0x0000_FFFF) as u16;
        let level  = ((header >> 16) & 0x000F) as u8;
        let size   = (header >> 20) as u32;
        (tag_id, level, size)
    }

    /// 태그를 HwpTag 열거형으로 변환
    pub fn tag(&self) -> HwpTag {
        HwpTag::from(self.tag_id)
    }
}

// ──────────────────────────────────────────────
// 파싱 결과 도메인 모델
// ──────────────────────────────────────────────

/// 파싱된 HWP 문서
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HwpDocument {
    /// 파일 경로
    pub path: String,
    /// 파일 헤더
    pub header: HwpFileHeader,
    /// 섹션 목록
    pub sections: Vec<HwpSection>,
    /// DocInfo에서 읽은 글자 모양 목록
    pub char_shapes: Vec<CharShape>,
    /// DocInfo에서 읽은 글꼴 이름 목록
    pub face_names: Vec<FaceName>,
    /// 파싱 중 발생한 비치명적 경고
    pub warnings: Vec<HwpParseWarning>,
}

impl HwpDocument {
    /// 전체 문서의 플레인 텍스트 추출
    pub fn plain_text(&self) -> String {
        self.sections
            .iter()
            .flat_map(|s| s.paragraphs.iter())
            .map(|p| p.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// 전체 단락 목록 (섹션 경계 무시)
    pub fn all_paragraphs(&self) -> Vec<&HwpParagraph> {
        self.sections
            .iter()
            .flat_map(|s| s.paragraphs.iter())
            .collect()
    }
}

/// HWP 섹션 (BodyText/SectionN 스트림 1:1 대응)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HwpSection {
    pub index: usize,
    pub paragraphs: Vec<HwpParagraph>,
}

/// HWP 단락
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HwpParagraph {
    /// 섹션 내 단락 인덱스
    pub index: usize,
    /// 플레인 텍스트 내용 (HWPTAG_PARA_TEXT에서 추출)
    pub text: String,
    /// 단락에 포함된 인라인 제어 문자 정보 (표, 그림 등)
    pub controls: Vec<InlineControl>,
    /// 글자 모양 변경 위치 목록 (HWPTAG_PARA_CHAR_SHAPE)
    pub char_shape_changes: Vec<CharShapeChange>,
}

// ──────────────────────────────────────────────
// 텍스트 요소
// ──────────────────────────────────────────────

/// HWPTAG_PARA_TEXT 내 개별 글자 요소
///
/// 코드 범위별 처리:
/// - 0x0000        : NULL (무시)
/// - 0x000A        : 줄 바꿈
/// - 0x000D        : 문단 끝
/// - 0x0001~0x001F : 컨트롤 코드 (뒤에 12바이트 추가 데이터)
/// - 0x0020~       : 일반 유니코드 글자
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HwpChar {
    /// 일반 유니코드 글자
    Text(char),
    /// 줄 바꿈 (0x000A)
    LineBreak,
    /// 문단 끝 (0x000D)
    ParaBreak,
    /// 컨트롤 코드 + 12바이트 부가 데이터
    Control { code: u16, data: [u8; 12] },
}

// ──────────────────────────────────────────────
// 글자 모양 변경
// ──────────────────────────────────────────────

/// 문단 내 특정 위치부터 적용되는 글자 모양 변경 (HWPTAG_PARA_CHAR_SHAPE)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharShapeChange {
    /// 변경이 시작되는 문단 내 글자 위치 (0-based)
    pub pos: u32,
    /// 적용할 글자 모양 ID (DocInfo char_shapes 인덱스)
    pub char_shape_id: u32,
}

// ──────────────────────────────────────────────
// 글자 모양 (DocInfo)
// ──────────────────────────────────────────────

/// 글자 모양 속성 (HWPTAG_CHAR_SHAPE / CharShapeList)
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CharShape {
    /// 언어별 글꼴 ID [한글, 영문, 한자, 일어, 기타, 심볼, 사용자]
    pub face_name_ids: [u16; 7],
    /// 기준 크기 (포인트 × 100)
    pub base_size: u32,
    /// 글자 색상 (ARGB)
    pub char_color: u32,
    /// 굵게
    pub bold: bool,
    /// 기울임꼴
    pub italic: bool,
    /// 밑줄
    pub underline: bool,
    /// 취소선
    pub strikethrough: bool,
    /// 위 첨자
    pub superscript: bool,
    /// 아래 첨자
    pub subscript: bool,
}

// ──────────────────────────────────────────────
// 글꼴 이름 (DocInfo)
// ──────────────────────────────────────────────

/// 글꼴 이름 항목 (HWPTAG_FACE_NAME)
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FaceName {
    /// 글꼴 이름 (UTF-16LE 디코딩)
    pub name: String,
    /// 대체 글꼴 이름
    pub substitute_name: Option<String>,
}

// ──────────────────────────────────────────────
// 인라인 제어 개체
// ──────────────────────────────────────────────

/// 단락에 포함된 인라인 제어 개체
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InlineControl {
    pub ctrl_id: u32,
    pub kind: InlineControlKind,
}

/// 인라인 제어 개체 종류
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum InlineControlKind {
    /// 표 (HWPTAG_TABLE)
    Table(HwpTable),
    /// 그림 (HWPTAG_SHAPE_COMPONENT_PICTURE)
    Image(HwpPicture),
    /// 수식
    Equation,
    /// 필드 시작
    FieldBegin,
    /// 필드 끝
    FieldEnd,
    /// 기타 (지원하지 않는 컨트롤)
    Other,
}

// ──────────────────────────────────────────────
// 표 (Table)
// ──────────────────────────────────────────────

/// 표 구조 (HWPTAG_TABLE)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HwpTable {
    /// 행 수
    pub rows: u16,
    /// 열 수
    pub cols: u16,
    /// 각 행의 높이 (hwpunit)
    pub row_heights: Vec<u32>,
    /// 셀 목록
    pub cells: Vec<HwpTableCell>,
}

/// 표 셀 (HWPTAG_LIST_HEADER + 재귀적 문단 목록)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HwpTableCell {
    /// 시작 행 (0-based)
    pub row: u16,
    /// 시작 열 (0-based)
    pub col: u16,
    /// 행 병합 수
    pub row_span: u16,
    /// 열 병합 수
    pub col_span: u16,
    /// 셀 너비 (hwpunit)
    pub width: u32,
    /// 셀 높이 (hwpunit)
    pub height: u32,
    /// 셀 내 문단 목록
    pub paragraphs: Vec<HwpParagraph>,
}

impl HwpTableCell {
    /// 셀 내 모든 텍스트 추출 (문단 구분 \n)
    pub fn extract_text(&self) -> String {
        self.paragraphs.iter()
            .map(|p| p.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

// ──────────────────────────────────────────────
// 그림 (Picture)
// ──────────────────────────────────────────────

/// 그림 정보 (HWPTAG_SHAPE_COMPONENT_PICTURE)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HwpPicture {
    /// 바이너리 데이터 ID (BinData 스트림 인덱스)
    pub bin_data_id: u16,
    /// 너비 (hwpunit)
    pub width: u32,
    /// 높이 (hwpunit)
    pub height: u32,
}

// ──────────────────────────────────────────────
// 에러 / 경고
// ──────────────────────────────────────────────

/// 파싱 중 발생한 비치명적 경고
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HwpParseWarning {
    /// 알 수 없는 태그 ID — 건너뜀
    UnknownTag(u16),
    /// 레코드 데이터 크기 불일치
    UnexpectedRecordSize { tag_id: u16, expected: usize, actual: usize },
    /// 지원하지 않는 컨트롤 타입
    UnsupportedControl(u32),
    /// 글꼴 인덱스 범위 초과
    FaceNameIndexOutOfRange(u16),
}

/// HWP 파서 에러
#[derive(Debug)]
pub enum HwpError {
    /// I/O 에러
    Io(std::io::Error),
    /// HWP 파일이 아님 (매직 문자열 불일치)
    InvalidMagic,
    /// 지원하지 않는 HWP 버전
    UnsupportedVersion(HwpVersion),
    /// 문서가 암호로 보호됨
    Encrypted,
    /// zlib 압축 해제 실패
    DecompressError(String),
    /// 레코드 데이터 파싱 실패
    ParseError(String),
    /// OLE/CFB 구조 파싱 실패
    OleError(String),
}

impl std::fmt::Display for HwpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e)                 => write!(f, "IO error: {}", e),
            Self::InvalidMagic          => write!(f, "Not a valid HWP file (invalid magic)"),
            Self::UnsupportedVersion(v) => write!(f, "Unsupported HWP version: {}", v),
            Self::Encrypted             => write!(f, "HWP file is password-protected"),
            Self::DecompressError(msg)  => write!(f, "Decompression failed: {}", msg),
            Self::ParseError(msg)       => write!(f, "Parse error: {}", msg),
            Self::OleError(msg)         => write!(f, "OLE/CFB error: {}", msg),
        }
    }
}

impl std::error::Error for HwpError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for HwpError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

// ──────────────────────────────────────────────
// 단위 변환 유틸리티
// ──────────────────────────────────────────────

/// hwpunit → 밀리미터 변환 (1 hwpunit = 1/7200인치)
pub fn hwpunit_to_mm(hwpunit: u32) -> f64 {
    hwpunit as f64 * 25.4 / 7200.0
}

/// 기준 크기(포인트 × 100) → 포인트
pub fn base_size_to_pt(base_size: u32) -> f64 {
    base_size as f64 / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_display() {
        let v = HwpVersion { major: 5, minor: 0, micro: 3, build: 2 };
        assert_eq!(v.to_string(), "5.0.3.2");
    }

    #[test]
    fn test_tag_from_u16() {
        assert_eq!(HwpTag::from(0x0034u16), HwpTag::ParaHeader);
        assert_eq!(HwpTag::from(0x0035u16), HwpTag::ParaText);
        assert_eq!(HwpTag::from(0x0047u16), HwpTag::Table);
        assert_eq!(HwpTag::from(0x004Eu16), HwpTag::ShapeComponentPicture);
        assert_eq!(HwpTag::from(0x9999u16), HwpTag::Unknown);
    }

    #[test]
    fn test_record_header_parse() {
        // tag=0x035, level=1, size=10
        let header: u32 = (10u32 << 20) | (1u32 << 16) | 0x035;
        let (tag_id, level, size) = HwpRecord::parse_header(header);
        assert_eq!(tag_id, 0x035);
        assert_eq!(level, 1);
        assert_eq!(size, 10);
    }

    #[test]
    fn test_hwpunit_to_mm() {
        // A4 용지 너비 ≈ 210mm → 약 59535 hwpunit
        let mm = hwpunit_to_mm(59535);
        assert!((mm - 210.0).abs() < 1.0, "expected ~210mm, got {}", mm);
    }

    #[test]
    fn test_base_size_to_pt() {
        assert!((base_size_to_pt(1000) - 10.0).abs() < f64::EPSILON);
    }
}
