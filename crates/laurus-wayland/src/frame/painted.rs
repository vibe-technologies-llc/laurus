use std::num::NonZeroU32;

use laurus_color::{ImageDescription, Transfer};
use laurus_platform::{
    Control, Extent, Framing, Lettering, Scale,
    frame::{
        A_CONTROL_IS_WIDE, BRIGHT, CLOSES, DIM, GROUND, GROUND_BEHIND_OTHERS, HIGH, Halves, LINE,
        MAXIMIZES, MINIMIZES, PEN, PRESSED, QUIET, RAISED, RESTORES, RESTORES_OVER, TEXT, WRONG,
    },
};

pub const ABOVE: i32 = HIGH as i32;
pub const AROUND: i32 = 24;

const FADES_WITHIN: f32 = 20.0;
const FALLS_BY: f32 = 4.0;
const DARKEST: f32 = 0.62;
const DARKEST_BEHIND_OTHERS: f32 = 0.36;
const ROUND: f32 = 12.0;
const PRESSED_CLOSE_KEEPS: f32 = 0.8;
const HALVES_A_POINT: f32 = 2.0;
const BESIDE_THE_LETTERS: f32 = 12.0;
const LETTERS_FADE_OVER: f32 = 24.0;
const MOST_ACROSS: u32 = 16_384;

type Colour = [f32; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Top,
    Left,
    Right,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lies {
    pub at: [i32; 2],
    pub size: [i32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lit {
    pub control: Control,
    pub is_pressed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub extent: Extent,
    pub scale: Scale,
    pub framing: Framing,
    pub is_active: bool,
    pub lit: Option<Lit>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Painted {
    pub size: [u32; 2],
    pub pixels: Vec<[u8; 4]>,
}

struct Ink {
    ground: Colour,
    line: Colour,
    text: Colour,
    icon: Colour,
    raised: Colour,
    pressed: Colour,
    bright: Colour,
    wrong: Colour,
    under: Colour,
    darkest: f32,
}

struct Shade {
    across: Vec<f32>,
    down: Vec<f32>,
}

struct Button {
    left: f32,
    right: f32,
    fill: Option<Colour>,
    ink: Colour,
    lines: Vec<[[f32; 2]; 2]>,
}

struct Bar<'a> {
    buttons: Vec<Button>,
    title: &'a Lettering,
    title_at: [f32; 2],
    title_ends: f32,
    fades_over: Option<f32>,
    pen: f32,
}

struct Sides {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

impl Part {
    pub const ALL: [Self; 4] = [Self::Top, Self::Left, Self::Right, Self::Bottom];

    pub fn lies_around(self, extent: Extent, lies_free: bool) -> Option<Lies> {
        let [width, height] = [extent.width, extent.height].map(points);

        if !lies_free {
            return (self == Self::Top).then_some(Lies {
                at: [0, -ABOVE],
                size: [width, ABOVE],
            });
        }

        let wider = width.saturating_add(2 * AROUND);

        Some(match self {
            Self::Top => Lies {
                at: [-AROUND, -ABOVE - AROUND],
                size: [wider, ABOVE + AROUND],
            },
            Self::Left => Lies {
                at: [-AROUND, 0],
                size: [AROUND, height],
            },
            Self::Right => Lies {
                at: [width, 0],
                size: [AROUND, height],
            },
            Self::Bottom => Lies {
                at: [-AROUND, height],
                size: [wider, AROUND],
            },
        })
    }
}

fn points(side: NonZeroU32) -> i32 {
    i32::try_from(side.get()).unwrap_or(i32::MAX)
}

fn in_pixels(scale: Scale, points: i32) -> f32 {
    let pixels = scale.in_pixels(points.unsigned_abs()) as f32;

    if points < 0 { -pixels } else { pixels }
}

fn as_an_undescribed_surface_is_taken(colour: [u8; 3]) -> Colour {
    colour.map(|part| {
        let light = Transfer::Srgb.decoded(f64::from(part) / 255.0);

        ImageDescription::UNDESCRIBED.transfer.encoded(light) as f32
    })
}

fn mixed(under: Colour, over: Colour, covers: f32) -> Colour {
    [0, 1, 2].map(|part| under[part] + (over[part] - under[part]) * covers)
}

fn smoothly(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);

    share * share * (3.0 - 2.0 * share)
}

fn covers(outside: f32) -> f32 {
    (0.5 - outside).clamp(0.0, 1.0)
}

impl Ink {
    fn of(is_active: bool) -> Self {
        let of = as_an_undescribed_surface_is_taken;

        let (ground, text, icon, darkest) = if is_active {
            (GROUND, TEXT, QUIET, DARKEST)
        } else {
            (GROUND_BEHIND_OTHERS, DIM, DIM, DARKEST_BEHIND_OTHERS)
        };

        Self {
            ground: of(ground),
            line: of(LINE),
            text: of(text),
            icon: of(icon),
            raised: of(RAISED),
            pressed: of(PRESSED),
            bright: of(BRIGHT),
            wrong: of(WRONG),
            under: of(GROUND),
            darkest,
        }
    }

    fn of_a_button(&self, control: Control, lit: Option<Lit>) -> (Option<Colour>, Colour) {
        let is_pressed = lit
            .filter(|lit| lit.control == control)
            .map(|lit| lit.is_pressed);

        match (control, is_pressed) {
            (_, None) => (None, self.icon),
            (Control::Close, Some(false)) => (Some(self.wrong), self.under),
            (Control::Close, Some(true)) => (
                Some(mixed(self.ground, self.wrong, PRESSED_CLOSE_KEEPS)),
                self.under,
            ),
            (_, Some(false)) => (Some(self.raised), self.bright),
            (_, Some(true)) => (Some(self.pressed), self.bright),
        }
    }
}

fn corners_of([[left, top], [right, bottom]]: [Halves; 2]) -> [[Halves; 2]; 4] {
    [
        [[left, top], [right, top]],
        [[right, top], [right, bottom]],
        [[right, bottom], [left, bottom]],
        [[left, bottom], [left, top]],
    ]
}

fn lines_of(control: Control) -> Vec<[Halves; 2]> {
    match control {
        Control::Minimize => vec![MINIMIZES],
        Control::Maximize => corners_of(MAXIMIZES).to_vec(),
        Control::Close => CLOSES.to_vec(),

        Control::Restore => {
            let over = RESTORES_OVER.array_windows().copied();

            corners_of(RESTORES).into_iter().chain(over).collect()
        }
    }
}

fn from_a_line([x, y]: [f32; 2], [from, to]: [[f32; 2]; 2]) -> f32 {
    let along = [to[0] - from[0], to[1] - from[1]];
    let whole = along[0].mul_add(along[0], along[1] * along[1]);

    let share = if whole > 0.0 {
        ((x - from[0]).mul_add(along[0], (y - from[1]) * along[1]) / whole).clamp(0.0, 1.0)
    } else {
        0.0
    };

    (x - along[0].mul_add(share, from[0])).hypot(y - along[1].mul_add(share, from[1]))
}

impl<'a> Bar<'a> {
    fn of(look: &Look, ink: &Ink, sides: &Sides, title: &'a Lettering) -> Self {
        let factor = look.scale.factor() as f32;
        let wide = A_CONTROL_IS_WIDE * factor;
        let middle = sides.top * 0.5;
        let pen = (PEN * factor).round().max(1.0);

        let on_a_line = |at: f32| {
            if pen % 2.0 == 0.0 {
                at.round()
            } else {
                at.floor() + 0.5
            }
        };

        let shown: Vec<Control> = look.framing.controls().into_iter().flatten().collect();
        let first = sides.right - wide * shown.len() as f32;

        let buttons = shown
            .into_iter()
            .enumerate()
            .map(|(at, control)| {
                let left = wide.mul_add(at as f32, first).round();
                let right = wide.mul_add((at + 1) as f32, first).round();

                let centre = [(left + right) * 0.5, middle];
                let (fill, icon) = ink.of_a_button(control, look.lit);

                let placed = |halves: Halves| {
                    [0, 1].map(|axis| {
                        let along = f32::from(halves[axis]) / HALVES_A_POINT * factor;

                        on_a_line(centre[axis] + along)
                    })
                };

                Button {
                    left,
                    right,
                    fill,
                    ink: icon,
                    lines: lines_of(control)
                        .into_iter()
                        .map(|line| line.map(placed))
                        .collect(),
                }
            })
            .collect();

        let [title_wide, title_high] = title.size.map(|side| side as f32);
        let from = BESIDE_THE_LETTERS * factor;
        let to = first - from;

        let free = (to - from).max(0.0);
        let centred = ((sides.right - title_wide) * 0.5).min(to - title_wide);

        Self {
            buttons,
            title,
            title_at: [
                centred.max(from).round(),
                ((sides.top - title_high) * 0.5).round(),
            ],
            title_ends: to,
            fades_over: (title_wide > free).then_some(LETTERS_FADE_OVER * factor),
            pen,
        }
    }

    fn letters_at(&self, [x, y]: [f32; 2]) -> Option<([f32; 4], f32)> {
        let [across, down] = [x - self.title_at[0], y - self.title_at[1]].map(f32::floor);
        let [wide, high] = self.title.size;

        if across < 0.0 || down < 0.0 || across >= wide as f32 || down >= high as f32 {
            return None;
        }

        let pixel = self
            .title
            .covered
            .get(down as usize * wide as usize + across as usize)?;
        let left_of_it = self
            .fades_over
            .map_or(1.0, |over| ((self.title_ends - x) / over).clamp(0.0, 1.0));

        Some((pixel.map(|part| f32::from(part) / 255.0), left_of_it))
    }

    fn at(&self, ink: &Ink, at: [f32; 2]) -> Colour {
        if let Some(button) = self
            .buttons
            .iter()
            .find(|button| (button.left..button.right).contains(&at[0]))
        {
            let under = button.fill.unwrap_or(ink.ground);
            let nearest = button
                .lines
                .iter()
                .map(|line| from_a_line(at, *line))
                .fold(f32::INFINITY, f32::min);

            return mixed(under, button.ink, covers(nearest - self.pen * 0.5));
        }

        self.letters_at(at)
            .map_or(ink.ground, |([red, green, blue, covered], kept)| {
                let letters = [red, green, blue];

                [0, 1, 2].map(|part| {
                    ink.ground[part] * (1.0 - covered * kept)
                        + letters[part] * ink.text[part] * kept
                })
            })
    }
}

impl Shade {
    fn along(from: f32, size: u32, [near, far]: [f32; 2], reach: f32) -> Vec<f32> {
        (0..size)
            .map(|pixel| {
                let at = from + pixel as f32 + 0.5;
                let within = |inside: f32| smoothly((inside + reach) / (2.0 * reach));

                within(at - near) * within(far - at)
            })
            .collect()
    }

    fn of(factor: f32, from: [f32; 2], [wide, high]: [u32; 2], sides: &Sides) -> Self {
        let reach = FADES_WITHIN * factor;
        let falls = FALLS_BY * factor;

        Self {
            across: Self::along(from[0], wide, [sides.left, sides.right], reach),
            down: Self::along(
                from[1],
                high,
                [falls - sides.top, sides.bottom + falls],
                reach,
            ),
        }
    }
}

impl Sides {
    fn outside(&self, [x, y]: [f32; 2], round: f32) -> f32 {
        let top = -self.top;
        let across = (self.left - x).max(x - self.right);
        let down = (top - y).max(y - self.bottom);

        let corner = [across + round, top + round - y];

        if corner[0] > 0.0 && corner[1] > 0.0 {
            corner[0].hypot(corner[1]) - round
        } else {
            across.max(down)
        }
    }
}

pub fn painted(part: Part, look: &Look, title: &Lettering) -> Option<Painted> {
    let lies_free = look.framing.lies_free();
    let Lies { at, size } = part.lies_around(look.extent, lies_free)?;

    let factor = look.scale.factor() as f32;
    let size = size.map(|side| look.scale.in_pixels(side.unsigned_abs()));

    if size.iter().any(|side| !(1..=MOST_ACROSS).contains(side)) {
        return None;
    }

    let from = at.map(|side| in_pixels(look.scale, side));
    let whole = look.extent.in_pixels(look.scale);
    let sides = Sides {
        left: 0.0,
        top: in_pixels(look.scale, ABOVE),
        right: whole.width as f32,
        bottom: whole.height as f32,
    };

    let ink = Ink::of(look.is_active);
    let bar = Bar::of(look, &ink, &sides, title);
    let shade = Shade::of(factor, from, size, &sides);

    let (round, line) = if lies_free {
        (ROUND * factor, factor.round().max(1.0))
    } else {
        (0.0, 0.0)
    };

    let pixel = |across: u32, down: u32| {
        let at = [across, down].map(|along| along as f32 + 0.5);
        let at = [at[0] + from[0], at[1] + from[1]];

        let outside = sides.outside(at, round);
        let of_the_bar = covers(outside);

        let of_the_line = covers(outside - line).max(of_the_bar);

        let shadow = shade.across[across as usize]
            * shade.down[down as usize]
            * ink.darkest
            * f32::from(lies_free);
        let covered = shadow.mul_add(1.0 - of_the_line, of_the_line);

        let colour = if of_the_bar > 0.0 {
            mixed(
                ink.line,
                bar.at(&ink, [at[0], at[1] + sides.top]),
                of_the_bar,
            )
        } else {
            ink.line
        };

        let [red, green, blue] = colour.map(|part| (part * of_the_line * 255.0).round() as u8);

        [red, green, blue, (covered * 255.0).round() as u8]
    };

    let pixels = (0..size[1])
        .flat_map(|down| (0..size[0]).map(move |across| (across, down)))
        .map(|(across, down)| pixel(across, down))
        .collect();

    Some(Painted { size, pixels })
}

#[cfg(test)]
mod tests;
