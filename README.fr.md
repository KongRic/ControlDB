<p align="center">
  <img src="crates/dbm-app/assets/logo.png" width="128" height="128" alt="ControlDB Logo" />
</p>

<h1 align="center">ControlDB</h1>

<p align="center">
  Un client natif haute performance pour bases de données et entrepôts de données, conçu en <strong>100% Pure Rust + GPUI</strong> avec <strong>AI SQL Agent</strong> intégré
</p>

<p align="center">
  <code>Rust 2024 Edition</code> · <code>Rendu GPU GPUI</code> · <code>AI SQL Agent intégré</code> · <code>Apache-2.0</code> · <code>macOS</code> · <code>Linux</code> · <code>Windows</code>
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
  <a href="../../releases/latest"><strong>Télécharger v0.3.0</strong></a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-macos-aarch64.dmg">macOS (Apple Silicon)</a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-macos-x86_64.dmg">macOS (Intel)</a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-linux-amd64.deb">Linux (.deb)</a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-linux-x86_64.tar.gz">Linux (.tar.gz)</a> ·
  <a href="../../releases/download/v0.3.0/ControlDB-0.3.0-windows-x86_64.zip">Windows (.zip)</a>
</p>

---

## Aperçu de l'interface

| AI SQL Agent · requêtes automatiques et analyse structurée | Assistant IA · multi-connexions et collaboration avec l'éditeur |
| :---: | :---: |
| <img src="crates/dbm-app/assets/screenshots/05-ai-analysis.png" alt="AI SQL Agent data analysis" width="480" /> | <img src="crates/dbm-app/assets/screenshots/06-ai-capabilities.png" alt="AI assistant capabilities" width="480" /> |
| Espace de requêtes · de SQL à l'export | Concepteur visuel de tables · modifier le schéma sans écrire de DDL |
| <img src="crates/dbm-app/assets/screenshots/02-query.png" alt="Query workspace" width="480" /> | <img src="crates/dbm-app/assets/screenshots/03-table-designer.png" alt="Table designer" width="480" /> |

### Par rapport aux clients Electron

| Critère | ControlDB (GPUI natif) | Client Electron typique |
| :--- | :--- | :--- |
| Démarrage jusqu'à stabilisation | **0,85 s** | 2,8 s |
| Mémoire physique au repos (1 onglet) | **76,3 Mo** (`MALLOC` alloué **28,7 Mo**) | 420 Mo |
| 9 onglets × 1 000 lignes | **119,6 Mo** | — |
| Taille du DMG | **18,9 Mo** | 110 Mo |
| Défilement d'1 million de lignes | **120 FPS** | 45 FPS |
| CPU au repos | **0,6 %** | 3,5 % |

> Le démarrage, la mémoire, la taille du DMG et le CPU de la colonne ControlDB sont mesurés sur la version macOS arm64 (`phys_footprint` du Moniteur d'activité) ; les FPS de défilement et la colonne Electron sont des références. Les `76,3 Mo` au repos incluent le tas `MALLOC` (`28,7 Mo` alloués, `34,2 Mo` avec fragmentation), `IOSurface` (`12,1 Mo`) et les tampons graphiques Metal (`10,2 Mo`) ; lors du rendu actif, le triple tampon `IOSurface` peut atteindre environ `48 Mo`.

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

### 1. AI SQL Agent — requêtes automatiques et analyse de données

![AI SQL Agent analyse de données](crates/dbm-app/assets/screenshots/05-ai-analysis.png)

- **Exécution SQL en lecture seule multi-étapes** : planifie et exécute automatiquement `SHOW TABLES`, `DESCRIBE`, `SHOW INDEX` ainsi que des `SELECT` avec jointures et agrégations à partir du langage naturel, avec trace d'exécution repliable et temps total.
- **Rendu Markdown natif** : affichage en streaming SSE des tableaux, listes, titres, code en ligne et blocs de code, avec sélection/copie de texte et boutons d'action dédiés aux blocs SQL.
- **Protection des grandes tables et timeouts** : vérifie d'abord les index et la volumétrie avant d'échantillonner, avec un timeout de 25 s par requête et un bouton d'arrêt immédiat.
- **Navigation rapide dans la conversation** : la règle latérale à droite affiche au survol l'historique des questions pour sauter instantanément à n'importe quel échange.

### 2. Assistant IA — multi-connexions, éditeur et validation d'écriture

![Capacités de l'assistant IA](crates/dbm-app/assets/screenshots/06-ai-capabilities.png)

- **Multi-connexions et connaissance du schéma actif** : détecte toutes les connexions disponibles et les tables de la base courante ; changez de cible depuis le sélecteur de contexte ou interrogez directement une autre connexion.
- **Collaboration bidirectionnelle avec l'éditeur SQL** : lit le contenu ou la sélection active pour diagnostiquer et optimiser vos requêtes, puis ajoute, insère au curseur, remplace ou exécute directement le SQL généré.
- **Approbation humaine pour les écritures et DDL** : les opérations `INSERT`, `UPDATE`, `DELETE` et `DDL` se mettent en pause avec une carte de confirmation avant exécution (strictement bloquées sur les connexions en lecture seule).
- **Protocole compatible OpenAI et trousseau système** : fonctionne avec toute API compatible OpenAI (Base URL et modèle personnalisés), avec stockage sécurisé de la clé API dans le Keychain du système.

### 3. Espace de requêtes

![Espace de requêtes](crates/dbm-app/assets/screenshots/02-query.png)

- **Onglets indépendants et panneau latéral IA** : chaque onglet garde sa connexion et sa base active, commutables depuis la barre supérieure aux côtés du bouton d'ouverture/redimensionnement de l'assistant IA.
- **Trois modes d'exécution et bouton dans la marge** : script complet (`⌘+↵`), instruction sous le curseur (y compris depuis la marge de ligne) ou plan `EXPLAIN`.
- **Filtrer sans SQL** : contrôles `WHERE` / `ORDER BY` côté serveur au-dessus de l'éditeur, plus un filtre rapide sur les lignes affichées.
- **Tri, statistiques de colonnes et export** : tri par en-tête, statistiques en direct sur les colonnes sélectionnées (total, NULL, somme, moyenne), durée et export CSV, JSON, SQL ou Excel.
- **Métadonnées asynchrones** : vous pouvez écrire immédiatement après la connexion, la complétion des tables et colonnes suit en arrière-plan.

### 4. Concepteur de tables

![Concepteur de tables](crates/dbm-app/assets/screenshots/03-table-designer.png)

- **Édition directe dans la grille** : nom, type, longueur, décimales, NOT NULL, clé primaire, auto-incrément et commentaire ; ajout, insertion, suppression, réorganisation et définition de la clé depuis la barre d'outils.
- **Propriétés complètes** : raccourcis de valeur par défaut (`NULL`, `0`, `''`, `CURRENT_TIMESTAMP`), UNSIGNED, ZEROFILL, mise à jour par horodatage, charset et collation.
- **Cinq onglets** : Colonnes, Index, Clés étrangères, Options et Aperçu SQL ; enregistrement par `⌘S`. Pour les nouvelles tables comme pour les `ALTER TABLE` incrémentaux.

## Fonctionnalités clés

- **Panneau latéral AI SQL Agent intégré** :
  - **Exploration et analyse automatiques** : requêtes SQL multi-étapes en lecture seule avec trace repliable, rendu Markdown natif en streaming (tableaux, listes, code), garde-fous pour grandes tables et timeout de 25 s.
  - **Validation d'écriture sécurisée et multi-connexions** : carte d'approbation obligatoire pour `INSERT`/`UPDATE`/`DELETE`/`DDL` (bloqué en lecture seule), requêtes inter-connexions et détection automatique du schéma actif.
  - **Collaboration éditeur et gestion des conversations** : lecture du tampon/sélection, ajout/insertion/remplacement/exécution SQL, historique multi-sessions persistant, bouton d'arrêt, règle de saut rapide et compatibilité avec toute API OpenAI (clé dans le Keychain).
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

## Raccourcis clavier

Compatible avec `Cmd` sur macOS et `Ctrl` sur Windows/Linux :

| Raccourci | Action |
| :--- | :--- |
| `Cmd/Ctrl + Enter` | Exécuter le SQL (ou la sélection) |
| `Cmd/Ctrl + Shift + Enter` | Exécuter l'instruction au curseur |
| `Alt + Cmd + E` | Afficher le plan `EXPLAIN` |
| `Cmd/Ctrl + Z` | Annuler (modifications programmatiques et sélection incluses) |
| `Cmd/Ctrl + Shift + Z` / `Cmd/Ctrl + Y` | Rétablir |
| `Cmd/Ctrl + D` | Dupliquer la ligne courante ou la sélection |
| `Cmd/Ctrl + Shift + K` | Supprimer la ligne courante / les lignes sélectionnées |
| `Cmd/Ctrl + L` | Sélectionner la ligne courante |
| `Alt + ↑ / ↓` | Déplacer la ou les lignes vers le haut / bas |
| `Cmd/Ctrl + /` | Commenter / décommenter (`-- `) la ou les lignes |
| `Cmd/Ctrl + Shift + U` / `Cmd/Ctrl + Alt + U` | Passer la sélection (ou tout) en majuscules / minuscules |
| `Cmd/Ctrl + Shift + F` | Formater le SQL |
| `Cmd/Ctrl + F` | Rechercher et remplacer |
| `Cmd/Ctrl + S` | Enregistrer la structure / valider les modifications / exporter le SQL |
| `Cmd/Ctrl + K` | Recherche rapide globale |
| `Cmd/Ctrl + T` / `Cmd/Ctrl + W` | Nouvel onglet / Fermer l'onglet actif |
| `Cmd/Ctrl + 1–9` | Changer d'onglet |
| `Cmd/Ctrl + Shift + D` | Ajouter l'onglet courant aux favoris |
| `Cmd/Ctrl + B` / `Cmd/Ctrl + R` / `Cmd/Ctrl + ,` | Afficher/masquer la barre latérale / Actualiser / Paramètres |
| `Cmd/Ctrl + C` / `Shift + C` / `A` | Grille de résultats : Copier / Copier avec en-têtes / Tout sélectionner |

## Performances

**Démarrage à froid, répartition mémoire (Moniteur d'activité / `vmmap`), taille du DMG et CPU au repos** sont mesurés sur la version macOS arm64 (Apple Silicon, macOS 15.6, fenêtre Retina 1280×800). Les autres lignes sont des valeurs de référence qui varient selon le matériel, le réseau et le volume de données ; les PR avec vos propres mesures sont bienvenues.

| Critère | ControlDB | Note |
| :--- | :--- | :--- |
| Démarrage jusqu'à stabilisation | **0,85 s** | Mesuré 0,82–0,86 s, jusqu'au footprint stable |
| Mémoire physique (au repos) | **76,3 Mo** | `vmmap` `Physical footprint` 76,3 Mo (pic 102,0 Mo), 1 onglet après 10 min |
| Tas Rust (`vmmap`) | **28,7 Mo** | `MALLOC` alloué 28,7 Mo (`DIRTY+SWAP` 34,2 Mo, frag. 16 % ; 18,1 Mo juste après démarrage) |
| 9 onglets de requête vides | **102,4 Mo** | Éditeur `tree-sitter-sql` unique partagé, 7 threads |
| 9 onglets × 1 000 lignes | **119,6 Mo** | 1 000 lignes × 15 colonnes par onglet (+17,2 Mo pour 9 000 lignes ≈ 1,9 Mo/1k lignes), 10 threads |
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

**Répartition de la mémoire (`vmmap -summary`, état stable après 10 min : `Physical footprint` = 76,3 Mo, pic 102,0 Mo ; `DIRTY` 9,4 Mo + `SWAPPED` 66,9 Mo) :**

- **`MALLOC_*` (34,2 Mo / 28,7 Mo alloués, 44,8 %)** : toute la mémoire Rust de ControlDB (GPUI, runtime Tokio borné, pool de pilotes, éditeur `tree-sitter-sql`, métadonnées et état des onglets ; fragmentation 16 %).
- **`IOSurface` (12,1 Mo, 15,9 %)** : canevas de fenêtre au repos (11 petites surfaces/récupérées ; en rendu actif, 4 surfaces Retina `CAMetalLayer` en triple tampon atteignent ~48,1 Mo).
- **`IOAccelerator (graphics)` (10,2 Mo, 13,4 %)** et **`CG image` (8,4 Mo, 11,0 %)** : atlas de textures/tampons de sommets Metal et cache d'images.
- **`CoreUI` / `CoreAnimation` / bibliothèques système, etc. (~11,4 Mo, 14,9 %)**.

Aucune couche intermédiaire : les pilotes Rust asynchrones parlent directement à la base, GPUI compose l'interface sur GPU, tous les onglets partagent un seul éditeur `tree-sitter-sql`, les résultats sont partagés sans copie via `Arc` avec défilement virtuel, et les imports/exports passent en streaming sans WebView, GC ni IPC supplémentaire.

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
    │       ├── services/              # Client AI Agent, pool auto-reconnect, tunnel SSH, complétion SQL, dialogues natifs
    │       ├── state/                 # État de l'espace de travail et des requêtes
    │       └── ui/                    # Modules UI (espace de travail, panneau latéral IA, thèmes/fond d'écran, dump SQL, concepteur, etc.)
    └── drivers/                       # Crates indépendants de pilotes de bases de données
        ├── dbm-mysql/                 # MySQL / Apache Doris
        ├── dbm-postgres/              # PostgreSQL / Hologres
        ├── dbm-redis/                 # Redis
        ├── dbm-sqlite/                # SQLite
        └── dbm-access/                # Microsoft Access
```

## Téléchargement

Téléchargez directement les paquets précompilés **v0.3.0** ci-dessous, ou consultez [**Toutes les versions**](../../releases) pour l'historique et `SHA256SUMS.txt` :

| Plateforme | Lien direct | Remarques |
| :--- | :--- | :--- |
| **macOS (Apple Silicon)** | [`ControlDB-0.3.0-macos-aarch64.dmg`](../../releases/download/v0.3.0/ControlDB-0.3.0-macos-aarch64.dmg) | Puces Apple M ; si Gatekeeper bloque l'ouverture, exécutez `xattr -cr /Applications/ControlDB.app` |
| **macOS (Intel)** | [`ControlDB-0.3.0-macos-x86_64.dmg`](../../releases/download/v0.3.0/ControlDB-0.3.0-macos-x86_64.dmg) | Mac Intel |
| **Linux (Debian / Ubuntu)** | [`ControlDB-0.3.0-linux-amd64.deb`](../../releases/download/v0.3.0/ControlDB-0.3.0-linux-amd64.deb) | x86_64, installation via `sudo dpkg -i` |
| **Linux (Portable)** | [`ControlDB-0.3.0-linux-x86_64.tar.gz`](../../releases/download/v0.3.0/ControlDB-0.3.0-linux-x86_64.tar.gz) | x86_64, extrayez puis lancez `./install.sh` ou `ControlDB` |
| **Windows (x86_64)** | [`ControlDB-0.3.0-windows-x86_64.zip`](../../releases/download/v0.3.0/ControlDB-0.3.0-windows-x86_64.zip) | Version portable — extrayez et lancez `ControlDB.exe` |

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
