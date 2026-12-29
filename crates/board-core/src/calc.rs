//! A calculator: the keys of a pocket calculator, percentages, and the rule
//! of three.

/// What a key of the calculator does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Digit(u8),
    Point,
    Do(Sum),
    Equals,
    Percent,
    /// From plus to minus and back.
    Sign,
    Back,
    /// The last number only.
    ClearEntry,
    Clear,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sum {
    Add,
    Subtract,
    Multiply,
    Divide,
}

impl Sum {
    pub const fn sign(self) -> char {
        match self {
            Self::Add => '+',
            Self::Subtract => '−',
            Self::Multiply => '×',
            Self::Divide => '÷',
        }
    }

    fn of(self, a: f64, b: f64) -> f64 {
        match self {
            Self::Add => a + b,
            Self::Subtract => a - b,
            Self::Multiply => a * b,
            Self::Divide => a / b,
        }
    }
}

impl Key {
    /// The key that writes a letter, on any keyboard.
    pub fn of_letter(letter: char) -> Option<Self> {
        Some(match letter {
            '0'..='9' => Self::Digit(letter.to_digit(10)? as u8),
            '.' | ',' => Self::Point,
            '+' => Self::Do(Sum::Add),
            '-' | '−' => Self::Do(Sum::Subtract),
            '*' | '×' | 'x' | 'X' => Self::Do(Sum::Multiply),
            '/' | '÷' | ':' => Self::Do(Sum::Divide),
            '=' => Self::Equals,
            '%' => Self::Percent,
            _ => return None,
        })
    }
}

/// More digits than these are not kept by the numbers it reckons with.
const DIGITS: usize = 15;

/// A calculator that does one thing after the other, as they are pressed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Calculator {
    /// The number being typed, with a point.
    typed: Option<String>,
    /// The number that shows when none is being typed.
    value: f64,
    /// What waits for the next number.
    waiting: Option<(f64, Sum)>,
    /// What another `=` does again.
    again: Option<(Sum, f64)>,
    /// What led to the result.
    before: String,
}

impl Calculator {
    /// The number on the display. Not finite after a division by zero.
    pub fn value(&self) -> f64 {
        let typed = self.typed.as_ref().map(|typed| typed.parse());
        typed.map_or(self.value, |typed| typed.unwrap_or(0.0))
    }

    /// The display, with a point.
    pub fn shown(&self) -> String {
        self.typed.clone().unwrap_or_else(|| written(self.value))
    }

    /// The line above it, with points: `12 + 3 =`
    pub fn line(&self) -> String {
        match self.waiting {
            Some((number, sum)) => format!("{} {}", written(number), sum.sign()),
            None => self.before.clone(),
        }
    }

    /// Puts a whole number on the display, as if it was typed.
    pub fn put(&mut self, number: f64) {
        self.start_over_after_error();
        if self.waiting.is_none() {
            self.before.clear();
        }
        self.typed = Some(written(number)).filter(|text| text.parse::<f64>().is_ok());
        self.value = number;
    }

    fn start_over_after_error(&mut self) {
        if !self.value().is_finite() {
            *self = Self::default();
        }
    }

    pub fn press(&mut self, key: Key) {
        self.start_over_after_error();
        match key {
            Key::Digit(digit) => {
                let typed = self.typing();
                if typed.chars().filter(char::is_ascii_digit).count() < DIGITS {
                    if typed == "0" || typed == "-0" {
                        typed.pop();
                    }
                    typed.push(char::from(b'0' + digit.min(9)));
                }
            }
            Key::Point => {
                let typed = self.typing();
                if !typed.contains(['.', 'e']) {
                    typed.push('.');
                }
            }
            Key::Sign => match &mut self.typed {
                Some(typed) => match typed.strip_prefix('-') {
                    Some(rest) => *typed = rest.to_owned(),
                    None => typed.insert(0, '-'),
                },
                None => self.value = -self.value,
            },
            Key::Back => {
                if let Some(typed) = &mut self.typed {
                    typed.pop();
                    if typed.is_empty() || typed == "-" {
                        "0".clone_into(typed);
                    }
                }
            }
            Key::ClearEntry => self.typed = Some("0".to_owned()),
            Key::Clear => *self = Self::default(),
            Key::Percent => {
                // 200 + 10 % is 10 % of 200; elsewhere it is a hundredth.
                let whole = match self.waiting {
                    Some((number, Sum::Add | Sum::Subtract)) => number,
                    _ => 1.0,
                };
                self.value = part_of(self.value(), whole);
                self.typed = None;
                self.is_ready();
            }
            Key::Do(sum) => {
                let is_new = self.typed.is_some() || self.waiting.is_none();
                let number = match self.waiting {
                    // Another sign right after the first is a change of mind.
                    Some((number, _)) if !is_new => number,
                    Some((number, waiting)) => waiting.of(number, self.value()),
                    None => self.value(),
                };
                self.show(number);
                self.waiting = number.is_finite().then_some((number, sum));
                self.again = None;
            }
            Key::Equals => {
                let number = self.value();
                let (first, sum, second) = match (self.waiting, self.again) {
                    (Some((first, sum)), _) => (first, sum, number),
                    (None, Some((sum, second))) => (number, sum, second),
                    (None, None) => {
                        self.show(number);
                        return;
                    }
                };
                self.before = format!("{} {} {} =", written(first), sum.sign(), written(second));
                self.waiting = None;
                self.again = Some((sum, second));
                self.show(sum.of(first, second));
            }
        }
    }

    /// A number that was not typed counts like one that was: `5 + 10 % +`.
    fn is_ready(&mut self) {
        if self.waiting.is_some() {
            self.typed = Some(written(self.value));
        }
    }

    fn show(&mut self, number: f64) {
        self.value = number;
        self.typed = None;
    }

    fn typing(&mut self) -> &mut String {
        if self.typed.is_none() && self.waiting.is_none() {
            self.before.clear();
            self.again = None;
        }
        self.typed.get_or_insert_with(|| "0".to_owned())
    }
}

/// `15 % of 200`
pub fn part_of(percent: f64, whole: f64) -> f64 {
    whole * percent / 100.0
}

/// How many percent of `whole` a part is.
pub fn share_of(part: f64, whole: f64) -> f64 {
    part / whole * 100.0
}

/// How many percent more or less `to` is than `from`.
pub fn change(from: f64, to: f64) -> f64 {
    (to - from) / from.abs() * 100.0
}

/// The rule of three: `a` is to `b` as `c` is to the result. In an inverse
/// one, more of the first is less of the second.
pub fn rule_of_three(a: f64, b: f64, c: f64, is_inverse: bool) -> f64 {
    if is_inverse { a * b / c } else { b * c / a }
}

/// A number as people read it, with a point, without the traces of how a
/// computer keeps it: 0.1 + 0.2 is 0.3.
pub fn written(number: f64) -> String {
    let rounded: f64 = format!("{number:.11e}").parse().unwrap_or(number);
    if rounded == 0.0 {
        return "0".to_owned();
    }
    if rounded.is_finite() && !(1e-9..1e15).contains(&rounded.abs()) {
        return format!("{rounded:e}");
    }
    rounded.to_string()
}

/// Reads a number with a point or a comma, and with thousands apart.
pub fn read(text: &str) -> Option<f64> {
    let text = text.trim().replace('−', "-");
    let mut plain: String = text
        .chars()
        .filter(|letter| !letter.is_whitespace() && !matches!(letter, '\'' | '’'))
        .collect();
    let last = plain.rfind(['.', ',']);
    if let Some(last) = last {
        let mark = plain[last..].chars().next()?;
        // Twice the same one is between thousands.
        let is_decimal = plain.matches(mark).count() == 1;
        let whole: String = plain[..last]
            .chars()
            .filter(|letter| !matches!(letter, '.' | ','))
            .collect();
        let rest = &plain[last + 1..];
        plain = format!("{whole}{}{rest}", if is_decimal { "." } else { "" });
    }
    let is_number = plain.contains(|letter: char| letter.is_ascii_digit())
        && plain
            .chars()
            .all(|letter| letter.is_ascii_digit() || matches!(letter, '.' | '-' | '+' | 'e' | 'E'));
    let number: f64 = plain.parse().ok().filter(|_| is_number)?;
    number.is_finite().then_some(number)
}
