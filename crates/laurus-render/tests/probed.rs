use std::iter::repeat_n;

use glam::{DVec3, Vec3};
use laurus_platform::Size;
use laurus_render::{
    Cone, Effort, Exposure, Fog, Grading, Lamp, Lens, Lit as Lighting, Shutter, Sky, View,
};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, Square, matt, mean_nits, walked},
    particles::{self, alike, one_at, solid},
};

const PICTURE: Size = Size {
    width: 96,
    height: 96,
};
const PIXELS_OF_A_BLOCK: usize = 24;
const FRAMES: usize = 48;
const FRAMES_TRACED: usize = 300;
const HALF_A_ROOM: Vec3 = Vec3::new(2.0, 1.5, 2.0);
const PAST_THE_CORNERS: f32 = 1.1;
const BRIGHT_ROOM: Vec3 = Vec3::new(2.0, 1.5, 0.0);
const DARK_ROOM: Vec3 = Vec3::new(-2.0, 1.5, 0.0);
const WALL_WITH_THE_WINDOW: usize = 3;
const CORNERS_OF_THE_DARK_ROOM: usize = 2;
const LIT: Differs = Differs {
    together: 0.05,
    a_block: 0.45,
    a_block_by_the_mean: 0.12,
};
const LIT_BY_WHAT_GLOWS: Differs = Differs {
    together: 0.07,
    a_block: 0.25,
    a_block_by_the_mean: 0.12,
};
const LIT_BY_THE_WALLS_ALL_AROUND: Differs = Differs {
    together: 0.14,
    a_block: 0.15,
    a_block_by_the_mean: 0.0,
};
const LIT_BY_A_WINDOW: Differs = Differs {
    together: 0.05,
    a_block: 0.06,
    a_block_by_the_mean: 0.0,
};
const LIT_FROM_BEHIND: Differs = Differs {
    together: 0.5,
    a_block: 0.5,
    a_block_by_the_mean: 0.0,
};
const HALF_A_PUFF: f32 = 0.4;
const SHARE_THAT_COMES_THROUGH_A_WALL: f32 = 0.003;
const SHARE_OF_THE_SKY_THAT_COMES_THROUGH_A_WALL: f32 = 0.0005;

const RASTERIZED: Effort = Effort {
    lit: Lighting::Rasterized,
    ..Effort::REFERENCE
};
pub(crate) const UNTIL_IT_SCATTERS_NO_MORE: Effort = Effort {
    bounces: 256,
    ..Effort::REFERENCE
};

pub(crate) struct Differs {
    pub(crate) together: f32,
    pub(crate) a_block: f32,
    pub(crate) a_block_by_the_mean: f32,
}

pub(crate) struct Compared {
    pub(crate) found: Vec<f32>,
    pub(crate) traced: Vec<f32>,
}

fn inward(centre: Vec3, normal: Vec3) -> Square {
    let right = if normal.y == 0.0 { Vec3::Y } else { Vec3::X };
    let up = normal.cross(right);
    let half = HALF_A_ROOM * PAST_THE_CORNERS;

    Square {
        centre,
        right: right * half.dot(right.abs()),
        up: up * half.dot(up.abs()),
        material: matt(0.5, 0.0),
    }
}

fn room(centre: Vec3) -> Vec<Square> {
    [
        Vec3::X,
        Vec3::Y,
        Vec3::Z,
        Vec3::NEG_X,
        Vec3::NEG_Y,
        Vec3::NEG_Z,
    ]
    .map(|out| inward(centre + out * HALF_A_ROOM, -out))
    .into()
}

fn within(centre: Vec3, stops: f32) -> View {
    let position = centre + Vec3::new(1.5, 1.0, 1.5);

    View {
        position: position.as_dvec3(),
        toward: (centre - Vec3::Y - position).normalize(),
        up: Vec3::Y,
        vertical_field: 1.3,
        exposure: Exposure::Held { stops },
        white: None,
        flat: None,
        grade: Grading::NONE,
        lens: Lens::NONE,
        shutter: Shutter::NONE,
    }
}

fn lamp() -> Lamp {
    Lamp {
        at: (BRIGHT_ROOM + Vec3::Y).as_dvec3(),
        toward: Vec3::NEG_Y,
        candela: Vec3::splat(100.0),
        radius: 0.05,
        cone: None,
        pattern: None,
    }
}

fn noon() -> Sky {
    Sky {
        toward_the_sun: Vec3::Y,
        ..Sky::default()
    }
}

fn blocks(light: &[[f32; 4]]) -> Vec<f32> {
    let across = PICTURE.width as usize;
    let blocks_across = across / PIXELS_OF_A_BLOCK;

    (0..blocks_across * blocks_across)
        .map(|block| {
            let [column, row] =
                [block % blocks_across, block / blocks_across].map(|at| at * PIXELS_OF_A_BLOCK);
            let pixels: Vec<[f32; 4]> = (row..row + PIXELS_OF_A_BLOCK)
                .flat_map(|row| {
                    let first = row * across + column;

                    light[first..first + PIXELS_OF_A_BLOCK].iter().copied()
                })
                .collect();

            mean_nits(&pixels).y
        })
        .collect()
}

fn mean(blocks: &[f32]) -> f32 {
    blocks.iter().sum::<f32>() / blocks.len() as f32
}

fn rasterized(squares: &[Square], (lamps, sky): (&[Lamp], Sky), view: View) -> Vec<f32> {
    let mut lit = Lit::of(squares).seen_at(PICTURE);

    let found = blocks(&lit.filmed(lamps, sky, RASTERIZED, repeat_n(view, FRAMES)));

    lit.heard_nothing();

    found
}

pub(crate) fn compared(squares: &[Square], light: (&[Lamp], Sky), view: View) -> Compared {
    compared_in(Lit::of(squares), light, view)
}

pub(crate) fn compared_in(lit: Lit, light: (&[Lamp], Sky), view: View) -> Compared {
    compared_by(lit, light, view, Effort::REFERENCE)
}

pub(crate) fn compared_by(
    lit: Lit,
    (lamps, sky): (&[Lamp], Sky),
    view: View,
    reference: Effort,
) -> Compared {
    let mut lit = lit.seen_at(PICTURE);

    let [found, traced] = [(RASTERIZED, FRAMES), (reference, FRAMES_TRACED)]
        .map(|(effort, frames)| blocks(&lit.filmed(lamps, sky, effort, repeat_n(view, frames))));

    lit.heard_nothing();

    Compared { found, traced }
}

impl Compared {
    pub(crate) fn is_within(&self, most: &Differs) {
        let [found, traced] = [&self.found, &self.traced].map(|blocks| mean(blocks));

        assert!(
            traced > 0.0 && (found - traced).abs() <= traced * most.together,
            "{found} rasterized against {traced} traced"
        );

        for (block, (found, traced_here)) in self.found.iter().zip(&self.traced).enumerate() {
            let most = traced_here * most.a_block + traced * most.a_block_by_the_mean;

            assert!(
                (found - traced_here).abs() <= most,
                "{found} rasterized against {traced_here} traced in block {block}"
            );
        }
    }
}

#[test]
fn a_room_is_filled_by_what_its_walls_give_back_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    let compared = compared(
        &room(BRIGHT_ROOM),
        (&[lamp()], NIGHT),
        within(BRIGHT_ROOM, 5.0),
    );

    compared.is_within(&LIT);
}

#[test]
fn a_room_is_lit_through_its_window_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    let mut squares = room(BRIGHT_ROOM);

    squares.remove(WALL_WITH_THE_WINDOW);

    let compared = compared(&squares, (&[], noon()), within(BRIGHT_ROOM, 9.0));

    compared.is_within(&LIT);
}

#[test]
fn a_room_is_lit_by_what_glows_in_it_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    for (up, half) in [(1.4, 0.3), (0.5, 0.05)] {
        let glowing = Square {
            centre: BRIGHT_ROOM + Vec3::Y * up,
            right: Vec3::X * half,
            up: Vec3::Z * half,
            material: matt(0.5, 300.0),
        };
        let squares: Vec<Square> = room(BRIGHT_ROOM).into_iter().chain([glowing]).collect();

        let compared = compared(&squares, (&[], NIGHT), within(BRIGHT_ROOM, 5.0));

        compared.is_within(&LIT_BY_WHAT_GLOWS);
    }
}

#[test]
fn a_dark_room_beside_a_bright_one_stays_dark() {
    if gpu_is_skipped() {
        return;
    }

    let squares: Vec<Square> = room(BRIGHT_ROOM)
        .into_iter()
        .chain(room(DARK_ROOM))
        .collect();

    let [bright, dark] = [BRIGHT_ROOM, DARK_ROOM]
        .map(|room| rasterized(&squares, (&[lamp()], NIGHT), within(room, 5.0)));

    let bright = mean(&bright);
    let lighter_than_dark = dark.iter().filter(|dark| **dark > bright * 0.005).count();

    assert!(
        bright > 0.0 && mean(&dark) <= bright * SHARE_THAT_COMES_THROUGH_A_WALL,
        "{} beside {bright}",
        mean(&dark)
    );
    assert!(lighter_than_dark <= CORNERS_OF_THE_DARK_ROOM, "{dark:?}");
}

#[test]
fn a_closed_room_keeps_the_sky_out() {
    if gpu_is_skipped() {
        return;
    }

    let view = within(BRIGHT_ROOM, 9.0);

    let closed = rasterized(&room(BRIGHT_ROOM), (&[], noon()), view);
    let sky = rasterized(
        &room(BRIGHT_ROOM + Vec3::Y * 100.0),
        (&[], noon()),
        View {
            toward: Vec3::new(1.0, 1.0, 0.0).normalize(),
            ..view
        },
    );

    assert!(
        mean(&sky) > 0.0
            && mean(&closed) <= mean(&sky) * SHARE_OF_THE_SKY_THAT_COMES_THROUGH_A_WALL,
        "{} under a sky of {}",
        mean(&closed),
        mean(&sky)
    );
}

fn with_a_puff_in_it(
    squares: &[Square],
    (lamps, sky): (&[Lamp], Sky),
    (aside, stops): (f32, f32),
) -> Compared {
    let mut lit = Lit::of(squares);
    let puff = BRIGHT_ROOM + Vec3::NEG_Y * 0.4;
    let position = BRIGHT_ROOM + Vec3::new(aside, 1.0, 1.5);

    lit.emitters = vec![vec![one_at(
        1,
        puff.as_dvec3(),
        alike(solid(HALF_A_PUFF, 0.8)),
        1.0,
    )]];

    compared_in(
        lit,
        (lamps, sky),
        View {
            position: position.as_dvec3(),
            toward: (puff - position).normalize(),
            vertical_field: 0.03,
            ..within(BRIGHT_ROOM, stops)
        },
    )
}

#[test]
fn a_puff_in_a_room_is_lit_by_what_the_walls_give_back_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    let closed = room(BRIGHT_ROOM);
    let mut with_a_window = room(BRIGHT_ROOM);

    with_a_window.remove(WALL_WITH_THE_WINDOW);

    let by_a_lamp =
        [1.5, 0.0].map(|aside| with_a_puff_in_it(&closed, (&[lamp()], NIGHT), (aside, 5.0)));
    let by_day =
        [0.0, -1.5].map(|aside| with_a_puff_in_it(&with_a_window, (&[], noon()), (aside, 9.0)));
    let of_its_dark_side = with_a_puff_in_it(&with_a_window, (&[], noon()), (1.5, 9.0));

    for compared in by_a_lamp {
        compared.is_within(&LIT_BY_THE_WALLS_ALL_AROUND);
    }

    for compared in by_day {
        compared.is_within(&LIT_BY_A_WINDOW);
    }

    of_its_dark_side.is_within(&LIT_FROM_BEHIND);
}

#[test]
fn a_puff_in_a_closed_room_takes_no_light_of_the_sky() {
    if gpu_is_skipped() {
        return;
    }

    let mut open = room(BRIGHT_ROOM);

    open.truncate(WALL_WITH_THE_WINDOW);

    let [closed, open] = [room(BRIGHT_ROOM), open]
        .map(|squares| mean(&with_a_puff_in_it(&squares, (&[], noon()), (1.5, 9.0)).found));

    assert!(
        open > 0.0 && closed <= open * SHARE_OF_THE_SKY_THAT_COMES_THROUGH_A_WALL,
        "{closed} in a closed room and {open} in an open one"
    );
}

#[test]
fn fog_close_about_a_lamp_never_flashes_over_a_wall_far_from_it() {
    if gpu_is_skipped() {
        return;
    }

    let wall = Square {
        centre: Vec3::new(0.0, 0.0, -12.0),
        right: Vec3::X * 12.0,
        up: Vec3::Y * 12.0,
        material: matt(0.5, 0.0),
    };
    let upward = Lamp {
        at: DVec3::new(0.0, 8.0, -4.0),
        toward: Vec3::Y,
        candela: Vec3::splat(400.0),
        cone: Some(Cone {
            inner: 0.5,
            outer: 0.6,
        }),
        ..lamp()
    };
    let view = View {
        position: DVec3::new(0.0, 0.0, 6.0),
        toward: Vec3::NEG_Z,
        ..within(Vec3::ZERO, 2.0)
    };

    let mut lit = Lit::of(&[wall]).seen_at(PICTURE);

    lit.fog = Some(Fog {
        lost_a_metre: 0.006,
        reflects: Vec3::splat(0.95),
        forward: 0.0,
        level: 0.0,
        thins_over: 1e4,
    });

    let found = [66, 132, 252, 396].map(|frames| {
        let walked = walked(view, DVec3::X * 0.01, frames);

        mean_nits(&lit.filmed(&[upward], NIGHT, particles::RASTERIZED, walked)).y
    });
    let [least, most] = [f32::min, f32::max].map(|further| found.into_iter().reduce(further));

    assert!(
        least
            .zip(most)
            .is_some_and(|(least, most)| least > 0.0 && most < least * 1.5),
        "the wall is lit by {found:?} nits"
    );

    lit.heard_nothing();
}
