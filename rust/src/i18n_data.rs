//! Translation tables. Each language is a plain-text `key=value` file in
//! `Project/rust/i18n/` embedded at compile time. English is the base language
//! and the fallback for any missing key.

pub static ENGLISH: &str = include_str!("../i18n/en.txt");

pub fn translations(code: &str) -> Option<&'static str> {
    match code {
        "ru" => Some(include_str!("../i18n/ru.txt")),
        "de" => Some(include_str!("../i18n/de.txt")),
        "fr" => Some(include_str!("../i18n/fr.txt")),
        "es" => Some(include_str!("../i18n/es.txt")),
        "it" => Some(include_str!("../i18n/it.txt")),
        "pt-BR" => Some(include_str!("../i18n/pt-BR.txt")),
        "pl" => Some(include_str!("../i18n/pl.txt")),
        "uk" => Some(include_str!("../i18n/uk.txt")),
        "tr" => Some(include_str!("../i18n/tr.txt")),
        "zh-CN" => Some(include_str!("../i18n/zh-CN.txt")),
        "ja" => Some(include_str!("../i18n/ja.txt")),
        "ko" => Some(include_str!("../i18n/ko.txt")),
        "vi" => Some(include_str!("../i18n/vi.txt")),
        "id" => Some(include_str!("../i18n/id.txt")),
        "nl" => Some(include_str!("../i18n/nl.txt")),
        _ => None,
    }
}

/// All keys defined in the English base file (used by tests and tooling).
pub fn english_keys() -> Vec<&'static str> {
    ENGLISH
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.split_once('=').map(|(k, _)| k.trim()))
        .collect()
}
