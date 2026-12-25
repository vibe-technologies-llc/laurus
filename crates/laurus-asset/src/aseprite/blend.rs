use std::array;

use super::scanned::Depth;

const WHOLE: i32 = 255;
const HALF: i32 = 128;
const WEIGHTS_OF_LIGHT: [f64; 3] = [0.3, 0.59, 0.11];

pub type Pixel = [u8; 4];
type Hued = [f64; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blend {
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColourDodge,
    ColourBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Colour,
    Luminosity,
    Addition,
    Subtract,
    Divide,
}

pub const fn shares(one: i32, other: i32) -> i32 {
    let product = one * other + HALF;

    ((product >> 8) + product) >> 8
}

pub fn both(one: u8, other: u8) -> u8 {
    shares(i32::from(one), i32::from(other)) as u8
}

const fn portion(part: i32, of: i32) -> i32 {
    (part * WHOLE + of / 2) / of
}

const fn screened(under: i32, over: i32) -> i32 {
    under + over - shares(under, over)
}

const fn lit_hard(under: i32, over: i32) -> i32 {
    if over < HALF {
        shares(under, over << 1)
    } else {
        screened(under, (over << 1) - WHOLE)
    }
}

const fn dodged(under: i32, over: i32) -> i32 {
    let left = WHOLE - over;

    if under == 0 {
        0
    } else if under >= left {
        WHOLE
    } else {
        portion(under, left)
    }
}

const fn burnt(under: i32, over: i32) -> i32 {
    let left = WHOLE - under;

    if left == 0 {
        WHOLE
    } else if left >= over {
        0
    } else {
        WHOLE - portion(left, over)
    }
}

const fn divided(under: i32, over: i32) -> i32 {
    if under == 0 {
        0
    } else if under >= over {
        WHOLE
    } else {
        portion(under, over)
    }
}

fn lit_softly(under: i32, over: i32) -> i32 {
    let [under, over] = [under, over].map(|part| f64::from(part) / f64::from(WHOLE));

    let bent = if under <= 0.25 {
        ((16.0 * under - 12.0) * under + 4.0) * under
    } else {
        under.sqrt()
    };
    let lit = if over <= 0.5 {
        under - (1.0 - 2.0 * over) * under * (1.0 - under)
    } else {
        under + (2.0 * over - 1.0) * (bent - under)
    };

    (lit * f64::from(WHOLE) + 0.5) as i32
}

fn light_of(colour: Hued) -> f64 {
    colour
        .iter()
        .zip(WEIGHTS_OF_LIGHT)
        .map(|(part, weight)| part * weight)
        .sum()
}

fn least_and_most(colour: Hued) -> [f64; 2] {
    let [red, green, blue] = colour;

    [red.min(green).min(blue), red.max(green).max(blue)]
}

fn spread_of(colour: Hued) -> f64 {
    let [least, most] = least_and_most(colour);

    most - least
}

fn with_a_spread_of(colour: Hued, spread: f64) -> Hued {
    let [least, most] = least_and_most(colour);

    if most > least {
        colour.map(|part| (part - least) * spread / (most - least))
    } else {
        [0.0; 3]
    }
}

fn with_a_light_of(colour: Hued, light: f64) -> Hued {
    let by = light - light_of(colour);
    let colour = colour.map(|part| part + by);

    let light = light_of(colour);
    let [least, most] = least_and_most(colour);

    let colour = if least < 0.0 {
        colour.map(|part| light + (part - light) * light / (light - least))
    } else {
        colour
    };

    if most > 1.0 {
        colour.map(|part| light + (part - light) * (1.0 - light) / (most - light))
    } else {
        colour
    }
}

fn laid_over(under: Pixel, over: Pixel, opacity: u8) -> Pixel {
    let [.., alpha_under] = under;
    let [red, green, blue, alpha_over] = over;
    let alpha = both(alpha_over, opacity);

    if alpha_under == 0 {
        return [red, green, blue, alpha];
    }

    if alpha == 0 {
        return under;
    }

    let [beneath, above] = [alpha_under, alpha].map(i32::from);

    let covered = above + beneath - shares(beneath, above);
    let mixed = |part: usize| {
        let [under, over] = [under[part], over[part]].map(i32::from);

        (under + (over - under) * above / covered) as u8
    };

    [mixed(0), mixed(1), mixed(2), covered as u8]
}

fn gone_toward(from: Pixel, to: Pixel, share: i32) -> Pixel {
    array::from_fn(|part| {
        let [from, to] = [from[part], to[part]].map(i32::from);

        (from + shares(to - from, share)) as u8
    })
}

impl Blend {
    pub const fn of(mode: u16) -> Option<Self> {
        Some(match mode {
            0 => Self::Normal,
            1 => Self::Multiply,
            2 => Self::Screen,
            3 => Self::Overlay,
            4 => Self::Darken,
            5 => Self::Lighten,
            6 => Self::ColourDodge,
            7 => Self::ColourBurn,
            8 => Self::HardLight,
            9 => Self::SoftLight,
            10 => Self::Difference,
            11 => Self::Exclusion,
            12 => Self::Hue,
            13 => Self::Saturation,
            14 => Self::Colour,
            15 => Self::Luminosity,
            16 => Self::Addition,
            17 => Self::Subtract,
            18 => Self::Divide,
            _ => return None,
        })
    }

    pub fn within(self, depth: Depth) -> Self {
        match (self, depth) {
            (Self::Hue | Self::Saturation | Self::Colour | Self::Luminosity, Depth::Greys) => {
                Self::Normal
            }

            _ => self,
        }
    }

    fn part(self, under: i32, over: i32) -> i32 {
        match self {
            Self::Multiply => shares(under, over),
            Self::Screen => screened(under, over),
            Self::Overlay => lit_hard(over, under),
            Self::Darken => under.min(over),
            Self::Lighten => under.max(over),
            Self::ColourDodge => dodged(under, over),
            Self::ColourBurn => burnt(under, over),
            Self::HardLight => lit_hard(under, over),
            Self::SoftLight => lit_softly(under, over),
            Self::Difference => (under - over).abs(),
            Self::Exclusion => under + over - 2 * shares(under, over),
            Self::Addition => (under + over).min(WHOLE),
            Self::Subtract => (under - over).max(0),
            Self::Divide => divided(under, over),

            Self::Normal | Self::Hue | Self::Saturation | Self::Colour | Self::Luminosity => over,
        }
    }

    fn blended(self, under: Pixel, over: Pixel) -> Pixel {
        let hued = |pixel: Pixel| {
            let [red, green, blue, _] = pixel.map(|part| f64::from(part) / f64::from(WHOLE));

            [red, green, blue]
        };
        let [beneath, above] = [hued(under), hued(over)];

        let [red, green, blue] = match self {
            Self::Hue => with_a_light_of(
                with_a_spread_of(above, spread_of(beneath)),
                light_of(beneath),
            ),
            Self::Saturation => with_a_light_of(
                with_a_spread_of(beneath, spread_of(above)),
                light_of(beneath),
            ),
            Self::Colour => with_a_light_of(above, light_of(beneath)),
            Self::Luminosity => with_a_light_of(beneath, light_of(above)),

            _ => {
                let part = |at: usize| self.part(i32::from(under[at]), i32::from(over[at])) as u8;

                return [part(0), part(1), part(2), over[3]];
            }
        }
        .map(|part| (part * f64::from(WHOLE)) as u8);

        [red, green, blue, over[3]]
    }

    pub fn mixes(self, under: Pixel, over: Pixel, opacity: u8) -> Pixel {
        let normal = laid_over(under, over, opacity);

        if self == Self::Normal || under[3] == 0 || both(over[3], opacity) == 0 {
            return normal;
        }

        let blended = laid_over(under, self.blended(under, over), opacity);
        let beneath = i32::from(under[3]);
        let above = shares(i32::from(over[3]), i32::from(opacity));

        let toward = gone_toward(normal, blended, beneath);

        gone_toward(toward, blended, shares(beneath, above))
    }
}
