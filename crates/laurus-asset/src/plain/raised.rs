use glam::Vec3;

use super::{Built, pictured};

const ACROSS_A_METRE: u32 = 384;

const HALF_A_CRATE: f32 = 0.5;
const POST: f32 = 0.1;
const RAILS_STAND_BACK: f32 = 0.004;
const BOARDS_STAND_BACK: f32 = 0.024;
const THICKNESS_OF_A_BOARD: f32 = 0.03;

const WALL: Vec3 = Vec3::new(4.0, 2.4, 0.24);

const BOARDS_IN_A_METRE: u32 = 5;
const GAP: u32 = 2;
const WOOD: [u8; 3] = [148, 104, 62];
const DARK_WOOD: [u8; 3] = [66, 43, 26];

const COURSES_IN_A_METRE: u32 = 12;
const BRICKS_IN_A_METRE: u32 = 4;
const MORTAR: u32 = 4;
const GRAIN_OF_GRIT: u32 = 4;
const BRICK: [u8; 3] = [142, 66, 48];
const GREY_OF_MORTAR: [u8; 3] = [158, 152, 142];

fn scattered(at: [u32; 2]) -> f32 {
    let mixed = at[0]
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add(at[1].wrapping_mul(0x85EB_CA77));
    let mixed = (mixed ^ (mixed >> 15)).wrapping_mul(0xC2B2_AE3D);

    (mixed ^ (mixed >> 13)) as f32 / u32::MAX as f32
}

fn shaded(colour: [u8; 3], by: f32) -> [u8; 3] {
    colour.map(|part| (f32::from(part) * by) as u8)
}

fn coloured(colour: impl Fn([u32; 2]) -> [u8; 3]) -> Vec<u8> {
    let pixels: Vec<u8> = (0..ACROSS_A_METRE)
        .flat_map(|row| (0..ACROSS_A_METRE).map(move |column| [column, row]))
        .flat_map(colour)
        .collect();

    pictured(png::ColorType::Rgb, [ACROSS_A_METRE; 2], &pixels)
}

impl Built {
    fn and_a_slab(&mut self, at: Vec3, size: Vec3) {
        let slab = Self::slab(size);
        let first = self.places.len() as u32;

        self.places
            .extend(slab.places.iter().map(|place| *place + at));
        self.normals.extend(slab.normals);
        self.within.extend(slab.within);
        self.indices
            .extend(slab.indices.iter().map(|index| first + index));
    }
}

pub fn crate_of_boards() -> Built {
    let mut built = Built::default();
    let sides = [-1.0, 1.0];
    let post = HALF_A_CRATE - POST * 0.5;
    let rail = post - RAILS_STAND_BACK;
    let board = HALF_A_CRATE - BOARDS_STAND_BACK - THICKNESS_OF_A_BOARD * 0.5;
    let between = 2.0 * post;

    for one in sides {
        for other in sides {
            built.and_a_slab(
                Vec3::new(one * post, 0.0, other * post),
                Vec3::new(POST, 2.0 * HALF_A_CRATE, POST),
            );
            built.and_a_slab(
                Vec3::new(0.0, one * rail, other * rail),
                Vec3::new(between, POST, POST),
            );
            built.and_a_slab(
                Vec3::new(one * rail, other * rail, 0.0),
                Vec3::new(POST, POST, between),
            );
        }

        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            built.and_a_slab(
                axis * one * board,
                Vec3::splat(between) + axis * (THICKNESS_OF_A_BOARD - between),
            );
        }
    }

    built
}

pub fn wall() -> Built {
    Built::slab(WALL)
}

pub fn boards() -> Vec<u8> {
    let across = ACROSS_A_METRE / BOARDS_IN_A_METRE;

    coloured(|[column, row]| {
        let board = (row / across).min(BOARDS_IN_A_METRE - 1);
        let is_a_gap = row - board * across < GAP;

        if is_a_gap {
            return DARK_WOOD;
        }

        let of_the_board = scattered([board, 7]);
        let of_the_grain = scattered([row, 31]);
        let along_the_grain = scattered([column / 24, row * 3 + 1]);

        shaded(
            WOOD,
            0.78 + 0.2 * of_the_board + 0.12 * of_the_grain + 0.1 * along_the_grain,
        )
    })
}

pub fn bricks() -> Vec<u8> {
    let [length, height] =
        [BRICKS_IN_A_METRE, COURSES_IN_A_METRE].map(|many| ACROSS_A_METRE / many);

    coloured(|[column, row]| {
        let course = row / height;
        let along = (column + course % 2 * length / 2) % ACROSS_A_METRE;
        let is_mortar = row % height < MORTAR || along % length < MORTAR;
        let grit = scattered([column / GRAIN_OF_GRIT, row / GRAIN_OF_GRIT]);

        if is_mortar {
            shaded(GREY_OF_MORTAR, 0.9 + 0.1 * grit)
        } else {
            shaded(
                BRICK,
                0.75 + 0.4 * scattered([along / length, course]) + 0.1 * grit,
            )
        }
    })
}
