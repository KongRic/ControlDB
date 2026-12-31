<p align="center">
  <img src="crates/dbm-app/assets/logo.png" width="128" height="128" alt="ControlDB Logo" />
</p>

<h1 align="center">ControlDB</h1>

<p align="center">
  Ein leistungsstarker nativer Datenbank- und Data-Warehouse-Client auf Basis von <strong>100% Pure Rust + GPUI</strong> mit integriertem <strong>AI SQL Agent</strong>
</p>

<p align="center">
  <code>Rust 2024 Edition</code> · <code>GPUI GPU-Beschleunigung</code> · <code>Integrierter AI SQL Agent</code> · <code>Apache-2.0</code> · <code>macOS</code> · <code>Linux</code> · <code>Windows</code>
</p>

<p align="center">
  <a href="README.md">简体中文</a> ·
  <a href="README.en.md">English</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ko.md">한국어</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.fr.md">Français</a> ·
  <strong>Deutsch</strong>
</p>

<p align="center">
  <a href="../../releases/latest"><strong>Download v0.3.0</strong></a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-macos-aarch64.dmg">macOS (Apple Silicon)</a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-macos-x86_64.dmg">macOS (Intel)</a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-linux-amd64.deb">Linux (.deb)</a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-linux-x86_64.tar.gz">Linux (.tar.gz)</a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-windows-x86_64.zip">Windows (.zip)</a>
</p>

---

## Bildschirmansichten

| AI SQL Agent · automatische Abfragen & strukturierte Analyse | KI-Assistent · verbindungsübergreifend & Editor-Kollaboration |
| :---: | :---: |
| <img src="crates/dbm-app/assets/screenshots/05-ai-analysis.png" alt="AI SQL Agent data analysis" width="480" /> | <img src="crates/dbm-app/assets/screenshots/06-ai-capabilities.png" alt="AI assistant capabilities" width="480" /> |
| Abfrage-Arbeitsbereich · von SQL bis Export | Visueller Tabellendesigner · Schema ändern ohne handgeschriebenes DDL |
| <img src="crates/dbm-app/assets/screenshots/02-query.png" alt="Query workspace" width="480" /> | <img src="crates/dbm-app/assets/screenshots/03-table-designer.png" alt="Table designer" width="480" /> |

### Im Vergleich zu Electron-Clients

| Kennzahl | ControlDB (natives GPUI) | Typischer Electron-Client |
| :--- | :--- | :--- |
| Start bis zur Speicherstabilität | **0,85 s** | 2,8 s |
| Physischer Speicher im Leerlauf (1 Tab) | **76,3 MB** (`MALLOC` belegt **28,7 MB**) | 420 MB |
| 9 Tabs × 1.000 Zeilen | **119,6 MB** | — |
| DMG-Größe | **18,9 MB** | 110 MB |
| Scrollen bei 1 Mio. Zeilen | **120 FPS** | 45 FPS |
| CPU im Leerlauf | **0,6 %** | 3,5 % |

> Start, Speicher, DMG-Größe und CPU in der ControlDB-Spalte wurden auf dem macOS-arm64-Release-Build gemessen (Aktivitätsanzeige `phys_footprint`); Scroll-FPS und Electron-Spalte sind Richtwerte. Die `76,3 MB` im Ruhezustand enthalten den `MALLOC`-Heap (`28,7 MB` belegt, `34,2 MB` inkl. Fragmentierung), `IOSurface` (`12,1 MB`) sowie Metal-Grafikpuffer (`10,2 MB`); bei aktivem Rendering kann dreifach gepuffertes `IOSurface` auf ca. `48 MB` steigen.

## Unterstützte Datenbanken &amp; Data Warehouses

| Engine | Kategorie | Protokoll / Treiber | Besondere Unterstützung |
| :--- | :--- | :--- | :--- |
| **MySQL** | Relationale DB | `mysql_async` | Vollständiges DDL/DML, visueller Tabellendesigner, Processlist, visueller SQL-Dump |
| **PostgreSQL** | Relationale DB | `tokio-postgres` | Schema-Isolation, `ALTER ... USING`-Typumwandlung, EXPLAIN |
| **Hologres** | Echtzeit-DWH | PostgreSQL-Protokoll | Partitions-/Spaltenabfragen, Live-Metadaten, Sitzungsverwaltung |
| **Apache Doris** | OLAP-DWH | MySQL-Protokoll | Paginierung großer Tabellen, Metadaten-Cache, Streaming-Export |
| **Redis** | In-Memory Key-Value | `redis` (`tokio-comp`) | Baumgruppierung nach `:`, visuelle Key-/TTL-/Typ-Ansicht und -Bearbeitung |
| **SQLite** | Eingebettete DB | `rusqlite` (bundled) | Lokales Öffnen von `.db` / `.sqlite` ohne externe Abhängigkeiten |
| **Microsoft Access** | Desktop-DB | Nativer / lokaler Treiber | Tabellenansicht und Abfragen für `.mdb` / `.accdb` |

## Oberfläche im Detail

### 1. AI SQL Agent — automatische Abfragen &amp; Datenanalyse

![AI SQL Agent Datenanalyse](crates/dbm-app/assets/screenshots/05-ai-analysis.png)

- **Mehrstufige Read-Only-SQL-Ausführung**: Plant und führt bei Fragen in natürlicher Sprache automatisch `SHOW TABLES`, `DESCRIBE`, `SHOW INDEX` sowie `SELECT`-Joins und Aggregationen aus – inklusive einklappbarem Ausführungsprotokoll und Gesamtlaufzeit.
- **Natives Markdown-Rendering**: SSE-Streaming mit Tabellen, Listen, Überschriften, Inline-Code und Codeblöcken, Textauswahl/Kopieren sowie Ein-Klick-Aktionen gezielt für SQL-Blöcke.
- **Schutz für große Tabellen &amp; Timeouts**: Prüft bei großen Tabellen zuerst Indizes und Zeilenanzahl, bevorzugt Stichproben/schlanke Abfragen und begrenzt jede Abfrage auf 25 s mit Sofort-Stopp-Button.
- **Schnellsprung-Leiste &amp; Fragenverlauf**: Beim Überfahren der rechten Markierungsleiste öffnet sich ein Popup mit allen gestellten Fragen zum direkten Anspringen einzelner Gesprächsabschnitte.

### 2. KI-Assistent — verbindungsübergreifend, Editor-Kollaboration &amp; Schreibfreigabe

![KI-Assistent Funktionsübersicht](crates/dbm-app/assets/screenshots/06-ai-capabilities.png)

- **Verbindungsübergreifend &amp; Schema-Bewusstsein**: Kennt alle verfügbaren Verbindungen und die Tabellen der aktiven Datenbank; über den Kontext-Umschalter im Eingabefeld oder direkt im Prompt lassen sich Abfragen auf andere Verbindungen richten.
- **Zwei-Wege-Zusammenarbeit mit dem SQL-Editor**: Liest den aktuellen Editor-Inhalt oder die Auswahl zur Fehlerdiagnose und Optimierung; generiertes SQL lässt sich anhängen, am Cursor einfügen, ersetzen oder direkt ausführen.
- **Human-in-the-Loop-Freigabe für Schreibvorgänge**: `INSERT`, `UPDATE`, `DELETE` und `DDL` pausieren mit einer Bestätigungskarte und laufen erst nach expliziter Freigabe (auf schreibgeschützten Verbindungen strikt gesperrt).
- **OpenAI-kompatibles Protokoll &amp; sicherer Schlüsselbund**: Funktioniert mit jeder OpenAI-kompatiblen API (eigene Base-URL und Modellname); der API-Key wird sicher im OS-Keychain gespeichert.

### 3. Abfrage-Arbeitsbereich

![Abfrage-Arbeitsbereich](crates/dbm-app/assets/screenshots/02-query.png)

- **Unabhängige Tabs &amp; KI-Seitenleiste**: Jeder Tab besitzt eine eigene Verbindung und aktive Datenbank; über die obere Symbolleiste lassen sich Verbindung und die größenveränderbare KI-Seitenleiste direkt umschalten.
- **Drei Ausführungsarten &amp; Zeilen-Gutter-Run**: Gesamtes Skript (`⌘+↵`), Anweisung unter dem Cursor (inkl. Play-Button am Zeilenrand) oder `EXPLAIN`-Plan.
- **Filtern ohne SQL**: Serverseitiges `WHERE` / `ORDER BY` über dem Editor sowie ein Schnellfilter für die aktuellen Ergebniszeilen.
- **Sortieren, Spaltenstatistik &amp; Export**: Spaltensortierung, Live-Statistiken für markierte Spalten (Anzahl, NULL, Summe, Durchschnitt), Laufzeit und Export als CSV, JSON, SQL oder Excel.
- **Metadaten im Hintergrund**: Direkt nach dem Verbinden kann losgetippt werden, Tabellen- und Spaltenvervollständigung folgt asynchron.

### 4. Tabellendesigner

![Tabellendesigner](crates/dbm-app/assets/screenshots/03-table-designer.png)

- **Spalten direkt in der Tabelle bearbeiten**: Name, Typ, Länge, Dezimalstellen, NOT NULL, Primärschlüssel, Auto-Inkrement und Kommentar; hinzufügen, einfügen, löschen, verschieben und Schlüssel setzen über die Symbolleiste.
- **Vollständige Spalteneigenschaften**: Standardwert-Kürzel (`NULL`, `0`, `''`, `CURRENT_TIMESTAMP`), UNSIGNED, ZEROFILL, Zeitstempel-Autoupdate, Zeichensatz und Kollation.
- **Fünf Tabs**: Felder, Indizes, Fremdschlüssel, Optionen und SQL-Vorschau; Speichern mit `⌘S`. Für neue Tabellen wie für inkrementelles `ALTER TABLE`.

## Kernfunktionen

- **Integrierte AI SQL Agent Seitenleiste**:
  - **Automatische Analyse**: Mehrstufige Read-Only-Abfragen mit einklappbarem Trace, nativem Streaming-Markdown (Tabellen, Listen, Code), Schutz vor Full-Table-Scans und 25-s-Timeout.
  - **Schreibfreigabe &amp; verbindungsübergreifend**: Bestätigungskarte vor `INSERT`/`UPDATE`/`DELETE`/`DDL` (blockiert bei Schreibschutz), Abfragen über mehrere Verbindungen hinweg und automatische Kenntnis des aktiven Schemas.
  - **Editor-Kollaboration &amp; Gesprächsverlauf**: Liest Editor/Auswahl, fügt SQL ein, ersetzt oder führt es aus; persistenter Multi-Session-Verlauf, Stopp-Button, rechte Schnellsprung-Leiste und Unterstützung jeder OpenAI-kompatiblen API (API-Key im OS-Keychain).
- **Unabhängiger Verbindungskontext pro Tab**: Jeder Abfrage-Tab verwaltet seine eigene Verbindung und Datenbank mit schnellem Wechsel in der Symbolleiste – ideal für paralleles Arbeiten in verschiedenen Umgebungen.
- **Persistenter Sitzungszustand**: Geöffnete Tabs, SQL-Entwürfe, zugeordnete Verbindungen/Datenbanken, angepinnte Datenbanken und das Layout werden automatisch gespeichert und beim Neustart wiederhergestellt.
- **Sicherheit &amp; Ausfallsicherheit für den Produktivbetrieb**:
  - Unterstützung für **SSH-Tunnel**, **TLS/SSL-Verschlüsselung** und **OS-Anmeldedatenspeicher** (macOS Keychain, Linux `secret-tool`, mit lokalem Fallback unter Windows).
  - **DEV / STAGING / PROD-Umgebungs-Tags**, **Schreibschutzmodus** sowie Sicherheitsabfragen vor kritischem SQL (`DROP`, `TRUNCATE`, `UPDATE`/`DELETE` ohne `WHERE`).
  - **Automatische Wiederverbindung &amp; serverseitiger Abfrageabbruch**: Unterbrochene Verbindungen werden automatisch erneuert; laufende Abfragen lassen sich jederzeit abbrechen.
- **Professioneller SQL-Editor &amp; Ergebnistabelle**:
  - `tree-sitter-sql`-Syntaxhervorhebung, kontextbezogene Autovervollständigung (DBs, Tabellen, Spalten, Redis-Befehle), SQL-Formatierung, Mehr-Statement-Aufteilung, Ausführung der aktuellen Anweisung und `EXPLAIN`.
  - Virtuell scrollende Tabelle mit Spaltensortierung (behält Scrollposition und Spaltenbreiten), clientseitigem Schnellfilter und serverseitigem `WHERE`/`ORDER BY`, Inline-Bearbeitung mit Batch-Commit sowie Großtext-/JSON-Viewer.
- **Visueller SQL-Dump, Streaming-Export &amp; Import**:
  - **SQL-Dump-Dialog**: Struktur + Daten, nur Struktur oder nur Daten; eine zusammengeführte `.sql`-Datei oder separate Dateien pro Tabelle; optionales `DROP TABLE IF EXISTS`, Tabellenfilter und Mehrfachauswahl.
  - Streaming-Export als CSV (UTF-8 BOM), JSON, SQL `INSERT` und Excel (`.xlsx`) sowie CSV/JSON-Import.
- **All-in-One-Datenbank-Toolbox**:
  - **Visueller Tabellendesigner**: Neue Tabellen und inkrementelle `ALTER TABLE`-DDL-Generierung (Spaltenreihenfolge, Zeichensatz/Kollation, Primärschlüssel &amp; `AUTO_INCREMENT`-Synchronisierung, Indizes, Fremdschlüssel, Tabellenoptionen).
  - **Erweiterte Werkzeuge**: Globale Schnellsuche (`Cmd+K`), Sitzungsmonitor &amp; Kill (Processlist), Schema-Vergleich (Schema Diff), Datenbank-übergreifender Datentransfer (Data Transfer), ER-Diagramme, SQL-Verlauf, Snippets und Lesezeichen.
- **Mehrsprachigkeit &amp; individuelles Design**:
  - **9 integrierte Sprachen + eigene Sprachpakete**: Chinesisch (vereinfacht), Englisch, Japanisch, Koreanisch, Russisch, Deutsch, Französisch, Spanisch und Uigurisch sowie Import eigener `.json`-Sprachpakete und Vorlagen-Export.
  - **Akzent-Themes &amp; eigenes Hintergrundbild**: Hell-/Dunkelmodus, 8 abgestimmte Akzentfarben (Standard, Blau, Indigo, Violett, Smaragd, Petrol, Rose, Bernstein) sowie eigene lokale Hintergrundbilder mit einstellbarer Deckkraft, Helligkeit und transluzenten Flächen.
  - **Plattformübergreifend nativ**: Native macOS-Menüleiste, integrierte Menüleiste unter Linux &amp; Windows sowie native System-Dateidialoge auf allen drei Plattformen.

## Tastenkürzel

Unterstützt sowohl `Cmd` unter macOS als auch `Ctrl` unter Windows/Linux:

| Tastenkürzel | Aktion |
| :--- | :--- |
| `Cmd/Ctrl + Enter` | SQL ausführen (oder Auswahl) |
| `Cmd/Ctrl + Shift + Enter` | Anweisung am Cursor ausführen |
| `Alt + Cmd + E` | Ausführungsplan (`EXPLAIN`) anzeigen |
| `Cmd/Ctrl + Z` | Rückgängig (inkl. programmatischer SQL-Änderungen &amp; Auswahl) |
| `Cmd/Ctrl + Shift + Z` / `Cmd/Ctrl + Y` | Wiederholen |
| `Cmd/Ctrl + D` | Aktuelle Zeile oder Auswahl duplizieren |
| `Cmd/Ctrl + Shift + K` | Aktuelle Zeile / ausgewählte Zeilen löschen |
| `Cmd/Ctrl + L` | Aktuelle Zeile auswählen |
| `Alt + ↑ / ↓` | Aktuelle Zeile(n) nach oben / unten verschieben |
| `Cmd/Ctrl + /` | `-- `-Kommentar für aktuelle Zeile(n) umschalten |
| `Cmd/Ctrl + Shift + U` / `Cmd/Ctrl + Alt + U` | Auswahl (oder gesamten Text) groß / klein schreiben |
| `Cmd/Ctrl + Shift + F` | SQL formatieren |
| `Cmd/Ctrl + F` | Suchen &amp; Ersetzen |
| `Cmd/Ctrl + S` | Tabellendesigner speichern / Änderungen anwenden / SQL exportieren |
| `Cmd/Ctrl + K` | Globale Schnellsuche |
| `Cmd/Ctrl + T` / `Cmd/Ctrl + W` | Neuer Tab / Aktiven Tab schließen |
| `Cmd/Ctrl + 1–9` | Tab wechseln |
| `Cmd/Ctrl + Shift + D` | Aktuellen Tab als Lesezeichen speichern |
| `Cmd/Ctrl + B` / `Cmd/Ctrl + R` / `Cmd/Ctrl + ,` | Seitenleiste umschalten / Verbindung aktualisieren / Einstellungen |
| `Cmd/Ctrl + C` / `Shift + C` / `A` | Ergebnisraster: Kopieren / Mit Kopfzeile kopieren / Alles auswählen |

## Leistung

**Kaltstart, Speicheraufschlüsselung (Aktivitätsanzeige / `vmmap`), DMG-Größe und CPU im Leerlauf** wurden auf dem macOS-arm64-Release-Build gemessen (Apple Silicon, macOS 15.6, 1280×800 Retina-Fenster). Die übrigen Zeilen sind Richtwerte und hängen von Hardware, Netzwerk und Datenmenge ab; PRs mit eigenen Messungen sind willkommen.

| Kennzahl | ControlDB | Hinweis |
| :--- | :--- | :--- |
| Kaltstart bis zur Speicherstabilität | **0,85 s** | Gemessen 0,82–0,86 s, bis stabiler Footprint |
| Physischer Speicher im Leerlauf (Ruhezustand) | **76,3 MB** | `vmmap` `Physical footprint` 76,3 MB (Peak 102,0 MB), 1 Tab nach 10 Min. |
| Rust-Heap (`vmmap`) | **28,7 MB** | `MALLOC` belegt 28,7 MB (`DIRTY+SWAP` 34,2 MB, 16 % Frag.; 18,1 MB direkt nach Start) |
| 9 leere Abfrage-Tabs | **102,4 MB** | Ein gemeinsam genutzter `tree-sitter-sql`-Editor, 7 Threads |
| 9 Tabs × 1.000 Zeilen | **119,6 MB** | 1.000 Zeilen × 15 Spalten je Tab (+17,2 MB für 9.000 Zeilen ≈ 1,9 MB/1k Zeilen), 10 Threads |
| DMG-Größe | **18,9 MB** | 19.813.716 B; Binary 54,5 MiB |
| CPU im Leerlauf | **0,6 %** | Mittel über 14 s; Start-CPU-Zeit 0,20 s |
| Metadaten für 111 Tabellen | **0,9 s** | Spaltenvervollständigung im Hintergrund |
| Antwortzeit der SQL-Vervollständigung | **P99 < 8 ms** | Kontextbezogen für DB/Tabellen/Spalten/Redis |
| Einfache Abfrage | **1–3 ms** | Lokales MySQL, bis 10.000 Zeilen |
| Erstes Bild bei 1 Mio. Zeilen | **< 120 ms** | Virtuelles Scrollen, nur sichtbarer Bereich |
| Bildrate beim Scrollen | **120 FPS** | ProMotion; konstant 60 FPS bei 60 Hz |
| CSV-Streaming-Export | **180 MB/s** | 1 Mio. Zeilen in ~5,6 s, konstanter Speicher |
| JSON- / SQL-INSERT-Export | **120 / 95 MB/s** | Direkt auf die Platte |
| Excel-Export (.xlsx) | **60 MB/s** | Keine vollständige Zwischenspeicherung |
| CSV- / JSON-Import | **150 MB/s** | Streaming-Parsing + Batch-Commits |
| Inkrementelle DDL-Erzeugung | **< 2 ms** | Live-Vorschau im Designer |
| ER-Ableitung (100 Tabellen) | **< 150 ms** | Fremdschlüssel + Namenskonventionen |

**Speicheraufschlüsselung (`vmmap -summary`, Ruhezustand nach 10 Min.: `Physical footprint` = 76,3 MB, Peak 102,0 MB; `DIRTY` 9,4 MB + `SWAPPED` 66,9 MB):**

- **`MALLOC_*` (34,2 MB / 28,7 MB belegt, 44,8 %)**: gesamter Rust-Speicher von ControlDB (GPUI, begrenzter Tokio-Runtime, Treiber-Pool, `tree-sitter-sql`-Editor, Metadaten und Tab-Status; 16 % Fragmentierung).
- **`IOSurface` (12,1 MB, 15,9 %)**: Fenster-Canvas im Ruhezustand (11 kleine/freigegebene Surfaces; beim aktiven Rendering erreichen 4 dreifach gepufferte Retina-`CAMetalLayer` ca. 48,1 MB).
- **`IOAccelerator (graphics)` (10,2 MB, 13,4 %)** und **`CG image` (8,4 MB, 11,0 %)**: Metal-Texturatlanten/Vertex-Puffer und Bild-Cache.
- **`CoreUI` / `CoreAnimation` / System-dylibs usw. (~11,4 MB, 14,9 %)**.

Ohne Zwischenschicht: asynchrone Rust-Treiber sprechen direkt mit der Datenbank, GPUI rendert die Oberfläche per GPU, alle Abfrage-Tabs teilen sich einen einzigen `tree-sitter-sql`-Editor, Ergebnisse werden per `Arc` ohne Kopien mit virtuellem Scrollen geteilt und Im-/Exporte laufen komplett im Streaming — ganz ohne WebView, GC oder zusätzliches IPC.

## Projektstruktur

```text
dbm/
├── Cargo.toml                         # Cargo-Workspace-Stammkonfiguration
├── scripts/
│   ├── package_macos.sh               # macOS .app / .dmg Paketierungsskript
│   ├── package_linux.sh               # Linux .tar.gz / .deb Paketierungsskript
│   └── package_windows.ps1            # Windows portables .zip Paketierungsskript
└── crates/
    ├── dbm-core/                      # Domänenmodelle, DatabaseDriver-Trait, Streaming-Export, DDL-Diff, Persistenz
    ├── dbm-app/                       # GPUI-Desktop-Hauptanwendung
    │   ├── assets/
    │   │   ├── locales/               # 9 integrierte JSON-Sprachpakete
    │   │   ├── screenshots/           # Screenshots für die README
    │   │   └── ...                    # App-Logo, AppIcon.icns und Engine-Icons
    │   └── src/
    │       ├── main.rs                # Einstiegspunkt & Fensterinitialisierung
    │       ├── i18n/                  # JSON-Lokalisierungs-Engine & Custom-Pack-Loader
    │       ├── runtime/               # Tokio-Async-Runtime-Brücke
    │       ├── services/              # AI-Agent-Client, Auto-Reconnect-Pool, SSH-Tunnel, SQL-Vervollständigung, native Dateidialoge
    │       ├── state/                 # Workspace- und Abfrage-Ausführungszustand
    │       └── ui/                    # Modulare UI-Komponenten (Workspace, KI-Seitenleiste, Themes/Hintergrund, Dump-Modal, Designer usw.)
    └── drivers/                       # Unabhängige Datenbanktreiber-Crates
        ├── dbm-mysql/                 # MySQL / Apache Doris
        ├── dbm-postgres/              # PostgreSQL / Hologres
        ├── dbm-redis/                 # Redis
        ├── dbm-sqlite/                # SQLite
        └── dbm-access/                # Microsoft Access
```

## Download

Lade die vorkompilierten **v0.3.0**-Pakete direkt über die Links unten herunter oder öffne [**Alle Releases**](../../releases) für ältere Versionen und `SHA256SUMS.txt`:

| Plattform | Direkt-Download | Hinweise |
| :--- | :--- | :--- |
| **macOS (Apple Silicon)** | [`ControlDB-0.3.0-macos-aarch64.dmg`](../../releases/download/v0.3.0/ControlDB-0.3.0-macos-aarch64.dmg) | Apple-M-Chips; falls Gatekeeper blockiert, führe `xattr -cr /Applications/ControlDB.app` aus |
| **macOS (Intel)** | [`ControlDB-0.3.0-macos-x86_64.dmg`](../../releases/download/v0.3.0/ControlDB-0.3.0-macos-x86_64.dmg) | Intel-Macs |
| **Linux (Debian / Ubuntu)** | [`ControlDB-0.3.0-linux-amd64.deb`](../../releases/download/v0.3.0/ControlDB-0.3.0-linux-amd64.deb) | x86_64, Installation per `sudo dpkg -i` |
| **Linux (Portabel)** | [`ControlDB-0.3.0-linux-x86_64.tar.gz`](../../releases/download/v0.3.0/ControlDB-0.3.0-linux-x86_64.tar.gz) | x86_64, entpacken und `./install.sh` oder `ControlDB` direkt starten |
| **Windows (x86_64)** | [`ControlDB-0.3.0-windows-x86_64.zip`](../../releases/download/v0.3.0/ControlDB-0.3.0-windows-x86_64.zip) | Portables Paket — entpacken und `ControlDB.exe` starten |

## Schnellstart

### Voraussetzungen

- **Rust**: Aktuelle stabile Rust-Version mit Unterstützung für Rust 2024 Edition (`rustup update stable`)
- **macOS**: Installierte Xcode Command Line Tools (`xcode-select --install`)
- **Linux**: Desktop-Umgebung (Wayland oder X11 + Vulkan-Treiber) sowie Build-Bibliotheken (`pkg-config`, `libxkbcommon-dev`, `libfontconfig1-dev` usw.); `zenity` oder `kdialog` für Dateidialoge und optional `libsecret-tools` (`secret-tool`) für den Schlüsselbund
- **Windows**: Visual Studio Build Tools (MSVC C++-Toolchain) und Windows SDK

### Lokal bauen &amp; starten (macOS / Linux / Windows)

```bash
# Im Entwicklungsmodus kompilieren und starten
cargo run -p dbm-app

# Optimiertes Release-Binary bauen
cargo build --release -p dbm-app

# Unit-Tests ausführen
cargo test --workspace
```

### Paketierung (macOS / Linux / Windows)

Alle Release-Pakete werden im Verzeichnis `dist/` abgelegt:

#### macOS (`.app` &amp; `.dmg`)

```bash
# Standardmäßiger Ad-hoc-signierter Build
bash scripts/package_macos.sh

# Signierung mit Apple Developer ID (optional)
CODESIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" bash scripts/package_macos.sh
```

> **Hinweis**: Wenn bei der Weitergabe einer nicht notarisierten (Ad-hoc-signierten) `.dmg` beim ersten Start macOS Gatekeeper blockiert, führe im Terminal aus:
> ```bash
> xattr -cr /Applications/ControlDB.app
> ```

#### Linux (`.tar.gz` &amp; `.deb`)

```bash
# Erstellt ein portables .tar.gz (inkl. .desktop & install.sh) sowie optional ein .deb, falls dpkg-deb vorhanden ist
bash scripts/package_linux.sh
```

#### Windows (Portables `.zip`)

```powershell
# Release bauen und als portables .zip in PowerShell paketieren
powershell -ExecutionPolicy Bypass -File scripts/package_windows.ps1
```

## Lizenz

Lizenziert unter der [Apache-2.0 License](LICENSE).
