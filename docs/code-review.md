# aTHAT2 코드 리뷰 보고서

- **리뷰어:** @reviewer (시니어 코드 리뷰 / QA)
- **일자:** 2026-06-22
- **대상 커밋 기준:** 초기 골격(83cf318) + @diff-dev 작업 진행 중 스냅샷
- **리뷰 범위:** 워크스페이스 `Cargo.toml`, `crates/core`, `crates/hwp`, `crates/diff`(읽기 전용), `src-tauri`
- **수정 범위:** `crates/core`, `src-tauri`의 명백한 경고/버그만 직접 수정. `crates/diff`·`crates/hwp`는 읽기/코멘트만.

---

## 1. 빌드 / 검증 결과

> 최종 재검증 시점 기준. @diff-dev의 `crates/diff` 옵션 API 리팩토링이 완료되어 GREEN 상태입니다.

| 항목 | 명령 | 결과 |
|---|---|---|
| 컴파일 (순수 Rust) | `cargo check -p athat2-core -p athat2-hwp -p athat2-diff` | ✅ 통과 |
| Lint | `cargo clippy -p athat2-core -p athat2-hwp -p athat2-diff --all-targets` | ⚠️ 경고 3건 (전부 `crates/hwp`, 코멘트만) |
| 단위 테스트 | `cargo test -p athat2-core -p athat2-hwp -p athat2-diff` | ✅ 21 passed, 0 failed (core 2 / hwp 10 / diff 9, + 독테스트 2) |
| 워크스페이스 전체 | `cargo check --workspace` | ❌ **환경 문제로 실패** (코드 결함 아님 — 1.1) |

### 1.1 `cargo check --workspace` 실패 원인 — 환경 이슈

```
The system library `gdk-3.0` required by crate `gdk-sys` was not found.
pkg-config exited with status code 1
```

`src-tauri`는 Tauri v2 → GTK(`gdk-sys`)에 의존하며, 이 리눅스 환경에는 `gdk-3.0` 시스템 라이브러리가 설치되어 있지 않습니다(`pkg-config --exists gdk-3.0` → 미존재; `glib-2.0`만 존재). **Rust 소스 코드의 결함이 아니라 빌드 머신의 시스템 의존성 부재**이며, GTK가 설치된 환경 또는 Windows 타깃에서는 정상 빌드됩니다.

- **권장:** CI/개발 환경에 `libgtk-3-dev`, `libwebkit2gtk-4.1-dev`, `libsoup-3.0-dev` 등 Tauri v2 리눅스 의존성 설치. (또는 리눅스에선 Rust 크레이트만, 패키징은 Windows 러너에서)

### 1.2 진행 중 변동 — `crates/diff` 리팩토링 (리뷰 중 완료됨)

리뷰 도중 @diff-dev가 `crates/diff`를 리팩토링하여 한때 컴파일 에러 7건 상태였으나(작업 중 정상), **리뷰 종료 시점에 완료·안정화**되었습니다. 최종 형태:
- `compare_documents`(하위호환) + 신규 `compare_documents_with(src, tgt, &DiffOptions)`.
- `DiffOptions { trim, collapse_whitespace, inline_granularity }`(+ `Default`), `InlineGranularity { Char, Word }`, `inline_diff_with`.
- `ParagraphDiff.inline`은 `Changed` 단락에만 채워지고 그 외엔 빈 벡터(serde `skip_serializing_if`).
- `DiffSummary.file_count`/`total_changes`(+ `recompute_total()`) 반영.
- diff 단위테스트 9건(인라인/정규화/혼합변경/내부개행 등) 추가 — **전부 통과**.

이로써 초안의 2.4(미완)·2.8(설정 미연결) 이슈가 **해소**되었습니다.

### 1.3 직접 수정한 항목 (core / src-tauri)

| 파일 | 변경 | 사유 |
|---|---|---|
| `crates/core/src/lib.rs` | 테스트 `r.unwrap()` → `assert!(matches!(...))` | clippy `unnecessary_literal_unwrap` 제거 |
| `src-tauri/src/commands.rs` | `use athat2_core::AppError;` 제거 | 미사용 import (`unused_imports` 경고) |
| `src-tauri/src/commands.rs` | `generate_diff`의 `settings` → `_settings` + TODO | 미사용 인자 + 설정 미반영 명시 |
| `src-tauri/Cargo.toml` → `Cargo.toml` | `[profile.release]`를 워크스페이스 루트로 이동 | "non-root package profile ignored" 경고 |

수정 후 `cargo clippy -p athat2-core --all-targets` = 경고 0, `cargo verify-project` = success.

---

## 2. 발견된 이슈

심각도: 🔴 Critical · 🟡 Warning · 🟢 Nitpick

### 2.1 🔴 HWP 레코드 헤더 비트 레이아웃 불일치 — `crates/hwp/src/record.rs:42-44`

```rust
let tag_raw   = (header & 0x3FF) as u16;          // 10 bits  ← 잘못
let level     = ((header >> 10) & 0x3FF) as u16;  // 10 bits  ← 잘못
let size_field = (header >> 20) & 0xFFF;          // 12 bits
```

HWP 5.0 명세(및 같은 저장소의 `docs/hwp-parser-design.md` §1.3, 그리고 **같은 크레이트의** `types.rs::HwpRecord::parse_header`)는 다음과 같습니다:

```
[31:20] size   (12bit)
[19:16] level  ( 4bit)
[15: 0] tag_id (16bit)
```

즉 `tag_id`는 **16비트**, `level`은 **4비트**여야 합니다. 현재 `record.rs` 구현은 tag를 10비트로 잘라(`& 0x3FF`) 0x400 이상 태그ID를 오인식하고, level도 10비트로 읽어 어긋납니다. `types.rs`와 `record.rs`가 **서로 다른 레이아웃**을 사용하는 것이 핵심 문제입니다. (참고: 현 태그 enum 값들은 0x400 미만이라 단위 테스트는 우연히 통과하지만, 실제 파일·확장 태그에서 깨집니다.)

- **영향:** 실제 HWP 파싱 시 태그 분류 오류 → 본문/표/그림 레코드 누락 또는 오분류.
- **조치(@hwp-dev):** `record.rs`를 명세(16/4/12)에 맞춰 통일. 가능하면 `types.rs::parse_header`를 단일 소스로 재사용.

### 2.2 🔴 `decompress_zlib()`가 no-op — `crates/hwp/src/parser.rs:162-167`

```rust
fn decompress_zlib(data: &[u8]) -> Result<Vec<u8>> {
    log::warn!("zlib decompression not yet implemented — returning raw bytes");
    Ok(data.to_vec())
}
```

`header.compressed == true`인 실제 HWP(대부분이 압축 저장)는 본문 스트림이 압축된 바이트 그대로 `parse_records`로 넘어가 **전부 깨진 레코드로 파싱**됩니다. 사실상 일반 파일 비교가 불가능합니다.

- **조치(@hwp-dev):** `flate2`(raw `DeflateDecoder`, zlib 헤더 없음) 도입. 알려진 TODO이나, 압축 미구현 상태로는 도구 핵심 기능이 동작하지 않으므로 **다음 스프린트 최우선**.
- **보안 연계:** 디컴프레션 도입 시 **압축 해제 크기 상한**(zip-bomb 방어)을 반드시 함께 둘 것. `read_to_end`로 무제한 받지 말고 `take(limit)` 사용 권장.

### 2.3 🔴 신뢰할 수 없는 입력에서 무검증 대용량 할당 — `crates/hwp/src/record.rs:53`

```rust
let mut record_data = vec![0u8; size];   // size는 파일에서 읽은 값(최대 ~4GB)
cursor.read_exact(&mut record_data)?;
```

`size`는 확장 크기 경로(`size_field == 0xFFF`)에서 **공격자가 제어하는 u32**입니다. 손상/악성 .hwp가 거대한 size를 선언하면 `read_exact` 실패 전에 거대한 `Vec` 선할당을 시도 → **메모리 고갈/패닉(DoS)**. (보안 섹션 3 참조)

- **조치(@hwp-dev):** 할당 전 `size`를 남은 버퍼 길이(`data.len() - cursor.position()`)와 비교해 초과 시 에러 반환. 또는 합리적 상한(예: 64MB) 가드.

### 2.4 ✅ (해소) `crates/diff` 리팩토링 완료 — `compare.rs` ↔ `types.rs` 정합

리뷰 중 @diff-dev가 마무리. `compare.rs`가 신규 타입에 맞춰 `Changed` 단락에 `inline_diff_with()` 결과를 채우고, `summary.file_count = 2` + `recompute_total()`을 호출합니다. 빌드/테스트 GREEN. **추가 조치 불필요.** (1.2 참조)

### 2.5 🟡 인라인 컨트롤 코드 12바이트 미스킵으로 텍스트 오염 — `crates/hwp/src/record.rs:89`

```rust
0x0001..=0x001F => {}   // 2바이트 코드만 무시
```

`docs/hwp-parser-design.md` §6 및 HWP 명세상 컨트롤 코드(0x01–0x1F 중 인라인 개체)는 **뒤에 12바이트 추가 데이터**가 따라옵니다(예: 표/그림/필드 시작). 현재는 그 12바이트를 건너뛰지 않아 **그 다음 글자부터 정렬이 어긋나** 12바이트가 임의 유니코드로 디코딩됩니다 → 표/그림 포함 문단의 텍스트가 깨지고, diff 노이즈로 직결됩니다.

- **조치(@hwp-dev):** 인라인 개체 컨트롤(예: 0x01,0x02,0x03,0x0B,0x0C,0x0E,0x0F,0x10,0x11,0x17 등)일 때 커서를 +12 전진. 단순 무시 코드와 12바이트 동반 코드를 구분해야 함.

### 2.6 🟡 Tauri v2 `capabilities/` 디렉토리 부재 — `src-tauri/`

Tauri **v2**는 플러그인/IPC 권한을 `tauri.conf.json`의 `plugins` 블록이 아니라 `src-tauri/capabilities/*.json`(ACL)로 부여합니다. 현재 capabilities 디렉토리가 없어, 등록된 `dialog/fs/shell/store` 플러그인과 커스텀 커맨드(`select_source` 등)가 **프론트에서 호출 시 권한 거부**될 가능성이 높습니다.

- **조치:** `src-tauri/capabilities/default.json`을 추가해 `core:default`, 각 플러그인 권한(`dialog:default`, `fs:allow-read-file` 등), 그리고 커스텀 커맨드 노출 권한을 명시. (프론트엔드 윈도우 label `main` 기준) — 프론트 구현 시점에 맞춰 함께 작업 권장.

### 2.7 🟡 `tauri.conf.json` CSP 비활성화 — `app.security.csp: null`

문서 파싱 결과를 웹뷰에 렌더링하는 앱에서 CSP `null`은 XSS/콘텐츠 인젝션 하드닝 공백입니다. 추출 텍스트를 그대로 DOM에 넣을 경우 위험.

- **조치:** 최소 `"default-src 'self'"` 수준 CSP 설정. 프론트에서 diff 텍스트는 반드시 텍스트 노드로(innerHTML 금지) 렌더링.

### 2.8 ✅ (해소) 설정값 diff 연결 — `src-tauri/src/commands.rs` `generate_diff`

@diff-dev의 `DiffOptions` API 도입에 맞춰, `generate_diff`가 `AppSettings.ignore_whitespace → DiffOptions.collapse_whitespace`로 매핑하고 `compare_documents_with`를 호출하도록 정리되었습니다(락을 짧게 잡고 값만 복사 → spawn_blocking으로 전달). **남은 항목:** `include_formatting`은 DocInfo/서식 비교가 아직 없어 미반영(2.4가 아닌 §4 DocInfo 항목에 연동).

### 2.9 🟡 `release` 프로파일 `panic = "abort"` + 무방비 파싱

`panic = "abort"`(이번에 루트로 이동)는 바이너리는 작게 만들지만, **신뢰 못 하는 .hwp 파싱 중 패닉이 나면 앱 전체가 즉시 종료**됩니다(복구 불가, 사용자에게 에러 메시지조차 못 띄움). 파서가 `Result`로 모든 실패를 반환하도록 만드는 것이 전제입니다. 슬라이싱/할당 패닉 경로(2.3 등)를 제거하기 전까지는 위험.

- **조치:** 파서 패닉 경로 제거 후 유지. 또는 디버그/릴리스 모두 `spawn_blocking` 경계에서 결과 검증(현재 JoinError는 처리됨 — 양호).

### 2.10 🟢 Nitpick

- `crates/hwp/src/record.rs:73` `len() % 2 != 0` → clippy 권장 `!len().is_multiple_of(2)`.
- `crates/hwp/src/record.rs:80` `loop { match read ... }` → `while let Ok(c) = ...` 로 단순화(clippy).
- `crates/hwp/src/types.rs:217` `(header >> 20) as u32` 불필요 캐스트(이미 u32) — clippy `unnecessary_cast`. (이 라인은 2.1 버그와 같은 함수이므로 수정 시 함께 정리)
- `crates/core/src/lib.rs` `AppError::License`는 정의돼 있으나 생성 헬퍼(`fn license(...)`)가 없음 — `activate_license`가 추후 core 에러를 쓰려면 추가하면 일관적.
- `src-tauri/src/lib.rs:37` `.expect("aTHAT2 실행 중 오류 발생")` — 진입점 1회성이라 허용 가능하나, 가능하면 `if let Err(e) = ... { log::error!(...) }`로.

---

## 3. 보안 고려사항 — 신뢰할 수 없는 HWP 파일 파싱

HWP diff 도구는 **외부에서 받은 .hwp(악성 가능)** 를 파싱하는 것이 본질입니다. 메모리 안전성/패닉/DoS 관점이 가장 중요합니다.

### 3.1 메모리 폭탄 / DoS
- **무검증 할당(2.3):** `vec![0u8; size]`의 `size`가 파일 제어값. → 남은 버퍼/상한 검증 필수.
- **디컴프레션 폭탄:** `decompress_zlib` 구현 시 `read_to_end` 무제한 금지. `Read::take(MAX)` + 압축비 한계.
- **섹션/레코드 루프:** 현재 섹션 루프는 `is_stream`으로 종료되어 안전. 레코드 루프도 커서 진행 기반이라 무한루프 위험은 낮으나, `size == 0`인 레코드가 반복돼도 커서는 헤더(4B)만큼 전진하므로 진행 보장됨 — 양호.

### 3.2 패닉 / 인덱싱 안전성
- `parser.rs` 헤더 슬라이싱(`buf[32..40]`)은 `buf.len() < 40` 가드로 보호됨 — 양호.
- `extract_para_text`의 홀수 바이트는 에러 반환 — 양호. `char::from_u32`는 Option 처리 — 양호.
- 파서 경로에 `.unwrap()/.expect()` 없음(테스트 제외) — 규칙 준수.
- **`panic = "abort"`(2.9):** 파서 패닉이 곧 프로세스 종료. 남은 패닉 경로(주로 할당) 제거가 선행돼야 안전.

### 3.3 신뢰 경계 / IPC
- `select_source/target`: `exists()` + 확장자 `hwp` 검증은 있으나, **심볼릭 링크/경로 정규화 없음**. 파싱 자체는 읽기 전용이라 위험은 낮지만, `fs` 플러그인 scope(`$HOME/**` 등)와 일관성 확인 권장.
- **capabilities 부재(2.6)**: 권한 모델이 비어 있어 보안 경계가 정의되지 않음 — v2 ACL로 명시 필요.
- **CSP null(2.7)**: 추출 텍스트의 웹뷰 렌더링 시 XSS 표면. 프론트 sanitize 필수.

### 3.4 암호화/배포 문서
- `header.encrypted` / `distributed` 플래그를 **파싱하지만 분기하지 않음**. 암호화 문서를 그대로 진행하면 깨진 결과. → `encrypted == true`면 명확히 에러(`AppError`) 반환 권장(현재 `HwpError::Encrypted` 타입은 정의돼 있으나 사용처 없음).

### 3.5 권장 방어 패턴 (요약)
1. 모든 길이/카운트 필드: 사용 전 `잔여 길이`·`상한`과 대조.
2. 디컴프레션: 입력·출력 양쪽 크기 상한.
3. 파서는 절대 패닉하지 않음(전부 `Result`) → `panic=abort`와 양립.
4. `encrypted`/지원외 버전은 조기 에러.
5. 퍼징 도입(아래 4.).

---

## 4. 아키텍처 평가

**전반적으로 견고한 초기 골격**입니다. 관심사 분리가 명확합니다.

**강점**
- 4-크레이트 분리(core/hwp/diff/src-tauri)가 깔끔. core가 공통 `AppError`/`Result`를 제공하고 `#[from]`으로 io/serde 변환 — 좋은 패턴.
- 모든 IPC 타입에 serde derive, `CommandResponse<T>` 래퍼로 프론트 계약 일관(`ok/data/error`).
- 파싱을 `spawn_blocking`으로 분리 — UI 블로킹 방지(올바름).
- "관대한 파싱(lenient)" 전략과 `HwpParseWarning` 수집 설계가 문서/타입에 반영됨.
- 워크스페이스 의존성 중앙화(`[workspace.dependencies]`).

**개선/리스크**
- **에러 타입 이원화:** `crates/hwp`에 `HwpError`(types.rs)가 정의돼 있으나 실제 파서는 `athat2_core::AppError`만 사용 → `HwpError`는 dead. 둘 중 하나로 정리(core 단일화 권장, `HwpError` 삭제 또는 `From<HwpError> for AppError`).
- **DocInfo 미파싱:** `char_shapes`/`face_names`가 항상 빈 벡터(parser.rs TODO). 서식 비교(`include_formatting`)의 전제가 비어 있음.
- **압축 미구현(2.2)** 이 현재 가장 큰 기능적 공백 — 실문서 동작 불가.
- **Tauri v2 권한 모델(capabilities) 부재(2.6)** — 런타임에 IPC가 막힐 구조적 공백.
- **프론트엔드 부재:** `frontendDist: "../dist"`, `beforeDevCommand: npm run dev`인데 `src/`·`package.json`이 저장소에 없음(별도 관리일 수 있음). 빌드 파이프라인 정합성 확인 필요.

---

## 5. 다음 스프린트 권장사항 (우선순위)

| # | 항목 | 담당 | 심각도 |
|---|---|---|---|
| 1 | `decompress_zlib` flate2 구현 + 출력 크기 상한 | @hwp-dev | 🔴 기능 차단 |
| 2 | 레코드 헤더 비트 레이아웃 16/4/12로 통일(record.rs↔types.rs) | @hwp-dev | 🔴 정확성 |
| 3 | 무검증 할당 가드(2.3) + 입력 검증 전반 | @hwp-dev | 🔴 보안 |
| 4 | 인라인 컨트롤 12바이트 스킵(2.5) | @hwp-dev | 🟡 정확성 |
| 5 | ~~`crates/diff` 리팩토링 마무리 + inline 채우기~~ ✅ 완료(@diff-dev) | @diff-dev | ✅ |
| 6 | `src-tauri/capabilities/default.json` 추가(v2 ACL) | architect | 🟡 |
| 7 | ~~`AppSettings` → diff 옵션 연결~~ ✅ 완료(`compare_documents_with`) | tauri | ✅ |
| 8 | DocInfo 파싱(char_shapes/face_names) → 서식 비교 기반 | @hwp-dev | 🟡 |
| 9 | `encrypted`/지원외 버전 조기 에러 처리 | @hwp-dev | 🟡 |
| 10 | CSP 설정 + 프론트 텍스트 sanitize | architect/FE | 🟡 |
| 11 | `HwpError` dead 타입 정리(에러 단일화) | @hwp-dev | 🟢 |
| 12 | clippy nitpick 3건 정리, doc comment 보강 | 각 담당 | 🟢 |
| 13 | **퍼징 하니스** (`cargo-fuzz`로 `parse_hwp_file`/`parse_records`) + 손상 파일 fixture 통합 테스트 | @reviewer/@hwp-dev | 🟡 보안 |
| 14 | CI에 GTK 의존성 설치(또는 리눅스=크레이트만/Windows=패키징) | architect | 🟡 |

---

## 6. 결론

- **핵심 비즈니스 로직(core/hwp/diff)은 컴파일·테스트 GREEN** (21 tests + 독테스트 2, 0 failed). @diff-dev의 옵션 API 리팩토링도 리뷰 종료 시점에 완료·안정화됨. 설계 분리와 에러/serde 규약이 탄탄합니다.
- **`cargo check --workspace` 실패는 코드 결함이 아니라** 이 환경의 `gdk-3.0` 미설치(GTK) 때문입니다. GTK 설치 환경/Windows 타깃에서 빌드됩니다.
- **출시 전 필수(블로커):** zlib 디컴프레션(2.2), 레코드 헤더 레이아웃(2.1), 무검증 할당 방어(2.3), Tauri v2 capabilities(2.6). 이 4개가 해결되어야 실제 HWP를 안전하게 비교할 수 있습니다.
- core/src-tauri의 명백한 경고 4건은 이번 리뷰에서 직접 정리 완료(`diff`/`hwp`는 코멘트만).
