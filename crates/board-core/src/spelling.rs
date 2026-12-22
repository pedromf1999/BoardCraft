//! Spelling in up to two languages at once: a word is right when either
//! knows it, because notes mix them.

mod languages;
mod slips;
mod words;

pub use languages::{File, LANGUAGES, Language, Source, language};
pub use words::{Word, words};

use std::collections::HashSet;
use std::sync::Arc;

use craft_proof::affix::AffixDict;

use crate::find::folded;

/// How many words the menu offers.
const SUGGESTIONS: usize = 7;

/// The words of one language. English is two lists, because British and
/// American spelling are both right.
pub struct Dictionary(Vec<AffixDict>);

impl Dictionary {
    /// Reads pairs of files: the rules and the words.
    pub fn read(files: &[(&[u8], &[u8])]) -> Result<Self, String> {
        let lists = files.iter().map(|(rules, words)| {
            let (rules, words) = craft_proof::hunspell::decode(rules, words)?;
            AffixDict::from_hunspell(&rules, &words, &[])
        });
        Ok(Self(lists.collect::<Result<_, _>>()?))
    }

    fn knows(&self, word: &str) -> bool {
        // "ok" and "Pdf" are only known in capitals.
        let is_small = !word.chars().skip(1).any(char::is_uppercase);
        let capitals = is_small.then(|| word.to_uppercase());
        self.0.iter().any(|list| {
            list.check(word) || capitals.as_ref().is_some_and(|word| list.contains(word))
        })
    }
}

/// The languages in use, and the user's own words.
pub struct Speller {
    languages: Vec<(&'static Language, Arc<Dictionary>)>,
    /// In small letters.
    own: HashSet<String>,
}

impl Speller {
    pub fn new(
        languages: Vec<(&'static Language, Arc<Dictionary>)>,
        own: impl IntoIterator<Item = String>,
    ) -> Self {
        let own = own.into_iter().map(|word| word.to_lowercase()).collect();
        Self { languages, own }
    }

    pub fn add(&mut self, word: &str) {
        self.own.insert(word.to_lowercase());
    }

    pub fn knows(&self, word: &str) -> bool {
        let word = word.replace('\u{2019}', "'");
        if self.knows_whole(&word) {
            return true;
        }
        // The lists have few words with a hyphen or apostrophe, so their
        // parts count: "porta-retratos", "Pedro's", "d'água".
        if word.contains('-') {
            return word
                .split('-')
                .all(|part| part.chars().count() < 2 || self.knows(part));
        }
        match word.split_once('\'') {
            Some((name, "s" | "S")) => self.knows_whole(name),
            Some((first, rest)) if first.chars().count() == 1 => self.knows_whole(rest),
            _ => false,
        }
    }

    fn knows_whole(&self, word: &str) -> bool {
        self.own.contains(&word.to_lowercase())
            || self.languages.iter().any(|(_, list)| list.knows(word))
    }

    /// Better words for one that is not known, the best first. `line` is
    /// the text around it, which tells the language.
    pub fn suggest(&self, word: &str, line: &str) -> Vec<String> {
        let others: Vec<Word> = words(line).into_iter().filter(|w| w.text != word).collect();
        let known: Vec<usize> = self
            .languages
            .iter()
            .map(|(_, list)| others.iter().filter(|w| list.knows(&w.text)).count())
            .collect();
        let plain = folded(word);
        let mut found: Vec<(bool, usize, u32, String)> = Vec::new();
        // What a common slip stands for is as sure as a missing accent.
        found.extend(self.correction(word).map(|meant| (false, 0, 0, meant)));
        for ((_, language), count) in self.languages.iter().zip(&known) {
            let rank = known.iter().filter(|other| *other > count).count();
            let words = language
                .0
                .iter()
                .flat_map(|list| list.suggest(word, SUGGESTIONS));
            for other in words {
                if !found.iter().any(|(.., known)| *known == other) {
                    // Only accents or capitals are missing.
                    let is_far = folded(&other) != plain;
                    found.push((is_far, rank, distance(word, &other), other));
                }
            }
        }
        found.sort_by_key(|(is_far, rank, distance, _)| (*is_far, *rank, *distance));
        found.truncate(SUGGESTIONS);
        found.into_iter().map(|(.., word)| word).collect()
    }

    /// What was meant by a common slip. Never for a word of any of the
    /// languages.
    pub fn correction(&self, word: &str) -> Option<String> {
        let small = word.to_lowercase();
        let meant = self
            .languages
            .iter()
            .find_map(|(language, _)| slips::meant(language.id, &small))?;
        if self.knows(word) || !meant.split(' ').all(|word| self.knows(word)) {
            return None;
        }
        Some(if word.starts_with(char::is_uppercase) {
            let mut letters = meant.chars();
            let first = letters.next()?;
            first.to_uppercase().chain(letters).collect()
        } else {
            meant.to_owned()
        })
    }
}

/// How far two words are from each other: 2 for each letter that is
/// different, missing, too much or swapped with the next, and 1 for an
/// accent.
fn distance(one: &str, other: &str) -> u32 {
    let letters = |word: &str| -> Vec<(char, String)> {
        let small = word.to_lowercase();
        small.chars().map(|c| (c, folded(&c.to_string()))).collect()
    };
    let (a, b) = (letters(one), letters(other));
    let width = b.len() + 1;
    let mut far = vec![0u32; (a.len() + 1) * width];
    for i in 0..=a.len() {
        for j in 0..=b.len() {
            let at = i * width + j;
            if i == 0 || j == 0 {
                far[at] = 2 * (i + j) as u32;
                continue;
            }
            let change = if a[i - 1].0 == b[j - 1].0 {
                0
            } else if a[i - 1].1 == b[j - 1].1 {
                1
            } else {
                2
            };
            let mut least = (far[at - width - 1] + change)
                .min(far[at - 1] + 2)
                .min(far[at - width] + 2);
            let is_swapped = i > 1 && j > 1 && a[i - 1].1 == b[j - 2].1 && a[i - 2].1 == b[j - 1].1;
            if is_swapped {
                least = least.min(far[at - 2 * width - 2] + 2);
            }
            far[at] = least;
        }
    }
    far[far.len() - 1]
}
