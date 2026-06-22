//! Diff 결과 타입 정의

use serde::{Deserialize, Serialize};

/// 단일 diff 항목의 변경 유형
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    /// 추가된 항목 (target에만 존재)
    Added,
    /// 삭제된 항목 (source에만 존재)
    Deleted,
    /// 변경된 항목 (양쪽 모두 존재하지만 내용 다름)
    Changed,
    /// 동일한 항목
    Equal,
}

/// 단락 단위 diff 항목
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParagraphDiff {
    pub kind: ChangeKind,
    /// source 문서에서의 단락 인덱스 (Added이면 None)
    pub source_index: Option<usize>,
    /// target 문서에서의 단락 인덱스 (Deleted이면 None)
    pub target_index: Option<usize>,
    /// source 단락 텍스트
    pub source_text: Option<String>,
    /// target 단락 텍스트
    pub target_text: Option<String>,
}

/// 문자 단위 인라인 diff (Changed 항목의 세부 정보)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InlineDiff {
    pub kind: ChangeKind,
    pub text: String,
}

/// 전체 Diff 결과
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffResult {
    /// source 파일 경로
    pub source_path: String,
    /// target 파일 경로
    pub target_path: String,
    /// 단락 단위 diff 목록
    pub paragraphs: Vec<ParagraphDiff>,
    /// 요약 통계
    pub summary: DiffSummary,
}

/// Diff 통계 요약
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiffSummary {
    pub total_paragraphs_source: usize,
    pub total_paragraphs_target: usize,
    pub added: usize,
    pub deleted: usize,
    pub changed: usize,
    pub equal: usize,
}

impl DiffSummary {
    /// 변경 비율 (0.0 ~ 1.0)
    pub fn change_ratio(&self) -> f64 {
        let total = self.added + self.deleted + self.changed + self.equal;
        if total == 0 {
            return 0.0;
        }
        (self.added + self.deleted + self.changed) as f64 / total as f64
    }

    /// 변경 없음 여부
    pub fn is_identical(&self) -> bool {
        self.added == 0 && self.deleted == 0 && self.changed == 0
    }
}

impl DiffResult {
    /// 추가된 단락만 필터링
    pub fn added_paragraphs(&self) -> Vec<&ParagraphDiff> {
        self.paragraphs.iter().filter(|p| p.kind == ChangeKind::Added).collect()
    }

    /// 삭제된 단락만 필터링
    pub fn deleted_paragraphs(&self) -> Vec<&ParagraphDiff> {
        self.paragraphs.iter().filter(|p| p.kind == ChangeKind::Deleted).collect()
    }

    /// 변경된 단락만 필터링
    pub fn changed_paragraphs(&self) -> Vec<&ParagraphDiff> {
        self.paragraphs.iter().filter(|p| p.kind == ChangeKind::Changed).collect()
    }
}
