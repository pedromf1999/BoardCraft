//! The language of the program. Words are written in English where they are
//! used, and looked up in `locales/<language>/boardcraft.tsv` when they show.

use std::sync::{LazyLock, Mutex, PoisonError};

use craft_i18n::{I18n, Lang};

include!(concat!(env!("OUT_DIR"), "/craft_i18n.rs"));

static WORDS: LazyLock<I18n> = LazyLock::new(|| I18n::new(CRAFT_I18N, CRAFT_I18N_OFFERED).0);
static CURRENT: Mutex<Lang> = Mutex::new(Lang::EN);

/// The choice that follows the computer.
pub const AUTO: &str = "auto";

fn current() -> Lang {
    *CURRENT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// These words in the language of the program, or as they are.
pub fn tl(words: &'static str) -> &'static str {
    WORDS.t(current(), words)
}

/// For words that mean two things, with which of them it is.
pub fn tc(meaning: &str, words: &'static str) -> &'static str {
    WORDS.tc(current(), meaning, words)
}

/// The same with values in it: `{name}` in the words is where they go.
pub fn fill(words: &'static str, values: &[(&str, &str)]) -> String {
    craft_i18n::fmt(tl(words), values)
}

/// `Undo Move`. Other languages keep the two apart.
pub fn step_of(command: &str, step: &'static str) -> String {
    if current() == Lang::EN {
        format!("{command} {step}")
    } else {
        format!("{command}: {}", tl(step))
    }
}

/// Speaks a language from now on. One that is not there is English.
pub fn speak(id: &str) {
    let lang = if id == AUTO {
        WORDS.system_lang()
    } else {
        WORDS.from_code(id).unwrap_or(Lang::EN)
    };
    *CURRENT.lock().unwrap_or_else(PoisonError::into_inner) = lang;
}

/// The id of the language that is spoken.
pub fn spoken() -> &'static str {
    WORDS.code(current())
}

/// How the language that is spoken writes the start of the decimals.
pub fn decimal_mark() -> char {
    let id = spoken();
    if ["en", "hi", "ja", "ko", "zh"]
        .iter()
        .any(|with_point| id.starts_with(with_point))
    {
        '.'
    } else {
        ','
    }
}

/// Every language there is: its id, and its name in itself.
pub fn all() -> Vec<(&'static str, &'static str)> {
    let mut all: Vec<_> = WORDS
        .languages()
        .into_iter()
        .map(|lang| (WORDS.code(lang), WORDS.name(lang)))
        .collect();
    all.sort_by_key(|(_, name)| name.to_lowercase());
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_the_same_words() {
        assert_eq!(WORDS.check_all(), Vec::<String>::new());
        let words = |id: &str| -> Vec<String> {
            let file = format!(
                "{}/../../locales/{id}/boardcraft.tsv",
                env!("CARGO_MANIFEST_DIR")
            );
            let text = std::fs::read_to_string(file).unwrap();
            let rows = text.lines().filter(|line| !line.starts_with('#'));
            rows.map(|row| row.rsplit_once('\t').unwrap().0.to_owned())
                .collect()
        };
        let all = all();
        assert_eq!(all.len(), 30);
        for (id, _) in all {
            if id != "en" {
                assert_eq!(words(id), words("pt-pt"), "{id}");
            }
        }
    }
}
