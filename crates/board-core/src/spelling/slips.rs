//! Common slips of the keyboard and the memory, corrected while writing.
//!
//! The lists are our own. Each line has the slip and what was meant. A slip
//! that is a word of its own in either language is never touched, whatever
//! the lists say.

const PORTUGUESE: &str = include_str!("slips/pt.txt");
const BRAZIL: &str = include_str!("slips/pt-br.txt");
const PORTUGAL: &str = include_str!("slips/pt-pt.txt");
const ENGLISH: &str = include_str!("slips/en.txt");
const SPANISH: &str = include_str!("slips/es.txt");
const FRENCH: &str = include_str!("slips/fr.txt");
const GERMAN: &str = include_str!("slips/de.txt");
const ITALIAN: &str = include_str!("slips/it.txt");

fn lists(language: &str) -> &'static [&'static str] {
    match language {
        "pt-pt" => &[PORTUGAL, PORTUGUESE],
        "pt-br" => &[BRAZIL, PORTUGUESE],
        "en" => &[ENGLISH],
        "es" => &[SPANISH],
        "fr" => &[FRENCH],
        "de" => &[GERMAN],
        "it" => &[ITALIAN],
        _ => &[],
    }
}

pub fn meant(language: &str, slip: &str) -> Option<&'static str> {
    lists(language)
        .iter()
        .flat_map(|list| list.lines())
        .filter_map(|line| line.split_once(' '))
        .find_map(|(wrong, right)| (wrong == slip).then_some(right))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spelling::LANGUAGES;

    /// A slip twice in a list, or a line that is not a pair, is a mistake
    /// in the list that nobody would notice.
    #[test]
    fn every_slip_has_one_meaning() {
        for language in LANGUAGES {
            let mut seen = std::collections::HashSet::new();
            for line in lists(language.id).iter().flat_map(|list| list.lines()) {
                let (wrong, right) = line.split_once(' ').expect(line);
                assert!(!right.is_empty() && wrong != right, "{line}");
                assert_eq!(wrong, wrong.to_lowercase());
                assert!(seen.insert(wrong), "{}: {wrong} twice", language.id);
            }
            assert!(!seen.is_empty());
        }
    }
}
