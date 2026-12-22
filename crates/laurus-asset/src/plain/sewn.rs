use std::f32::consts::FRAC_PI_2;

use glam::{Vec2, Vec3};

use super::{Built, pictured};

const FLAG: Vec2 = Vec2::new(1.5, 1.0);
const THREADS_OF_A_FLAG: [u32; 2] = [30, 20];

const SHOULDERS: f32 = 1.47;
const HEM: f32 = 0.42;
const ROUND_THE_SHOULDERS: Vec2 = Vec2::new(0.19, 0.17);
const ROUND_THE_HEM: Vec2 = Vec2::new(0.44, 0.40);
const TURN_TO_ITS_EDGES: f32 = FRAC_PI_2 * 0.9;
const THREADS_OF_A_CAPE: [u32; 2] = [20, 24];

const PIXELS: [u32; 2] = [96, 64];
const DEEP_BLUE: [u8; 3] = [24, 52, 108];
const CREAM: [u8; 3] = [226, 214, 184];
const CRIMSON: [u8; 3] = [132, 20, 26];
const GOLD: [u8; 3] = [186, 138, 48];

fn sheet([across, down]: [u32; 2], place: impl Fn(Vec2) -> Vec3) -> Built {
    let mut built = Built::default();
    let a_hair = 1e-3;

    for row in 0..=down {
        for column in 0..=across {
            let within = Vec2::new(column as f32 / across as f32, row as f32 / down as f32);
            let along = place(within + Vec2::X * a_hair) - place(within - Vec2::X * a_hair);
            let below = place(within + Vec2::Y * a_hair) - place(within - Vec2::Y * a_hair);

            built.corner(place(within), below.cross(along).normalize(), within);
        }
    }

    for row in 0..down {
        for column in 0..across {
            let corner = row * (across + 1) + column;
            let below = corner + across + 1;

            built.quad([corner, below, below + 1, corner + 1]);
        }
    }

    built
}

fn dyed(colour: impl Fn([u32; 2]) -> [u8; 3]) -> Vec<u8> {
    let [width, height] = PIXELS;

    let pixels: Vec<u8> = (0..height)
        .flat_map(|row| (0..width).map(move |column| [column, row]))
        .flat_map(colour)
        .collect();

    pictured(png::ColorType::Rgb, PIXELS, &pixels)
}

pub fn flag() -> Built {
    sheet(THREADS_OF_A_FLAG, |within| {
        (within * FLAG * Vec2::new(1.0, -1.0)).extend(0.0)
    })
}

pub fn cape() -> Built {
    sheet(THREADS_OF_A_CAPE, |within| {
        let round = ROUND_THE_SHOULDERS.lerp(ROUND_THE_HEM, within.y);
        let (aside, behind) = ((1.0 - 2.0 * within.x) * TURN_TO_ITS_EDGES).sin_cos();

        Vec3::new(
            round.x * aside,
            SHOULDERS + (HEM - SHOULDERS) * within.y,
            -round.y * behind,
        )
    })
}

pub fn bunting() -> Vec<u8> {
    let [_, height] = PIXELS;

    dyed(|[_, row]| {
        let is_in_the_middle = (height / 3..height * 2 / 3).contains(&row);

        if is_in_the_middle { CREAM } else { DEEP_BLUE }
    })
}

pub fn hemmed() -> Vec<u8> {
    let [width, height] = PIXELS;
    let hem = height / 16;

    dyed(|[column, row]| {
        let is_hem = row + hem >= height || column < hem || column + hem >= width;

        if is_hem { GOLD } else { CRIMSON }
    })
}
