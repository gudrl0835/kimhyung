//! athat2-core: 공통 타입, 에러, 유틸리티
//!
//! 모든 크레이트가 의존하는 공통 기반 레이어입니다.

pub mod error;
pub mod types;

pub use error::{AppError, Result};

// ─────────────────────────────────────────────
// error.rs를 인라인으로 선언
// ─────────────────────────────────────────────
mod error {
    use thiserror::Error;

    /// aTHAT2 애플리케이션 전역 에러 타입
    #[derive(Debug, Error)]
    pub enum AppError {
        /// HWP 파일 읽기/파싱 오류
        #[error("HWP parse error: {0}")]
        HwpParse(String),

        /// OLE 컨테이너 접근 오류
        #[error("OLE compound document error: {0}")]
        Ole(String),

        /// Diff 연산 오류
        #[error("Diff error: {0}")]
        Diff(String),

        /// I/O 오류
        #[error("I/O error: {0}")]
        Io(#[from] std::io::Error),

        /// 라이선스 오류
        #[error("License error: {0}")]
        License(String),

        /// 직렬화/역직렬화 오류
        #[error("Serialization error: {0}")]
        Serde(#[from] serde_json::Error),

        /// 기타 예상치 못한 오류
        #[error("Internal error: {0}")]
        Internal(String),
    }

    impl AppError {
        pub fn hwp(msg: impl Into<String>) -> Self {
            AppError::HwpParse(msg.into())
        }

        pub fn ole(msg: impl Into<String>) -> Self {
            AppError::Ole(msg.into())
        }

        pub fn diff(msg: impl Into<String>) -> Self {
            AppError::Diff(msg.into())
        }

        pub fn internal(msg: impl Into<String>) -> Self {
            AppError::Internal(msg.into())
        }
    }

    /// 프로젝트 전역 Result 타입
    pub type Result<T, E = AppError> = std::result::Result<T, E>;
}

mod types {
    use serde::{Deserialize, Serialize};

    /// 문서 내 단락(paragraph) 위치 정보
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub struct DocPosition {
        /// 섹션 인덱스 (0-based)
        pub section: usize,
        /// 단락 인덱스 (0-based)
        pub paragraph: usize,
    }

    /// 파일 경로 래퍼
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct FilePath(pub String);

    impl FilePath {
        pub fn new(path: impl Into<String>) -> Self {
            FilePath(path.into())
        }

        pub fn as_str(&self) -> &str {
            &self.0
        }
    }

    impl std::fmt::Display for FilePath {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "{}", self.0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_display() {
        let e = AppError::hwp("invalid header");
        assert!(e.to_string().contains("HWP parse error"));
    }

    #[test]
    fn result_ok() {
        let r: Result<i32> = Ok(42);
        assert_eq!(r.unwrap(), 42);
    }
}
