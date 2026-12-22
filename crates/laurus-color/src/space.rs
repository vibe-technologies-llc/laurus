use crate::{
    coded::Curve,
    gamut::Gamut,
    matrix::Matrix,
    primaries::{Chromaticity, Primaries, adaptation},
    transfer::Transfer,
};

const LEAST_APART_FROM_ANOTHER_SPACE: f64 = 4e-3;
const STEPS_OF_EIGHT_BITS: u32 = 255;
const HOLDS_WITHIN: f64 = 2e-3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColoursIn {
    Working,
    Bt709,
    DisplayP3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pieces {
    pub power: f64,
    pub scale: f64,
    pub offset: f64,
    pub raised_by: f64,
    pub straight_below: f64,
    pub slope: f64,
    pub straight_raised_by: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Tone {
    Of(Curve),
    Power(f64),
    Pieces(Pieces),
    Table(Vec<f64>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Space {
    to_working: Matrix,
    weights: [f64; 3],
    tones: [Tone; 3],
}

#[derive(Clone, Debug)]
pub struct Taken<'a> {
    space: &'a Space,
    gamut: Gamut,
}

impl ColoursIn {
    pub const NARROWEST_FIRST: [Self; 3] = [Self::Bt709, Self::DisplayP3, Self::Working];

    pub const fn primaries(self) -> Primaries {
        match self {
            Self::Working => Primaries::WORKING,
            Self::Bt709 => Primaries::BT709,
            Self::DisplayP3 => Primaries::DISPLAY_P3,
        }
    }

    pub fn from_bt709(self, colour: [f64; 3]) -> [f64; 3] {
        match self {
            Self::Bt709 => colour,

            Self::Working | Self::DisplayP3 => Primaries::BT709
                .to(self.primaries())
                .map_or(colour, |matrix| matrix * colour),
        }
    }

    pub fn into_bt709(self) -> Matrix {
        self.primaries()
            .to(Primaries::BT709)
            .unwrap_or(Matrix::IDENTITY)
    }
}

impl Pieces {
    fn light(&self, signal: f64) -> f64 {
        if signal < self.straight_below {
            self.slope * signal + self.straight_raised_by
        } else {
            (self.scale * signal + self.offset)
                .max(0.0)
                .powf(self.power)
                + self.raised_by
        }
    }
}

fn read_between(table: &[f64], signal: f64) -> f64 {
    let Some(last) = table.len().checked_sub(1) else {
        return signal;
    };
    let at = signal * last as f64;

    let below = (at.floor() as usize).min(last);
    let above = (below + 1).min(last);

    table[below] + (table[above] - table[below]) * (at - below as f64)
}

impl Tone {
    pub const SRGB: Self = Self::Of(Curve::Srgb);

    pub fn light(&self, signal: f64) -> f64 {
        let signal = signal.clamp(0.0, 1.0);

        match self {
            Self::Of(curve) => curve.channel(signal),
            Self::Power(power) => signal.powf(*power),
            Self::Pieces(pieces) => pieces.light(signal),
            Self::Table(table) => read_between(table, signal),
        }
    }

    pub fn is_sound(&self) -> bool {
        (0..=STEPS_OF_EIGHT_BITS).all(|step| {
            self.light(f64::from(step) / f64::from(STEPS_OF_EIGHT_BITS))
                .is_finite()
        })
    }

    fn is_as_good_as_srgb(&self) -> bool {
        let step_of_eight_bits = 1.0 / f64::from(STEPS_OF_EIGHT_BITS);

        (0..=STEPS_OF_EIGHT_BITS).all(|step| {
            let signal = f64::from(step) * step_of_eight_bits;
            let shown = Transfer::Srgb.encoded(self.light(signal));

            (shown - signal).abs() < step_of_eight_bits
        })
    }
}

fn is_one_matrix(one: Matrix, other: Matrix) -> bool {
    one.rows
        .iter()
        .flatten()
        .zip(other.rows.iter().flatten())
        .all(|(one, other)| (one - other).abs() < LEAST_APART_FROM_ANOTHER_SPACE)
}

impl Space {
    pub fn of(primaries: Primaries, tones: [Tone; 3]) -> Option<Self> {
        Self::made(primaries.adapted_to(Primaries::WORKING)?, tones)
    }

    pub fn of_a_profile(to_xyz: Matrix, tones: [Tone; 3]) -> Option<Self> {
        let from_the_profile = adaptation(Chromaticity::OF_A_PROFILE, Primaries::WORKING.white)?;

        Self::made(
            Primaries::WORKING.from_xyz()? * from_the_profile * to_xyz,
            tones,
        )
    }

    fn made(to_working: Matrix, tones: [Tone; 3]) -> Option<Self> {
        let [red, green, blue] = Primaries::WORKING.luminance_weights()?;
        let [of_red, of_green, of_blue] = to_working.rows;

        let is_sound = to_working
            .rows
            .iter()
            .flatten()
            .all(|part| part.is_finite())
            && to_working.determinant().is_normal()
            && tones.iter().all(Tone::is_sound);

        is_sound.then(|| Self {
            to_working,
            weights: [0, 1, 2]
                .map(|part| red * of_red[part] + green * of_green[part] + blue * of_blue[part]),
            tones,
        })
    }

    pub fn channel(&self, part: usize, signal: f64) -> f64 {
        self.tones[part].light(signal)
    }

    pub fn working(&self, channels: [f64; 3]) -> [f64; 3] {
        let light = match self.tones[0] {
            Tone::Of(curve) => curve.displayed(channels, self.weights),
            Tone::Power(_) | Tone::Pieces(_) | Tone::Table(_) => channels,
        };

        self.to_working * light
    }

    fn is_held_by(&self, colours: ColoursIn) -> bool {
        colours
            .primaries()
            .from_xyz()
            .zip(Primaries::WORKING.to_xyz())
            .is_some_and(|(from_xyz, to_xyz)| {
                (from_xyz * to_xyz * self.to_working)
                    .rows
                    .iter()
                    .flatten()
                    .all(|part| *part > -HOLDS_WITHIN)
            })
    }

    pub fn narrowest(&self) -> ColoursIn {
        ColoursIn::NARROWEST_FIRST
            .into_iter()
            .find(|colours| self.is_held_by(*colours))
            .unwrap_or(ColoursIn::Working)
    }

    pub fn is_already_in(&self) -> Option<ColoursIn> {
        let has_the_primaries_of = |colours: &ColoursIn| {
            colours
                .primaries()
                .to(Primaries::WORKING)
                .is_some_and(|matrix| is_one_matrix(matrix, self.to_working))
        };

        if !self.tones.iter().all(Tone::is_as_good_as_srgb) {
            return None;
        }

        ColoursIn::NARROWEST_FIRST
            .into_iter()
            .find(has_the_primaries_of)
    }

    pub fn taken_into(&self, colours: ColoursIn) -> Option<Taken<'_>> {
        Some(Taken {
            space: self,
            gamut: Gamut::of(colours.primaries(), 1.0)?,
        })
    }
}

impl Taken<'_> {
    pub fn signal(&self, channels: [f64; 3]) -> [f64; 3] {
        self.gamut
            .nearest(self.space.working(channels))
            .map(|part| Transfer::Srgb.encoded(part))
    }
}

#[cfg(test)]
mod tests;
