# aTHAT2 — AI 팀 협업 가이드

회사: threeone-tech  
제품: aTHAT2 (HWP 문서 비교 데스크톱 앱)  
기술 스택: Rust + Tauri v2 + Vite/React

---

## 프로젝트 개요

aTHAT2는 두 개의 HWP 파일을 파싱하여 단락 단위로 비교하고, 변경 내용(추가/삭제/수정)을 시각적으로 표시하는 데스크톱 앱입니다. 국내 공공기관 및 법무/계약 업무에서 HWP 문서 개정 추적을 자동화합니다.

---

## 크레이트 구조

```
crates/
  core/   — 공통 에러 타입(AppError), Result alias
  hwp/    — OLE/CFB 컨테이너 파싱 → 단락 텍스트 추출
  diff/   — 단락 목록 Myers diff → DiffResult 생성
src-tauri/ — Tauri v2 IPC 커맨드, 앱 상태 관리
```

### crates/core

- `AppError`: `thiserror`로 정의한 열거형 에러
- `Result<T>`: `std::result::Result<T, AppError>` alias
- 모든 크레이트가 이 타입을 공유 — 에러 변환은 `From` impl 활용

### crates/hwp

- 진입점: `parse_hwp_file(path: &Path) -> Result<HwpDocument>`
- OLE 컨테이너: `cfb` 크레이트로 스트림 열기
- `FileHeader` 스트림: 매직 바이트 검증, 버전/플래그 파싱
- `BodyText/SectionN` 스트림: 레코드 헤더(32bit) → 데이터 블록 → `ParaText` 태그에서 UTF-16LE 텍스트 추출
- 압축(`compressed` 플래그): zlib raw deflate (TODO: `flate2` 크레이트 추가)

핵심 파일:
- `src/types.rs` — `HwpDocument`, `HwpSection`, `HwpParagraph`, `HwpTag`, `HwpFileHeader`
- `src/record.rs` — `parse_records()`, `extract_para_text()`
- `src/parser.rs` — `parse_hwp_file()`, `parse_file_header()`, `parse_body_text()`

### crates/diff

- 진입점: `compare_documents(src: &HwpDocument, tgt: &HwpDocument) -> Result<DiffResult>`
- `similar` 크레이트의 `TextDiff::from_lines()` 사용 (Myers 알고리즘)
- 연속 Delete+Insert 쌍은 `Changed`로 병합 (휴리스틱)
- `inline_diff(src: &str, tgt: &str)` — 문자 단위 세부 diff (하이라이트용)

핵심 파일:
- `src/types.rs` — `DiffResult`, `ParagraphDiff`, `DiffSummary`, `ChangeKind`
- `src/compare.rs` — `compare_documents()`, `diff_paragraph_lists()`, `inline_diff()`

### src-tauri

- `lib.rs`: `tauri::Builder` 설정, 상태/플러그인 등록
- `commands.rs`: IPC 커맨드 (`#[tauri::command]`)

등록된 커맨드:
| 커맨드 | 설명 |
|---|---|
| `select_source(path)` | source HWP 파일 경로 등록 |
| `select_target(path)` | target HWP 파일 경로 등록 |
| `generate_diff()` | 두 파일 비교 실행 → `DiffResult` 반환 |
| `get_settings()` | 현재 앱 설정 조회 |
| `set_settings(settings)` | 앱 설정 업데이트 |
| `activate_license(key)` | 라이선스 키 활성화 |
| `get_status()` | 파일 선택 상태 + 라이선스 조회 |

---

## 개발 규칙

### 에러 처리
- 모든 함수는 `athat2_core::Result<T>`를 반환
- `unwrap()` / `expect()` 사용 금지 (테스트 코드 제외)
- 에러 컨텍스트는 `.map_err(|e| AppError::hwp(format!("...: {e}")))` 패턴

### 비동기
- Tauri 커맨드는 `async fn` 사용
- HWP 파싱 등 CPU 집약 작업은 `tokio::task::spawn_blocking`으로 분리

### 직렬화
- 프론트엔드로 전달되는 모든 타입은 `#[derive(Serialize, Deserialize)]`
- 커맨드 응답은 `CommandResponse<T>` 래퍼 사용 (`ok: bool`, `data`, `error`)

### 테스트
- 각 크레이트의 `#[cfg(test)] mod tests` 블록에 단위 테스트 작성
- HWP 파일이 필요한 통합 테스트는 `tests/fixtures/` 디렉토리에 샘플 파일 배치

### 코드 스타일
- `cargo fmt` (rustfmt 기본값)
- `cargo clippy -- -D warnings` 통과 필수
- 공개 타입/함수에는 doc comment 필수

---

## 빌드 및 실행

```bash
# Rust 의존성 확인
cargo check

# 단위 테스트
cargo test

# 개발 서버 (프론트엔드 + 백엔드)
npm run tauri dev

# 프로덕션 빌드
npm run tauri build
```

---

## 주요 TODO

1. `decompress_zlib()` 구현 — `flate2` 크레이트 추가 후 raw deflate 디컴프레션
2. DocInfo 스트림 파싱 — 글꼴/스타일 메타데이터 추출
3. 라이선스 서버 연동 — `activate_license` 커맨드의 실제 HTTP 검증
4. 프론트엔드 구현 — `src/` 디렉토리에 React 컴포넌트 작성
5. HWP 표/이미지 비교 — 현재 텍스트 단락만 비교, 인라인 개체 무시

---

## 참고 자료

- HWP 5.0 파일 포맷 명세서 (한글과컴퓨터 공개 문서)
- [cfb crate](https://docs.rs/cfb) — OLE Compound File Binary 파싱
- [similar crate](https://docs.rs/similar) — diff 알고리즘
- [Tauri v2 docs](https://tauri.app/v2/)
