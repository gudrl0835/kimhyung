//! athat2-diff: HWP 문서 비교 엔진
//!
//! 두 [`HwpDocument`]를 받아 단락 단위 / 문자 단위 diff를 수행합니다.
//!
//! ## 사용 예시
//! ```no_run
//! use athat2_diff::compare_documents;
//! use athat2_hwp::parse_hwp_file;
//! use std::path::Path;
//!
//! let src = parse_hwp_file(Path::new("original.hwp")).unwrap();
//! let tgt = parse_hwp_file(Path::new("revised.hwp")).unwrap();
//! let result = compare_documents(&src, &tgt).unwrap();
//! println!("변경된 단락: {}", result.summary.changed);
//! ```

pub mod compare;
pub mod types;

pub use compare::{
    compare_documents, compare_documents_with, inline_diff, inline_diff_with, DiffOptions,
    InlineGranularity,
};
pub use types::{
    ChangeKind, DiffResult, DiffSummary, InlineDiff, InlineKind, ParagraphDiff,
};
