//! HWP 문서 비교 엔진
//!
//! `similar` 크레이트의 Myers diff 알고리즘을 사용하여 두 HWP 문서의
//! 단락 시퀀스를 비교합니다.
//!
//! ## 알고리즘 개요
//! 1. 각 문서에서 단락별 plain text를 추출합니다.
//!    (HWP 타입에 단락 단위 텍스트 추출기가 없으므로 [`paragraph_texts`]
//!    어댑터로 [`HwpParagraph::text`](athat2_hwp::HwpParagraph)를 모읍니다.)
//! 2. 선택적으로 텍스트를 정규화합니다([`DiffOptions`]).
//! 3. `similar::capture_diff_slices` 로 **문단 슬라이스를 직접** 비교합니다.
//!    문단을 개행으로 join 하지 않으므로 문단 내부 개행(`HwpChar::LineBreak`)이
//!    단락 인덱스를 망치지 않습니다.
//! 4. `Compact` + `Replace` 후처리 덕분에, 삭제 묶음과 삽입 묶음이 인접하면
//!    `DiffOp::Replace` 로 묶입니다. 이를 인덱스별로 짝지어 `Changed`로
//!    분류하고, 짝지어지지 않고 남는 항목은 `Added`/`Deleted`가 됩니다.
//! 5. `Changed` 단락에는 문자/단어 단위 인라인 diff를 부착합니다.

use similar::{capture_diff_slices, Algorithm, ChangeTag, DiffTag, TextDiff};

use athat2_core::Result;
use athat2_hwp::{HwpDocument, HwpParagraph};

use crate::types::{ChangeKind, DiffResult, DiffSummary, InlineDiff, InlineKind, ParagraphDiff};

// ──────────────────────────────────────────────
// 옵션
// ──────────────────────────────────────────────

/// 인라인(문단 내부) diff 단위
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InlineGranularity {
    /// 문자(char) 단위 — 한글처럼 단어 경계가 애매한 경우에 유용
    Char,
    /// 단어 단위
    Word,
}

/// 비교 동작을 제어하는 옵션
#[derive(Debug, Clone, Copy)]
pub struct DiffOptions {
    /// 비교 전 각 단락의 앞뒤 공백을 제거합니다.
    pub trim: bool,
    /// 연속된 공백류(스페이스/탭/개행)를 단일 스페이스로 축약합니다.
    /// (예: `"a\t b"` → `"a b"`)
    pub collapse_whitespace: bool,
    /// 인라인 diff 단위
    pub inline_granularity: InlineGranularity,
}

impl Default for DiffOptions {
    fn default() -> Self {
        Self {
            trim: true,
            collapse_whitespace: false,
            inline_granularity: InlineGranularity::Char,
        }
    }
}

// ──────────────────────────────────────────────
// 퍼블릭 API
// ──────────────────────────────────────────────

/// 두 HWP 문서를 기본 옵션으로 비교합니다.
///
/// 세밀한 제어가 필요하면 [`compare_documents_with`]를 사용하세요.
///
/// 비교 단위: 단락(paragraph) 텍스트.
/// 동일한 텍스트의 단락은 `Equal`, 한쪽에만 있으면 `Added`/`Deleted`,
/// 유사하지만 다른 텍스트는 `Changed`로 분류합니다.
pub fn compare_documents(source: &HwpDocument, target: &HwpDocument) -> Result<DiffResult> {
    compare_documents_with(source, target, &DiffOptions::default())
}

/// 두 HWP 문서를 주어진 옵션으로 비교하여 [`DiffResult`]를 반환합니다.
pub fn compare_documents_with(
    source: &HwpDocument,
    target: &HwpDocument,
    opts: &DiffOptions,
) -> Result<DiffResult> {
    // 표시는 원본 텍스트로, 비교는 정규화 텍스트로 수행한다.
    let source_raw = paragraph_texts(source);
    let target_raw = paragraph_texts(target);

    let source_norm: Vec<String> = source_raw.iter().map(|t| normalize(t, opts)).collect();
    let target_norm: Vec<String> = target_raw.iter().map(|t| normalize(t, opts)).collect();

    let paragraphs = diff_paragraph_lists(&source_raw, &target_raw, &source_norm, &target_norm, opts);

    let mut summary = DiffSummary {
        file_count: 2,
        total_paragraphs_source: source_raw.len(),
        total_paragraphs_target: target_raw.len(),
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
    summary.recompute_total();

    Ok(DiffResult {
        source_path: source.path.clone(),
        target_path: target.path.clone(),
        paragraphs,
        summary,
    })
}

// ──────────────────────────────────────────────
// 어댑터: HWP → 단락 텍스트
// ──────────────────────────────────────────────

/// 문서에서 단락별 plain text를 추출합니다 (섹션 경계 무시).
///
/// hwp 크레이트는 "단락 1개의 텍스트"를 [`HwpParagraph::text`] 필드로만
/// 노출하므로, 비교에 쓰기 좋은 `Vec<String>` 형태로 모으는 얇은 어댑터입니다.
/// (hwp 크레이트는 수정하지 않습니다 — @hwp-dev 담당.)
fn paragraph_texts(doc: &HwpDocument) -> Vec<String> {
    doc.all_paragraphs()
        .iter()
        .map(|p: &&HwpParagraph| p.text.clone())
        .collect()
}

/// 비교용 텍스트 정규화.
fn normalize(text: &str, opts: &DiffOptions) -> String {
    let mut s = if opts.collapse_whitespace {
        // 모든 공백류(스페이스/탭/개행)를 단일 스페이스로 축약
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    } else {
        text.to_string()
    };
    if opts.trim {
        s = s.trim().to_string();
    }
    s
}

// ──────────────────────────────────────────────
// 단락 시퀀스 diff
// ──────────────────────────────────────────────

/// 정규화 텍스트로 시퀀스 diff를 돌리고, 표시는 원본 텍스트로 채웁니다.
///
/// `similar::capture_diff_slices`로 Myers diff 연산 결과(DiffOp)를 얻은 뒤
/// 각 Op 범위를 단락 단위로 변환합니다. `Replace` 블록은 인덱스별로 짝지어
/// `Changed`(+ 인라인 diff)로 만들고, 남는 항목은 `Deleted`/`Added`로 분리합니다.
fn diff_paragraph_lists(
    source_raw: &[String],
    target_raw: &[String],
    source_norm: &[String],
    target_norm: &[String],
    opts: &DiffOptions,
) -> Vec<ParagraphDiff> {
    let ops = capture_diff_slices(Algorithm::Myers, source_norm, target_norm);
    let mut result = Vec::new();

    for op in &ops {
        match op.as_tag_tuple() {
            (DiffTag::Equal, src_range, tgt_range) => {
                for (si, ti) in src_range.zip(tgt_range) {
                    result.push(ParagraphDiff {
                        kind: ChangeKind::Equal,
                        source_index: Some(si),
                        target_index: Some(ti),
                        source_text: Some(source_raw[si].clone()),
                        target_text: Some(target_raw[ti].clone()),
                        inline: Vec::new(),
                    });
                }
            }
            (DiffTag::Delete, src_range, _tgt_range) => {
                for si in src_range {
                    result.push(deleted(si, &source_raw[si]));
                }
            }
            (DiffTag::Insert, _src_range, tgt_range) => {
                for ti in tgt_range {
                    result.push(added(ti, &target_raw[ti]));
                }
            }
            (DiffTag::Replace, src_range, tgt_range) => {
                // Replace = 삭제 범위를 삽입 범위로 교체.
                // 겹치는 만큼은 1:1 Changed, 남는 쪽은 Deleted/Added.
                let paired = src_range.len().min(tgt_range.len());
                let (src_start, tgt_start) = (src_range.start, tgt_range.start);

                for k in 0..paired {
                    let si = src_start + k;
                    let ti = tgt_start + k;
                    let inline =
                        inline_diff_with(&source_raw[si], &target_raw[ti], opts.inline_granularity);
                    result.push(ParagraphDiff {
                        kind: ChangeKind::Changed,
                        source_index: Some(si),
                        target_index: Some(ti),
                        source_text: Some(source_raw[si].clone()),
                        target_text: Some(target_raw[ti].clone()),
                        inline,
                    });
                }
                let del_start = src_start + paired;
                for (off, text) in source_raw[del_start..src_range.end].iter().enumerate() {
                    result.push(deleted(del_start + off, text));
                }
                let add_start = tgt_start + paired;
                for (off, text) in target_raw[add_start..tgt_range.end].iter().enumerate() {
                    result.push(added(add_start + off, text));
                }
            }
        }
    }

    result
}

/// `Deleted` 단락 항목 생성 헬퍼.
fn deleted(source_index: usize, text: &str) -> ParagraphDiff {
    ParagraphDiff {
        kind: ChangeKind::Deleted,
        source_index: Some(source_index),
        target_index: None,
        source_text: Some(text.to_string()),
        target_text: None,
        inline: Vec::new(),
    }
}

/// `Added` 단락 항목 생성 헬퍼.
fn added(target_index: usize, text: &str) -> ParagraphDiff {
    ParagraphDiff {
        kind: ChangeKind::Added,
        source_index: None,
        target_index: Some(target_index),
        source_text: None,
        target_text: Some(text.to_string()),
        inline: Vec::new(),
    }
}

// ──────────────────────────────────────────────
// 인라인(문단 내부) diff
// ──────────────────────────────────────────────

/// 두 문자열에 대한 인라인(문자 단위) diff.
///
/// Changed 단락의 세부 하이라이트에 사용합니다. 호출자가 단독으로도 쓸 수
/// 있도록 공개 API로 유지합니다.
pub fn inline_diff(source: &str, target: &str) -> Vec<InlineDiff> {
    inline_diff_with(source, target, InlineGranularity::Char)
}

/// 단위를 지정한 인라인 diff.
pub fn inline_diff_with(
    source: &str,
    target: &str,
    granularity: InlineGranularity,
) -> Vec<InlineDiff> {
    let diff = match granularity {
        InlineGranularity::Char => TextDiff::from_chars(source, target),
        InlineGranularity::Word => TextDiff::from_words(source, target),
    };

    let mut result: Vec<InlineDiff> = Vec::new();
    for change in diff.iter_all_changes() {
        let kind = match change.tag() {
            ChangeTag::Equal => InlineKind::Equal,
            ChangeTag::Delete => InlineKind::Deleted,
            ChangeTag::Insert => InlineKind::Added,
        };
        let text = change.value().to_string();

        // 같은 종류가 연속되면 한 조각으로 합쳐 프론트 렌더 비용을 줄인다.
        if let Some(last) = result.last_mut() {
            if last.kind == kind {
                last.text.push_str(&text);
                continue;
            }
        }
        result.push(InlineDiff { kind, text });
    }
    result
}

// ──────────────────────────────────────────────
// 테스트
// ──────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    /// 단락 텍스트 배열로 최소 HwpDocument 생성 (단일 섹션).
    fn make_doc(path: &str, paras: &[&str]) -> HwpDocument {
        use athat2_hwp::{HwpFileHeader, HwpParagraph, HwpSection, HwpVersion};

        let paragraphs = paras
            .iter()
            .enumerate()
            .map(|(i, &t)| HwpParagraph {
                index: i,
                text: t.to_string(),
                controls: vec![],
                char_shape_changes: vec![],
            })
            .collect();

        HwpDocument {
            path: path.to_string(),
            header: HwpFileHeader {
                version: HwpVersion {
                    major: 5,
                    minor: 1,
                    micro: 0,
                    build: 0,
                },
                compressed: false,
                encrypted: false,
                distributed: false,
                script: false,
                drm: false,
                has_xml_template: false,
                track_change: false,
            },
            sections: vec![HwpSection {
                index: 0,
                paragraphs,
            }],
            char_shapes: vec![],
            face_names: vec![],
            warnings: vec![],
        }
    }

    #[test]
    fn identical_documents() {
        let src = make_doc("a.hwp", &["안녕하세요", "반갑습니다"]);
        let tgt = make_doc("b.hwp", &["안녕하세요", "반갑습니다"]);
        let result = compare_documents(&src, &tgt).unwrap();
        assert!(result.summary.is_identical());
        assert_eq!(result.summary.equal, 2);
        assert_eq!(result.summary.total_changes, 0);
        assert_eq!(result.summary.file_count, 2);
    }

    #[test]
    fn added_paragraph() {
        let src = make_doc("a.hwp", &["첫 번째 단락"]);
        let tgt = make_doc("b.hwp", &["첫 번째 단락", "추가된 단락"]);
        let result = compare_documents(&src, &tgt).unwrap();
        assert_eq!(result.summary.added, 1);
        assert_eq!(result.summary.equal, 1);
        assert_eq!(result.summary.deleted, 0);
        assert_eq!(result.summary.total_changes, 1);

        let added = result.added_paragraphs();
        assert_eq!(added.len(), 1);
        assert_eq!(added[0].target_index, Some(1));
        assert_eq!(added[0].target_text.as_deref(), Some("추가된 단락"));
        assert!(added[0].source_index.is_none());
    }

    #[test]
    fn deleted_paragraph() {
        let src = make_doc("a.hwp", &["첫 번째 단락", "삭제될 단락"]);
        let tgt = make_doc("b.hwp", &["첫 번째 단락"]);
        let result = compare_documents(&src, &tgt).unwrap();
        assert_eq!(result.summary.deleted, 1);
        assert_eq!(result.summary.equal, 1);
        assert_eq!(result.summary.added, 0);
        assert_eq!(result.summary.total_changes, 1);

        let deleted = result.deleted_paragraphs();
        assert_eq!(deleted.len(), 1);
        assert_eq!(deleted[0].source_index, Some(1));
        assert_eq!(deleted[0].source_text.as_deref(), Some("삭제될 단락"));
        assert!(deleted[0].target_index.is_none());
    }

    #[test]
    fn changed_paragraph_has_inline_diff() {
        let src = make_doc("a.hwp", &["원본 텍스트입니다"]);
        let tgt = make_doc("b.hwp", &["수정된 텍스트입니다"]);
        let result = compare_documents(&src, &tgt).unwrap();

        assert_eq!(result.summary.changed, 1);
        assert_eq!(result.summary.added, 0);
        assert_eq!(result.summary.deleted, 0);
        assert_eq!(result.summary.total_changes, 1);

        let changed = result.changed_paragraphs();
        assert_eq!(changed.len(), 1);
        let c = changed[0];
        assert_eq!(c.source_index, Some(0));
        assert_eq!(c.target_index, Some(0));
        // Changed 단락은 inline diff를 가져야 한다.
        assert!(
            !c.inline.is_empty(),
            "changed paragraph must carry inline diff"
        );
        // 공통 부분 "텍스트입니다"는 Equal 조각으로 남아야 한다.
        let equal_text: String = c
            .inline
            .iter()
            .filter(|p| p.kind == InlineKind::Equal)
            .map(|p| p.text.as_str())
            .collect();
        assert!(
            equal_text.contains("텍스트입니다"),
            "got equal segment: {equal_text:?}"
        );
    }

    #[test]
    fn mixed_changes_in_one_doc() {
        // 0: 유지, 1: 변경, 2: 삭제, + 끝에 추가
        let src = make_doc(
            "a.hwp",
            &["머리말", "둘째 줄 원본", "삭제될 줄", "공통 꼬리말"],
        );
        let tgt = make_doc("b.hwp", &["머리말", "둘째 줄 수정본", "공통 꼬리말", "새 줄"]);
        let result = compare_documents(&src, &tgt).unwrap();

        assert_eq!(result.summary.equal, 2, "머리말 + 공통 꼬리말");
        assert_eq!(result.summary.changed, 1, "둘째 줄");
        assert_eq!(result.summary.deleted, 1, "삭제될 줄");
        assert_eq!(result.summary.added, 1, "새 줄");
        assert_eq!(result.summary.total_changes, 3);
        // 전체 항목 수 = equal + changed + deleted + added
        assert_eq!(result.paragraphs.len(), 2 + 1 + 1 + 1);
    }

    #[test]
    fn embedded_newline_does_not_split_paragraph() {
        // 문단 내부에 개행이 있어도 단락 1개로 취급되어야 한다 (슬라이스 diff).
        let src = make_doc("a.hwp", &["첫 줄\n둘째 줄"]);
        let tgt = make_doc("b.hwp", &["첫 줄\n둘째 줄"]);
        let result = compare_documents(&src, &tgt).unwrap();
        assert_eq!(result.summary.equal, 1);
        assert_eq!(result.paragraphs.len(), 1);
    }

    #[test]
    fn normalization_treats_whitespace_only_diff_as_equal() {
        let src = make_doc("a.hwp", &["가  나\t다"]);
        let tgt = make_doc("b.hwp", &["가 나 다"]);

        // 기본 옵션(trim만)에서는 내부 공백 차이가 살아있어 동일이 아니다.
        let default_res = compare_documents(&src, &tgt).unwrap();
        assert_eq!(default_res.summary.equal, 0);

        // collapse_whitespace 켜면 동일로 본다.
        let opts = DiffOptions {
            collapse_whitespace: true,
            ..DiffOptions::default()
        };
        let res = compare_documents_with(&src, &tgt, &opts).unwrap();
        assert_eq!(res.summary.equal, 1);
        assert!(res.summary.is_identical());
    }

    #[test]
    fn inline_word_granularity() {
        let diffs = inline_diff_with(
            "the quick brown fox",
            "the slow brown fox",
            InlineGranularity::Word,
        );
        let equal: String = diffs
            .iter()
            .filter(|d| d.kind == InlineKind::Equal)
            .map(|d| d.text.as_str())
            .collect();
        assert!(equal.contains("brown"));
        assert!(equal.contains("fox"));
    }

    #[test]
    fn inline_diff_char_reconstructs_both_sides() {
        let diffs = inline_diff("hello", "hallo");
        // 재구성한 source/target 가 원본과 일치해야 한다 (Equal+Deleted=src, Equal+Added=tgt).
        let recon_src: String = diffs
            .iter()
            .filter(|d| d.kind != InlineKind::Added)
            .map(|d| d.text.as_str())
            .collect();
        let recon_tgt: String = diffs
            .iter()
            .filter(|d| d.kind != InlineKind::Deleted)
            .map(|d| d.text.as_str())
            .collect();
        assert_eq!(recon_src, "hello");
        assert_eq!(recon_tgt, "hallo");
    }
}
