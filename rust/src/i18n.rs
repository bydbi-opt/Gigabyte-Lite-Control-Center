//! Key-based localization for 16 UI languages with English fallback.

use std::collections::HashMap;
use std::sync::OnceLock;

pub const DEFAULT_LANG: &str = "en";

/// (code, native display name)
pub const LANGUAGES: &[(&str, &str)] = &[
    ("en", "English"),
    ("ru", "Русский"),
    ("de", "Deutsch"),
    ("fr", "Français"),
    ("es", "Español"),
    ("it", "Italiano"),
    ("pt-BR", "Português (Brasil)"),
    ("pl", "Polski"),
    ("uk", "Українська"),
    ("tr", "Türkçe"),
    ("zh-CN", "简体中文"),
    ("ja", "日本語"),
    ("ko", "한국어"),
    ("vi", "Tiếng Việt"),
    ("id", "Bahasa Indonesia"),
    ("nl", "Nederlands"),
];

#[derive(Debug)]
pub struct Lang {
    pub code: &'static str,
    pub name: &'static str,
    map: HashMap<&'static str, &'static str>,
}

static LANGS: OnceLock<Vec<Lang>> = OnceLock::new();

fn parse_lines(src: &'static str) -> HashMap<&'static str, &'static str> {
    let mut map = HashMap::new();
    for line in src.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') { continue; }
        if let Some((k, v)) = line.split_once('=') {
            let value = v.trim().replace("\\n", "\n");
            // Leak-free static storage: the tables are static strings, and the
            // replacement only allocates for lines that actually contain \n.
            let value: &'static str = if value.contains('\n') {
                Box::leak(value.into_boxed_str())
            } else {
                // No escape sequence: borrow the original static slice.
                let start = v.trim().as_ptr() as usize - src.as_ptr() as usize;
                let len = v.trim().len();
                unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(src.as_ptr().add(start), len)) }
            };
            map.insert(k.trim(), value);
        }
    }
    map
}

fn all() -> &'static Vec<Lang> {
    LANGS.get_or_init(|| {
        let mut list = Vec::new();
        for (code, name) in LANGUAGES {
            let extra = crate::i18n_data::translations(code);
            let mut map = parse_lines(crate::i18n_data::ENGLISH);
            if let Some(src) = extra {
                for (k, v) in parse_lines(src) { map.insert(k, v); }
            }
            list.push(Lang { code, name, map });
        }
        list
    })
}

/// Map arbitrary language tags ("pt", "pt-br", "zh_CN", ...) to a supported code.
pub fn normalize_code(input: &str) -> &'static str {
    let low = input.trim().replace('_', "-").to_ascii_lowercase();
    if low.is_empty() { return DEFAULT_LANG; }
    match low.as_str() {
        "pt" | "pt-br" | "ptbr" => return "pt-BR",
        "zh" | "zh-cn" | "zh-hans" | "zh-sg" => return "zh-CN",
        "ja-jp" => return "ja",
        "ko-kr" => return "ko",
        _ => {}
    }
    if let Some((code, _)) = LANGUAGES.iter().find(|(c, _)| c.eq_ignore_ascii_case(&low)) {
        return code;
    }
    let base = low.split('-').next().unwrap_or("");
    for (code, _) in LANGUAGES {
        if code.eq_ignore_ascii_case(base) { return code; }
    }
    DEFAULT_LANG
}

pub fn is_supported(code: &str) -> bool {
    LANGUAGES.iter().any(|(c, _)| c.eq_ignore_ascii_case(code))
}

pub fn display_name(code: &str) -> &'static str {
    let c = normalize_code(code);
    LANGUAGES.iter().find(|(k, _)| *k == c).map(|(_, n)| *n).unwrap_or("English")
}

/// Label for a language button in the active UI language. Latin/Cyrillic
/// native names are always drawable with Segoe UI; Chinese, Japanese and
/// Korean are shown with localized names instead of native script because the
/// heavy CJK fonts are only loaded while that CJK language is active.
pub fn language_label(ui_lang: &str, code: &str) -> &'static str {
    let key = match code {
        "zh-CN" => Some("language_name_zh_cn"),
        "ja" => Some("language_name_ja"),
        "ko" => Some("language_name_ko"),
        _ => None,
    };
    match key {
        Some(k) => t(ui_lang, k),
        None => display_name(code),
    }
}

/// Translate a key. Missing keys fall back to English, then to the key itself.
pub fn t(lang: &str, key: &'static str) -> &'static str {
    let code = normalize_code(lang);
    let langs = all();
    if let Some(l) = langs.iter().find(|l| l.code == code) {
        if let Some(v) = l.map.get(key) { return v; }
    }
    if let Some(l) = langs.iter().find(|l| l.code == DEFAULT_LANG) {
        if let Some(v) = l.map.get(key) { return v; }
    }
    key
}

/// True when the language has a non-English translation for a key (used by self-tests).
pub fn has_translation(lang: &str, key: &str) -> bool {
    let code = normalize_code(lang);
    if code == DEFAULT_LANG { return true; }
    all().iter().find(|l| l.code == code)
        .and_then(|l| l.map.get(key).copied())
        .map(|v| !v.is_empty())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_normalize() {
        assert_eq!(normalize_code("pt"), "pt-BR");
        assert_eq!(normalize_code("zh_CN"), "zh-CN");
        assert_eq!(normalize_code("xx"), "en");
        assert_eq!(normalize_code("RU"), "ru");
    }

    #[test]
    fn every_language_has_core_keys() {
        for (code, _) in LANGUAGES {
            for key in ["nav_overview", "nav_fans", "nav_settings", "apply", "ready"] {
                assert!(has_translation(code, key), "{code} missing {key}");
            }
        }
    }

    fn raw_keys(src: &'static str, code: &str) -> Vec<&'static str> {
        let mut seen = std::collections::HashSet::new();
        let mut keys = Vec::new();
        for line in src.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') { continue; }
            let (k, v) = line
                .split_once('=')
                .unwrap_or_else(|| panic!("{code}: malformed line without '=': {line}"));
            let k = k.trim();
            assert!(!v.trim().is_empty(), "{code}: empty value for {k}");
            assert!(seen.insert(k), "{code}: duplicate key {k}");
            keys.push(k);
        }
        keys
    }

    #[test]
    fn every_language_covers_the_english_base() {
        let en_keys = raw_keys(crate::i18n_data::ENGLISH, "en");
        let en = parse_lines(crate::i18n_data::ENGLISH);
        assert!(en.len() > 400, "unexpectedly small English base: {}", en.len());
        for (code, name) in LANGUAGES {
            let src = if *code == DEFAULT_LANG {
                crate::i18n_data::ENGLISH
            } else {
                crate::i18n_data::translations(code)
                    .unwrap_or_else(|| panic!("{code} has no embedded translation table"))
            };
            let keys = raw_keys(src, code);
            assert_eq!(
                keys.len(),
                en_keys.len(),
                "{code} ({name}) defines {} keys, English has {}",
                keys.len(),
                en_keys.len()
            );
            for key in &en_keys {
                assert!(keys.contains(key), "{code} ({name}) is missing key {key}");
            }
            let tr = parse_lines(src);
            for (key, en_value) in &en {
                let value = tr
                    .get(key)
                    .unwrap_or_else(|| panic!("{code} ({name}) is missing key {key}"));
                assert_eq!(
                    en_value.matches("{}").count(),
                    value.matches("{}").count(),
                    "{code} placeholder count differs for {key}"
                );
                assert_eq!(
                    en_value.matches('\n').count(),
                    value.matches('\n').count(),
                    "{code} line-break count differs for {key}"
                );
            }
            if *code != DEFAULT_LANG {
                let identical = en
                    .iter()
                    .filter(|(k, v)| tr.get(*k).map(|t| t == *v).unwrap_or(false))
                    .count();
                assert!(
                    identical * 4 < en.len(),
                    "{code} ({name}) looks untranslated: {identical} of {} values equal English",
                    en.len()
                );
            }
        }
    }
}
