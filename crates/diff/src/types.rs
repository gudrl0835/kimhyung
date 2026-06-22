//! Diff 결과 타입 정의
//!
//! 이 타입들은 모두 `serde`로 직렬화되어 Tauri IPC를 통해
//! 프론트엔드(웹뷰)로 전달됩니다. 따라서 모든 공개 타입은
//! `Serialize` + `Deserialize`를 구현해야 합니다.

use serde::{Deserialize, Serialize};

/// 단일 diff 항목의 변경 유형
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
    /// source 단락 텍스트 (Added이면 None)
    pub source_text: Option<String>,
    /// target 단락 텍스트 (Deleted이면 None)
    pub target_text: Option<String>,
    /// `Changed` 항목에 한해 채워지는 문자/단어 단위 인라인 diff.
    /// 그 외 종류에서는 항상 빈 벡터입니다. (프론트 하이라이트용)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inline: Vec<InlineDiff>,
}

/// 인라인 diff 1조각의 변경 유형
///
/// 인라인 diff는 한쪽에서만 의미가 있으므로 단락 수준의
/// [`ChangeKind`](crate::types::ChangeKind)와 분리합니다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InlineKind {
    /// 양쪽 동일 (변경 없음)
    Equal,
    /// source에만 있던 조각 (삭제됨)
    Deleted,
    /// target에만 있는 조각 (추가됨)
    Added,
}

/// 문자/단어 단위 인라인 diff (Changed 항목의 세부 정보)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InlineDiff {
    pub kind: InlineKind,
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
///
/// 프론트 상단 배지에 그대로 바인딩됩니다.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiffSummary {
    /// 비교에 참여한 파일 수 (항상 2: source + target)
    pub file_count: usize,
    /// source 문서의 총 단락 수
    pub total_paragraphs_source: usize,
    /// target 문서의 총 단락 수
    pub total_paragraphs_target: usize,
    /// 변경 건수 합계 (added + changed + deleted)
    pub total_changes: usize,
    pub added: usize,
    pub deleted: usize,
    pub changed: usize,
    pub equal: usize,
}

impl DiffSummary {
    /// added/changed/deleted 카운트로부터 `total_changes`를 재계산합니다.
    ///
    /// 카운트를 누적한 뒤 한 번 호출하면 파생 필드가 일관되게 채워집니다.
    pub fn recompute_total(&mut self) {
        self.total_changes = self.added + self.changed + self.deleted;
    }

    /// 변경 비율 (0.0 ~ 1.0). 분모는 전체 비교 단락 수입니다.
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
        self.paragraphs
            .iter()
            .filter(|p| p.kind == ChangeKind::Added)
            .collect()
    }

    /// 삭제된 단락만 필터링
    pub fn deleted_paragraphs(&self) -> Vec<&ParagraphDiff> {
        self.paragraphs
            .iter()
            .filter(|p| p.kind == ChangeKind::Deleted)
            .collect()
    }

    /// 변경된 단락만 필터링
    pub fn changed_paragraphs(&self) -> Vec<&ParagraphDiff> {
        self.paragraphs
            .iter()
            .filter(|p| p.kind == ChangeKind::Changed)
            .collect()
    }
}
