use board_core::calc::{Calculator, Key, change, part_of, read, rule_of_three, share_of, written};

fn pressed(keys: &str) -> Calculator {
    let mut calculator = Calculator::default();
    for letter in keys.chars().filter(|letter| *letter != ' ') {
        calculator.press(match letter {
            '<' => Key::Back,
            'C' => Key::Clear,
            'E' => Key::ClearEntry,
            '~' => Key::Sign,
            letter => Key::of_letter(letter).unwrap(),
        });
    }
    calculator
}

fn shown(keys: &str) -> String {
    pressed(keys).shown()
}

#[test]
fn it_does_one_thing_after_the_other() {
    assert_eq!(shown(""), "0");
    assert_eq!(shown("12"), "12");
    assert_eq!(shown("007"), "7");
    assert_eq!(shown("2+3="), "5");
    assert_eq!(shown("2+3*4="), "20");
    assert_eq!(shown("2+3*"), "5");
    assert_eq!(shown("0,1+0.2="), "0.3");
    assert_eq!(shown("1/3*3="), "1");
    assert_eq!(shown("10/4="), "2.5");
    assert_eq!(shown("5-8="), "-3");
    // The last sign counts, and a result goes on.
    assert_eq!(shown("6+-*2="), "12");
    assert_eq!(shown("6+2=*2="), "16");
    // A new number after a result is a new sum.
    assert_eq!(shown("6+2=7+1="), "8");
    assert_eq!(shown("6+2=7="), "7");
    // Again and again.
    assert_eq!(shown("2+3==="), "11");
    // With no second number, the first is taken twice.
    assert_eq!(shown("6*="), "36");
}

#[test]
fn what_was_typed_can_be_mended() {
    assert_eq!(shown("123<"), "12");
    assert_eq!(shown("1<<"), "0");
    assert_eq!(shown("1.."), "1.");
    assert_eq!(shown("1.5.2"), "1.52");
    assert_eq!(shown("5~"), "-5");
    assert_eq!(shown("5~~"), "5");
    assert_eq!(shown("5~<7"), "7");
    assert_eq!(shown("8+5E2="), "10");
    assert_eq!(shown("8+5C2="), "2");
    assert_eq!(shown("2+3=~"), "-5");
    assert_eq!(shown("1234567890123456789"), "123456789012345");
    // A result is not taken apart.
    assert_eq!(shown("12+3=<"), "15");
}

#[test]
fn a_percentage_is_of_the_number_before() {
    assert_eq!(shown("200+10%="), "220");
    assert_eq!(shown("200-10%="), "180");
    assert_eq!(shown("200*10%="), "20");
    assert_eq!(shown("50%"), "0.5");
    assert_eq!(shown("200+10%+5="), "225");
}

#[test]
fn a_division_by_zero_is_no_number_and_does_no_harm() {
    let mut calculator = pressed("5/0=");
    assert!(!calculator.value().is_finite());
    calculator.press(Key::Digit(4));
    assert_eq!(calculator.shown(), "4");
    assert!(!pressed("5/0+").value().is_finite());
    assert_eq!(shown("5/0+3"), "3");
}

#[test]
fn the_line_says_what_was_done() {
    assert_eq!(pressed("12+").line(), "12 +");
    assert_eq!(pressed("12+3").line(), "12 +");
    assert_eq!(pressed("12+3=").line(), "12 + 3 =");
    assert_eq!(pressed("12+3=4").line(), "");
    let mut calculator = pressed("12+");
    calculator.put(0.5);
    calculator.press(Key::Equals);
    assert_eq!(calculator.shown(), "12.5");
}

#[test]
fn percentages_and_the_rule_of_three() {
    assert_eq!(part_of(15.0, 200.0), 30.0);
    assert_eq!(share_of(30.0, 200.0), 15.0);
    assert_eq!(change(80.0, 100.0), 25.0);
    assert_eq!(change(-80.0, -100.0), -25.0);
    // 3 m cost 12, so 5 m cost 20.
    assert_eq!(rule_of_three(3.0, 12.0, 5.0, false), 20.0);
    // 4 people take 6 days, so 8 take 3.
    assert_eq!(rule_of_three(4.0, 6.0, 8.0, true), 3.0);
    assert!(!rule_of_three(0.0, 6.0, 8.0, false).is_finite());
}

#[test]
fn numbers_are_read_and_written_as_people_do() {
    for (text, number) in [
        ("12,5", 12.5),
        ("12.5", 12.5),
        (" 1 234,5 ", 1234.5),
        ("1.234,5", 1234.5),
        ("1,234.5", 1234.5),
        ("1.234.567", 1_234_567.0),
        ("−3", -3.0),
        (",5", 0.5),
        ("7,", 7.0),
    ] {
        assert_eq!(read(text), Some(number), "{text}");
    }
    for text in ["", "-", "abc", "1a", "inf", "NaN", "1-2", ","] {
        assert_eq!(read(text), None, "{text}");
    }
    assert_eq!(written(1.0 / 3.0), "0.333333333333");
    assert_eq!(written(-0.0), "0");
    assert_eq!(written(123_456_789_012.0), "123456789012");
    assert_eq!(written(2e20), "2e20");
}
