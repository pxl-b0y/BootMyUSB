//! Very small translation layer.
//!
//! English is the default. French is used when the system speaks French.
//! `BOOTMYUSB_LANG=fr` or `BOOTMYUSB_LANG=en` forces a language.

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Fr,
    En,
}

/// 0 = not detected yet, 1 = French, 2 = English.
static LANG: AtomicU8 = AtomicU8::new(0);

fn from_value(value: &str) -> Option<Lang> {
    let value = value.trim().to_ascii_lowercase();
    if value.is_empty() || value == "c" || value == "posix" {
        return None;
    }
    if value.starts_with("fr") {
        Some(Lang::Fr)
    } else {
        Some(Lang::En)
    }
}

pub fn detect() -> Lang {
    if let Ok(forced) = std::env::var("BOOTMYUSB_LANG") {
        if let Some(lang) = from_value(&forced) {
            return lang;
        }
    }
    for key in ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"] {
        if let Ok(value) = std::env::var(key) {
            for part in value.split(':') {
                if let Some(lang) = from_value(part) {
                    return lang;
                }
            }
        }
    }
    Lang::En
}

pub fn lang() -> Lang {
    match LANG.load(Ordering::Relaxed) {
        1 => Lang::Fr,
        2 => Lang::En,
        _ => {
            let value = match detect() {
                Lang::Fr => 1,
                Lang::En => 2,
            };
            let _ = LANG.compare_exchange(0, value, Ordering::Relaxed, Ordering::Relaxed);
            if LANG.load(Ordering::Relaxed) == 1 {
                Lang::Fr
            } else {
                Lang::En
            }
        }
    }
}

/// Sets the language. Used by the worker, which gets it from the task.
pub fn set(lang: Lang) {
    LANG.store(
        match lang {
            Lang::Fr => 1,
            Lang::En => 2,
        },
        Ordering::Relaxed,
    );
}

pub fn is_fr() -> bool {
    lang() == Lang::Fr
}

/// French text on a French system, English text everywhere else.
pub fn t(fr: &'static str, en: &'static str) -> &'static str {
    if is_fr() {
        fr
    } else {
        en
    }
}

/// Same as [`t`], for text built at run time.
pub fn tf(fr: impl Into<String>, en: impl Into<String>) -> String {
    if is_fr() {
        fr.into()
    } else {
        en.into()
    }
}

/// Name stored in the task file, and read back by the worker.
pub fn code() -> &'static str {
    if is_fr() {
        "fr"
    } else {
        "en"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn french_and_other_locales() {
        assert_eq!(from_value("fr_FR.UTF-8"), Some(Lang::Fr));
        assert_eq!(from_value("fr"), Some(Lang::Fr));
        assert_eq!(from_value("en_US.UTF-8"), Some(Lang::En));
        assert_eq!(from_value("de_DE.UTF-8"), Some(Lang::En));
        assert_eq!(from_value("C"), None);
        assert_eq!(from_value(""), None);
    }

    #[test]
    fn text_follows_language() {
        set(Lang::En);
        assert_eq!(t("Annuler", "Cancel"), "Cancel");
        assert_eq!(t("Annuler", "Annuler"), "Annuler");
    }
}
