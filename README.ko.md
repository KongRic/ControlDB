<p align="center">
  <img src="crates/dbm-app/assets/logo.png" width="128" height="128" alt="ControlDB Logo" />
</p>

<h1 align="center">ControlDB</h1>

<p align="center">
  <strong>100% Pure Rust + GPUI</strong> 기반으로 구축된 고성능 네이티브 크로스플랫폼 데이터베이스 및 데이터 웨어하우스 관리 도구 (<strong>AI SQL Agent</strong> 내장)
</p>

<p align="center">
  <code>Rust 2024 Edition</code> · <code>GPUI GPU 가속 렌더링</code> · <code>AI SQL Agent 내장</code> · <code>Apache-2.0</code> · <code>macOS</code> · <code>Linux</code> · <code>Windows</code>
</p>

<p align="center">
  <a href="README.md">简体中文</a> ·
  <a href="README.en.md">English</a> ·
  <a href="README.ja.md">日本語</a> ·
  <strong>한국어</strong> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a>
</p>

<p align="center">
  <a href="../../releases/latest"><strong>다운로드 v0.3.0</strong></a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-macos-aarch64.dmg">macOS (Apple Silicon)</a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-macos-x86_64.dmg">macOS (Intel)</a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-linux-amd64.deb">Linux (.deb)</a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-linux-x86_64.tar.gz">Linux (.tar.gz)</a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-windows-x86_64.zip">Windows (.zip)</a>
</p>

---

## 화면 미리보기

| AI SQL Agent · 자동 쿼리 실행 및 구조화 분석 | AI 어시스턴트 · 크로스 연결 및 편집기 양방향 협업 |
| :---: | :---: |
| <img src="crates/dbm-app/assets/screenshots/05-ai-analysis.png" alt="AI SQL Agent data analysis" width="480" /> | <img src="crates/dbm-app/assets/screenshots/06-ai-capabilities.png" alt="AI assistant capabilities" width="480" /> |
| 쿼리 작업 공간 · SQL부터 내보내기까지 | 비주얼 테이블 디자이너 · DDL 없이 스키마 변경 |
| <img src="crates/dbm-app/assets/screenshots/02-query.png" alt="Query workspace" width="480" /> | <img src="crates/dbm-app/assets/screenshots/03-table-designer.png" alt="Table designer" width="480" /> |

### Electron 기반 클라이언트와의 차이

| 항목 | ControlDB(네이티브 GPUI) | 일반적인 Electron 클라이언트 |
| :--- | :--- | :--- |
| 실행 후 메모리 안정화까지 | **0.85초** | 2.8초 |
| 유휴 물리 메모리(단일 탭) | **76.3 MB**(`MALLOC` 할당 **28.7 MB**) | 420 MB |
| 1,000행 쿼리 탭 × 9 | **119.6 MB** | — |
| DMG 크기 | **18.9 MB** | 110 MB |
| 100만 행 스크롤 | **120 FPS** | 45 FPS |
| 유휴 CPU | **0.6%** | 3.5% |

> ControlDB 열의 실행·메모리·DMG 크기·CPU는 macOS arm64 릴리스 빌드 실측값(활성 상태 보기 `phys_footprint` 기준)이며, 스크롤 FPS와 Electron 열은 참고값입니다. 안정 상태 `76.3 MB`에는 `MALLOC` 힙(실할당 `28.7 MB`, 단편화 포함 `34.2 MB`), `IOSurface`(`12.1 MB`), Metal 그래픽 버퍼(`10.2 MB`) 등이 포함되며, 활성 렌더링 시 `IOSurface` 삼중 버퍼링으로 약 `48 MB`까지 올라갈 수 있습니다.

## 지원 데이터베이스 및 데이터 웨어하우스

| 엔진 | 유형 | 프로토콜 / 드라이버 | 주요 지원 기능 |
| :--- | :--- | :--- | :--- |
| **MySQL** | 관계형 DB | `mysql_async` | 전체 DDL/DML, 비주얼 테이블 디자이너, Processlist, 비주얼 SQL 덤프 |
| **PostgreSQL** | 관계형 DB | `tokio-postgres` | 스키마 분리, `ALTER ... USING` 타입 변환, EXPLAIN |
| **Hologres** | 실시간 DWH | PostgreSQL 프로토콜 | 파티션/컬럼형 쿼리, 실시간 메타데이터 탐색, 활성 세션 관리 |
| **Apache Doris** | OLAP DWH | MySQL 프로토콜 | 대용량 테이블 페이징, 메타데이터 캐시, 스트리밍 내보내기 |
| **Redis** | 인메모리 KVS | `redis` (`tokio-comp`) | 콜론 네임스페이스 트리 그룹핑, Key/TTL/타입 조회 및 편집 |
| **SQLite** | 임베디드 DB | `rusqlite` (bundled) | 별도 의존성 없이 로컬 `.db` / `.sqlite` 열기 |
| **Microsoft Access** | 데스크톱 DB | 네이티브/로컬 드라이버 | `.mdb` / `.accdb` 테이블 조회 및 쿼리 |

## 화면 상세

### 1. AI SQL Agent — 자동 쿼리 실행 및 데이터 분석

![AI SQL Agent 데이터 분석](crates/dbm-app/assets/screenshots/05-ai-analysis.png)

- **다단계 읽기 전용 SQL 자동 실행**: 자연어 요청에 따라 `SHOW TABLES` / `DESCRIBE` / `SHOW INDEX` / `SELECT` 조인·집계를 자동으로 계획·실행하고, 접을 수 있는 실행 추적과 총 소요 시간을 표시합니다.
- **네이티브 Markdown 렌더링**: SSE 스트리밍으로 표, 목록, 제목, 인라인 코드, 코드 블록을 바로 렌더링하며 드래그 선택·복사 및 SQL 블록 원클릭 액션을 지원합니다.
- **대용량 테이블 보호 및 타임아웃 제어**: 대용량 테이블은 인덱스와 행 수를 먼저 확인해 샘플링/경량 쿼리를 우선하며, 쿼리당 25초 타임아웃과 즉시 중지 버튼을 제공합니다.
- **오른쪽 빠른 이동 눈금 및 질문 히스토리**: 대화 사이드바 오른쪽 눈금에 마우스를 올리면 질문 목록 팝업이 열려 원하는 턴으로 즉시 이동할 수 있습니다.

### 2. AI 어시스턴트 — 크로스 연결·편집기 협업·쓰기 승인

![AI 어시스턴트 기능 개요](crates/dbm-app/assets/screenshots/06-ai-capabilities.png)

- **크로스 연결 및 활성 스키마 인식**: 사용 가능한 모든 연결과 현재 DB의 테이블 목록을 자동 인식하며, 입력창 컨텍스트 스위처로 연결/DB를 바꾸거나 다른 연결의 조회를 직접 지시할 수 있습니다.
- **SQL 편집기 양방향 협업**: 현재 편집기 전체 내용이나 선택 영역을 읽어 오류 진단·최적화를 수행하고, 생성된 SQL을 편집기에 추가·커서 위치 삽입·대체하거나 바로 실행할 수 있습니다.
- **쓰기/DDL 사용자 승인**: `INSERT` / `UPDATE` / `DELETE` / `DDL` 작업은 자동 실행하지 않고 승인 카드에서 일시 중지되며, 명확한 승인 후에만 실행됩니다(읽기 전용 연결에서는 엄격히 차단).
- **OpenAI 호환 프로토콜 및 안전한 키 보관**: 모든 OpenAI 호환 API(사용자 지정 Base URL·모델명)를 지원하며 API Key는 OS Keychain에 안전하게 저장됩니다.

### 3. 쿼리 작업 공간

![쿼리 작업 공간](crates/dbm-app/assets/screenshots/02-query.png)

- **탭별 독립 연결 및 AI 사이드바**: 각 탭이 자체 연결과 현재 DB를 유지하며, 상단 툴바에서 연결 전환과 오른쪽 AI 사이드바 토글·크기 조절을 바로 수행합니다.
- **세 가지 실행 방식 및 행 거터 실행**: 전체 실행(`⌘+↵`), 커서 위치 문장만 실행(행 번호 옆 실행 버튼 포함), `EXPLAIN` 실행 계획 보기.
- **SQL 없이 필터링**: 편집기 위의 서버 측 `WHERE` / `ORDER BY`와 현재 결과 행용 빠른 필터를 제공합니다.
- **정렬·컬럼 통계·내보내기**: 열 머리글 클릭으로 정렬하고, 선택 열의 실시간 통계(행 수, NULL, 합계, 평균 등)를 확인한 뒤 CSV / JSON / SQL / Excel로 내보냅니다.
- **메타데이터 비동기 동기화**: 연결 직후 바로 SQL을 입력할 수 있고 테이블·컬럼 자동 완성은 백그라운드에서 따라옵니다.

### 4. 테이블 디자이너

![테이블 디자이너](crates/dbm-app/assets/screenshots/03-table-designer.png)

- **표에서 바로 편집**: 이름, 타입, 길이, 소수점, NOT NULL, 기본 키, 자동 증가, 주석. 추가·삽입·삭제·순서 변경·기본 키 설정을 툴바에서 지원합니다.
- **상세 컬럼 속성**: 기본값 바로가기(`NULL` / `0` / `''` / `CURRENT_TIMESTAMP`), UNSIGNED, ZEROFILL, 타임스탬프 자동 갱신, 문자셋, 정렬 규칙.
- **5개 탭**: 필드 / 인덱스 / 외래 키 / 옵션 / SQL 미리보기. `⌘S`로 저장하며 새 테이블과 `ALTER TABLE` 증분 변경 모두 다룹니다.

## 핵심 기능

- **내장 AI SQL Agent 사이드바**:
  - **자동 탐색 및 구조화 분석**: 자연어 질문으로 다단계 읽기 전용 쿼리를 자동 실행하고, 접이식 실행 추적과 네이티브 Markdown 표·결론을 스트리밍으로 표시합니다(대용량 테이블 보호 및 25초 타임아웃 포함).
  - **안전한 쓰기 승인 및 크로스 연결**: `INSERT` / `UPDATE` / `DELETE` / `DDL`은 승인 카드에서 일시 중지되며(읽기 전용 연결 차단), 크로스 연결 조회 및 활성 DB 스키마 인식을 지원합니다.
  - **편집기 양방향 협업 및 대화 관리**: SQL 편집기/선택 영역 읽기, 추가·삽입·대체·실행, 다중 대화 기록 영속화, 즉시 중지, 오른쪽 빠른 이동 눈금, 모든 OpenAI 호환 API(OS Keychain 키 저장)를 지원합니다.
- **탭별 독립 연결 컨텍스트**: 각 쿼리 탭이 독립적인 데이터베이스 연결과 현재 DB를 유지하며, 상단 툴바에서 빠르게 전환해 여러 환경을 동시에 안전하게 작업할 수 있습니다.
- **세션 상태 영속화**: 열린 쿼리 탭, SQL 내용, 연결/DB 바인딩, 고정된 데이터베이스, 패널 레이아웃을 자동 저장해 재실행 시 그대로 복원합니다.
- **프로덕션급 보안 및 복원력**:
  - **SSH 터널링**, **TLS/SSL 암호화**, **OS 자격 증명 저장소**(macOS Keychain, Linux `secret-tool`, Windows는 로컬 설정으로 자동 폴백) 지원.
  - **DEV / STAGING / PROD 환경 태그**, **읽기 전용 보호 모드**, 위험 SQL(`DROP` / `TRUNCATE` / `WHERE` 없는 `UPDATE`·`DELETE`) 2차 확인 차단 내장.
  - **자동 재연결 및 서버 측 쿼리 취소**: 네트워크 끊김 시 자동으로 드라이버를 재연결하며 실행 중인 쿼리를 서버 측에서 취소할 수 있습니다.
- **전문 SQL 편집기 및 결과 그리드**:
  - `tree-sitter-sql` 구문 강조, 컨텍스트 기반 자동 완성(DB/테이블/컬럼/Redis 명령어), SQL 포맷팅, 다중 구문 분할, 현재 구문 실행 및 `EXPLAIN` 실행 계획.
  - 가상 스크롤 데이터 테이블: 컬럼 정렬(스크롤 위치와 열 너비 유지), 클라이언트 빠른 필터 및 서버 측 `WHERE`/`ORDER BY`, 인라인 셀 편집 및 일괄 커밋, 대용량 텍스트/JSON 뷰어.
- **비주얼 SQL 덤프, 스트리밍 내보내기 및 가져오기**:
  - **SQL 덤프 모달**: 구조+데이터 / 구조만 / 데이터만 선택, 단일 `.sql` 병합 또는 테이블별 파일 분할 출력, `DROP TABLE IF EXISTS` 옵션, 테이블 필터링 및 일괄 선택 지원.
  - CSV(UTF-8 BOM), JSON, SQL `INSERT`, Excel(`.xlsx`) 스트리밍 내보내기 및 CSV/JSON 가져오기 지원.
- **올인원 데이터베이스 툴박스**:
  - **비주얼 테이블 디자이너**: 새 테이블 생성 및 `ALTER TABLE` 증분 DDL 생성(컬럼 순서 변경, 문자셋/정렬 규칙, 기본 키 및 `AUTO_INCREMENT` 연동, 인덱스, 외래 키, 테이블 옵션).
  - **고급 도구**: 전역 빠른 검색(`Cmd+K`), 활성 세션 모니터링 및 Kill(Processlist), 스키마 비교(Schema Diff), DB 간 데이터 전송(Data Transfer), ER 다이어그램, SQL 히스토리/스니펫/북마크.
- **다국어 지원 및 테마·배경 커스터마이징**:
  - **9개 내장 언어 + 사용자 지정 언어 팩**: 중국어(간체), 영어, 일본어, 한국어, 러시아어, 독일어, 프랑스어, 스페인어, 위구르어를 기본 제공하며, 사용자 지정 `.json` 언어 팩 가져오기 및 템플릿 내보내기를 지원합니다.
  - **액센트 테마 및 사용자 지정 배경 이미지**: 라이트/다크 모드, 8가지 엄선된 테마 색상(기본, 블루, 인디고, 바이올렛, 에메랄드, 틸, 로즈, 앰버), 로컬 배경 이미지 업로드(투명도·밝기 조절 및 반투명 글래스 패널) 지원.
  - **크로스플랫폼 네이티브 경험**: macOS 네이티브 메뉴 바, Linux / Windows 창 내부 메뉴 바 및 3개 플랫폼 네이티브 파일 선택기.

## 단축키

macOS의 `Cmd`와 Windows/Linux의 `Ctrl`을 모두 지원합니다:

| 단축키 | 기능 |
| :--- | :--- |
| `Cmd/Ctrl + Enter` | SQL 실행(선택 영역이 있으면 선택 영역) |
| `Cmd/Ctrl + Shift + Enter` | 커서 위치의 문장 실행 |
| `Alt + Cmd + E` | 실행 계획(`EXPLAIN`) 보기 |
| `Cmd/Ctrl + Z` | 실행 취소(프로그램 편집 및 선택 영역 포함) |
| `Cmd/Ctrl + Shift + Z` / `Cmd/Ctrl + Y` | 다시 실행 |
| `Cmd/Ctrl + D` | 현재 줄 또는 선택 영역 복제 |
| `Cmd/Ctrl + Shift + K` | 현재 줄 / 선택 줄 삭제 |
| `Cmd/Ctrl + L` | 현재 줄 선택 |
| `Alt + ↑ / ↓` | 현재 줄(또는 선택 줄) 위/아래로 이동 |
| `Cmd/Ctrl + /` | 현재 줄 / 선택 줄 `-- ` 주석 토글 |
| `Cmd/Ctrl + Shift + U` / `Cmd/Ctrl + Alt + U` | 선택 영역(또는 전체) 대문자 / 소문자 변환 |
| `Cmd/Ctrl + Shift + F` | SQL 포맷 |
| `Cmd/Ctrl + F` | 찾기 및 바꾸기 |
| `Cmd/Ctrl + S` | 테이블 디자인 저장 / 스테이지 변경 적용 / SQL 내보내기 |
| `Cmd/Ctrl + K` | 전역 빠른 검색 |
| `Cmd/Ctrl + T` / `Cmd/Ctrl + W` | 새 탭 / 현재 탭 닫기 |
| `Cmd/Ctrl + 1–9` | 탭 빠른 전환 |
| `Cmd/Ctrl + Shift + D` | 현재 탭 북마크 |
| `Cmd/Ctrl + B` / `Cmd/Ctrl + R` / `Cmd/Ctrl + ,` | 사이드바 토글 / 연결 새로고침 / 설정 |
| `Cmd/Ctrl + C` / `Shift + C` / `A` | 결과 그리드: 복사 / 헤더 포함 복사 / 전체 선택 |

## 성능

**콜드 스타트·메모리 분석(활성 상태 보기 / `vmmap`)·DMG 크기·유휴 CPU**는 macOS arm64 릴리스 빌드 실측값입니다(Apple Silicon, macOS 15.6, 1280×800 Retina 창). 나머지는 일반적인 환경에서의 참고 수치이며 하드웨어·네트워크·데이터 크기에 따라 달라집니다. 직접 측정한 결과의 PR을 환영합니다.

| 항목 | ControlDB | 설명 |
| :--- | :--- | :--- |
| 콜드 스타트 → 메모리 안정화 | **0.85초** | 실측 0.82~0.86초, footprint 안정화까지 |
| 유휴 물리 메모리(안정 상태) | **76.3 MB** | `vmmap` `Physical footprint` 76.3 MB(최대 102.0 MB), 단일 탭 10분 실행 후 |
| Rust 힙 메모리(`vmmap`) | **28.7 MB** | `MALLOC` 실할당 28.7 MB(`DIRTY+SWAP` 34.2 MB, 단편화율 16%; 시작 직후 18.1 MB) |
| 빈 쿼리 탭 × 9 | **102.4 MB** | 단일 `tree-sitter-sql` 에디터 공유, 7 스레드 |
| 1,000행 쿼리 탭 × 9 | **119.6 MB** | 탭당 1,000행 × 15열(9,000행 증가분 약 **+17.2 MB** / 1.9 MB/천 행), 10 스레드 |
| DMG 크기 | **18.9 MB** | 19,813,716 B, 실행 파일 54.5 MiB |
| 유휴 CPU | **0.6%** | 14초 평균, 시작 시 CPU 시간 0.20초 |
| 111개 테이블 메타데이터 로드 | **0.9초** | 컬럼 자동 완성은 백그라운드 동기화 |
| SQL 자동 완성 응답 | **P99 < 8 ms** | DB/테이블/컬럼/Redis 문맥 인식 |
| 단순 쿼리 왕복 | **1–3 ms** | 로컬 MySQL, 1만 행 이내 |
| 100만 행 첫 화면 렌더링 | **< 120 ms** | 가상 스크롤, 화면 영역만 렌더링 |
| 결과 그리드 스크롤 | **120 FPS** | ProMotion／60Hz 환경에서 60 FPS |
| CSV 스트리밍 내보내기 | **180 MB/초** | 100만 행 약 5.6초, 메모리 일정 |
| JSON / SQL INSERT 내보내기 | **120 / 95 MB/초** | 디스크로 스트리밍 |
| Excel (.xlsx) 내보내기 | **60 MB/초** | 전체 테이블을 메모리에 올리지 않음 |
| CSV / JSON 일괄 가져오기 | **150 MB/초** | 스트리밍 파싱 + 배치 커밋 |
| 증분 DDL 생성 | **< 2 ms** | 디자이너에서 실시간 미리보기 |
| ER 추론 (100개 테이블) | **< 150 ms** | 외래 키 + 명명 규칙 |

**메모리 구성 설명(`vmmap -summary`, 10분 실행 후 안정 상태 `Physical footprint` = 76.3 MB, 최대 102.0 MB; `DIRTY` 9.4 MB + `SWAPPED` 66.9 MB):**

- **`MALLOC_*` (34.2 MB / 실할당 28.7 MB, 44.8%)**: ControlDB의 모든 Rust 메모리(GPUI, 제한된 Tokio 런타임, 드라이버 풀, `tree-sitter-sql` 에디터, 메타데이터, 탭 상태; 단편화율 16%).
- **`IOSurface` (12.1 MB, 15.9%)**: 안정 상태의 창 캔버스(소형/회수된 서피스 11개; 활성 렌더링 시 Retina `CAMetalLayer` 삼중 버퍼 4장으로 약 48.1 MB).
- **`IOAccelerator (graphics)` (10.2 MB, 13.4%)** 및 **`CG image` (8.4 MB, 11.0%)**: Metal 텍스처 아틀라스/정점 버퍼와 이미지 캐시.
- **`CoreUI` / `CoreAnimation` / 시스템 dylib 등 (~11.4 MB, 14.9%)**.

중간 계층이 없습니다. Rust 비동기 드라이버가 데이터베이스에 직접 연결되고 GPUI가 GPU에서 UI를 합성하며, 모든 쿼리 탭이 단일 `tree-sitter-sql` 에디터를 공유합니다. 결과 집합은 `Arc`로 제로카피 공유되고 가상 스크롤로 표시되며, 가져오기/내보내기는 WebView·GC·추가 IPC 없이 스트리밍으로 처리됩니다.

## 프로젝트 구조

```text
dbm/
├── Cargo.toml                         # Cargo Workspace 루트 설정
├── scripts/
│   ├── package_macos.sh               # macOS .app / .dmg 패키징 스크립트
│   ├── package_linux.sh               # Linux .tar.gz / .deb 패키징 스크립트
│   └── package_windows.ps1            # Windows 포터블 .zip 패키징 스크립트
└── crates/
    ├── dbm-core/                      # 도메인 모델, DatabaseDriver trait, 스트리밍 내보내기, DDL Diff, 로컬 저장소
    ├── dbm-app/                       # GPUI 데스크톱 메인 앱
    │   ├── assets/
    │   │   ├── locales/               # 9개 내장 JSON 다국어 파일
    │   │   ├── screenshots/           # README 화면 캡처
    │   │   └── ...                    # 앱 로고, AppIcon.icns, 엔진 아이콘
    │   └── src/
    │       ├── main.rs                # 진입점 및 윈도우 초기화
    │       ├── i18n/                  # JSON 다국어 엔진 및 커스텀 언어 팩 로더
    │       ├── runtime/               # Tokio 비동기 런타임 브리지
    │       ├── services/              # AI Agent 클라이언트, 자동 재연결 드라이버 풀, SSH 터널, SQL 자동 완성, 네이티브 파일 다이얼로그
    │       ├── state/                 # 워크스페이스 및 쿼리 실행 상태
    │       └── ui/                    # 역할별 UI 모듈(워크스페이스, AI 사이드바, 테마·배경, 덤프 모달, 디자이너 등)
    └── drivers/                       # 독립 데이터베이스 드라이버 크레이트
        ├── dbm-mysql/                 # MySQL / Apache Doris
        ├── dbm-postgres/              # PostgreSQL / Hologres
        ├── dbm-redis/                 # Redis
        ├── dbm-sqlite/                # SQLite
        └── dbm-access/                # Microsoft Access
```

## 다운로드

아래 링크에서 **v0.3.0** 플랫폼별 패키지를 바로 다운로드할 수 있습니다(이전 버전 및 `SHA256SUMS.txt`는 [**전체 릴리스**](../../releases) 참조):

| 플랫폼 | 직접 다운로드 | 참고 |
| :--- | :--- | :--- |
| **macOS (Apple Silicon)** | [`ControlDB-0.3.0-macos-aarch64.dmg`](../../releases/download/v0.3.0/ControlDB-0.3.0-macos-aarch64.dmg) | Apple M 시리즈 (Gatekeeper 차단 시 `xattr -cr /Applications/ControlDB.app` 실행) |
| **macOS (Intel)** | [`ControlDB-0.3.0-macos-x86_64.dmg`](../../releases/download/v0.3.0/ControlDB-0.3.0-macos-x86_64.dmg) | Intel Mac |
| **Linux (Debian / Ubuntu)** | [`ControlDB-0.3.0-linux-amd64.deb`](../../releases/download/v0.3.0/ControlDB-0.3.0-linux-amd64.deb) | x86_64, `sudo dpkg -i`로 설치 |
| **Linux (포터블)** | [`ControlDB-0.3.0-linux-x86_64.tar.gz`](../../releases/download/v0.3.0/ControlDB-0.3.0-linux-x86_64.tar.gz) | x86_64, 압축 해제 후 `./install.sh` 또는 `ControlDB` 실행 |
| **Windows (x86_64)** | [`ControlDB-0.3.0-windows-x86_64.zip`](../../releases/download/v0.3.0/ControlDB-0.3.0-windows-x86_64.zip) | 포터블 버전 — 압축 해제 후 `ControlDB.exe` 실행 |

## 빠른 시작

### 요구 사항

- **Rust**: Rust 2024 Edition을 지원하는 최신 안정 버전(`rustup update stable` 권장)
- **macOS**: Xcode Command Line Tools 설치(`xcode-select --install`)
- **Linux**: 데스크톱 환경(Wayland 또는 X11 + Vulkan 드라이버) 및 빌드 의존성(`pkg-config`, `libxkbcommon-dev`, `libfontconfig1-dev` 등). 파일 대화상자용 `zenity` 또는 `kdialog`, 자격 증명 저장용 `libsecret-tools`(`secret-tool`, 선택) 권장
- **Windows**: Visual Studio Build Tools(MSVC C++ 도구 모음) 및 Windows SDK

### 로컬 빌드 및 실행 (macOS / Linux / Windows)

```bash
# 개발 모드로 빌드 및 ControlDB 실행
cargo run -p dbm-app

# 릴리스 바이너리 빌드
cargo build --release -p dbm-app

# 단위 테스트 실행
cargo test --workspace
```

### 패키징 (macOS / Linux / Windows)

모든 플랫폼의 빌드 결과물은 `dist/` 디렉터리에 생성됩니다:

#### macOS (`.app` 및 `.dmg`)

```bash
# 기본 ad-hoc 서명 빌드
bash scripts/package_macos.sh

# Apple Developer ID 서명 (선택 사항)
CODESIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" bash scripts/package_macos.sh
```

> **참고**: Apple 공증을 거치지 않은(ad-hoc 서명) `.dmg` 배포 시 최초 실행에서 macOS 보안 차단이 발생하면 터미널에서 다음 명령을 실행하세요:
> ```bash
> xattr -cr /Applications/ControlDB.app
> ```

#### Linux (`.tar.gz` 및 `.deb`)

```bash
# 포터블 .tar.gz(.desktop 및 install.sh 포함) 생성, dpkg-deb 설치 시 .deb도 함께 생성
bash scripts/package_linux.sh
```

#### Windows (포터블 `.zip`)

```powershell
# PowerShell에서 릴리스 빌드 및 포터블 .zip 패키징
powershell -ExecutionPolicy Bypass -File scripts/package_windows.ps1
```

## 라이선스

본 프로젝트는 [Apache-2.0 License](LICENSE)를 따릅니다.
