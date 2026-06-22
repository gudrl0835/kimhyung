# HWP 파서 상세 설계 문서

## 프로젝트: aTHAT2 — HWP 문서 비교 도구

---

## 1. HWP 파일 바이너리 구조

### 1.1 OLE Compound Document 포맷

HWP 5.x 파일은 Microsoft의 OLE Compound Document (CFB, Compound File Binary) 포맷을 기반으로 합니다.
파일 내부는 "스토리지(Storage)"와 "스트림(Stream)"으로 구성된 가상 파일 시스템입니다.

```
[HWP 파일 (OLE Container)]
├── FileHeader           ← 파일 식별자 및 버전 정보 (스트림)
├── DocInfo              ← 문서 설정 정보 (스트림, 압축됨)
├── BodyText/            ← 본문 텍스트 (스토리지)
│   ├── Section0         ← 첫 번째 섹션 (스트림, 압축됨)
│   ├── Section1
│   └── ...
├── BinData/             ← 바이너리 데이터 (이미지 등)
├── Scripts/             ← 매크로 스크립트
└── PrvText              ← 미리보기 텍스트 (평문)
```

### 1.2 OLE 섹터 구조

OLE 파일은 고정 크기(512바이트 또는 4096바이트) 섹터로 분할됩니다:

```
오프셋  크기   설명
0x000   8      매직 넘버: D0 CF 11 E0 A1 B1 1A E1
0x008   16     CLSID
0x018   2      마이너 버전
0x01A   2      메이저 버전 (3 또는 4)
0x01C   2      바이트 오더 (FE FF = 리틀 엔디안)
0x01E   2      섹터 크기 (2^n, 보통 9 = 512바이트)
...
```

### 1.3 HWP 레코드 헤더 구조

DocInfo 및 BodyText 스트림 내부는 레코드 단위로 구성됩니다.
각 레코드는 4바이트 헤더로 시작합니다:

```
비트 레이아웃 (32비트 리틀 엔디안):
 [31:20] 크기(size)    — 12비트, 레코드 데이터 크기 (바이트)
 [19:16] 레벨(level)   — 4비트, 레코드 계층 깊이
 [15: 0] 태그ID        — 16비트, 레코드 종류 식별자

단, size == 0xFFF (4095)이면 헤더 뒤에 추가 4바이트로 실제 크기를 읽음:
  header(4) + extended_size(4) + data(extended_size)

일반:
  header(4) + data(size)
```

---

## 2. 레코드 태그 ID 목록

태그 ID는 `0x010`(16)부터 시작하며, 실제 태그 기본값은 `HWPTAG_BEGIN = 0x010`입니다.

| 태그 상수명                    | 태그 ID (hex) | 태그 ID (dec) | 설명                            |
|-------------------------------|--------------|--------------|-------------------------------|
| HWPTAG_DOCUMENT_PROPERTIES    | 0x010        | 16           | 문서 전체 속성 (용지, 여백 등)   |
| HWPTAG_ID_MAPPINGS            | 0x011        | 17           | ID 매핑 테이블                  |
| HWPTAG_BIN_DATA               | 0x012        | 18           | 바이너리 데이터 참조             |
| HWPTAG_FACE_NAME              | 0x013        | 19           | 글꼴 이름                       |
| HWPTAG_BORDER_FILL            | 0x014        | 20           | 테두리/채우기 정보               |
| HWPTAG_CHAR_SHAPE             | 0x015        | 21           | 글자 모양 (크기, 색상, 굵기 등)  |
| HWPTAG_TAB_DEF                | 0x016        | 22           | 탭 정의                         |
| HWPTAG_NUMBERING              | 0x017        | 23           | 번호 매기기 정보                 |
| HWPTAG_BULLET                 | 0x018        | 24           | 글머리 기호                     |
| HWPTAG_PARA_SHAPE             | 0x019        | 25           | 문단 모양                       |
| HWPTAG_STYLE                  | 0x01A        | 26           | 스타일                          |
| HWPTAG_DOC_DATA               | 0x01B        | 27           | 문서 데이터                     |
| HWPTAG_DISTRIBUTE_DOC_DATA    | 0x01C        | 28           | 배포용 문서 데이터               |
| HWPTAG_COMPATIBLE_DOCUMENT    | 0x01E        | 30           | 호환 문서 정보                  |
| HWPTAG_LAYOUT_COMPATIBILITY   | 0x01F        | 31           | 레이아웃 호환성                  |
| HWPTAG_PARA_HEADER            | 0x034        | 52           | 문단 헤더 (문단 속성)            |
| HWPTAG_PARA_TEXT              | 0x035        | 53           | 문단 텍스트 (실제 글자 데이터)   |
| HWPTAG_PARA_CHAR_SHAPE        | 0x036        | 54           | 문단 내 글자 모양 변경 정보      |
| HWPTAG_PARA_LINE_SEG          | 0x037        | 55           | 문단 줄 세그먼트                 |
| HWPTAG_PARA_RANGE_TAG         | 0x038        | 56           | 문단 범위 태그                  |
| HWPTAG_CTRL_HEADER            | 0x03A        | 58           | 컨트롤 헤더 (표, 그림 등의 시작) |
| HWPTAG_LIST_HEADER            | 0x03B        | 59           | 리스트 헤더 (표 셀 등)          |
| HWPTAG_PAGE_DEF               | 0x03C        | 60           | 페이지 정의                     |
| HWPTAG_FOOTNOTE_SHAPE         | 0x03D        | 61           | 각주 모양                       |
| HWPTAG_PAGE_BORDER_FILL       | 0x03E        | 62           | 페이지 테두리/배경               |
| HWPTAG_SHAPE_COMPONENT        | 0x045        | 69           | 도형 컴포넌트                   |
| HWPTAG_TABLE                  | 0x047        | 71           | 표 정보                         |
| HWPTAG_SHAPE_COMPONENT_PICTURE| 0x04E        | 78           | 그림 컴포넌트                   |

---

## 3. 파싱 순서

```
파싱 흐름:

1. OLE 컨테이너 열기 (cfb 크레이트)
   └── FileHeader 스트림 읽기
       ├── 매직 문자열 확인: "HWP Document File"
       ├── 버전 파싱 (major.minor.micro.build)
       └── 플래그 파싱 (압축 여부, 암호화 여부 등)

2. DocInfo 스트림 읽기 (zlib 압축 해제 후 레코드 파싱)
   ├── HWPTAG_DOCUMENT_PROPERTIES → 용지 크기, 여백
   ├── HWPTAG_FACE_NAME           → 글꼴 목록
   ├── HWPTAG_CHAR_SHAPE          → 글자 모양 목록
   ├── HWPTAG_PARA_SHAPE          → 문단 모양 목록
   └── HWPTAG_STYLE               → 스타일 목록

3. BodyText/Section0, Section1, ... 스트림 읽기 (zlib 압축 해제 후)
   └── 섹션(Section) 반복:
       └── 문단(Paragraph) 반복:
           ├── HWPTAG_PARA_HEADER     → 문단 속성 파싱
           ├── HWPTAG_PARA_TEXT       → 텍스트 추출
           ├── HWPTAG_PARA_CHAR_SHAPE → 글자 모양 변경 위치
           └── HWPTAG_CTRL_HEADER     → 컨트롤 시작 (표/그림)
               ├── HWPTAG_TABLE       → 표 구조 파싱
               │   └── HWPTAG_LIST_HEADER → 셀 파싱 (재귀적 문단 포함)
               └── HWPTAG_SHAPE_COMPONENT_PICTURE → 그림 참조
```

---

## 4. Rust 타입 정의 예시

```rust
// 버전 정보
pub struct HwpVersion {
    pub major: u8,
    pub minor: u8,
    pub micro: u8,
    pub build: u8,
}

// 레코드 헤더
pub struct HwpRecord {
    pub tag_id: u16,
    pub level: u8,
    pub size: u32,
    pub data: Vec<u8>,
}

// 문서 최상위 구조
pub struct HwpDocument {
    pub version: HwpVersion,
    pub sections: Vec<HwpSection>,
    pub char_shapes: Vec<CharShape>,
    pub face_names: Vec<String>,
}

// 섹션
pub struct HwpSection {
    pub paragraphs: Vec<HwpParagraph>,
}

// 문단
pub struct HwpParagraph {
    pub text: HwpText,
    pub char_shapes: Vec<CharShapeChange>,
    pub controls: Vec<HwpControl>,
}

// 텍스트
pub struct HwpText {
    pub chars: Vec<HwpChar>,
}

// 글자 모양
pub struct CharShape {
    pub face_name_ids: [u16; 7], // 언어별 글꼴 인덱스
    pub base_size: u32,          // 포인트 * 100
    pub char_color: u32,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}

// 표
pub struct HwpTable {
    pub rows: u16,
    pub cols: u16,
    pub cells: Vec<HwpTableCell>,
}

// 표 셀
pub struct HwpTableCell {
    pub row: u16,
    pub col: u16,
    pub row_span: u16,
    pub col_span: u16,
    pub paragraphs: Vec<HwpParagraph>,
}

// 에러 타입
pub enum HwpError {
    Io(std::io::Error),
    InvalidMagic,
    UnsupportedVersion(HwpVersion),
    Encrypted,
    DecompressError(String),
    ParseError(String),
    UnknownTag(u16),
}
```

---

## 5. cfb 크레이트를 사용한 OLE 파싱 예시

```rust
use cfb::CompoundFile;
use std::io::{Read, Seek};
use flate2::read::ZlibDecoder;

/// HWP 파일을 열고 FileHeader를 파싱합니다.
pub fn open_hwp(path: &str) -> Result<HwpDocument, HwpError> {
    // OLE 컨테이너 열기
    let file = std::fs::File::open(path).map_err(HwpError::Io)?;
    let mut cfb = CompoundFile::open(file).map_err(|e| HwpError::ParseError(e.to_string()))?;

    // FileHeader 스트림 읽기
    let mut header_stream = cfb.open_stream("/FileHeader")
        .map_err(|e| HwpError::ParseError(e.to_string()))?;
    let version = parse_file_header(&mut header_stream)?;

    // DocInfo 스트림 읽기 (압축 해제 후 레코드 파싱)
    let mut docinfo_stream = cfb.open_stream("/DocInfo")
        .map_err(|e| HwpError::ParseError(e.to_string()))?;
    let docinfo_data = decompress_stream(&mut docinfo_stream)?;
    let doc_info = parse_doc_info(&docinfo_data)?;

    // BodyText 섹션 읽기
    let mut sections = Vec::new();
    let mut section_idx = 0u32;
    loop {
        let path = format!("/BodyText/Section{}", section_idx);
        match cfb.open_stream(&path) {
            Ok(mut stream) => {
                let section_data = decompress_stream(&mut stream)?;
                let section = parse_section(&section_data)?;
                sections.push(section);
                section_idx += 1;
            }
            Err(_) => break,
        }
    }

    Ok(HwpDocument { version, sections, ..Default::default() })
}

/// zlib 압축 스트림 해제
fn decompress_stream<R: Read>(reader: &mut R) -> Result<Vec<u8>, HwpError> {
    let mut decoder = ZlibDecoder::new(reader);
    let mut buf = Vec::new();
    decoder.read_to_end(&mut buf).map_err(|e| HwpError::DecompressError(e.to_string()))?;
    Ok(buf)
}

/// FileHeader에서 버전 파싱
/// 오프셋 32~35: 버전 (build, micro, minor, major 순서로 저장)
fn parse_file_header<R: Read>(reader: &mut R) -> Result<HwpVersion, HwpError> {
    let mut buf = vec![0u8; 256];
    reader.read_exact(&mut buf).map_err(HwpError::Io)?;

    // 매직 문자열 확인 (0~31 바이트)
    let magic = &buf[0..17];
    if magic != b"HWP Document File" {
        return Err(HwpError::InvalidMagic);
    }

    Ok(HwpVersion {
        major: buf[35],
        minor: buf[34],
        micro: buf[33],
        build: buf[32],
    })
}
```

---

## 6. 텍스트 추출 알고리즘

### HWPTAG_PARA_TEXT 구조

`HWPTAG_PARA_TEXT` 레코드의 데이터는 가변 길이 글자 요소의 배열입니다.
각 글자는 2바이트(u16 리틀 엔디안)로 시작하며, 값에 따라 처리 방법이 다릅니다:

```
코드 범위         해석
0x0000           NULL (무시)
0x0001 ~ 0x001F  컨트롤 코드 (표, 그림, 필드 등)
                 → 뒤에 추가 12바이트 컨트롤 데이터가 옴
0x0020 ~ 0xFFFF  일반 유니코드 글자
```

### 텍스트 추출 Rust 코드

```rust
use std::io::{Cursor, Read};

pub enum HwpChar {
    Text(char),
    Control(u16, [u8; 12]),
    LineBreak,
    ParaBreak,
}

/// HWPTAG_PARA_TEXT 데이터에서 글자 목록 추출
pub fn parse_para_text(data: &[u8]) -> Result<Vec<HwpChar>, HwpError> {
    let mut cursor = Cursor::new(data);
    let mut chars = Vec::new();

    loop {
        let mut code_buf = [0u8; 2];
        match cursor.read_exact(&mut code_buf) {
            Err(_) => break,
            Ok(()) => {}
        }
        let code = u16::from_le_bytes(code_buf);

        match code {
            0x0000 => {} // NULL, 무시
            0x000D => chars.push(HwpChar::ParaBreak), // 문단 끝
            0x000A => chars.push(HwpChar::LineBreak),  // 줄 바꿈
            0x0001..=0x001F => {
                // 컨트롤 코드 — 뒤에 12바이트 추가 데이터
                let mut ctrl_data = [0u8; 12];
                cursor.read_exact(&mut ctrl_data).map_err(HwpError::Io)?;
                chars.push(HwpChar::Control(code, ctrl_data));
            }
            _ => {
                // 일반 유니코드 글자
                if let Some(c) = char::from_u32(code as u32) {
                    chars.push(HwpChar::Text(c));
                }
            }
        }
    }

    Ok(chars)
}

/// HwpChar 목록에서 순수 텍스트 문자열 추출
pub fn extract_plain_text(chars: &[HwpChar]) -> String {
    chars.iter().filter_map(|c| match c {
        HwpChar::Text(ch) => Some(*ch),
        HwpChar::LineBreak => Some('\n'),
        HwpChar::ParaBreak => Some('\n'),
        HwpChar::Control(_, _) => None,
    }).collect()
}
```

---

## 7. 에러 처리 전략

### 7.1 에러 분류

| 에러 종류         | 원인                                    | 처리 방침                        |
|------------------|-----------------------------------------|----------------------------------|
| InvalidMagic     | HWP 파일이 아님                          | 즉시 실패 반환                    |
| UnsupportedVersion | 5.0 미만 또는 6.0 이상                 | 즉시 실패 반환                    |
| Encrypted        | 문서 암호화됨                            | 사용자에게 암호 요청 또는 실패    |
| DecompressError  | 스트림 손상                              | 해당 스트림 건너뜀, 경고 로깅    |
| UnknownTag       | 알 수 없는 태그 ID                       | 태그 건너뜀 (size만큼 skip)       |
| ParseError       | 레코드 데이터 구조 불일치                 | 해당 레코드 건너뜀, 경고 로깅    |
| Io               | 파일 읽기 실패                           | 즉시 실패 반환                    |

### 7.2 에러 처리 원칙

1. **관대한 파싱 (Lenient Parsing)**: 알 수 없는 태그나 예상치 못한 크기의 레코드는 건너뛰고 계속 파싱합니다. HWP 버전 간 호환성을 위해 필수적입니다.
2. **비치명적 에러 수집**: 파싱 과정에서 발생한 경고는 `Vec<HwpWarning>`으로 수집하여 최종 결과에 포함합니다.
3. **체계적 로깅**: `tracing` 크레이트를 사용하여 레코드 단위 로그를 남깁니다.

```rust
/// 관대한 레코드 파싱 — 알 수 없는 태그는 건너뜀
pub fn parse_records_lenient(data: &[u8]) -> (Vec<HwpRecord>, Vec<HwpWarning>) {
    let mut records = Vec::new();
    let mut warnings = Vec::new();
    let mut cursor = Cursor::new(data);

    while let Ok(record) = read_next_record(&mut cursor) {
        match HwpTagId::try_from(record.tag_id) {
            Ok(_known_tag) => records.push(record),
            Err(_) => {
                warnings.push(HwpWarning::UnknownTag(record.tag_id));
                tracing::debug!("Unknown tag: 0x{:04X}, skipping {} bytes", record.tag_id, record.size);
            }
        }
    }

    (records, warnings)
}
```

### 7.3 버전 호환성

| HWP 버전   | 지원 여부 | 비고                              |
|-----------|----------|----------------------------------|
| 5.0.x.x   | 완전 지원 | 기본 대상                         |
| 5.1.x.x   | 완전 지원 | 기본 대상                         |
| 5.0.3.x   | 부분 지원 | 일부 확장 태그 무시               |
| 3.x / 4.x | 미지원    | 다른 파일 포맷 (레거시 HWP)       |

---

## 참고 문헌

- [HWP 파일 포맷 공개 문서 v5.0](https://www.hancom.com/board/devPartner.do)
- [cfb crate (Rust OLE parser)](https://crates.io/crates/cfb)
- [flate2 crate (zlib decoder)](https://crates.io/crates/flate2)
