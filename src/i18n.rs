//! English / Spanish. Static content uses `L(en, es)`; formatted text uses `tr!(en, es, ...)`.
//! Text saved into the world (chronicle, causes of death) keeps both languages joined by `SEP`,
//! so switching language later still shows the history correctly.

use std::sync::atomic::{AtomicU8, Ordering};

static LANG: AtomicU8 = AtomicU8::new(0);
const LANG_KEY: &str = "lineage_below_lang";
pub const SEP: char = '\u{1f}';

pub fn es() -> bool {
    LANG.load(Ordering::Relaxed) == 1
}

pub fn set_spanish(on: bool) {
    LANG.store(on as u8, Ordering::Relaxed);
    crate::storage::set(LANG_KEY, if on { "es" } else { "en" });
}

pub fn load() {
    let on = crate::storage::get(LANG_KEY).map(|s| s.trim() == "es").unwrap_or(false);
    LANG.store(on as u8, Ordering::Relaxed);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct L(pub &'static str, pub &'static str);

impl L {
    pub fn t(self) -> &'static str {
        if es() {
            self.1
        } else {
            self.0
        }
    }
}

/// Pick the current language's half of a stored bilingual string.
pub fn pick(s: &str) -> &str {
    match s.split_once(SEP) {
        Some((en, sp)) => {
            if es() {
                sp
            } else {
                en
            }
        }
        None => s,
    }
}

/// Translated `format!`.
#[macro_export]
macro_rules! tr {
    ($en:literal, $es:literal $(, $a:expr)* $(,)?) => {
        if $crate::i18n::es() { format!($es $(, $a)*) } else { format!($en $(, $a)*) }
    };
}

/// Both languages, joined for storage in the save file.
#[macro_export]
macro_rules! bi {
    ($en:literal, $es:literal $(, $a:expr)* $(,)?) => {
        format!("{}{}{}", format!($en $(, $a)*), $crate::i18n::SEP, format!($es $(, $a)*))
    };
}

/// Join two already-formatted strings into one bilingual stored string.
pub fn both(en: String, es: String) -> String {
    format!("{en}{SEP}{es}")
}
