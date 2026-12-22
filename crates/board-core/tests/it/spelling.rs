use std::sync::Arc;

use board_core::layout::Place;
use board_core::spelling::{Dictionary, Speller, language, words};
use board_core::text::{Look, Text};
use board_core::typing::Typing;

const RULES: &[u8] = b"SET UTF-8\nTRY aeiosrntl\n";

fn speller(languages: &[(&str, &str)]) -> Speller {
    let read = |(id, words): &(&str, &str)| {
        let count = words.split_whitespace().count();
        let list = format!("{count}\n{}\n", words.replace(' ', "\n"));
        let dictionary = Dictionary::read(&[(RULES, list.as_bytes())]).expect("words are read");
        (language(id).expect("a language"), Arc::new(dictionary))
    };
    Speller::new(languages.iter().map(read).collect(), Vec::new())
}

fn checked(line: &str) -> Vec<String> {
    words(line).into_iter().map(|word| word.text).collect()
}

#[test]
fn only_real_words_are_checked() {
    assert_eq!(checked("Olá, (mundo)! e/ou"), ["Olá", "mundo", "ou"]);
    assert_eq!(checked("fazê-lo - 'don’t'"), ["fazê-lo", "don’t"]);
    assert_eq!(checked("O ABS e os PDFs de A a B"), ["os", "de"]);
    assert_eq!(checked("M4 v2.1 10mm um_nome"), Vec::<String>::new());
    let addresses = "www.site.pt https://a.b/c eu@casa.pt foto.jpg, (site.com) \
        C:\\Casa\\nova src/lib/coisa ~/pasta";
    assert_eq!(checked(addresses), Vec::<String>::new());
    // A full stop without a space after it is not a file.
    assert_eq!(checked("acabou.Depois"), ["acabou", "Depois"]);
    assert_eq!(checked("Привет 你好 olá"), ["olá"]);
}

#[test]
fn places_count_characters() {
    let words = words("é não");
    assert_eq!((words[0].start, words[0].end), (2, 5));
}

#[test]
fn a_word_is_right_in_either_language() {
    let mut speller = speller(&[("pt-pt", "casa água Lisboa retrato OK"), ("en", "house")]);
    for word in [
        "casa", "Casa", "house", "Lisboa", "ok", "Ok", "Casa's", "d'água",
    ] {
        assert!(speller.knows(word), "{word}");
    }
    assert!(speller.knows("casa-retrato"));
    for word in ["lisboa", "cassa", "casa-cassa", "cassa's"] {
        assert!(!speller.knows(word), "{word}");
    }
    speller.add("Cassa");
    assert!(speller.knows("cassa"));
}

#[test]
fn missing_accents_come_first_then_the_language_of_the_line() {
    let speller = speller(&[
        ("pt-pt", "carta cartas está uma"),
        ("en", "cart carts this is"),
    ]);
    assert_eq!(speller.suggest("esta", "")[0], "está");
    assert_eq!(speller.suggest("cartt", "uma cartt está")[0], "carta");
    assert_eq!(speller.suggest("cartt", "this is cartt")[0], "cart");
    // Alone in its line, the closest one wins, whatever its language.
    assert_eq!(speller.suggest("thiss", "")[0], "this");
}

#[test]
fn only_slips_that_are_no_word_are_corrected() {
    let portuguese = ("pt-pt", "não também");
    let both = speller(&[portuguese, ("en", "the")]);
    assert_eq!(both.correction("nao").as_deref(), Some("não"));
    assert_eq!(both.correction("Tambem").as_deref(), Some("Também"));
    assert_eq!(both.correction("teh").as_deref(), Some("the"));
    assert_eq!(both.correction("casa"), None);
    // Somebody's name, or a word of the other language.
    let other = speller(&[portuguese, ("en", "nao the")]);
    assert_eq!(other.correction("nao"), None);
    // English slips are not looked for in a Portuguese note.
    assert_eq!(speller(&[portuguese]).correction("teh"), None);
}

#[test]
fn a_replaced_word_keeps_its_look_and_the_cursor() {
    let mut note = Typing::new(Text::plain("eu nao sei", &Look::default()));
    note.select(Place::new(0, 3), Place::new(0, 6));
    note.restyle(|look| look.italic = true);
    note.put_cursor(Place::new(0, 7), false);
    note.replace_word(0, 3, 6, "nunca");
    assert_eq!(note.text().to_plain().trim_end(), "eu nunca sei");
    assert_eq!(note.cursor(), Place::new(0, 9));
    let line = note.text().lines().next().expect("a line");
    let italic: Vec<&str> = line
        .runs
        .iter()
        .filter(|run| run.look.italic)
        .map(|run| run.text.as_str())
        .collect();
    assert_eq!(italic, ["nunca"]);
    // Ctrl+Z brings back what was written.
    assert!(note.undo());
    assert_eq!(note.text().to_plain().trim_end(), "eu nao sei");
}
