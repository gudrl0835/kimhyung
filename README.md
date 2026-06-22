# aTHAT2

**HWP 문서 비교 데스크톱 앱** — threeone-tech

aTHAT2는 두 개의 HWP(.hwp) 파일을 단락 단위로 비교하여 추가/삭제/수정된 내용을 시각적으로 표시합니다.

---

## 주요 기능

- HWP 5.0 파일 파싱 (OLE 컨테이너 기반)
- 단락 단위 Myers diff
- 문자 단위 인라인 diff 하이라이트
- 변경 통계 요약
- 라이선스 기반 활성화

## 기술 스택

| 레이어 | 기술 |
|---|---|
| 백엔드 | Rust, Tauri v2 |
| HWP 파싱 | cfb (OLE), byteorder |
| Diff 엔진 | similar (Myers algorithm) |
| 프론트엔드 | Vite + React + TypeScript |

## 빌드

```bash
# 사전 요구사항
# - Rust 1.77+
# - Node.js 18+
# - Tauri CLI v2

npm install
npm run tauri dev    # 개발 모드
npm run tauri build  # 프로덕션 빌드
```

## 라이선스

Proprietary — © 2024 threeone-tech. All rights reserved.
