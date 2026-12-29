//! Units of length, volume and weight, and from one to another.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Length,
    Volume,
    /// Mass, and what it weighs on Earth.
    Weight,
}

impl Kind {
    pub const ALL: [Self; 3] = [Self::Length, Self::Volume, Self::Weight];

    pub fn units(self) -> impl Iterator<Item = &'static Unit> {
        UNITS.iter().filter(move |unit| unit.kind == self)
    }

    /// The unit to start from.
    pub fn usual(self) -> &'static Unit {
        let sign = match self {
            Self::Length => "mm",
            Self::Volume => "l",
            Self::Weight => "kg",
        };
        self.units()
            .find(|unit| unit.sign == sign)
            .unwrap_or(&UNITS[0])
    }
}

#[derive(Debug, PartialEq)]
pub struct Unit {
    /// How it is written, the same in every language.
    pub sign: &'static str,
    pub kind: Kind,
    /// In metres, cubic metres or kilograms.
    size: f64,
}

const fn unit(sign: &'static str, kind: Kind, size: f64) -> Unit {
    Unit { sign, kind, size }
}

const INCH: f64 = 0.0254;
const CUBIC_INCH: f64 = INCH * INCH * INCH;
const POUND: f64 = 0.453_592_37;
/// How hard the Earth pulls at a kilogram, in newtons.
const GRAVITY: f64 = 9.806_65;

#[rustfmt::skip]
const UNITS: [Unit; 32] = [
    unit("µm", Kind::Length, 1e-6),
    unit("mm", Kind::Length, 1e-3),
    unit("cm", Kind::Length, 1e-2),
    unit("m", Kind::Length, 1.0),
    unit("km", Kind::Length, 1e3),
    unit("in", Kind::Length, INCH),
    unit("ft", Kind::Length, 12.0 * INCH),
    unit("yd", Kind::Length, 36.0 * INCH),
    unit("mi", Kind::Length, 63_360.0 * INCH),
    unit("mm³", Kind::Volume, 1e-9),
    unit("cm³", Kind::Volume, 1e-6),
    unit("ml", Kind::Volume, 1e-6),
    unit("cl", Kind::Volume, 1e-5),
    unit("dl", Kind::Volume, 1e-4),
    unit("l", Kind::Volume, 1e-3),
    unit("m³", Kind::Volume, 1.0),
    unit("in³", Kind::Volume, CUBIC_INCH),
    unit("ft³", Kind::Volume, 1728.0 * CUBIC_INCH),
    unit("fl oz (US)", Kind::Volume, 231.0 / 128.0 * CUBIC_INCH),
    unit("pt (US)", Kind::Volume, 231.0 / 8.0 * CUBIC_INCH),
    unit("gal (US)", Kind::Volume, 231.0 * CUBIC_INCH),
    unit("gal (UK)", Kind::Volume, 4.546_09e-3),
    unit("mg", Kind::Weight, 1e-6),
    unit("g", Kind::Weight, 1e-3),
    unit("kg", Kind::Weight, 1.0),
    unit("t", Kind::Weight, 1e3),
    unit("oz", Kind::Weight, POUND / 16.0),
    unit("lb", Kind::Weight, POUND),
    unit("st", Kind::Weight, 14.0 * POUND),
    unit("N", Kind::Weight, 1.0 / GRAVITY),
    unit("kN", Kind::Weight, 1e3 / GRAVITY),
    unit("kgf", Kind::Weight, 1.0),
];

impl Unit {
    /// Also as it is typed: `mm3` and `um`, and `gal (US)` without brackets.
    pub fn named(name: &str) -> Option<&'static Self> {
        let plain = |text: &str| {
            text.replace('³', "3")
                .replace(['µ', 'μ'], "u")
                .replace(['(', ')', ' '], "")
        };
        let name = plain(name);
        let mut all = UNITS.iter();
        let is_same = |unit: &&Self| plain(unit.sign) == name;
        all.find(is_same).or_else(|| {
            let mut all = UNITS.iter();
            all.find(|unit| plain(unit.sign).eq_ignore_ascii_case(&name))
        })
    }

    /// How many of `to` this many are. They have to be of one kind. Eight
    /// digits are more than anybody measures, and hide how computers count.
    pub fn into(&self, amount: f64, to: &Self) -> f64 {
        if self == to {
            return amount;
        }
        let exact = amount * (self.size / to.size);
        format!("{exact:.7e}").parse().unwrap_or(exact)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(amount: f64, from: &str, to: &str) -> f64 {
        let [from, to] = [from, to].map(|name| Unit::named(name).unwrap());
        assert_eq!(from.kind, to.kind);
        from.into(amount, to)
    }

    #[test]
    fn one_unit_becomes_another() {
        assert_eq!(turn(1.0, "in", "mm"), 25.4);
        assert_eq!(turn(1.0, "mi", "km"), 1.609_344);
        assert_eq!(turn(3.0, "ft", "yd"), 1.0);
        assert_eq!(turn(250.0, "um", "mm"), 0.25);
        assert_eq!(turn(1.0, "l", "cm3"), 1000.0);
        assert_eq!(turn(1.0, "m3", "l"), 1000.0);
        assert_eq!(turn(1.0, "gal us", "l"), 3.785_411_8);
        assert_eq!(turn(1.0, "gal (US)", "fl oz (US)"), 128.0);
        assert_eq!(turn(1.0, "lb", "g"), 453.592_37);
        assert_eq!(turn(1.0, "st", "lb"), 14.0);
        assert_eq!(turn(2.0, "kg", "N"), 19.6133);
        assert_eq!(turn(0.0, "kg", "lb"), 0.0);
        assert_eq!(turn(-4.0, "cm", "mm"), -40.0);
    }

    #[test]
    fn every_unit_is_found_by_its_own_name() {
        for unit in &UNITS {
            assert_eq!(Unit::named(unit.sign), Some(unit));
        }
        // Large and small letters matter only where they tell units apart.
        assert_eq!(Unit::named("MM").unwrap().sign, "mm");
        assert_eq!(Unit::named("n").unwrap().sign, "N");
        assert_eq!(Unit::named("parsec"), None);
        for kind in Kind::ALL {
            assert_eq!(kind.usual().kind, kind);
        }
    }
}
