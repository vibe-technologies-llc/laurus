use std::iter::repeat_n;

use glam::{DVec3, Vec3};
use laurus_platform::Size;
use laurus_render::{
    Effort, Exposure, Grading, Lamp, Lens, Lit as Lighting, Placing, Shutter, Sky, View,
};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, Square, floor, matt, mean_nits},
    probed::{Differs, compared},
};

const PICTURE: Size = Size {
    width: 640,
    height: 384,
};
const FRAMES: usize = 32;
const FRAMES_WALKED: usize = 160;
const METRES_WALKED_A_FRAME: f32 = 0.05;
const THICK: f32 = 0.2;
const ROOM: Vec3 = Vec3::new(5.0, 2.8, 4.0);
const HALL: Vec3 = Vec3::new(30.0, 2.8, 5.0);
const DOORWAY: Opening = Opening {
    from: 0.0,
    to: 2.0,
    wide: 1.0,
};
const WINDOW: Opening = Opening {
    from: 1.0,
    to: 2.2,
    wide: 1.2,
};
const METRES_THE_DOOR_STANDS_ASIDE: f64 = 3.0;
const FRAMES_AFTER_THE_DOOR_SHUT: usize = 200;
const CANDELA_OF_3000_LUMENS: f32 = 238.7;
const SHARE_OF_A_LAMP_THE_DAY_MAY_COME_TO: f32 = 1e-4;
const SHARE_OF_A_LAMP_THE_DAY_MAY_COME_TO_IN_A_PIXEL: f32 = 0.01;
const SHARE_OF_A_LAMP_LEFT_ONCE_THE_DOOR_IS_SHUT: f32 = 0.01;
const THROUGH_AN_OPENING: Differs = Differs {
    together: 0.62,
    a_block: 1.4,
    a_block_by_the_mean: 0.4,
};

const RASTERIZED: Effort = Effort {
    lit: Lighting::Rasterized,
    ..Effort::REFERENCE
};
const PLAYED: Effort = Effort {
    lit: Lighting::Rasterized,
    ..Effort::LIVE
};

struct Opening {
    from: f32,
    to: f32,
    wide: f32,
}

struct Slab {
    centre: Vec3,
    whole: Vec3,
}

impl Slab {
    const fn new(centre: Vec3, whole: Vec3) -> Self {
        Self { centre, whole }
    }

    fn sides(&self) -> [Square; 6] {
        let half = self.whole * 0.5;

        [
            Vec3::X,
            Vec3::Y,
            Vec3::Z,
            Vec3::NEG_X,
            Vec3::NEG_Y,
            Vec3::NEG_Z,
        ]
        .map(|out| {
            let right = if out.y == 0.0 { Vec3::Y } else { Vec3::X };
            let up = out.cross(right);

            Square {
                centre: self.centre + out * half,
                right: right * half.dot(right.abs()),
                up: up * half.dot(up.abs()),
                material: matt(0.6, 0.0),
            }
        })
    }

    fn opened(self, opening: &Opening) -> Vec<Self> {
        let Self { centre, whole } = self;

        let ground = centre.y - whole.y * 0.5;
        let [from, to] = [opening.from, opening.to].map(|high| ground + THICK + high);
        let top = ground + whole.y;
        let beside = (whole.z - opening.wide) * 0.5;

        [-1.0, 1.0]
            .map(|side| {
                Self::new(
                    centre + Vec3::Z * (side * (opening.wide + beside) * 0.5),
                    whole.with_z(beside),
                )
            })
            .into_iter()
            .chain([(ground, from), (to, top)].map(|(low, high)| {
                Self::new(
                    centre.with_y((low + high) * 0.5),
                    Vec3::new(whole.x, high - low, opening.wide),
                )
            }))
            .collect()
    }
}

fn house(at: Vec3, inside: Vec3, opening: Option<&Opening>) -> Vec<Square> {
    let middle = at + Vec3::Y * (THICK + inside.y * 0.5);
    let outside = inside + Vec3::splat(2.0 * THICK);

    let slab = |out: Vec3| {
        Slab::new(
            middle + out * (inside + THICK) * 0.5,
            outside * (Vec3::ONE - out.abs()) + out.abs() * THICK,
        )
    };

    let toward_the_opening = match opening {
        Some(opening) => slab(Vec3::X).opened(opening),
        None => vec![slab(Vec3::X)],
    };
    let standing_in_it = [
        (Vec3::new(-1.2, 0.4, -1.0), Vec3::new(1.0, 0.8, 0.6)),
        (Vec3::new(1.0, 0.25, 0.9), Vec3::splat(0.5)),
        (Vec3::new(-1.9, 1.0, 1.3), Vec3::new(0.5, 2.0, 0.9)),
    ]
    .map(|(centre, whole)| Slab::new(at + Vec3::Y * THICK + centre, whole));

    [Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z]
        .map(slab)
        .into_iter()
        .chain(toward_the_opening)
        .chain(standing_in_it)
        .flat_map(|slab| slab.sides())
        .chain([floor(0.5)])
        .collect()
}

fn noon() -> Sky {
    Sky {
        toward_the_sun: Vec3::new(0.4, 1.0, 0.3).normalize(),
        ..Sky::default()
    }
}

fn lamp(at: Vec3) -> Lamp {
    Lamp {
        at: (at + Vec3::Y * 2.5).as_dvec3(),
        toward: Vec3::NEG_Y,
        candela: Vec3::splat(CANDELA_OF_3000_LUMENS),
        radius: 0.05,
        cone: None,
        pattern: None,
    }
}

fn from(position: Vec3, toward: Vec3, stops: f32) -> View {
    View {
        position: position.as_dvec3(),
        toward: toward.normalize(),
        up: Vec3::Y,
        vertical_field: 1.2,
        exposure: Exposure::Held { stops },
        white: None,
        grade: Grading::NONE,
        lens: Lens::NONE,
        shutter: Shutter::NONE,
        flat: None,
    }
}

fn is_dark_by_day(lit: &mut Lit, lamp: Lamp, effort: Effort, views: &[View]) {
    let last = *views.last().expect("a view");

    let day = lit.filmed(&[], noon(), effort, views.iter().copied());
    let night = lit.filmed(&[lamp], NIGHT, effort, repeat_n(last, FRAMES));

    let [by_day, lamplit] = [&day, &night].map(|light| mean_nits(light).y);
    let brightest = day
        .iter()
        .map(|pixel| mean_nits(&[*pixel]).y)
        .fold(0.0, f32::max);

    assert!(
        lamplit > 0.0
            && by_day <= lamplit * SHARE_OF_A_LAMP_THE_DAY_MAY_COME_TO
            && brightest <= lamplit * SHARE_OF_A_LAMP_THE_DAY_MAY_COME_TO_IN_A_PIXEL,
        "{by_day} by day and {brightest} in a pixel beside {lamplit} by a lamp, from {}",
        last.position
    );
}

#[test]
fn a_closed_house_of_real_walls_is_dark_at_noon() {
    if gpu_is_skipped() {
        return;
    }

    for at in [
        Vec3::ZERO,
        Vec3::new(0.37, 0.0, 0.61),
        Vec3::new(-3.8, 0.0, 1.15),
    ] {
        let mut lit = Lit::of(&house(at, ROOM, None)).seen_at(PICTURE);

        for (position, toward) in [
            (Vec3::new(2.3, 1.7, 1.8), Vec3::new(-1.0, -0.3, -0.7)),
            (Vec3::new(-2.3, 1.5, -1.8), Vec3::new(1.0, 0.1, 1.0)),
            (Vec3::new(0.0, 1.7, 0.0), Vec3::new(-0.6, 0.6, 1.0)),
            (Vec3::new(2.4, 2.9, -1.9), Vec3::new(-1.0, -1.0, 0.8)),
            (Vec3::new(1.6, 1.0, 1.0), Vec3::new(1.0, -0.6, 1.0)),
        ] {
            let view = from(at + position, toward, 5.0);

            is_dark_by_day(&mut lit, lamp(at), RASTERIZED, &[view; FRAMES]);
        }

        lit.heard_nothing();
    }
}

#[test]
fn a_closed_hall_longer_than_the_finest_probes_reach_is_dark_at_noon_as_one_walks_it() {
    if gpu_is_skipped() {
        return;
    }

    let at = Vec3::new(0.37, 0.0, 0.61);
    let mut lit = Lit::of(&house(at, HALL, None)).seen_at(PICTURE);

    for (start, toward) in [
        (Vec3::new(14.0, 1.7, 0.0), Vec3::new(-1.0, -0.1, 0.0)),
        (Vec3::new(-14.0, 1.7, 2.2), Vec3::new(1.0, 0.0, -0.1)),
    ] {
        let ahead = toward.with_y(0.0).normalize() * METRES_WALKED_A_FRAME;
        let walked: Vec<View> = (0..FRAMES_WALKED)
            .map(|step| from(at + start + ahead * step as f32, toward, 5.0))
            .collect();

        is_dark_by_day(&mut lit, lamp(at), PLAYED, &walked);
    }

    lit.heard_nothing();
}

#[test]
fn a_house_of_real_walls_is_lit_through_its_openings_and_not_through_its_walls() {
    if gpu_is_skipped() {
        return;
    }

    let at = Vec3::new(0.37, 0.0, 0.61);

    for opening in [DOORWAY, WINDOW] {
        let squares = house(at, ROOM, Some(&opening));

        for (position, toward) in [
            (Vec3::new(2.2, 1.7, -1.7), Vec3::new(-1.0, -0.3, 0.8)),
            (Vec3::new(-2.0, 1.7, -1.5), Vec3::new(0.3, -0.3, 1.0)),
        ] {
            let view = from(at + position, toward, 9.0);

            compared(&squares, (&[], noon()), view).is_within(&THROUGH_AN_OPENING);
        }
    }
}

#[test]
fn a_house_is_dark_again_once_its_door_is_shut() {
    if gpu_is_skipped() {
        return;
    }

    let at = Vec3::new(0.37, 0.0, 0.61);
    let door = Slab::new(
        at + Vec3::new((ROOM.x + THICK) * 0.5, THICK + DOORWAY.to * 0.5, 0.0),
        Vec3::new(THICK * 0.5, DOORWAY.to + THICK, DOORWAY.wide + THICK),
    );
    let walls = house(at, ROOM, Some(&DOORWAY));

    let of_the_door = walls.len()..walls.len() + door.sides().len();
    let squares: Vec<Square> = walls.into_iter().chain(door.sides()).collect();
    let view = from(
        at + Vec3::new(-2.0, 1.7, -1.5),
        Vec3::new(1.0, -0.2, 0.4),
        5.0,
    );

    let lamps = [lamp(at)];
    let mut lit = Lit::of(&squares).seen_at(PICTURE);

    let mut nits = |(lamps, sky), door_moves, frames| {
        for slot in of_the_door.clone().map(|slot| slot as u32) {
            let placing = lit.placings.get(slot).expect("a side of the door").clone();

            lit.placings.change(
                slot,
                Placing {
                    at: placing.at + DVec3::X * door_moves,
                    ..placing
                },
            );
        }

        mean_nits(&lit.filmed(lamps, sky, RASTERIZED, repeat_n(view, frames))).y
    };

    let lamplit = nits((&lamps[..], NIGHT), 0.0, FRAMES);
    let by_day = nits((&[], noon()), METRES_THE_DOOR_STANDS_ASIDE, FRAMES);
    let once_shut = nits(
        (&[], noon()),
        -METRES_THE_DOOR_STANDS_ASIDE,
        FRAMES_AFTER_THE_DOOR_SHUT,
    );

    assert!(
        by_day > lamplit && once_shut <= lamplit * SHARE_OF_A_LAMP_LEFT_ONCE_THE_DOOR_IS_SHUT,
        "{once_shut} once shut and {by_day} before, beside {lamplit} by a lamp"
    );

    lit.heard_nothing();
}
