//! Interface text in English, Spanish and the other languages of the Nodalia suite.
//!
//! The source is written in English, through [`tr`]. Translations live in `i18n/<code>.tsv`
//! (English, a tab, the translation). Tests check every `tr("…")` in `src/` against the sorted
//! Spanish catalog and check the same keys and placeholders in every language. Text with a
//! value in it uses `{}` placeholders filled by [`trf`].

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lang {
    Es,
    En,
    Ar,
    Bg,
    Bs,
    Cs,
    Da,
    De,
    Fi,
    Fr,
    He,
    Hu,
    Id,
    It,
    Ja,
    Ka,
    Ko,
    Nb,
    Nl,
    Pl,
    PtBr,
    Ro,
    Ru,
    Sr,
    Sv,
    Tr,
    Uk,
    Vi,
    ZhHans,
    ZhHant,
}

impl Lang {
    /// Every language, in the order the preferences list them. The first is the initial one.
    pub const ALL: [Lang; 30] = [
        Lang::Es,
        Lang::En,
        Lang::Ar,
        Lang::Bg,
        Lang::Bs,
        Lang::Cs,
        Lang::Da,
        Lang::De,
        Lang::Fi,
        Lang::Fr,
        Lang::He,
        Lang::Hu,
        Lang::Id,
        Lang::It,
        Lang::Ja,
        Lang::Ka,
        Lang::Ko,
        Lang::Nb,
        Lang::Nl,
        Lang::Pl,
        Lang::PtBr,
        Lang::Ro,
        Lang::Ru,
        Lang::Sr,
        Lang::Sv,
        Lang::Tr,
        Lang::Uk,
        Lang::Vi,
        Lang::ZhHans,
        Lang::ZhHant,
    ];

    /// The system language when the app has it, English otherwise. macOS and Windows keep the
    /// language in their own settings (an app opened from the Dock has no `LANG`), so ask them;
    /// Linux and the BSDs say it in the environment.
    pub fn system() -> Lang {
        system_tag().map_or(Lang::En, |tag| from_tag(&tag))
    }

    /// The language's own name.
    pub fn name(self) -> &'static str {
        match self {
            Lang::Es => "Español",
            Lang::En => "English",
            Lang::Ar => "العربية",
            Lang::Bg => "Български",
            Lang::Bs => "Bosanski",
            Lang::Cs => "Čeština",
            Lang::Da => "Dansk",
            Lang::De => "Deutsch",
            Lang::Fi => "Suomi",
            Lang::Fr => "Français",
            Lang::He => "עברית",
            Lang::Hu => "Magyar",
            Lang::Id => "Bahasa Indonesia",
            Lang::It => "Italiano",
            Lang::Ja => "日本語",
            Lang::Ka => "ქართული",
            Lang::Ko => "한국어",
            Lang::Nb => "Norsk bokmål",
            Lang::Nl => "Nederlands",
            Lang::Pl => "Polski",
            Lang::PtBr => "Português (Brasil)",
            Lang::Ro => "Română",
            Lang::Ru => "Русский",
            Lang::Sr => "Српски",
            Lang::Sv => "Svenska",
            Lang::Tr => "Türkçe",
            Lang::Uk => "Українська",
            Lang::Vi => "Tiếng Việt",
            Lang::ZhHans => "简体中文",
            Lang::ZhHant => "繁體中文",
        }
    }

    /// The code the shared Nodalia crates use (`pt-br`, `zh-hans`).
    pub fn code(self) -> &'static str {
        match self {
            Lang::Es => "es",
            Lang::En => "en",
            Lang::Ar => "ar",
            Lang::Bg => "bg",
            Lang::Bs => "bs",
            Lang::Cs => "cs",
            Lang::Da => "da",
            Lang::De => "de",
            Lang::Fi => "fi",
            Lang::Fr => "fr",
            Lang::He => "he",
            Lang::Hu => "hu",
            Lang::Id => "id",
            Lang::It => "it",
            Lang::Ja => "ja",
            Lang::Ka => "ka",
            Lang::Ko => "ko",
            Lang::Nb => "nb",
            Lang::Nl => "nl",
            Lang::Pl => "pl",
            Lang::PtBr => "pt-br",
            Lang::Ro => "ro",
            Lang::Ru => "ru",
            Lang::Sr => "sr",
            Lang::Sv => "sv",
            Lang::Tr => "tr",
            Lang::Uk => "uk",
            Lang::Vi => "vi",
            Lang::ZhHans => "zh-hans",
            Lang::ZhHant => "zh-hant",
        }
    }

    /// English is the source. All other languages have a bundled catalog.
    fn catalog_text(self) -> &'static str {
        match self {
            Lang::Es => SPANISH,
            Lang::En => "",
            Lang::Ar => include_str!("i18n/ar.tsv"),
            Lang::Bg => include_str!("i18n/bg.tsv"),
            Lang::Bs => include_str!("i18n/bs.tsv"),
            Lang::Cs => include_str!("i18n/cs.tsv"),
            Lang::Da => include_str!("i18n/da.tsv"),
            Lang::De => include_str!("i18n/de.tsv"),
            Lang::Fi => include_str!("i18n/fi.tsv"),
            Lang::Fr => include_str!("i18n/fr.tsv"),
            Lang::He => include_str!("i18n/he.tsv"),
            Lang::Hu => include_str!("i18n/hu.tsv"),
            Lang::Id => include_str!("i18n/id.tsv"),
            Lang::It => include_str!("i18n/it.tsv"),
            Lang::Ja => include_str!("i18n/ja.tsv"),
            Lang::Ka => include_str!("i18n/ka.tsv"),
            Lang::Ko => include_str!("i18n/ko.tsv"),
            Lang::Nb => include_str!("i18n/nb.tsv"),
            Lang::Nl => include_str!("i18n/nl.tsv"),
            Lang::Pl => include_str!("i18n/pl.tsv"),
            Lang::PtBr => include_str!("i18n/pt-br.tsv"),
            Lang::Ro => include_str!("i18n/ro.tsv"),
            Lang::Ru => include_str!("i18n/ru.tsv"),
            Lang::Sr => include_str!("i18n/sr.tsv"),
            Lang::Sv => include_str!("i18n/sv.tsv"),
            Lang::Tr => include_str!("i18n/tr.tsv"),
            Lang::Uk => include_str!("i18n/uk.tsv"),
            Lang::Vi => include_str!("i18n/vi.tsv"),
            Lang::ZhHans => include_str!("i18n/zh-hans.tsv"),
            Lang::ZhHant => include_str!("i18n/zh-hant.tsv"),
        }
    }
}

/// The language a locale tag (`de`, `pt_BR.UTF-8`, `zh-Hant-TW`) names; English when the app has none.
fn from_tag(tag: &str) -> Lang {
    let tag = tag.split(':').next().unwrap_or_default();
    if is_spanish(tag) {
        return Lang::Es;
    }
    let tag = tag.trim().to_ascii_lowercase();
    let mut parts = tag.split(['-', '_', '.', '@']);
    match parts.next().unwrap_or_default() {
        "ar" => Lang::Ar,
        "bg" => Lang::Bg,
        "bs" => Lang::Bs,
        "cs" => Lang::Cs,
        "da" => Lang::Da,
        "de" => Lang::De,
        "fi" => Lang::Fi,
        "fr" => Lang::Fr,
        "hu" => Lang::Hu,
        "it" => Lang::It,
        "ja" => Lang::Ja,
        "ka" => Lang::Ka,
        "ko" => Lang::Ko,
        "nl" => Lang::Nl,
        "pl" => Lang::Pl,
        "ro" => Lang::Ro,
        "ru" => Lang::Ru,
        "sr" => Lang::Sr,
        "sv" => Lang::Sv,
        "tr" => Lang::Tr,
        "uk" => Lang::Uk,
        "vi" => Lang::Vi,
        "nb" | "nn" | "no" => Lang::Nb,
        "he" | "iw" => Lang::He,
        "id" | "in" => Lang::Id,
        "pt" => Lang::PtBr,
        "zh" => {
            let rest: Vec<&str> = parts.collect();
            let has = |t: &str| rest.contains(&t);
            if has("hant") || (!has("hans") && (has("tw") || has("hk") || has("mo"))) {
                Lang::ZhHant
            } else {
                Lang::ZhHans
            }
        }
        _ => Lang::En,
    }
}

fn system_tag() -> Option<String> {
    let platform = || sys_locale::get_locale().filter(|tag| !tag.is_empty() && tag.len() <= 64);
    if cfg!(any(target_os = "macos", target_os = "windows")) {
        return platform();
    }
    ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .find(|v| !v.is_empty())
        .or_else(platform)
}

/// Whether a locale tag (`es`, `es-ES`, `es_MX.UTF-8`, `es-419`) names Spanish.
fn is_spanish(tag: &str) -> bool {
    let tag = tag.trim().to_ascii_lowercase();
    tag.strip_prefix("es")
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(['-', '_', '.', '@']))
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set(lang: Lang) {
    let index = Lang::ALL.iter().position(|&l| l == lang).unwrap_or(0);
    CURRENT.store(u8::try_from(index).unwrap_or(0), Ordering::Relaxed);
}

pub fn current() -> Lang {
    let index = usize::from(CURRENT.load(Ordering::Relaxed));
    Lang::ALL.get(index).copied().unwrap_or(Lang::Es)
}

/// A catalog's rows, read once.
fn catalog(lang: Lang) -> &'static HashMap<&'static str, &'static str> {
    static CATALOGS: [OnceLock<HashMap<&str, &str>>; Lang::ALL.len()] =
        [const { OnceLock::new() }; Lang::ALL.len()];
    static EMPTY: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    let index = Lang::ALL.iter().position(|&l| l == lang).unwrap_or(0);
    CATALOGS
        .get(index)
        .unwrap_or(&EMPTY)
        .get_or_init(|| rows(lang.catalog_text()))
}

fn rows(text: &'static str) -> HashMap<&'static str, &'static str> {
    text.lines().filter_map(|l| l.split_once('\t')).collect()
}

/// The text in the current language.
pub fn tr(english: &'static str) -> &'static str {
    lookup(english).unwrap_or(english)
}

/// Translate a key that may only be known at run time, such as a server's message.
fn lookup(english: &str) -> Option<&'static str> {
    match current() {
        Lang::En => None,
        other => catalog(other).get(english).copied(),
    }
}

/// What to tell a person about a failed request, in their language and in plain words: what
/// went wrong and, where there is one, what to do. The server's own message is kept when it
/// says something specific and has a translation (or the interface is English).
pub fn explain(error: &agora_client::ClientError) -> String {
    use agora_client::ClientError as E;
    use agora_protocol::ErrorCode as C;
    let english = current() == Lang::En;
    match error {
        E::Api { error, .. } => {
            if !english {
                if let Some(es) = lookup(&error.message) {
                    return es.to_owned();
                }
            }
            let general = match error.code {
                C::Forbidden => tr("You are not allowed to do that."),
                C::NotFound => tr("That no longer exists, or you cannot see it."),
                C::Unauthenticated => tr("Your session ended. Sign in again."),
                C::RateLimited => tr("Too many requests. Wait a moment and try again."),
                C::Conflict => tr("That already exists."),
                C::RegistrationClosed => tr("This server does not accept new accounts."),
                C::Invalid => tr("That is not valid."),
                _ => "",
            };
            match (english, general.is_empty()) {
                (true, _) | (_, true) => error.message.clone(),
                (false, false) if matches!(error.code, C::Invalid | C::Conflict) => {
                    format!("{general} ({})", error.message)
                }
                (false, false) => general.to_owned(),
            }
        }
        E::Network(_) => tr("Cannot reach the server. Check the address and your connection.").to_owned(),
        E::InvalidUrl(_) => tr("The server address is not valid.").to_owned(),
        E::Decode(_) => tr("The server answered something unexpected. Is it running a compatible version of Ágora?").to_owned(),
        E::Encryption(detail) => trf("Encryption failed: {}", &[detail]),
        E::Local(detail) => detail.clone(),
    }
}

/// [`tr`] with each `{}` replaced, in order, by `args`.
pub fn trf(english: &'static str, args: &[&str]) -> String {
    let mut out = String::new();
    let mut rest = tr(english);
    for arg in args {
        match rest.split_once("{}") {
            Some((before, after)) => {
                out.push_str(before);
                out.push_str(arg);
                rest = after;
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

/// Reference catalog, sorted by the English text.
const SPANISH: &str = include_str!("i18n/es.tsv");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spanish_locale_tags_are_recognised() {
        for tag in ["es", "es-ES", "es_ES.UTF-8", "es-419", "ES_mx", "es@euro"] {
            assert!(is_spanish(tag), "{tag}");
        }
        for tag in ["en-US", "en_GB.UTF-8", "et-EE", "", "C", "POSIX", "est"] {
            assert!(!is_spanish(tag), "{tag}");
        }
    }

    #[test]
    fn locale_tags_choose_the_language() {
        for (tag, lang) in [
            ("es_ES.UTF-8", Lang::Es),
            ("de-DE", Lang::De),
            ("de:en", Lang::De),
            ("pt_BR.UTF-8", Lang::PtBr),
            ("nn_NO", Lang::Nb),
            ("iw-IL", Lang::He),
            ("zh-CN", Lang::ZhHans),
            ("zh_TW.UTF-8", Lang::ZhHant),
            ("zh-Hans-HK", Lang::ZhHans),
            ("zh-Hant", Lang::ZhHant),
            ("et-EE", Lang::En),
            ("C", Lang::En),
            ("", Lang::En),
        ] {
            assert_eq!(from_tag(tag), lang, "{tag}");
        }
    }

    #[test]
    fn every_catalog_translates_the_same_strings_as_spanish() {
        let spanish = catalog(Lang::Es);
        for lang in Lang::ALL {
            if lang == Lang::En {
                continue;
            }
            let catalog = catalog(lang);
            assert_eq!(catalog.len(), spanish.len(), "{}", lang.code());
            assert_eq!(
                lang.catalog_text().lines().count(),
                spanish.len(),
                "{}",
                lang.code()
            );
            for english in spanish.keys() {
                let text = catalog.get(english).copied().unwrap_or_default();
                assert!(!text.is_empty(), "{}: {english}", lang.code());
                assert_eq!(
                    text.matches("{}").count(),
                    english.matches("{}").count(),
                    "{}: {english}",
                    lang.code()
                );
            }
        }
    }

    #[test]
    fn the_table_is_sorted_without_duplicates() {
        let mut previous = "";
        for row in SPANISH.lines() {
            let (key, value) = row.split_once('\t').unwrap();
            assert!(
                previous < key,
                "{key:?} must follow {previous:?} and appear once"
            );
            assert!(!value.is_empty() && !value.contains('\t'), "{key:?}");
            previous = key;
        }
    }

    /// The English literal each `tr(` / `trf(` call takes, wherever the call
    /// breaks its line: rustfmt moves a long literal below the parenthesis.
    fn literal_arguments(text: &str) -> Vec<String> {
        let mut found = Vec::new();
        for marker in ["tr(", "trf("] {
            for (at, _) in text.match_indices(marker) {
                let before = text[..at].chars().next_back();
                if before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.') {
                    continue;
                }
                let rest = text[at + marker.len()..].trim_start();
                let Some(rest) = rest.strip_prefix('"') else {
                    continue;
                };
                let mut end = None;
                let mut escaped = false;
                for (i, c) in rest.char_indices() {
                    if escaped {
                        escaped = false;
                    } else if c == '\\' {
                        escaped = true;
                    } else if c == '"' {
                        end = Some(i);
                        break;
                    }
                }
                if let Some(end) = end {
                    found.push(rest[..end].to_string());
                }
            }
        }
        found
    }

    #[test]
    fn every_interface_string_has_spanish() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let spanish = catalog(Lang::Es);
        let mut missing = Vec::new();
        let mut stack = vec![src];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                if path.file_name().is_some_and(|n| n == "i18n.rs") {
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                for english in literal_arguments(&text) {
                    if !spanish.contains_key(english.as_str()) {
                        missing.push(format!("{}: {english}", path.display()));
                    }
                }
            }
        }
        missing.sort();
        missing.dedup();
        assert!(
            missing.is_empty(),
            "untranslated strings:\n{}",
            missing.join("\n")
        );
    }

    #[test]
    fn placeholders_fill_in_order() {
        set(Lang::Es);
        assert_eq!(trf("{} replies", &["3"]), "3 respuestas");
        assert_eq!(tr("not in the table"), "not in the table");
        set(Lang::En);
        assert_eq!(trf("Message #{}", &["general"]), "Message #general");
        set(Lang::Es);
    }
}
