//! Points, rectangles and transforms, all in `f64`. A real board reaches
//! tens of thousands of millions of units, where `f32` moves in steps of
//! thousands.

/// A point, or a distance in x and y. y points down, as on a screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }

    /// The point a fraction `t` of the way from here to `other`.
    pub fn towards(self, other: Self, t: f64) -> Self {
        Self::new(
            self.x + (other.x - self.x) * t,
            self.y + (other.y - self.y) * t,
        )
    }
}

/// A rectangle with its sides along the axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Rect {
    pub const fn new(left: f64, top: f64, right: f64, bottom: f64) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub fn from_size(left: f64, top: f64, width: f64, height: f64) -> Self {
        Self::new(left, top, left + width, top + height)
    }

    /// The smallest rectangle around the points, or `None` without points.
    pub fn around(points: impl IntoIterator<Item = Point>) -> Option<Self> {
        points
            .into_iter()
            .map(|p| Self::new(p.x, p.y, p.x, p.y))
            .reduce(Self::union)
    }

    pub fn width(&self) -> f64 {
        self.right - self.left
    }

    pub fn height(&self) -> f64 {
        self.bottom - self.top
    }

    pub fn center(&self) -> Point {
        Point::new(
            f64::midpoint(self.left, self.right),
            f64::midpoint(self.top, self.bottom),
        )
    }

    /// Clockwise from the top left.
    pub fn corners(&self) -> [Point; 4] {
        [
            Point::new(self.left, self.top),
            Point::new(self.right, self.top),
            Point::new(self.right, self.bottom),
            Point::new(self.left, self.bottom),
        ]
    }

    pub fn holds(&self, at: Point) -> bool {
        at.x >= self.left && at.x <= self.right && at.y >= self.top && at.y <= self.bottom
    }

    pub fn union(self, other: Self) -> Self {
        Self::new(
            self.left.min(other.left),
            self.top.min(other.top),
            self.right.max(other.right),
            self.bottom.max(other.bottom),
        )
    }

    /// The part both share, or `None` when they do not touch.
    pub fn intersect(self, other: Self) -> Option<Self> {
        let both = Self::new(
            self.left.max(other.left),
            self.top.max(other.top),
            self.right.min(other.right),
            self.bottom.min(other.bottom),
        );
        (both.left <= both.right && both.top <= both.bottom).then_some(both)
    }

    pub fn grown(self, by: f64) -> Self {
        Self::new(
            self.left - by,
            self.top - by,
            self.right + by,
            self.bottom + by,
        )
    }

    pub fn is_finite(&self) -> bool {
        self.left.is_finite()
            && self.top.is_finite()
            && self.right.is_finite()
            && self.bottom.is_finite()
    }
}

/// Maps one coordinate system to another:
/// `(a x + c y + x0, b x + d y + y0)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub x0: f64,
    pub y0: f64,
}

impl Transform {
    pub const IDENTITY: Self = Self {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        x0: 0.0,
        y0: 0.0,
    };

    /// An element's own coordinates to its parent's. The flip and the
    /// stretch come after the rotation: `docs/FILE-FORMAT.md` §3.2.
    pub fn of_element(
        position: Point,
        scale: f64,
        rotation_degrees: f64,
        flip: f64,
        stretch: (f64, f64),
    ) -> Self {
        let (sin, cos) = rotation_degrees.to_radians().sin_cos();
        let across = scale * flip * stretch.0;
        let down = scale * stretch.1;
        Self {
            a: cos * across,
            b: sin * down,
            c: -sin * across,
            d: cos * down,
            x0: position.x,
            y0: position.y,
        }
    }

    pub fn apply(&self, p: Point) -> Point {
        Point::new(
            self.a * p.x + self.c * p.y + self.x0,
            self.b * p.x + self.d * p.y + self.y0,
        )
    }

    /// This transform first, then `outer`.
    pub fn then(&self, outer: &Self) -> Self {
        let origin = outer.apply(Point::new(self.x0, self.y0));
        Self {
            a: outer.a * self.a + outer.c * self.b,
            b: outer.b * self.a + outer.d * self.b,
            c: outer.a * self.c + outer.c * self.d,
            d: outer.b * self.c + outer.d * self.d,
            x0: origin.x,
            y0: origin.y,
        }
    }

    /// The way back, or `None` when everything lands on a line or a point.
    pub fn inverse(&self) -> Option<Self> {
        let det = self.a * self.d - self.b * self.c;
        if det == 0.0 || !det.is_finite() {
            return None;
        }
        let (a, b, c, d) = (self.d / det, -self.b / det, -self.c / det, self.a / det);
        Some(Self {
            a,
            b,
            c,
            d,
            x0: -(a * self.x0 + c * self.y0),
            y0: -(b * self.x0 + d * self.y0),
        })
    }

    /// The box around a transformed rectangle.
    pub fn bounds_of(&self, rect: &Rect) -> Rect {
        let [first, rest @ ..] = rect.corners().map(|p| self.apply(p));
        rest.into_iter()
            .fold(Rect::new(first.x, first.y, first.x, first.y), |r, p| {
                r.union(Rect::new(p.x, p.y, p.x, p.y))
            })
    }

    /// How much longer lines become, on average over all directions.
    pub fn scale(&self) -> f64 {
        (self.a * self.d - self.b * self.c).abs().sqrt()
    }

    pub fn is_finite(&self) -> bool {
        [self.a, self.b, self.c, self.d, self.x0, self.y0]
            .iter()
            .all(|v| v.is_finite())
    }
}
