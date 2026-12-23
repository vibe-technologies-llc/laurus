mod font;

pub use self::font::font_of_signs;
use self::font::{Contour, Point};

const FIRST_LETTER: u32 = 0xf_0000;
const MIDDLE: [f32; 2] = [500.0, 364.0];
const ACROSS: f32 = 1000.0;
const THIN: f32 = 44.0;
const PARTS_OF_A_ROUND: usize = 8;

const PLACES_APART: f32 = 268.0;
const A_PLACE: f32 = 150.0;
const THE_PLACE_MEANT: f32 = 176.0;

const ARM: f32 = 410.0;
const HALF_AN_ARM_WIDE: f32 = 145.0;

const ROUND_A_STICK: f32 = 410.0;
const A_STICK: f32 = 190.0;
const A_STICK_PRESSED: f32 = 300.0;
const A_STICK_LEANS: f32 = 165.0;
const A_STICK_AT_REST: f32 = 130.0;
const ARROW_FROM_THE_STICK: f32 = 330.0;

const HALF_A_MOUSE: [f32; 2] = [300.0, 430.0];
const BELOW_THE_BUTTONS: f32 = MIDDLE[1] + 40.0;
const THE_WHEEL: [f32; 2] = [MIDDLE[0], MIDDLE[1] + 215.0];
const A_WHEEL_BESIDE_AN_ARROW: [f32; 2] = [MIDDLE[0], MIDDLE[1] + 90.0];
const HALF_A_WHEEL: [f32; 2] = [62.0, 120.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toward {
    Left,
    Right,
    Down,
    Up,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Place(Toward),
    Cross,
    CrossTo(Toward),
    Stick,
    StickTo(Toward),
    StickPressed,
    Mouse,
    MouseLeft,
    MouseRight,
    MouseMiddle,
    WheelUp,
    WheelDown,
}

impl Toward {
    const ALL: [Self; 4] = [Self::Left, Self::Right, Self::Down, Self::Up];

    const fn goes(self) -> [f32; 2] {
        match self {
            Self::Left => [-1.0, 0.0],
            Self::Right => [1.0, 0.0],
            Self::Down => [0.0, -1.0],
            Self::Up => [0.0, 1.0],
        }
    }
}

impl Sign {
    pub const ALL: [Self; 21] = [
        Self::Place(Toward::Left),
        Self::Place(Toward::Right),
        Self::Place(Toward::Down),
        Self::Place(Toward::Up),
        Self::Cross,
        Self::CrossTo(Toward::Left),
        Self::CrossTo(Toward::Right),
        Self::CrossTo(Toward::Down),
        Self::CrossTo(Toward::Up),
        Self::Stick,
        Self::StickTo(Toward::Left),
        Self::StickTo(Toward::Right),
        Self::StickTo(Toward::Down),
        Self::StickTo(Toward::Up),
        Self::StickPressed,
        Self::Mouse,
        Self::MouseLeft,
        Self::MouseRight,
        Self::MouseMiddle,
        Self::WheelUp,
        Self::WheelDown,
    ];

    pub fn letter(self) -> char {
        Self::ALL
            .iter()
            .zip(FIRST_LETTER..)
            .find(|(sign, _)| **sign == self)
            .and_then(|(_, letter)| char::from_u32(letter))
            .unwrap_or(char::REPLACEMENT_CHARACTER)
    }

    fn outlined(self) -> Vec<Contour> {
        match self {
            Self::Place(meant) => Toward::ALL
                .into_iter()
                .flat_map(|toward| {
                    let at = beside(MIDDLE, toward, PLACES_APART);

                    if toward == meant {
                        vec![disc(at, THE_PLACE_MEANT)]
                    } else {
                        ring(at, A_PLACE)
                    }
                })
                .collect(),

            Self::Cross => cross(),
            Self::CrossTo(toward) => [cross(), vec![arm(toward)]].concat(),

            Self::Stick => Toward::ALL
                .into_iter()
                .map(|toward| arrow(beside(MIDDLE, toward, ARROW_FROM_THE_STICK), toward, 56.0))
                .chain(ring(MIDDLE, ROUND_A_STICK))
                .chain([disc(MIDDLE, A_STICK_AT_REST)])
                .collect(),

            Self::StickTo(toward) => ring(MIDDLE, ROUND_A_STICK)
                .into_iter()
                .chain([disc(beside(MIDDLE, toward, A_STICK_LEANS), A_STICK)])
                .collect(),

            Self::StickPressed => ring(MIDDLE, ROUND_A_STICK)
                .into_iter()
                .chain([disc(MIDDLE, A_STICK_PRESSED)])
                .collect(),

            Self::Mouse => mouse_with(vec![between_the_buttons()]),
            Self::MouseLeft => mouse_with(vec![between_the_buttons(), button(-1.0)]),
            Self::MouseRight => mouse_with(vec![between_the_buttons(), button(1.0)]),
            Self::MouseMiddle => mouse_with(vec![wheel(THE_WHEEL)]),
            Self::WheelUp => wheel_turned(Toward::Up),
            Self::WheelDown => wheel_turned(Toward::Down),
        }
    }
}

fn beside([across, up]: [f32; 2], toward: Toward, by: f32) -> [f32; 2] {
    let [right, above] = toward.goes();

    [across + right * by, up + above * by]
}

fn turn_of(round: f32) -> [f32; 2] {
    let (up, across) = (round * std::f32::consts::TAU).sin_cos();

    [across, up]
}

fn arc([across, up]: [f32; 2], radius: f32, [from, to]: [f32; 2]) -> Contour {
    let parts = ((to - from).abs() * PARTS_OF_A_ROUND as f32)
        .round()
        .max(1.0);
    let a_part = (to - from) / parts;
    let outside = radius / (a_part * std::f32::consts::PI).cos();

    let at = |round: f32, radius: f32| {
        let [right, above] = turn_of(round);

        [across + right * radius, up + above * radius]
    };

    (0..=parts as usize)
        .flat_map(|part| {
            let round = from + a_part * part as f32;
            let on = Point::on(at(round, radius));
            let off = Point::off(at(round + a_part / 2.0, outside));

            if part < parts as usize {
                vec![on, off]
            } else {
                vec![on]
            }
        })
        .collect()
}

fn disc(at: [f32; 2], radius: f32) -> Contour {
    let mut round = arc(at, radius, [0.0, 1.0]);

    round.pop();

    round
}

fn cut_out(contour: Contour) -> Contour {
    contour.into_iter().rev().collect()
}

fn ring(at: [f32; 2], radius: f32) -> Vec<Contour> {
    vec![disc(at, radius), cut_out(disc(at, radius - THIN))]
}

fn cornered<const CORNERS: usize>(corners: [[f32; 2]; CORNERS]) -> Contour {
    corners.map(Point::on).to_vec()
}

fn plus(half: f32, arm: f32) -> Contour {
    let [x, y] = MIDDLE;

    cornered([
        [x + arm, y - half],
        [x + arm, y + half],
        [x + half, y + half],
        [x + half, y + arm],
        [x - half, y + arm],
        [x - half, y + half],
        [x - arm, y + half],
        [x - arm, y - half],
        [x - half, y - half],
        [x - half, y - arm],
        [x + half, y - arm],
        [x + half, y - half],
    ])
}

fn cross() -> Vec<Contour> {
    vec![
        plus(HALF_AN_ARM_WIDE, ARM),
        cut_out(plus(HALF_AN_ARM_WIDE - THIN, ARM - THIN)),
    ]
}

fn box_around([x, y]: [f32; 2], [across, up]: [f32; 2]) -> Contour {
    cornered([
        [x + across, y - up],
        [x + across, y + up],
        [x - across, y + up],
        [x - across, y - up],
    ])
}

fn arm(toward: Toward) -> Contour {
    let long = (ARM - HALF_AN_ARM_WIDE) / 2.0;
    let [right, above] = toward.goes();

    let half = if right.abs() > above.abs() {
        [long, HALF_AN_ARM_WIDE]
    } else {
        [HALF_AN_ARM_WIDE, long]
    };

    box_around(beside(MIDDLE, toward, HALF_AN_ARM_WIDE + long), half)
}

fn arrow(at: [f32; 2], toward: Toward, size: f32) -> Contour {
    let [right, above] = toward.goes();
    let [x, y] = beside(at, toward, size / 2.0);
    let [foot_x, foot_y] = beside(at, toward, -size / 2.0);

    cornered([
        [x, y],
        [foot_x - above * size, foot_y + right * size],
        [foot_x + above * size, foot_y - right * size],
    ])
}

fn standing_round([x, y]: [f32; 2], [across, up]: [f32; 2]) -> Contour {
    let straight = up - across;

    [
        arc([x, y + straight], across, [0.0, 0.5]),
        arc([x, y - straight], across, [0.5, 1.0]),
    ]
    .concat()
}

fn mouse_with(parts: Vec<Contour>) -> Vec<Contour> {
    let body = standing_round(MIDDLE, HALF_A_MOUSE);
    let within = standing_round(MIDDLE, HALF_A_MOUSE.map(|side| side - THIN));

    [vec![body, cut_out(within)], parts].concat()
}

fn between_the_buttons() -> Contour {
    let top = MIDDLE[1] + HALF_A_MOUSE[1] - THIN / 2.0;
    let half = [THIN / 2.0, (top - BELOW_THE_BUTTONS) / 2.0];

    box_around([MIDDLE[0], BELOW_THE_BUTTONS + half[1]], half)
}

fn button(side: f32) -> Contour {
    let [across, up] = HALF_A_MOUSE;
    let round = if side > 0.0 { [0.0, 0.25] } else { [0.25, 0.5] };

    let mut contour = arc([MIDDLE[0], MIDDLE[1] + up - across], across, round);

    contour.extend(if side > 0.0 {
        cornered([
            [MIDDLE[0], BELOW_THE_BUTTONS],
            [MIDDLE[0] + across, BELOW_THE_BUTTONS],
        ])
    } else {
        cornered([
            [MIDDLE[0] - across, BELOW_THE_BUTTONS],
            [MIDDLE[0], BELOW_THE_BUTTONS],
        ])
    });

    contour
}

fn wheel(at: [f32; 2]) -> Contour {
    standing_round(at, HALF_A_WHEEL)
}

fn wheel_turned(toward: Toward) -> Vec<Contour> {
    let from_the_wheel = HALF_A_WHEEL[1] + 90.0;
    let points = arrow(
        beside(A_WHEEL_BESIDE_AN_ARROW, toward, from_the_wheel),
        toward,
        110.0,
    );

    mouse_with(vec![wheel(A_WHEEL_BESIDE_AN_ARROW), points])
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{ACROSS, Sign, font_of_signs};

    #[test]
    fn every_sign_has_a_letter_and_an_outline_of_its_own_within_its_room() {
        let letters: BTreeSet<char> = Sign::ALL.into_iter().map(Sign::letter).collect();
        let font = font_of_signs();
        let face = ttf_parser::Face::parse(&font, 0).expect("a font");

        assert_eq!(letters.len(), Sign::ALL.len());
        assert!(!letters.contains(&char::REPLACEMENT_CHARACTER));

        for sign in Sign::ALL {
            let glyph = face.glyph_index(sign.letter()).expect("a glyph");
            let within = face.glyph_bounding_box(glyph).expect("an outline");

            assert_eq!(face.glyph_hor_advance(glyph), Some(ACROSS as u16));
            assert!(
                within.x_min >= 0 && f32::from(within.x_max) <= ACROSS,
                "{sign:?}"
            );
            assert!(within.y_min >= -100 && within.y_max <= 830, "{sign:?}");
        }
    }
}
