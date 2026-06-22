//! aTHAT2 Tauri 앱 라이브러리 진입점
//!
//! `tauri::Builder`를 구성하고 커맨드 핸들러, 플러그인, 상태를 등록합니다.

use std::sync::Mutex;

use commands::{AppSettings, FileState, LicenseStatus};

pub mod commands;

/// Tauri 앱을 빌드하고 실행합니다.
///
/// `main.rs`에서 `athat2_lib::run()` 형태로 호출합니다.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // ── 플러그인 등록 ──
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        // ── 공유 상태 등록 ──
        .manage(Mutex::new(FileState::default()))
        .manage(Mutex::new(AppSettings::default()))
        .manage(Mutex::new(LicenseStatus::default()))
        // ── IPC 커맨드 등록 ──
        .invoke_handler(tauri::generate_handler![
            commands::select_source,
            commands::select_target,
            commands::generate_diff,
            commands::get_settings,
            commands::set_settings,
            commands::activate_license,
            commands::get_status,
        ])
        .run(tauri::generate_context!())
        .expect("aTHAT2 실행 중 오류 발생");
}
