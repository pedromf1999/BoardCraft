//! How a layer mixes with what is below it. The formulas are those of the
//! W3C's "Compositing and Blending", which every painting program shares.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Blend {
    #[default]
    Normal,
    Darken,
    Multiply,
    ColorBurn,
    LinearBurn,
    Lighten,
    Screen,
    ColorDodge,
    Add,
    Overlay,
    SoftLight,
    HardLight,
    Difference,
    Hue,
    Saturation,
    Color,
    Luminosity,
}

type Rgb = [f32; 3];

impl Blend {
    /// In the order of menus: those that darken, those that lighten, those
    /// that do both, and those that only change a part of the colour.
    pub const GROUPS: [&'static [Self]; 5] = [
        &[Self::Normal],
        &[
            Self::Darken,
            Self::Multiply,
            Self::ColorBurn,
            Self::LinearBurn,
        ],
        &[Self::Lighten, Self::Screen, Self::ColorDodge, Self::Add],
        &[
            Self::Overlay,
            Self::SoftLight,
            Self::HardLight,
            Self::Difference,
        ],
        &[Self::Hue, Self::Saturation, Self::Color, Self::Luminosity],
    ];

    pub fn all() -> impl Iterator<Item = Self> {
        Self::GROUPS.into_iter().flatten().copied()
    }

    /// In the file.
    pub fn id(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Darken => "darken",
            Self::Multiply => "multiply",
            Self::ColorBurn => "color-burn",
            Self::LinearBurn => "linear-burn",
            Self::Lighten => "lighten",
            Self::Screen => "screen",
            Self::ColorDodge => "color-dodge",
            Self::Add => "add",
            Self::Overlay => "overlay",
            Self::SoftLight => "soft-light",
            Self::HardLight => "hard-light",
            Self::Difference => "difference",
            Self::Hue => "hue",
            Self::Saturation => "saturation",
            Self::Color => "color",
            Self::Luminosity => "luminosity",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::all().find(|blend| blend.id() == id)
    }

    /// The colour where both are solid: `back` is below, `own` on top.
    pub fn mix(self, back: Rgb, own: Rgb) -> Rgb {
        let each = |mix: fn(f32, f32) -> f32| {
            [
                mix(back[0], own[0]),
                mix(back[1], own[1]),
                mix(back[2], own[2]),
            ]
        };
        match self {
            Self::Normal => own,
            Self::Darken => each(f32::min),
            Self::Multiply => each(|b, s| b * s),
            Self::ColorBurn => each(burn),
            Self::LinearBurn => each(|b, s| (b + s - 1.0).max(0.0)),
            Self::Lighten => each(f32::max),
            Self::Screen => each(screen),
            Self::ColorDodge => each(dodge),
            Self::Add => each(|b, s| (b + s).min(1.0)),
            Self::Overlay => each(|b, s| hard(s, b)),
            Self::SoftLight => each(soft),
            Self::HardLight => each(hard),
            Self::Difference => each(|b, s| (b - s).abs()),
            Self::Hue => with_light(with_saturation(own, saturation(back)), light(back)),
            Self::Saturation => with_light(with_saturation(back, saturation(own)), light(back)),
            Self::Color => with_light(own, light(back)),
            Self::Luminosity => with_light(back, light(own)),
        }
    }
}

fn screen(b: f32, s: f32) -> f32 {
    b + s - b * s
}

fn hard(b: f32, s: f32) -> f32 {
    if s <= 0.5 {
        b * 2.0 * s
    } else {
        screen(b, 2.0 * s - 1.0)
    }
}

fn dodge(b: f32, s: f32) -> f32 {
    if b <= 0.0 {
        0.0
    } else if s >= 1.0 {
        1.0
    } else {
        (b / (1.0 - s)).min(1.0)
    }
}

fn burn(b: f32, s: f32) -> f32 {
    if b >= 1.0 {
        1.0
    } else if s <= 0.0 {
        0.0
    } else {
        1.0 - ((1.0 - b) / s).min(1.0)
    }
}

fn soft(b: f32, s: f32) -> f32 {
    if s <= 0.5 {
        b - (1.0 - 2.0 * s) * b * (1.0 - b)
    } else {
        let d = if b <= 0.25 {
            ((16.0 * b - 12.0) * b + 4.0) * b
        } else {
            b.sqrt()
        };
        b + (2.0 * s - 1.0) * (d - b)
    }
}

fn light([r, g, b]: Rgb) -> f32 {
    0.3 * r + 0.59 * g + 0.11 * b
}

fn saturation([r, g, b]: Rgb) -> f32 {
    r.max(g).max(b) - r.min(g).min(b)
}

fn with_light(color: Rgb, wanted: f32) -> Rgb {
    let by = wanted - light(color);
    let color = color.map(|part| part + by);
    let (now, [r, g, b]) = (light(color), color);
    let (least, most) = (r.min(g).min(b), r.max(g).max(b));
    let mut color = color;
    if least < 0.0 {
        color = color.map(|part| now + (part - now) * now / (now - least));
    }
    if most > 1.0 {
        color = color.map(|part| now + (part - now) * (1.0 - now) / (most - now));
    }
    color
}

fn with_saturation(color: Rgb, wanted: f32) -> Rgb {
    let [r, g, b] = color;
    let least = r.min(g).min(b);
    let range = saturation(color);
    if range <= 0.0 {
        return [0.0; 3];
    }
    color.map(|part| (part - least) * wanted / range)
}
