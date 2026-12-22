//! Which words of a line are to be checked.

/// A word, and where it is in the line, in characters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

/// The words of a line that spelling has a say in. Capitals ("ABS"), single
/// letters, addresses, names of files and folders, and anything with a
/// digit are left out.
pub fn words(line: &str) -> Vec<Word> {
    let letters: Vec<char> = line.chars().collect();
    let mut words = Vec::new();
    let mut at = 0;
    while at < letters.len() {
        if letters[at].is_whitespace() {
            at += 1;
            continue;
        }
        let length = letters[at..]
            .iter()
            .take_while(|c| !c.is_whitespace())
            .count();
        let between_spaces = &letters[at..at + length];
        if !is_address(between_spaces) {
            words_in(between_spaces, at, &mut words);
        }
        at += length;
    }
    words
}

fn words_in(letters: &[char], offset: usize, words: &mut Vec<Word>) {
    let is_part = |at: usize| {
        let Some(&c) = letters.get(at) else {
            return false;
        };
        let has_letters = |at: usize| letters.get(at).is_some_and(|c| c.is_alphabetic());
        c.is_alphanumeric()
            || c == '_'
            || is_loose_accent(c)
            || matches!(c, '\'' | '\u{2019}' | '-') && at > 0 && {
                has_letters(at - 1) && has_letters(at + 1)
            }
    };
    let mut at = 0;
    while at < letters.len() {
        let length = (at..letters.len()).take_while(|at| is_part(*at)).count();
        if length == 0 {
            at += 1;
            continue;
        }
        let word = &letters[at..at + length];
        if is_judged(word) {
            words.push(Word {
                start: offset + at,
                end: offset + at + length,
                text: word.iter().collect(),
            });
        }
        at += length;
    }
}

/// An accent on its own, after its letter, as some programs write them.
fn is_loose_accent(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

fn is_judged(word: &[char]) -> bool {
    // Letters of alphabets that none of the languages has.
    let is_ours = |c: &char| {
        c.is_alphabetic() && (*c < '\u{250}' || ('\u{1e00}'..'\u{1f00}').contains(c))
            || matches!(c, '\'' | '\u{2019}' | '-')
    };
    if word.len() < 2 || !word.iter().all(is_ours) {
        return false;
    }
    // "PDFs" is as much in capitals as "PDF".
    let stem = match word {
        [stem @ .., 's'] if stem.len() > 1 => stem,
        _ => word,
    };
    stem.iter().any(|c| c.is_lowercase())
}

/// An address of the web or of mail, a file or a folder. `text` has no
/// spaces.
fn is_address(text: &[char]) -> bool {
    let whole: String = text.iter().collect();
    let text = whole.trim_matches(|c: char| !c.is_alphanumeric() && !matches!(c, '/' | '\\' | '~'));
    if text.contains("://")
        || text.contains(['@', '\\'])
        || text.starts_with(['/', '~'])
        || text.to_lowercase().starts_with("www.")
        // One slash is "and/or".
        || text.matches('/').count() > 1
    {
        return true;
    }
    // "photo.jpg", "site.pt", but not a full stop without a space after it.
    text.rsplit_once('.').is_some_and(|(name, end)| {
        !name.is_empty()
            && (1..=4).contains(&end.len())
            && end
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    })
}
