//! athat2-hwp: HWP 5.0 파일 파서
//!
//! HWP(한글과컴퓨터 한글 워드프로세서) 파일의 OLE 컨테이너를 열고
//! 본문 텍스트와 단락 구조를 추출합니다.
//!
//! ## 사용 예시
//! ```no_run
//! use athat2_hwp::parse_hwp_file;
//! use std::path::Path;
//!
//! let doc = parse_hwp_file(Path::new("example.hwp")).unwrap();
//! println!("섹션 수: {}", doc.sections.len());
//! println!("전체 텍스트:\n{}", doc.plain_text());
//! ```

pub mod parser;
pub mod record;
pub mod types;

pub use parser::parse_hwp_file;
pub use types::{
    HwpDocument, HwpFileHeader, HwpParagraph, HwpSection, HwpTag, HwpVersion,
    InlineControl, InlineControlKind,
};
