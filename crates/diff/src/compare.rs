//! HWP 문서 비교 엔진
//!
//! `similar` 크레이트의 Myers diff 알고리즘을 사용하여
//! 두 HWP 문서의 단락 목록을 비교합니다.

use similar::{ChangeTag, TextDiff};

use athat2_core::{AppError, Result};
use athat2_hwp::HwpDocument;

use crate::types::{ChangeKind, DiffResult, DiffSummary, InlineDiff, ParagraphDiff};

// ──────────────────────────────────────────────
// 퍼블릭 API
// ──────────────────────────────────────────────

/// 두 HWP 문서를 비교하여 [`DiffResult`]를 반환합니다.
///
/// 비교 단위: 단락(paragraph) 텍스트
/// 동일한 텍스트의 단락은 `Equal`, 한쪽에만 있으면 `Added`/`Deleted`,
/// 유사하지만 다른 텍스트는 `Changed`로 분류합니다.
pub fn compare_documents(source: &HwpDocument, target: &HwpDocument) -> Result<DiffResult> {
    let source_paras: Vec<&str> = source
        .all_paragraphs()
        .iter()
        .map(|p| p.text.as_str())
        .collect();

    let target_paras: Vec<&str> = target
        .all_paragraphs()
        .iter()
        .map(|p| p.text.as_str())
        .collect();

    let paragraphs = diff_paragraph_lists(&source_paras, &target_paras)?;

    let mut summary = DiffSummary {
        total_paragraphs_source: source_paras.len(),
        total_paragraphs_target: target_paras.len(),
        ..Default::default()
    };

    for p in &paragraphs {
        match p.kind {
            ChangeKind::Added => summary.added += 1,
            ChangeKind::Deleted => summary.deleted += 1,
            ChangeKind::Changed => summary.changed += 1,
            ChangeKind::Equal => summary.equal += 1,
        }
    }

    Ok(DiffResult {
        source_path: source.path.clone(),
        target_path: target.path.clone(),
        paragraphs,
        summary,
    })
}

/// 단락 텍스트 목록을 비교하여 [`ParagraphDiff`] 목록 반환
fn diff_paragraph_lists(
    source: &[&str],
    target: &[&str],
) -> Result<Vec<ParagraphDiff>> {
    // similar의 TextDiff를 줄(line) 단위로 사용
    // 단락 배열을 개행으로 연결 → 줄 단위 diff → 단락 단위로 재구성
    let source_joined = source.join("\n");
    let target_joined = target.join("\n");

    let diff = TextDiff::from_lines(&source_joined, &target_joined);

    let mut result = Vec::new();
    let mut src_idx = 0usize;
    let mut tgt_idx = 0usize;

    for change in diff.iter_all_changes() {
        let text = change.value().trim_end_matches('\n').to_string();

        match change.tag() {
            ChangeTag::Equal => {
                result.push(ParagraphDiff {
                    kind: ChangeKind::Equal,
                    source_index: Some(src_idx),
                    target_index: Some(tgt_idx),
                    source_text: Some(text.clone()),
                    target_text: Some(text),
                });
                src_idx += 1;
                tgt_idx += 1;
            }
            ChangeTag::Delete => {
                // 다음 변경이 Insert이면 Changed로 병합 (휴리스틱)
                result.push(ParagraphDiff {
                    kind: ChangeKind::Deleted,
                    source_index: Some(src_idx),
                    target_index: None,
                    source_text: Some(text),
                    target_text: None,
                });
                src_idx += 1;
            }
            ChangeTag::Insert => {
                // 직전 항목이 Deleted이면 Changed로 업그레이드
                if let Some(prev) = result.last_mut() {
                    if prev.kind == ChangeKind::Deleted {
                        let src_text = prev.source_text.take().unwrap_or_default();
                        let src_i = prev.source_index;
                        *prev = ParagraphDiff {
                            kind: ChangeKind::Changed,
                            source_index: src_i,
                            target_index: Some(tgt_idx),
                            source_text: Some(src_text),
                            target_text: Some(text),
                        };
                        tgt_idx += 1;
                        continue;
                    }
                }

                result.push(ParagraphDiff {
                    kind: ChangeKind::Added,
                    source_index: None,
                    target_index: Some(tgt_idx),
                    source_text: None,
                    target_text: Some(text),
                });
                tgt_idx += 1;
            }
        }
    }

    Ok(result)
}

/// 두 문자열에 대한 인라인(문자 단위) diff
///
/// Changed 단락의 세부 하이라이트에 사용합니다.
pub fn inline_diff(source: &str, target: &str) -> Vec<InlineDiff> {
    let diff = TextDiff::from_chars(source, target);
    let mut result = Vec::new();

    for change in diff.iter_all_changes() {
        let kind = match change.tag() {
            ChangeTag::Equal => ChangeKind::Equal,
            ChangeTag::Delete => ChangeKind::Deleted,
            ChangeTag::Insert => ChangeKind::Added,
        };
        result.push(InlineDiff {
            kind,
            text: change.value().to_string(),
        });
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_doc(path: &str, paras: &[&str]) -> HwpDocument {
        use athat2_hwp::{HwpSection, HwpParagraph, HwpFileHeader, HwpVersion};

        let paragraphs = paras
            .iter()
            .enumerate()
            .map(|(i, &t)| HwpParagraph {
                index: i,
                text: t.to_string(),
                controls: vec![],
            })
            .collect();

        HwpDocument {
            path: path.to_string(),
            header: HwpFileHeader {
                version: HwpVersion { major: 5, minor: 1, micro: 0, build: 0 },
                compressed: false,
                encrypted: false,
                distributed: false,
                script: false,
                drm: false,
                has_xml_template: false,
                track_change: false,
            },
            sections: vec![HwpSection { index: 0, paragraphs }],
        }
    }

    #[test]
    fn identical_documents() {
        let src = make_doc("a.hwp", &["안녕하세요", "반갑습니다"]);
        let tgt = make_doc("b.hwp", &["안녕하세요", "반갑습니다"]);
        let result = compare_documents(&src, &tgt).unwrap();
        assert!(result.summary.is_identical());
        assert_eq!(result.summary.equal, 2);
    }

    #[test]
    fn added_paragraph() {
        let src = make_doc("a.hwp", &["첫 번째 단락"]);
        let tgt = make_doc("b.hwp", &["첫 번째 단락", "추가된 단락"]);
        let result = compare_documents(&src, &tgt).unwrap();
        assert_eq!(result.summary.added, 1);
        assert_eq!(result.summary.equal, 1);
    }

    #[test]
    fn deleted_paragraph() {
        let src = make_doc("a.hwp", &["첫 번째 단락", "삭제될 단락"]);
        let tgt = make_doc("b.hwp", &["첫 번째 단락"]);
        let result = compare_documents(&src, &tgt).unwrap();
        assert_eq!(result.summary.deleted, 1);
        assert_eq!(result.summary.equal, 1);
    }

    #[test]
    fn changed_paragraph() {
        let src = make_doc("a.hwp", &["원본 텍스트"]);
        let tgt = make_doc("b.hwp", &["수정된 텍스트"]);
        let result = compare_documents(&src, &tgt).unwrap();
        // Changed 또는 Delete+Add 조합
        let has_change = result.summary.changed > 0
            || (result.summary.deleted > 0 && result.summary.added > 0);
        assert!(has_change);
    }

    #[test]
    fn inline_diff_basic() {
        let diffs = inline_diff("hello", "helo");
        let combined: String = diffs.iter().map(|d| d.text.as_str()).collect();
        assert!(combined.contains('h'));
    }
}
