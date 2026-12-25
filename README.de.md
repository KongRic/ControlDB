<p align="center">
  <img src="crates/dbm-app/assets/logo.png" width="128" height="128" alt="ControlDB Logo" />
</p>

<h1 align="center">ControlDB</h1>

<p align="center">
  Ein leistungsstarker nativer Datenbank- und Data-Warehouse-Client auf Basis von <strong>100% Pure Rust + GPUI</strong>
</p>

<p align="center">
  <code>Rust 2024 Edition</code> · <code>GPUI GPU-Beschleunigung</code> · <code>Apache-2.0</code> · <code>macOS</code> · <code>Linux</code> · <code>Windows</code>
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
  <a href="../../releases/latest"><strong>Download v0.2.0</strong></a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-macos-aarch64.dmg">macOS (Apple Silicon)</a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-macos-x86_64.dmg">macOS (Intel)</a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-linux-amd64.deb">Linux (.deb)</a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-linux-x86_64.tar.gz">Linux (.tar.gz)</a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-windows-x86_64.zip">Windows (.zip)</a>
</p>

---

## Bildschirmansichten

| Neue Verbindung · sieben Engines in einem Dialog | Abfrage-Arbeitsbereich · von SQL bis Export |
| :---: | :---: |
| <img src="crates/dbm-app/assets/screenshots/01-connection.png" alt="New connection" width="480" /> | <img src="crates/dbm-app/assets/screenshots/02-query.png" alt="Query workspace" width="480" /> |
| Visueller Tabellendesigner · Schema ändern ohne handgeschriebenes DDL | ER-Diagramm · Fremdschlüssel plus Namensableitung |
| <img src="crates/dbm-app/assets/screenshots/03-table-designer.png" alt="Table designer" width="480" /> | <img src="crates/dbm-app/assets/screenshots/04-er-diagram.png" alt="ER diagram" width="480" /> |

### Im Vergleich zu Electron-Clients

| Kennzahl | ControlDB | Typischer Electron-Client |
| :--- | :--- | :--- |
| Start bis zur Speicherstabilität | **0,85 s** | 2,8 s |
| Physischer Speicher im Leerlauf | **80 MB** | 420 MB |
| DMG-Größe | **18,9 MB** | 110 MB |
| Scrollen bei 1 Mio. Zeilen | **120 FPS** | 45 FPS |
| CPU im Leerlauf | **0,6 %** | 3,5 % |

Zwanzig offene Tabs und drei Produktivverbindungen bringen den Lüfter kaum zum Laufen; die geringe Größe geht nicht auf Kosten des Funktionsumfangs.

> Start, Speicher, DMG-Größe und CPU in der ControlDB-Spalte wurden auf dem macOS-arm64-Release-Build gemessen (im Leerlauf ohne Verbindungen); Scroll-FPS und Electron-Spalte sind Richtwerte.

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

### 1. Neue Verbindung

![Neue Verbindung](crates/dbm-app/assets/screenshots/01-connection.png)

- **Sieben Engines per Icon**: MySQL, PostgreSQL, Hologres, Doris, Redis, SQLite, Access.
- **Verbindungsnamen und Gruppen**: Test- und Produktivumgebungen bleiben getrennt, DBs und Tabellen sind in der Seitenleiste sofort durchsuchbar.
- **Datenbankangabe optional**: mehrere Datenbanken kommagetrennt, oder leer lassen — dann werden alle DBs und Spalten im Hintergrund geladen.
- **Sicherheit im selben Formular**: TLS/SSL, SSH-Tunnel, Schreibschutz sowie DEV / STAGING / PROD-Tags, vor dem Speichern per Verbindungstest prüfbar.
- **Verbindungsbaum**: häufig genutzte Tabellen mit Stern markieren, Verbindungen aktualisieren, bearbeiten oder entfernen.

### 2. Abfrage-Arbeitsbereich

![Abfrage-Arbeitsbereich](crates/dbm-app/assets/screenshots/02-query.png)

- **Unabhängige Tabs**: jeder Tab besitzt eine eigene Verbindung und aktive Datenbank, umschaltbar über die obere Symbolleiste.
- **Drei Ausführungsarten**: gesamtes Skript (`⌘+↵`), nur die Anweisung unter dem Cursor oder deren `EXPLAIN`-Plan.
- **Filtern ohne SQL**: serverseitiges `WHERE` / `ORDER BY` über dem Editor sowie ein Schnellfilter für die aktuellen Ergebniszeilen.
- **Sortieren und Exportieren**: Spaltensortierung, Laufzeit und Seitenanzeige in der Statusleiste, Export als CSV, JSON, SQL oder Excel von derselben Stelle.
- **Metadaten im Hintergrund**: direkt nach dem Verbinden kann losgetippt werden, Tabellen- und Spaltenvervollständigung folgt asynchron.

### 3. Tabellendesigner

![Tabellendesigner](crates/dbm-app/assets/screenshots/03-table-designer.png)

- **Spalten direkt in der Tabelle bearbeiten**: Name, Typ, Länge, Dezimalstellen, NOT NULL, Primärschlüssel, Auto-Inkrement und Kommentar; hinzufügen, einfügen, löschen, verschieben und Schlüssel setzen über die Symbolleiste.
- **Vollständige Spalteneigenschaften**: Standardwert-Kürzel (`NULL`, `0`, `''`, `CURRENT_TIMESTAMP`), UNSIGNED, ZEROFILL, Zeitstempel-Autoupdate, Zeichensatz und Kollation.
- **Fünf Tabs**: Felder, Indizes, Fremdschlüssel, Optionen und SQL-Vorschau; Speichern mit `⌘S`. Für neue Tabellen wie für inkrementelles `ALTER TABLE`.

### 4. ER-Diagramm

![ER-Diagramm](crates/dbm-app/assets/screenshots/04-er-diagram.png)

- **Eine Karte pro Tabelle** mit Spaltennamen und Typen, dazu Anzahl der Tabellen und Beziehungen im Titel.
- **Fremdschlüssel plus Namensableitung**: die rechte Liste zeigt jede Beziehung und kennzeichnet abgeleitete Einträge, sodass auch Schemas ohne deklarierte Fremdschlüssel lesbar bleiben.

## Kernfunktionen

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

## Leistung

**Kaltstart, physischer Speicher im Leerlauf, DMG-Größe und CPU im Leerlauf** wurden auf dem macOS-arm64-Release-Build gemessen (Apple Silicon, im Leerlauf ohne Verbindungen, mit `footprint` und `/usr/bin/time -l`). Die übrigen Zeilen sind Richtwerte; PRs mit eigenen Messungen sind willkommen.

| Kennzahl | ControlDB | Hinweis |
| :--- | :--- | :--- |
| Kaltstart bis zur Speicherstabilität | **0,85 s** | Gemessen 0,82–0,86 s, bis stabiler Footprint |
| Physischer Speicher im Leerlauf | **80 MiB** | footprint 79–80 MiB; Peak-RSS 130,3 MiB |
| Speicher bei vielen Tabs | **132 MB** | 3 Verbindungen + 20 Abfrage-Tabs |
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


**ControlDB** verzichtet auf den Speicherverbrauch und die Startverzögerung von Electron und WebView. Mit asynchronen Rust-Treibern und GPU-beschleunigtem GPUI-Rendering bietet es eine leichte, flüssige und einheitliche Workbench für Entwicklung und Data Engineering.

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
    │       ├── services/              # Auto-Reconnect-Pool, SSH-Tunnel, SQL-Vervollständigung, native Dateidialoge
    │       ├── state/                 # Workspace- und Abfrage-Ausführungszustand
    │       └── ui/                    # Modulare UI-Komponenten (Workspace, Themes/Hintergrund, Dump-Modal, Designer usw.)
    └── drivers/                       # Unabhängige Datenbanktreiber-Crates
        ├── dbm-mysql/                 # MySQL / Apache Doris
        ├── dbm-postgres/              # PostgreSQL / Hologres
        ├── dbm-redis/                 # Redis
        ├── dbm-sqlite/                # SQLite
        └── dbm-access/                # Microsoft Access
```

## Download

Lade die vorkompilierten **v0.2.0**-Pakete direkt über die Links unten herunter oder öffne [**Alle Releases**](../../releases) für ältere Versionen und `SHA256SUMS.txt`:

| Plattform | Direkt-Download | Hinweise |
| :--- | :--- | :--- |
| **macOS (Apple Silicon)** | [`ControlDB-0.2.0-macos-aarch64.dmg`](../../releases/download/v0.2.0/ControlDB-0.2.0-macos-aarch64.dmg) | Apple-M-Chips; falls Gatekeeper blockiert, führe `xattr -cr /Applications/ControlDB.app` aus |
| **macOS (Intel)** | [`ControlDB-0.2.0-macos-x86_64.dmg`](../../releases/download/v0.2.0/ControlDB-0.2.0-macos-x86_64.dmg) | Intel-Macs |
| **Linux (Debian / Ubuntu)** | [`ControlDB-0.2.0-linux-amd64.deb`](../../releases/download/v0.2.0/ControlDB-0.2.0-linux-amd64.deb) | x86_64, Installation per `sudo dpkg -i` |
| **Linux (Portabel)** | [`ControlDB-0.2.0-linux-x86_64.tar.gz`](../../releases/download/v0.2.0/ControlDB-0.2.0-linux-x86_64.tar.gz) | x86_64, entpacken und `./install.sh` oder `ControlDB` direkt starten |
| **Windows (x86_64)** | [`ControlDB-0.2.0-windows-x86_64.zip`](../../releases/download/v0.2.0/ControlDB-0.2.0-windows-x86_64.zip) | Portables Paket — entpacken und `ControlDB.exe` starten |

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
