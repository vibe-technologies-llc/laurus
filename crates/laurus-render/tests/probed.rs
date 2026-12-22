use std::iter::repeat_n;

use glam::Vec3;
use laurus_platform::Size;
use laurus_render::{Effort, Exposure, Lamp, Lit as Lighting, Sky, View};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, Square, matt, mean_nits},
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
const SHARE_A_LIT_ROOM_MAY_DIFFER_BY: f32 = 0.05;
const SHARE_A_ROOM_LIT_BY_WHAT_GLOWS_MAY_DIFFER_BY: f32 = 0.2;
const SHARE_A_BLOCK_MAY_DIFFER_BY: f32 = 0.45;
const SHARE_A_BLOCK_LIT_BY_WHAT_GLOWS_MAY_DIFFER_BY: f32 = 0.65;
const SHARE_OF_THE_MEAN_A_BLOCK_MAY_DIFFER_BY: f32 = 0.12;
const SHARE_THAT_COMES_THROUGH_A_WALL: f32 = 0.003;
const SHARE_OF_THE_SKY_THAT_COMES_THROUGH_A_WALL: f32 = 0.0005;

const RASTERIZED: Effort = Effort {
    lit: Lighting::Rasterized,
    ..Effort::REFERENCE
};

struct Compared {
    found: Vec<f32>,
    traced: Vec<f32>,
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
    }
}

fn lamp() -> Lamp {
    Lamp {
        at: (BRIGHT_ROOM + Vec3::Y).as_dvec3(),
        toward: Vec3::NEG_Y,
        candela: Vec3::splat(100.0),
        radius: 0.05,
        cone: None,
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

fn compared(squares: &[Square], (lamps, sky): (&[Lamp], Sky), view: View) -> Compared {
    let mut lit = Lit::of(squares).seen_at(PICTURE);

    let [found, traced] = [(RASTERIZED, FRAMES), (Effort::REFERENCE, FRAMES_TRACED)]
        .map(|(effort, frames)| blocks(&lit.filmed(lamps, sky, effort, repeat_n(view, frames))));

    lit.heard_nothing();

    Compared { found, traced }
}

impl Compared {
    fn is_within(&self, share: f32, share_of_a_block: f32) {
        let [found, traced] = [&self.found, &self.traced].map(|blocks| mean(blocks));

        assert!(
            traced > 0.0 && (found - traced).abs() <= traced * share,
            "{found} rasterized against {traced} traced"
        );

        for (block, (found, traced_here)) in self.found.iter().zip(&self.traced).enumerate() {
            let most =
                traced_here * share_of_a_block + traced * SHARE_OF_THE_MEAN_A_BLOCK_MAY_DIFFER_BY;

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

    compared.is_within(SHARE_A_LIT_ROOM_MAY_DIFFER_BY, SHARE_A_BLOCK_MAY_DIFFER_BY);
}

#[test]
fn a_room_is_lit_through_its_window_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    let mut squares = room(BRIGHT_ROOM);

    squares.remove(WALL_WITH_THE_WINDOW);

    let compared = compared(&squares, (&[], noon()), within(BRIGHT_ROOM, 9.0));

    compared.is_within(SHARE_A_LIT_ROOM_MAY_DIFFER_BY, SHARE_A_BLOCK_MAY_DIFFER_BY);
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

        compared.is_within(
            SHARE_A_ROOM_LIT_BY_WHAT_GLOWS_MAY_DIFFER_BY,
            SHARE_A_BLOCK_LIT_BY_WHAT_GLOWS_MAY_DIFFER_BY,
        );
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
