//! Tauri IPC 커맨드 모듈
//!
//! 프론트엔드(React)에서 `invoke('커맨드명', {...})` 으로 호출합니다.
//! 모든 커맨드는 `#[tauri::command]`로 표시하고 `lib.rs`의 `.invoke_handler()`에 등록합니다.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::State;

use athat2_diff::{compare_documents_with, DiffOptions, DiffResult};
use athat2_hwp::parse_hwp_file;

// ──────────────────────────────────────────────
// 앱 상태
// ──────────────────────────────────────────────

/// Tauri 관리 상태 — 선택된 파일 경로
#[derive(Default)]
pub struct FileState {
    pub source: Option<PathBuf>,
    pub target: Option<PathBuf>,
}

/// 앱 설정
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    /// 비교 시 공백 무시 여부
    pub ignore_whitespace: bool,
    /// 비교 시 서식 정보 포함 여부
    pub include_formatting: bool,
    /// UI 언어 (ko / en)
    pub language: String,
    /// 테마 (light / dark / system)
    pub theme: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            ignore_whitespace: false,
            include_formatting: false,
            language: "ko".to_string(),
            theme: "system".to_string(),
        }
    }
}

/// 라이선스 상태
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LicenseStatus {
    pub activated: bool,
    pub license_key: Option<String>,
    pub expires_at: Option<String>,
    pub edition: String,
}

impl Default for LicenseStatus {
    fn default() -> Self {
        Self {
            activated: false,
            license_key: None,
            expires_at: None,
            edition: "Trial".to_string(),
        }
    }
}

/// 커맨드 응답 래퍼
#[derive(Debug, Serialize)]
pub struct CommandResponse<T: Serialize> {
    pub ok: bool,
    pub data: Option<T>,
    pub error: Option<String>,
}

impl<T: Serialize> CommandResponse<T> {
    pub fn success(data: T) -> Self {
        Self { ok: true, data: Some(data), error: None }
    }
    pub fn failure(msg: impl Into<String>) -> Self {
        Self { ok: false, data: None, error: Some(msg.into()) }
    }
}

// ──────────────────────────────────────────────
// 파일 선택 커맨드
// ──────────────────────────────────────────────

/// source 파일 경로 설정
///
/// 프론트엔드에서 파일 다이얼로그 결과를 받아 상태에 저장합니다.
#[tauri::command]
pub async fn select_source(
    path: String,
    state: State<'_, Mutex<FileState>>,
) -> Result<CommandResponse<String>, String> {
    let pb = PathBuf::from(&path);
    if !pb.exists() {
        return Ok(CommandResponse::failure(format!("파일을 찾을 수 없습니다: {path}")));
    }
    if pb.extension().and_then(|e| e.to_str()) != Some("hwp") {
        return Ok(CommandResponse::failure("HWP 파일만 지원합니다"));
    }

    let mut s = state.lock().map_err(|e| e.to_string())?;
    s.source = Some(pb);
    Ok(CommandResponse::success(path))
}

/// target 파일 경로 설정
#[tauri::command]
pub async fn select_target(
    path: String,
    state: State<'_, Mutex<FileState>>,
) -> Result<CommandResponse<String>, String> {
    let pb = PathBuf::from(&path);
    if !pb.exists() {
        return Ok(CommandResponse::failure(format!("파일을 찾을 수 없습니다: {path}")));
    }
    if pb.extension().and_then(|e| e.to_str()) != Some("hwp") {
        return Ok(CommandResponse::failure("HWP 파일만 지원합니다"));
    }

    let mut s = state.lock().map_err(|e| e.to_string())?;
    s.target = Some(pb);
    Ok(CommandResponse::success(path))
}

// ──────────────────────────────────────────────
// Diff 생성
// ──────────────────────────────────────────────

/// 선택된 두 HWP 파일을 비교하여 DiffResult 반환
///
/// 프론트엔드에서 결과를 받아 하이라이트 뷰어를 렌더링합니다.
#[tauri::command]
pub async fn generate_diff(
    state: State<'_, Mutex<FileState>>,
    settings: State<'_, Mutex<AppSettings>>,
) -> Result<CommandResponse<DiffResult>, String> {
    let (source_path, target_path) = {
        let s = state.lock().map_err(|e| e.to_string())?;
        match (&s.source, &s.target) {
            (Some(src), Some(tgt)) => (src.clone(), tgt.clone()),
            _ => return Ok(CommandResponse::failure("source 또는 target 파일이 선택되지 않았습니다")),
        }
    };

    // AppSettings → DiffOptions 매핑 (락은 짧게 잡고 값만 복사)
    let opts = {
        let cfg = settings.lock().map_err(|e| e.to_string())?;
        DiffOptions {
            // 공백 무시 설정 → 공백 축약 정규화
            collapse_whitespace: cfg.ignore_whitespace,
            ..DiffOptions::default()
        }
    };

    // 파싱은 블로킹 — tokio spawn_blocking으로 분리
    let result = tokio::task::spawn_blocking(move || {
        let src_doc = parse_hwp_file(&source_path)
            .map_err(|e| e.to_string())?;
        let tgt_doc = parse_hwp_file(&target_path)
            .map_err(|e| e.to_string())?;
        compare_documents_with(&src_doc, &tgt_doc, &opts)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?;

    match result {
        Ok(diff) => Ok(CommandResponse::success(diff)),
        Err(e) => Ok(CommandResponse::failure(e)),
    }
}

// ──────────────────────────────────────────────
// 설정
// ──────────────────────────────────────────────

/// 현재 앱 설정 조회
#[tauri::command]
pub async fn get_settings(
    settings: State<'_, Mutex<AppSettings>>,
) -> Result<CommandResponse<AppSettings>, String> {
    let s = settings.lock().map_err(|e| e.to_string())?;
    Ok(CommandResponse::success(s.clone()))
}

/// 앱 설정 업데이트
#[tauri::command]
pub async fn set_settings(
    new_settings: AppSettings,
    settings: State<'_, Mutex<AppSettings>>,
) -> Result<CommandResponse<AppSettings>, String> {
    let mut s = settings.lock().map_err(|e| e.to_string())?;
    *s = new_settings.clone();
    Ok(CommandResponse::success(new_settings))
}

// ──────────────────────────────────────────────
// 라이선스
// ──────────────────────────────────────────────

/// 라이선스 키 활성화
///
/// TODO: 실제 라이선스 서버 연동 (현재 항상 성공 반환)
#[tauri::command]
pub async fn activate_license(
    key: String,
    license: State<'_, Mutex<LicenseStatus>>,
) -> Result<CommandResponse<LicenseStatus>, String> {
    // 기본 형식 검증 (XXXXX-XXXXX-XXXXX-XXXXX)
    let segments: Vec<&str> = key.split('-').collect();
    if segments.len() != 4 || segments.iter().any(|s| s.len() != 5) {
        return Ok(CommandResponse::failure(
            "라이선스 키 형식이 올바르지 않습니다 (XXXXX-XXXXX-XXXXX-XXXXX)",
        ));
    }

    let mut l = license.lock().map_err(|e| e.to_string())?;
    *l = LicenseStatus {
        activated: true,
        license_key: Some(key),
        expires_at: Some("2027-12-31".to_string()), // TODO: 서버에서 응답
        edition: "Professional".to_string(),
    };
    Ok(CommandResponse::success(l.clone()))
}

/// 라이선스 / 앱 상태 조회
#[tauri::command]
pub async fn get_status(
    file_state: State<'_, Mutex<FileState>>,
    license: State<'_, Mutex<LicenseStatus>>,
) -> Result<CommandResponse<serde_json::Value>, String> {
    let fs = file_state.lock().map_err(|e| e.to_string())?;
    let lic = license.lock().map_err(|e| e.to_string())?;

    let status = serde_json::json!({
        "source_file": fs.source.as_ref().map(|p| p.to_string_lossy().to_string()),
        "target_file": fs.target.as_ref().map(|p| p.to_string_lossy().to_string()),
        "license": {
            "activated": lic.activated,
            "edition": lic.edition,
            "expires_at": lic.expires_at,
        }
    });

    Ok(CommandResponse::success(status))
}
