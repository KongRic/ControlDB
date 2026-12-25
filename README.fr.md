<p align="center">
  <img src="crates/dbm-app/assets/logo.png" width="128" height="128" alt="ControlDB Logo" />
</p>

<h1 align="center">ControlDB</h1>

<p align="center">
  Un client natif haute performance pour bases de données et entrepôts de données, conçu en <strong>100% Pure Rust + GPUI</strong>
</p>

<p align="center">
  <code>Rust 2024 Edition</code> · <code>Rendu GPU GPUI</code> · <code>Apache-2.0</code> · <code>macOS</code> · <code>Linux</code> · <code>Windows</code>
</p>

<p align="center">
  <a href="README.md">简体中文</a> ·
  <a href="README.en.md">English</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ko.md">한국어</a> ·
  <a href="README.ru.md">Русский</a> ·
  <strong>Français</strong> ·
  <a href="README.de.md">Deutsch</a>
</p>

<p align="center">
  <a href="../../releases/latest"><strong>Télécharger v0.2.0</strong></a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-macos-aarch64.dmg">macOS (Apple Silicon)</a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-macos-x86_64.dmg">macOS (Intel)</a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-linux-amd64.deb">Linux (.deb)</a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-linux-x86_64.tar.gz">Linux (.tar.gz)</a> ·
  <a href="../../releases/download/v0.2.0/ControlDB-0.2.0-windows-x86_64.zip">Windows (.zip)</a>
</p>

---

## Aperçu de l'interface

| Nouvelle connexion · sept moteurs dans un seul dialogue | Espace de requêtes · de SQL à l'export |
| :---: | :---: |
| <img src="crates/dbm-app/assets/screenshots/01-connection.png" alt="New connection" width="480" /> | <img src="crates/dbm-app/assets/screenshots/02-query.png" alt="Query workspace" width="480" /> |
| Concepteur visuel de tables · modifier le schéma sans écrire de DDL | Diagramme ER · clés étrangères et inférence par nommage |
| <img src="crates/dbm-app/assets/screenshots/03-table-designer.png" alt="Table designer" width="480" /> | <img src="crates/dbm-app/assets/screenshots/04-er-diagram.png" alt="ER diagram" width="480" /> |

### Par rapport aux clients Electron

| Critère | ControlDB | Client Electron typique |
| :--- | :--- | :--- |
| Démarrage jusqu'à stabilisation | **0,85 s** | 2,8 s |
| Mémoire physique au repos | **80 Mo** | 420 Mo |
| Taille du DMG | **18,9 Mo** | 110 Mo |
| Défilement d'1 million de lignes | **120 FPS** | 45 FPS |
| CPU au repos | **0,6 %** | 3,5 % |

Vingt onglets ouverts et trois connexions de production ne font presque pas tourner le ventilateur ; ce gain de légèreté ne retire aucune fonctionnalité.

> Le démarrage, la mémoire, la taille du DMG et le CPU de la colonne ControlDB sont mesurés sur la version macOS arm64 (au repos, sans connexion) ; les FPS de défilement et la colonne Electron sont des références.

## Bases de données et entrepôts pris en charge

| Moteur | Catégorie | Protocole / Pilote | Points forts |
| :--- | :--- | :--- | :--- |
| **MySQL** | Base relationnelle | `mysql_async` | DDL/DML complet, concepteur visuel de tables, Processlist, dump SQL visuel |
| **PostgreSQL** | Base relationnelle | `tokio-postgres` | Isolation par schéma, conversion de types `ALTER ... USING`, EXPLAIN |
| **Hologres** | Entrepôt temps réel | Protocole PostgreSQL | Requêtes partitionnées/colonnaires, métadonnées temps réel, gestion de sessions |
| **Apache Doris** | Entrepôt OLAP | Protocole MySQL | Pagination des grandes tables, cache de métadonnées, export en streaming |
| **Redis** | Clé-valeur en mémoire | `redis` (`tokio-comp`) | Arborescence par préfixes `:`, inspection et édition visuelle des clés, TTL et types |
| **SQLite** | Base embarquée | `rusqlite` (bundled) | Ouverture locale de `.db` / `.sqlite` sans dépendance externe |
| **Microsoft Access** | Base bureautique | Pilote natif / local | Exploration des tables et requêtes `.mdb` / `.accdb` |

## Détails de l'interface

### 1. Nouvelle connexion

![Nouvelle connexion](crates/dbm-app/assets/screenshots/01-connection.png)

- **Sept moteurs en icônes** : MySQL, PostgreSQL, Hologres, Doris, Redis, SQLite, Access.
- **Noms et groupes de connexions** : séparez les environnements de test et de production, et recherchez bases et tables directement dans la barre latérale.
- **Base de données facultative** : plusieurs bases séparées par des virgules, ou laissez vide pour charger toutes les bases et colonnes en arrière-plan.
- **Sécurité dans le même formulaire** : TLS/SSL, tunnel SSH bastion, mode lecture seule et étiquettes DEV / STAGING / PROD, avec un bouton de test avant l'enregistrement.
- **Arborescence** : marquez les tables fréquentes d'une étoile, actualisez, modifiez ou supprimez une connexion sur place.

### 2. Espace de requêtes

![Espace de requêtes](crates/dbm-app/assets/screenshots/02-query.png)

- **Onglets indépendants** : chaque onglet garde sa connexion et sa base active, commutables depuis la barre supérieure.
- **Trois modes d'exécution** : script complet (`⌘+↵`), instruction sous le curseur uniquement, ou plan `EXPLAIN`.
- **Filtrer sans SQL** : contrôles `WHERE` / `ORDER BY` côté serveur au-dessus de l'éditeur, plus un filtre rapide sur les lignes affichées.
- **Tri et export** : tri par en-tête de colonne, durée et pagination dans la barre d'état, export CSV, JSON, SQL ou Excel depuis cette même barre.
- **Métadonnées asynchrones** : vous pouvez écrire immédiatement après la connexion, la complétion des tables et colonnes suit en arrière-plan.

### 3. Concepteur de tables

![Concepteur de tables](crates/dbm-app/assets/screenshots/03-table-designer.png)

- **Édition directe dans la grille** : nom, type, longueur, décimales, NOT NULL, clé primaire, auto-incrément et commentaire ; ajout, insertion, suppression, réorganisation et définition de la clé depuis la barre d'outils.
- **Propriétés complètes** : raccourcis de valeur par défaut (`NULL`, `0`, `''`, `CURRENT_TIMESTAMP`), UNSIGNED, ZEROFILL, mise à jour par horodatage, charset et collation.
- **Cinq onglets** : Colonnes, Index, Clés étrangères, Options et Aperçu SQL ; enregistrement par `⌘S`. Pour les nouvelles tables comme pour les `ALTER TABLE` incrémentaux.

### 4. Diagramme ER

![Diagramme ER](crates/dbm-app/assets/screenshots/04-er-diagram.png)

- **Une carte par table** listant les colonnes et leurs types, avec le nombre de tables et de relations dans le titre.
- **Clés étrangères + inférence par nommage** : le panneau de droite répertorie chaque relation en signalant celles qui sont déduites, ce qui rend lisibles même les schémas sans clés étrangères déclarées.

## Fonctionnalités clés

- **Contexte de connexion indépendant par onglet** : chaque onglet conserve sa propre connexion et base active avec changement rapide dans la barre d'outils, permettant de travailler sur plusieurs environnements en parallèle sans interférence.
- **Persistance de session** : sauvegarde automatique des onglets ouverts, requêtes SQL, connexions/bases associées, bases épinglées et disposition de l'interface pour une reprise instantanée au redémarrage.
- **Sécurité et résilience de niveau production** :
  - Prise en charge des **tunnels SSH**, du chiffrement **TLS/SSL** et du **stockage sécurisé des identifiants** (macOS Keychain, Linux `secret-tool`, avec repli local sous Windows).
  - **Étiquettes d'environnement DEV / STAGING / PROD**, **mode lecture seule** et confirmation pour les requêtes critiques (`DROP`, `TRUNCATE`, `UPDATE`/`DELETE` sans `WHERE`).
  - **Reconnexion automatique et annulation côté serveur** : rétablissement transparent en cas de coupure réseau et interruption des requêtes en cours.
- **Éditeur SQL et grille de résultats avancés** :
  - Coloration syntaxique `tree-sitter-sql`, autocomplétion contextuelle (bases, tables, colonnes, commandes Redis), formatage SQL, découpage multi-instructions, exécution de l'instruction courante et `EXPLAIN`.
  - Grille à défilement virtuel : tri par colonne (en conservant la position et les largeurs), filtre rapide côté client et `WHERE`/`ORDER BY` côté serveur, édition en ligne avec validation par lot, visionneuse texte long/JSON.
- **Dump SQL visuel, export en streaming et import** :
  - **Fenêtre de dump SQL** : structure + données, structure seule ou données seules ; fichier `.sql` unique ou un fichier par table ; option `DROP TABLE IF EXISTS`, filtrage et sélection par lot des tables.
  - Export en streaming vers CSV (UTF-8 BOM), JSON, SQL `INSERT` et Excel (`.xlsx`), ainsi qu'import CSV/JSON.
- **Boîte à outils complète** :
  - **Concepteur visuel de tables** : création de tables et génération de DDL `ALTER TABLE` incrémental (réorganisation de colonnes, encodage/collation, synchronisation clé primaire & `AUTO_INCREMENT`, index, clés étrangères, options).
  - **Outils avancés** : recherche rapide globale (`Cmd+K`), surveillance et arrêt des sessions (Processlist), comparaison de schémas (Schema Diff), transfert de données inter-bases (Data Transfer), diagrammes ER, historique/extraits/favoris SQL.
- **Multilingue et personnalisation visuelle** :
  - **9 langues intégrées + packs personnalisés** : chinois simplifié, anglais, japonais, coréen, russe, allemand, français, espagnol et ouïghour, avec import de packs `.json` personnalisés et export de modèle.
  - **Thèmes d'accentuation et fond d'écran personnalisé** : modes clair/sombre, 8 thèmes de couleurs (Défaut, Bleu, Indigo, Violet, Émeraude, Sarcelle, Rose, Ambre) et image d'arrière-plan locale avec réglage d'opacité, de luminosité et panneaux translucides.
  - **Intégration native multiplateforme** : barre de menus native sous macOS, barre de menus intégrée sous Linux et Windows, et boîtes de dialogue système sur les trois plateformes.

## Performances

**Démarrage à froid, mémoire physique au repos, taille du DMG et CPU au repos** sont mesurés sur la version macOS arm64 (Apple Silicon, au repos sans connexion, via `footprint` et `/usr/bin/time -l`). Les autres lignes sont des valeurs de référence ; les PR avec vos propres mesures sont bienvenues.

| Critère | ControlDB | Note |
| :--- | :--- | :--- |
| Démarrage jusqu'à stabilisation | **0,85 s** | Mesuré 0,82–0,86 s, jusqu'au footprint stable |
| Mémoire physique au repos | **80 Mio** | footprint 79–80 Mio ; pic RSS 130,3 Mio |
| Mémoire avec plusieurs onglets | **132 Mo** | 3 connexions + 20 onglets de requêtes |
| Taille du DMG | **18,9 Mo** | 19 813 716 o ; exécutable 54,5 Mio |
| CPU au repos | **0,6 %** | Moyenne sur 14 s ; temps CPU au démarrage 0,20 s |
| Métadonnées de 111 tables | **0,9 s** | Complétion des colonnes en arrière-plan |
| Latence de l'autocomplétion SQL | **P99 < 8 ms** | Bases, tables, colonnes, commandes Redis |
| Requête simple aller-retour | **1–3 ms** | MySQL local, moins de 10 000 lignes |
| Premier affichage d'1 million de lignes | **< 120 ms** | Défilement virtuel, zone visible uniquement |
| Fluidité de la grille | **120 FPS** | ProMotion ; 60 FPS constants à 60 Hz |
| Export CSV en streaming | **180 Mo/s** | 1 million de lignes en ~5,6 s, mémoire constante |
| Export JSON / SQL INSERT | **120 / 95 Mo/s** | Écriture en streaming |
| Export Excel (.xlsx) | **60 Mo/s** | Sans mise en mémoire de toute la table |
| Import CSV / JSON | **150 Mo/s** | Analyse en streaming + commits par lot |
| Génération de DDL incrémental | **< 2 ms** | Aperçu en direct dans le concepteur |
| Inférence ER (100 tables) | **< 150 ms** | Clés étrangères + conventions de nommage |


**ControlDB** s'affranchit de l'empreinte mémoire et de la lenteur de démarrage d'Electron / WebView. Propulsé par des pilotes Rust asynchrones et un rendu GPU via GPUI, il offre un poste de travail unifié, léger et fluide pour le développement et l'ingénierie des données.

## Structure du projet

```text
dbm/
├── Cargo.toml                         # Configuration racine du Cargo Workspace
├── scripts/
│   ├── package_macos.sh               # Script de packaging macOS .app / .dmg
│   ├── package_linux.sh               # Script de packaging Linux .tar.gz / .deb
│   └── package_windows.ps1            # Script de packaging Windows portable .zip
└── crates/
    ├── dbm-core/                      # Modèles métier, trait DatabaseDriver, export streaming, DDL Diff, stockage
    ├── dbm-app/                       # Application desktop GPUI principale
    │   ├── assets/
    │   │   ├── locales/               # 9 packs de traduction JSON intégrés
    │   │   ├── screenshots/           # Captures d'écran pour le README
    │   │   └── ...                    # Logo, AppIcon.icns et icônes de moteurs
    │   └── src/
    │       ├── main.rs                # Point d'entrée et initialisation de la fenêtre
    │       ├── i18n/                  # Moteur i18n JSON et chargement de packs personnalisés
    │       ├── runtime/               # Pont vers le runtime asynchrone Tokio
    │       ├── services/              # Pool auto-reconnect, tunnel SSH, complétion SQL, dialogues natifs
    │       ├── state/                 # État de l'espace de travail et des requêtes
    │       └── ui/                    # Modules UI (espace de travail, thèmes/fond d'écran, dump SQL, concepteur, etc.)
    └── drivers/                       # Crates indépendants de pilotes de bases de données
        ├── dbm-mysql/                 # MySQL / Apache Doris
        ├── dbm-postgres/              # PostgreSQL / Hologres
        ├── dbm-redis/                 # Redis
        ├── dbm-sqlite/                # SQLite
        └── dbm-access/                # Microsoft Access
```

## Téléchargement

Téléchargez directement les paquets précompilés **v0.2.0** ci-dessous, ou consultez [**Toutes les versions**](../../releases) pour l'historique et `SHA256SUMS.txt` :

| Plateforme | Lien direct | Remarques |
| :--- | :--- | :--- |
| **macOS (Apple Silicon)** | [`ControlDB-0.2.0-macos-aarch64.dmg`](../../releases/download/v0.2.0/ControlDB-0.2.0-macos-aarch64.dmg) | Puces Apple M ; si Gatekeeper bloque l'ouverture, exécutez `xattr -cr /Applications/ControlDB.app` |
| **macOS (Intel)** | [`ControlDB-0.2.0-macos-x86_64.dmg`](../../releases/download/v0.2.0/ControlDB-0.2.0-macos-x86_64.dmg) | Mac Intel |
| **Linux (Debian / Ubuntu)** | [`ControlDB-0.2.0-linux-amd64.deb`](../../releases/download/v0.2.0/ControlDB-0.2.0-linux-amd64.deb) | x86_64, installation via `sudo dpkg -i` |
| **Linux (Portable)** | [`ControlDB-0.2.0-linux-x86_64.tar.gz`](../../releases/download/v0.2.0/ControlDB-0.2.0-linux-x86_64.tar.gz) | x86_64, extrayez puis lancez `./install.sh` ou `ControlDB` |
| **Windows (x86_64)** | [`ControlDB-0.2.0-windows-x86_64.zip`](../../releases/download/v0.2.0/ControlDB-0.2.0-windows-x86_64.zip) | Version portable — extrayez et lancez `ControlDB.exe` |

## Démarrage rapide

### Prérequis

- **Rust** : dernière version stable prenant en charge Rust 2024 Edition (`rustup update stable`)
- **macOS** : Xcode Command Line Tools (`xcode-select --install`)
- **Linux** : environnement de bureau (Wayland ou X11 + pilote Vulkan) et dépendances de compilation (`pkg-config`, `libxkbcommon-dev`, `libfontconfig1-dev`, etc.) ; `zenity` ou `kdialog` pour les boîtes de dialogue et `libsecret-tools` (`secret-tool`, optionnel) pour le trousseau
- **Windows** : Visual Studio Build Tools (chaîne MSVC C++) et Windows SDK

### Compilation et exécution locale (macOS / Linux / Windows)

```bash
# Compiler et lancer ControlDB en mode développement
cargo run -p dbm-app

# Compiler le binaire release
cargo build --release -p dbm-app

# Lancer les tests unitaires
cargo test --workspace
```

### Empaquetage (macOS / Linux / Windows)

Les archives de toutes les plateformes sont générées dans `dist/` :

#### macOS (`.app` et `.dmg`)

```bash
# Build par défaut avec signature ad-hoc
bash scripts/package_macos.sh

# Signature avec Apple Developer ID (optionnel)
CODESIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" bash scripts/package_macos.sh
```

> **Astuce** : lors de la distribution d'un `.dmg` non notarié (signature ad-hoc), si macOS Gatekeeper bloque le premier lancement, exécutez :
> ```bash
> xattr -cr /Applications/ControlDB.app
> ```

#### Linux (`.tar.gz` et `.deb`)

```bash
# Crée une archive portable .tar.gz (avec .desktop et install.sh) ainsi qu'un .deb si dpkg-deb est installé
bash scripts/package_linux.sh
```

#### Windows (`.zip` portable)

```powershell
# Compiler et empaqueter une archive .zip portable sous PowerShell
powershell -ExecutionPolicy Bypass -File scripts/package_windows.ps1
```

## Licence

Distribué sous licence [Apache-2.0 License](LICENSE).
