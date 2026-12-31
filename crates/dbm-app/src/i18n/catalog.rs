use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

use serde::{Deserialize, Serialize};

use super::Locale;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanguagePackMeta {
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub english_name: String,
    #[serde(default = "default_direction")]
    pub direction: String,
    #[serde(default = "default_version")]
    pub version: u32,
}

fn default_direction() -> String {
    "ltr".to_string()
}

fn default_version() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanguagePack {
    pub meta: LanguagePackMeta,
    pub strings: HashMap<String, String>,
}

/// Summary info for rendering available built-in and external language packs in Settings UI.
#[derive(Debug, Clone)]
pub struct LanguagePackInfo {
    pub locale: Locale,
    pub code: String,
    pub name: String,
    pub english_name: String,
    pub direction: String,
    pub is_external: bool,
    pub is_override: bool,
    pub covered: usize,
    pub total: usize,
}

/// Validation & coverage summary returned after importing an external `.json` language pack.
#[derive(Debug, Clone)]
pub struct ImportReport {
    pub locale: Locale,
    pub code: String,
    pub name: String,
    pub covered: usize,
    pub total: usize,
}

#[derive(Debug, Deserialize)]
struct LanguagePackMetaOnly {
    meta: LanguagePackMeta,
}

struct RegistryEntry {
    builtin_json: Option<&'static str>,
    meta: LanguagePackMeta,
    /// Lazily materialized translation table; built-in packs stay `None` until first accessed.
    strings: Option<HashMap<String, String>>,
    is_external: bool,
    is_override: bool,
    removed: bool,
}

impl RegistryEntry {
    fn ensure_loaded(&mut self) -> &HashMap<String, String> {
        if self.strings.is_none() {
            let parsed = self
                .builtin_json
                .map(|raw| {
                    serde_json::from_str::<LanguagePack>(raw)
                        .expect("built-in locale JSON must be valid")
                        .strings
                })
                .unwrap_or_default();
            self.strings = Some(parsed);
        }
        self.strings.as_ref().unwrap()
    }
}

struct I18nRegistry {
    entries: Vec<RegistryEntry>,
    base_key_count: Option<usize>,
}

const BUILTIN_PACK_JSONS: &[&str] = &[
    include_str!("../../assets/locales/zh-CN.json"),
    include_str!("../../assets/locales/en-US.json"),
    include_str!("../../assets/locales/ja-JP.json"),
    include_str!("../../assets/locales/ko-KR.json"),
    include_str!("../../assets/locales/ru-RU.json"),
    include_str!("../../assets/locales/de-DE.json"),
    include_str!("../../assets/locales/fr-FR.json"),
    include_str!("../../assets/locales/es-ES.json"),
    include_str!("../../assets/locales/ug-CN.json"),
];

static REGISTRY: OnceLock<RwLock<I18nRegistry>> = OnceLock::new();

fn registry() -> &'static RwLock<I18nRegistry> {
    REGISTRY.get_or_init(|| RwLock::new(I18nRegistry::load()))
}

pub fn external_locales_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|base| base.join("dbm").join("locales"))
}

impl I18nRegistry {
    fn load() -> Self {
        let mut entries = Vec::with_capacity(BUILTIN_PACK_JSONS.len());
        for &raw in BUILTIN_PACK_JSONS {
            let header: LanguagePackMetaOnly =
                serde_json::from_str(raw).expect("built-in locale JSON meta must be valid");
            entries.push(RegistryEntry {
                builtin_json: Some(raw),
                meta: header.meta,
                strings: None,
                is_external: false,
                is_override: false,
                removed: false,
            });
        }

        let mut reg = Self {
            entries,
            base_key_count: None,
        };
        reg.load_external_dir();
        reg
    }

    fn load_external_dir(&mut self) {
        let Some(dir) = external_locales_dir() else {
            return;
        };
        let Ok(read_dir) = fs::read_dir(&dir) else {
            return;
        };
        let mut paths: Vec<PathBuf> = read_dir
            .filter_map(|e| e.ok().map(|entry| entry.path()))
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
            .collect();
        paths.sort();

        for path in paths {
            if let Ok(raw) = fs::read_to_string(&path)
                && let Ok(pack) = serde_json::from_str::<LanguagePack>(&raw)
                && validate_pack(&pack).is_ok()
            {
                self.upsert_external_pack(pack);
            }
        }
    }

    fn upsert_external_pack(&mut self, pack: LanguagePack) -> Locale {
        if let Some((idx, entry)) = self
            .entries
            .iter_mut()
            .enumerate()
            .find(|(_, e)| e.meta.code.eq_ignore_ascii_case(&pack.meta.code))
        {
            if let Some(raw) = entry.builtin_json {
                // Merge external strings on top of built-in strings for partial overrides
                let mut merged = serde_json::from_str::<LanguagePack>(raw)
                    .expect("built-in locale JSON must be valid")
                    .strings;
                for (k, v) in pack.strings {
                    if !v.trim().is_empty() {
                        merged.insert(k, v);
                    }
                }
                entry.meta = pack.meta;
                entry.strings = Some(merged);
                entry.is_override = true;
                entry.removed = false;
            } else {
                entry.meta = pack.meta;
                entry.strings = Some(pack.strings);
                entry.is_external = true;
                entry.removed = false;
            }
            return Locale(idx);
        }

        let idx = self.entries.len();
        self.entries.push(RegistryEntry {
            builtin_json: None,
            meta: pack.meta,
            strings: Some(pack.strings),
            is_external: true,
            is_override: false,
            removed: false,
        });
        Locale(idx)
    }
}

fn validate_pack(pack: &LanguagePack) -> Result<(), String> {
    let code = pack.meta.code.trim();
    if code.len() < 2 || code.len() > 32 {
        return Err("meta.code must be 2..=32 characters (e.g. 'pt-BR').".into());
    }
    if !code
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("meta.code may only contain ASCII letters, digits, '-' or '_'.".into());
    }
    if pack.meta.name.trim().is_empty() {
        return Err("meta.name cannot be empty.".into());
    }
    if pack.strings.is_empty() {
        return Err("strings map cannot be empty.".into());
    }
    Ok(())
}

pub(super) fn locale_from_code(code: &str) -> Locale {
    let reg = registry().read().unwrap();
    let trimmed = code.trim();
    if let Some((idx, _)) = reg
        .entries
        .iter()
        .enumerate()
        .find(|(_, e)| !e.removed && e.meta.code.eq_ignore_ascii_case(trimmed))
    {
        return Locale(idx);
    }
    Locale::ZhCn
}

pub(super) fn code_of(locale: Locale) -> String {
    let reg = registry().read().unwrap();
    reg.entries
        .get(locale.0)
        .filter(|e| !e.removed)
        .map(|e| e.meta.code.clone())
        .unwrap_or_else(|| "zh-CN".to_string())
}

pub(super) fn native_name_of(locale: Locale) -> String {
    let reg = registry().read().unwrap();
    reg.entries
        .get(locale.0)
        .filter(|e| !e.removed)
        .map(|e| e.meta.name.clone())
        .unwrap_or_else(|| "简体中文".to_string())
}

pub(super) fn is_rtl(locale: Locale) -> bool {
    let reg = registry().read().unwrap();
    reg.entries
        .get(locale.0)
        .filter(|e| !e.removed)
        .is_some_and(|e| e.meta.direction.eq_ignore_ascii_case("rtl"))
}

pub(super) fn next_locale(locale: Locale) -> Locale {
    let reg = registry().read().unwrap();
    let active_ids: Vec<usize> = reg
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| !e.removed)
        .map(|(i, _)| i)
        .collect();
    if active_ids.is_empty() {
        return Locale::ZhCn;
    }
    let pos = active_ids.iter().position(|&i| i == locale.0).unwrap_or(0);
    Locale(active_ids[(pos + 1) % active_ids.len()])
}

pub fn available_locales() -> Vec<LanguagePackInfo> {
    let mut reg = registry().write().unwrap();
    let total = if let Some(count) = reg.base_key_count {
        count
    } else {
        let count = reg.entries[Locale::EnUs.0].ensure_loaded().len();
        reg.base_key_count = Some(count);
        count
    };

    let has_external_or_override = reg
        .entries
        .iter()
        .any(|e| !e.removed && (e.is_external || e.is_override));
    if has_external_or_override {
        reg.entries[Locale::EnUs.0].ensure_loaded();
    }

    let base_keys = reg.entries[Locale::EnUs.0].strings.as_ref();
    reg.entries
        .iter()
        .enumerate()
        .filter(|(_, e)| !e.removed)
        .map(|(idx, e)| {
            let covered = if !e.is_external && !e.is_override {
                total
            } else if let (Some(base), Some(strings)) = (base_keys, e.strings.as_ref()) {
                base.keys()
                    .filter(|k| strings.get(*k).is_some_and(|v| !v.trim().is_empty()))
                    .count()
            } else {
                0
            };
            LanguagePackInfo {
                locale: Locale(idx),
                code: e.meta.code.clone(),
                name: e.meta.name.clone(),
                english_name: e.meta.english_name.clone(),
                direction: e.meta.direction.clone(),
                is_external: e.is_external,
                is_override: e.is_override,
                covered,
                total,
            }
        })
        .collect()
}

pub(super) fn lookup(locale: Locale, key: &str) -> String {
    // Fast path: read lock when the requested locale is already materialized.
    {
        let reg = registry().read().unwrap();
        let locale_ready = reg
            .entries
            .get(locale.0)
            .is_none_or(|e| e.removed || e.strings.is_some());
        if locale_ready {
            if let Some(entry) = reg.entries.get(locale.0)
                && !entry.removed
                && let Some(strings) = &entry.strings
                && let Some(val) = strings.get(key)
                && !val.is_empty()
            {
                return val.clone();
            }
            let en_ready = reg
                .entries
                .get(Locale::EnUs.0)
                .is_none_or(|e| e.strings.is_some());
            if en_ready {
                if let Some(en) = reg.entries.get(Locale::EnUs.0)
                    && let Some(strings) = &en.strings
                    && let Some(val) = strings.get(key)
                {
                    return val.clone();
                }
                return key.to_string();
            }
        }
    }

    // Slow path: lazily materialize the requested (or fallback en-US) locale once.
    let mut reg = registry().write().unwrap();
    if let Some(entry) = reg.entries.get_mut(locale.0)
        && !entry.removed
    {
        let strings = entry.ensure_loaded();
        if let Some(val) = strings.get(key)
            && !val.is_empty()
        {
            return val.clone();
        }
    }
    if let Some(en) = reg.entries.get_mut(Locale::EnUs.0) {
        let strings = en.ensure_loaded();
        if let Some(val) = strings.get(key) {
            return val.clone();
        }
    }
    key.to_string()
}

pub(super) fn format(locale: Locale, key: &str, args: &[(&str, &str)]) -> String {
    let mut out = lookup(locale, key);
    for (k, v) in args {
        let needle = format!("{{{k}}}");
        out = out.replace(&needle, v);
    }
    out
}

/// Import, validate, persist, and hot-register an external `.json` language pack.
pub fn import_external_pack_from_path(src: &Path) -> Result<ImportReport, String> {
    let raw = fs::read_to_string(src).map_err(|e| format!("Failed to read file: {e}"))?;
    let mut pack: LanguagePack =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid JSON schema: {e}"))?;
    pack.meta.code = pack.meta.code.trim().to_string();
    pack.meta.name = pack.meta.name.trim().to_string();
    validate_pack(&pack)?;

    let (covered, total) = {
        let mut reg = registry().write().unwrap();
        let base = reg.entries[Locale::EnUs.0].ensure_loaded();
        let total = base.len();
        let covered = base
            .keys()
            .filter(|k| pack.strings.get(*k).is_some_and(|v| !v.trim().is_empty()))
            .count();
        reg.base_key_count = Some(total);
        (covered, total)
    };

    let dir = external_locales_dir()
        .ok_or_else(|| "Cannot determine user config directory".to_string())?;
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create locales dir: {e}"))?;
    let dest = dir.join(format!("{}.json", pack.meta.code));
    let pretty = serde_json::to_string_pretty(&pack)
        .map_err(|e| format!("Failed to serialize pack: {e}"))?;
    fs::write(&dest, pretty).map_err(|e| format!("Failed to save pack: {e}"))?;

    let code = pack.meta.code.clone();
    let name = pack.meta.name.clone();
    let locale = {
        let mut reg = registry().write().unwrap();
        reg.upsert_external_pack(pack)
    };

    Ok(ImportReport {
        locale,
        code,
        name,
        covered,
        total,
    })
}

/// Remove a previously imported external language pack (or restore a built-in pack if overridden).
pub fn remove_external_pack(code: &str) -> Result<String, String> {
    if let Some(dir) = external_locales_dir() {
        let path = dir.join(format!("{code}.json"));
        if path.exists() {
            let _ = fs::remove_file(&path);
        }
    }

    let mut reg = registry().write().unwrap();
    let Some(entry) = reg
        .entries
        .iter_mut()
        .find(|e| e.meta.code.eq_ignore_ascii_case(code))
    else {
        return Err(format!("Language pack '{code}' not found."));
    };

    let removed_name = entry.meta.name.clone();
    if let Some(raw) = entry.builtin_json {
        let header: LanguagePackMetaOnly =
            serde_json::from_str(raw).expect("built-in locale JSON meta must be valid");
        entry.meta = header.meta;
        entry.strings = None;
        entry.is_override = false;
    } else {
        entry.removed = true;
        entry.strings = None;
    }
    Ok(removed_name)
}

/// Export a complete sorted JSON language pack template to the user's Downloads directory.
pub fn export_template_to_downloads(locale: Locale) -> Result<PathBuf, String> {
    let dir = dirs::download_dir()
        .or_else(dirs::home_dir)
        .ok_or_else(|| "Cannot determine Downloads directory".to_string())?;
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create Downloads dir: {e}"))?;

    #[derive(Serialize)]
    struct ExportPack {
        meta: LanguagePackMeta,
        strings: BTreeMap<String, String>,
    }

    let (code, export_pack) = {
        let mut reg = registry().write().unwrap();
        let target_idx = reg
            .entries
            .get(locale.0)
            .filter(|e| !e.removed)
            .map(|_| locale.0)
            .unwrap_or(Locale::EnUs.0);
        reg.entries[Locale::EnUs.0].ensure_loaded();
        reg.entries[target_idx].ensure_loaded();

        let en_strings = reg.entries[Locale::EnUs.0].strings.as_ref().unwrap();
        let active = &reg.entries[target_idx];
        let active_strings = active.strings.as_ref().unwrap();

        let mut merged = BTreeMap::new();
        for (k, v) in en_strings {
            let val = active_strings
                .get(k)
                .filter(|s| !s.is_empty())
                .cloned()
                .unwrap_or_else(|| v.clone());
            merged.insert(k.clone(), val);
        }
        (
            active.meta.code.clone(),
            ExportPack {
                meta: active.meta.clone(),
                strings: merged,
            },
        )
    };

    let path = dir.join(format!("controldb_locale_template_{code}.json"));
    let json = serde_json::to_string_pretty(&export_pack)
        .map_err(|e| format!("Failed to serialize template: {e}"))?;
    fs::write(&path, format!("{json}\n"))
        .map_err(|e| format!("Failed to write {}: {e}", path.display()))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn extract_placeholders(s: &str) -> HashSet<String> {
        let mut out = HashSet::new();
        let bytes = s.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'{' {
                if let Some(end) = s[i + 1..].find('}') {
                    let name = &s[i + 1..i + 1 + end];
                    if !name.is_empty()
                        && name
                            .chars()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                    {
                        out.insert(name.to_string());
                    }
                    i += end + 2;
                    continue;
                }
            }
            i += 1;
        }
        out
    }

    #[test]
    fn all_builtin_locale_packs_have_matching_keys_and_placeholders() {
        assert_eq!(BUILTIN_PACK_JSONS.len(), 9);
        let packs: Vec<LanguagePack> = BUILTIN_PACK_JSONS
            .iter()
            .map(|raw| serde_json::from_str(raw).expect("valid locale JSON"))
            .collect();

        let base = &packs[1]; // en-US
        assert_eq!(base.meta.code, "en-US");
        let base_keys: HashSet<&String> = base.strings.keys().collect();

        for pack in &packs {
            assert!(validate_pack(pack).is_ok(), "invalid meta in {}", pack.meta.code);
            let keys: HashSet<&String> = pack.strings.keys().collect();
            assert_eq!(
                keys, base_keys,
                "key mismatch in built-in locale {}",
                pack.meta.code
            );
            for (k, base_val) in &base.strings {
                let val = &pack.strings[k];
                assert!(
                    !val.trim().is_empty(),
                    "empty translation for {}.{}",
                    pack.meta.code,
                    k
                );
                assert_eq!(
                    extract_placeholders(val),
                    extract_placeholders(base_val),
                    "placeholder mismatch for {}.{}",
                    pack.meta.code,
                    k
                );
            }
        }
    }
}
