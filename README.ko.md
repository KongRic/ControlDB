<p align="center">
  <img src="crates/dbm-app/assets/logo.png" width="128" height="128" alt="ControlDB Logo" />
</p>

<h1 align="center">ControlDB</h1>

<p align="center">
  <strong>100% Pure Rust + GPUI</strong> 기반으로 구축된 고성능 네이티브 크로스플랫폼 데이터베이스 및 데이터 웨어하우스 관리 도구
</p>

<p align="center">
  <code>Rust 2024 Edition</code> · <code>GPUI GPU 가속 렌더링</code> · <code>Apache-2.0</code> · <code>macOS</code> · <code>Linux</code> · <code>Windows</code>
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
  <a href="../../releases/latest"><strong>다운로드 v0.2.0</strong></a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-macos-aarch64.dmg">macOS (Apple Silicon)</a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-macos-x86_64.dmg">macOS (Intel)</a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-linux-amd64.deb">Linux (.deb)</a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-linux-x86_64.tar.gz">Linux (.tar.gz)</a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-windows-x86_64.zip">Windows (.zip)</a>
</p>

---

## 화면 미리보기

| 새 연결 · 7개 엔진을 한 곳에서 | 쿼리 작업 공간 · SQL부터 내보내기까지 |
| :---: | :---: |
| <img src="crates/dbm-app/assets/screenshots/01-connection.png" alt="New connection" width="480" /> | <img src="crates/dbm-app/assets/screenshots/02-query.png" alt="Query workspace" width="480" /> |
| 비주얼 테이블 디자이너 · DDL 없이 스키마 변경 | ER 다이어그램 · 외래 키와 이름 기반 추론 |
| <img src="crates/dbm-app/assets/screenshots/03-table-designer.png" alt="Table designer" width="480" /> | <img src="crates/dbm-app/assets/screenshots/04-er-diagram.png" alt="ER diagram" width="480" /> |

### Electron 기반 클라이언트와의 차이

| 항목 | ControlDB | 일반적인 Electron 클라이언트 |
| :--- | :--- | :--- |
| 실행 후 메모리 안정화까지 | **0.85초** | 2.8초 |
| 유휴 물리 메모리 | **80 MB** | 420 MB |
| DMG 크기 | **18.9 MB** | 110 MB |
| 100만 행 스크롤 | **120 FPS** | 45 FPS |
| 유휴 CPU | **0.6%** | 3.5% |

쿼리 탭 20개와 운영 연결 3개를 동시에 열어도 팬은 거의 돌지 않습니다. 용량이 줄어든 대신 기능이 빠진 것은 아닙니다.

> ControlDB 열의 실행·메모리·DMG 크기·CPU는 macOS arm64 릴리스 빌드 실측값(연결 없음·유휴 상태)이며, 스크롤 FPS와 Electron 열은 참고값입니다.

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

### 1. 새 연결

![새 연결](crates/dbm-app/assets/screenshots/01-connection.png)

- **7개 엔진 아이콘**: MySQL, PostgreSQL, Hologres, Doris, Redis, SQLite, Access.
- **연결 이름과 그룹**: 테스트/운영 환경을 분리해 관리하고, 사이드바에서 DB와 테이블을 바로 검색합니다.
- **지정 DB는 선택 사항**: 쉼표로 여러 DB를 지정하거나 비워 두면 모든 DB와 컬럼을 백그라운드로 불러옵니다.
- **보안 설정도 같은 폼**: TLS/SSL, SSH 터널, 읽기 전용 모드, DEV / STAGING / PROD 태그를 지원하며 저장 전에 연결 테스트를 할 수 있습니다.
- **연결 트리**: 자주 쓰는 테이블에 별표를 붙이고, 연결 갱신·수정·삭제도 그 자리에서 처리합니다.

### 2. 쿼리 작업 공간

![쿼리 작업 공간](crates/dbm-app/assets/screenshots/02-query.png)

- **탭별 독립 연결**: 각 탭이 자체 연결과 현재 DB를 유지하며 오른쪽 상단 툴바에서 전환합니다.
- **세 가지 실행 방식**: 전체 실행(`⌘+↵`), 커서 위치 문장만 실행, `EXPLAIN` 실행 계획 보기.
- **SQL 없이 필터링**: 편집기 위의 서버 측 `WHERE` / `ORDER BY`와 현재 결과 행용 빠른 필터를 제공합니다.
- **정렬과 내보내기**: 열 머리글 클릭으로 정렬하고, 상태 표시줄에서 소요 시간과 페이지를 확인한 뒤 CSV / JSON / SQL / Excel로 내보냅니다.
- **메타데이터 비동기 동기화**: 연결 직후 바로 SQL을 입력할 수 있고 테이블·컬럼 자동 완성은 백그라운드에서 따라옵니다.

### 3. 테이블 디자이너

![테이블 디자이너](crates/dbm-app/assets/screenshots/03-table-designer.png)

- **표에서 바로 편집**: 이름, 타입, 길이, 소수점, NOT NULL, 기본 키, 자동 증가, 주석. 추가·삽입·삭제·순서 변경·기본 키 설정을 툴바에서 지원합니다.
- **상세 컬럼 속성**: 기본값 바로가기(`NULL` / `0` / `''` / `CURRENT_TIMESTAMP`), UNSIGNED, ZEROFILL, 타임스탬프 자동 갱신, 문자셋, 정렬 규칙.
- **5개 탭**: 필드 / 인덱스 / 외래 키 / 옵션 / SQL 미리보기. `⌘S`로 저장하며 새 테이블과 `ALTER TABLE` 증분 변경 모두 다룹니다.

### 4. ER 다이어그램

![ER 다이어그램](crates/dbm-app/assets/screenshots/04-er-diagram.png)

- **테이블별 카드**: 컬럼명과 타입을 한눈에 보여 주고 제목에 테이블 수와 관계 수를 표시합니다.
- **외래 키 + 이름 기반 추론**: 오른쪽 패널에 관계 목록을 정리하고 추론 항목을 표시하므로 외래 키가 없는 기존 데이터베이스도 관계를 파악할 수 있습니다.

## 핵심 기능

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

## 성능

**콜드 스타트·유휴 물리 메모리·DMG 크기·유휴 CPU** 4항은 macOS arm64 릴리스 빌드 실측값입니다(Apple Silicon, 연결 없는 유휴 상태, `footprint` 및 `/usr/bin/time -l`로 측정). 나머지는 일반적인 환경에서의 참고 수치이며, 직접 측정한 결과의 PR을 환영합니다.

| 항목 | ControlDB | 설명 |
| :--- | :--- | :--- |
| 콜드 스타트 → 메모리 안정화 | **0.85초** | 실측 0.82~0.86초, footprint 안정화까지 |
| 유휴 물리 메모리 | **80 MiB** | footprint 79~80 MiB, 최대 RSS 130.3 MiB |
| 탭 다수 사용 시 메모리 | **132 MB** | 연결 3개 + 쿼리 탭 20개 |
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


**ControlDB**는 Electron / WebView의 메모리 점유와 구동 지연을 없애고, Rust 비동기 드라이버와 GPUI GPU 가속 렌더링을 직접 채택하여 개발과 데이터 엔지니어링을 위한 가볍고 쾌적한 네이티브 통합 워크벤치를 제공합니다.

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
    │       ├── services/              # 자동 재연결 드라이버 풀, SSH 터널, SQL 자동 완성, 네이티브 파일 다이얼로그
    │       ├── state/                 # 워크스페이스 및 쿼리 실행 상태
    │       └── ui/                    # 역할별 UI 모듈(워크스페이스, 테마·배경, 덤프 모달, 디자이너 등)
    └── drivers/                       # 독립 데이터베이스 드라이버 크레이트
        ├── dbm-mysql/                 # MySQL / Apache Doris
        ├── dbm-postgres/              # PostgreSQL / Hologres
        ├── dbm-redis/                 # Redis
        ├── dbm-sqlite/                # SQLite
        └── dbm-access/                # Microsoft Access
```

## 다운로드

아래 링크에서 **v0.2.0** 플랫폼별 패키지를 바로 다운로드할 수 있습니다(이전 버전 및 `SHA256SUMS.txt`는 [**전체 릴리스**](../../releases) 참조):

| 플랫폼 | 직접 다운로드 | 참고 |
| :--- | :--- | :--- |
| **macOS (Apple Silicon)** | [`ControlDB-0.2.0-macos-aarch64.dmg`](../../releases/download/v0.2.0/ControlDB-0.2.0-macos-aarch64.dmg) | Apple M 시리즈 (Gatekeeper 차단 시 `xattr -cr /Applications/ControlDB.app` 실행) |
| **macOS (Intel)** | [`ControlDB-0.2.0-macos-x86_64.dmg`](../../releases/download/v0.2.0/ControlDB-0.2.0-macos-x86_64.dmg) | Intel Mac |
| **Linux (Debian / Ubuntu)** | [`ControlDB-0.2.0-linux-amd64.deb`](../../releases/download/v0.2.0/ControlDB-0.2.0-linux-amd64.deb) | x86_64, `sudo dpkg -i`로 설치 |
| **Linux (포터블)** | [`ControlDB-0.2.0-linux-x86_64.tar.gz`](../../releases/download/v0.2.0/ControlDB-0.2.0-linux-x86_64.tar.gz) | x86_64, 압축 해제 후 `./install.sh` 또는 `ControlDB` 실행 |
| **Windows (x86_64)** | [`ControlDB-0.2.0-windows-x86_64.zip`](../../releases/download/v0.2.0/ControlDB-0.2.0-windows-x86_64.zip) | 포터블 버전 — 압축 해제 후 `ControlDB.exe` 실행 |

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
