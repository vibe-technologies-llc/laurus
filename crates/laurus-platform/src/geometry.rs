use std::num::NonZeroU32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extent {
    pub width: NonZeroU32,
    pub height: NonZeroU32,
}

impl Extent {
    pub const fn new(width: NonZeroU32, height: NonZeroU32) -> Self {
        Self { width, height }
    }

    pub fn in_pixels(self, scale: Scale) -> Size {
        Size {
            width: scale.in_pixels(self.width.get()),
            height: scale.in_pixels(self.height.get()),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Position {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Scale {
    parts: NonZeroU32,
}

impl Scale {
    pub const PARTS_OF_ONE: u32 = 120;
    pub const ONE: Self = Self {
        parts: NonZeroU32::new(Self::PARTS_OF_ONE).unwrap(),
    };

    pub const fn of_parts(parts: NonZeroU32) -> Self {
        Self { parts }
    }

    pub fn whole(factor: NonZeroU32) -> Self {
        Self {
            parts: factor.saturating_mul(Self::ONE.parts),
        }
    }

    pub const fn parts(self) -> u32 {
        self.parts.get()
    }

    pub fn factor(self) -> f64 {
        f64::from(self.parts.get()) / f64::from(Self::PARTS_OF_ONE)
    }

    pub fn in_pixels(self, points: u32) -> u32 {
        let scaled = u64::from(points) * u64::from(self.parts.get());
        let rounded = (scaled + u64::from(Self::PARTS_OF_ONE / 2)) / u64::from(Self::PARTS_OF_ONE);

        u32::try_from(rounded).unwrap_or(u32::MAX)
    }

    pub fn position_in_pixels(self, x: f64, y: f64) -> Position {
        Position {
            x: x * self.factor(),
            y: y * self.factor(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use super::{Extent, Scale, Size};

    fn parts(parts: u32) -> Scale {
        Scale::of_parts(NonZeroU32::new(parts).expect("a scale above nothing"))
    }

    #[test]
    fn a_scale_of_one_changes_nothing() {
        assert_eq!(Scale::ONE.in_pixels(1280), 1280);
        assert!((Scale::ONE.factor() - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn a_fractional_scale_rounds_halves_away_from_zero() {
        assert_eq!(parts(180).in_pixels(1280), 1920);
        assert_eq!(parts(180).in_pixels(1), 2);
        assert_eq!(parts(180).in_pixels(3), 5);
        assert_eq!(parts(150).in_pixels(1), 1);
        assert_eq!(parts(150).in_pixels(2), 3);
        assert_eq!(parts(135).in_pixels(1707), 1920);
        assert_eq!(parts(90).in_pixels(1), 1);
        assert_eq!(parts(30).in_pixels(1), 0);
    }

    #[test]
    fn a_whole_scale_is_so_many_ones() {
        let two = Scale::whole(NonZeroU32::new(2).expect("two"));

        assert_eq!(two, parts(240));
        assert_eq!(two.in_pixels(800), 1600);
    }

    #[test]
    fn a_size_past_what_fits_saturates_rather_than_wrapping() {
        assert_eq!(parts(u32::MAX).in_pixels(u32::MAX), u32::MAX);
    }

    #[test]
    fn an_extent_is_scaled_side_by_side() {
        let extent = Extent::new(
            NonZeroU32::new(1280).expect("a width"),
            NonZeroU32::new(720).expect("a height"),
        );

        assert_eq!(
            extent.in_pixels(parts(180)),
            Size {
                width: 1920,
                height: 1080
            }
        );
    }

    #[test]
    fn a_pointer_position_is_scaled_without_rounding() {
        let at = parts(180).position_in_pixels(10.5, 3.0);

        assert!((at.x - 15.75).abs() < 1e-12);
        assert!((at.y - 4.5).abs() < 1e-12);
    }
}
