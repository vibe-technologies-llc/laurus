use std::iter::repeat_n;

use glam::{Vec2, Vec3};

use super::{ARMS, CHEST, HEAD, HIPS, LEGS, LIMBS, NECK, SPINE, block, limb, shod};
use crate::plain::{Built, pictured};

const PIXELS_OF_A_CLOTH: u32 = 16;

#[derive(Clone, Copy)]
enum Cloth {
    Skin,
    Hair,
    Shirt,
    Trousers,
    Shoes,
    Pack,
    Strap,
    Gloves,
}

const CLOTHS: [(Cloth, [u8; 3]); 8] = [
    (Cloth::Skin, [0xc9, 0x8d, 0x6b]),
    (Cloth::Hair, [0x2a, 0x1c, 0x18]),
    (Cloth::Shirt, [0x27, 0x35, 0x6b]),
    (Cloth::Trousers, [0x2b, 0x2d, 0x38]),
    (Cloth::Shoes, [0xf4, 0xf1, 0xea]),
    (Cloth::Pack, [0xff, 0x5a, 0x36]),
    (Cloth::Strap, [0xe8, 0x44, 0x24]),
    (Cloth::Gloves, [0xf0, 0xb4, 0x2c]),
];

const HEAD_OF_HAIR: (Vec3, Vec3, Vec2) = (
    Vec3::new(0.0, 1.68, -0.018),
    Vec3::new(0.0, 1.735, -0.012),
    Vec2::new(0.088, 0.104),
);
const PACK: [Vec3; 2] = [Vec3::new(-0.11, 1.16, -0.21), Vec3::new(0.11, 1.44, -0.09)];
const POCKET: [Vec3; 2] = [Vec3::new(-0.08, 1.18, -0.245), Vec3::new(0.08, 1.31, -0.2)];

pub fn clothes() -> Vec<u8> {
    let pixels: Vec<u8> = (0..PIXELS_OF_A_CLOTH)
        .flat_map(|_| {
            CLOTHS
                .iter()
                .flat_map(|(_, colour)| repeat_n(*colour, PIXELS_OF_A_CLOTH as usize))
        })
        .flatten()
        .collect();

    pictured(
        png::ColorType::Rgb,
        [PIXELS_OF_A_CLOTH * CLOTHS.len() as u32, PIXELS_OF_A_CLOTH],
        &pixels,
    )
}

fn wears(joint: usize) -> Cloth {
    match joint {
        HIPS => Cloth::Trousers,
        SPINE | CHEST => Cloth::Shirt,
        NECK | HEAD => Cloth::Skin,

        _ if LEGS
            .iter()
            .any(|[_, _, foot]| joint >= *foot && joint <= foot + 1) =>
        {
            Cloth::Shoes
        }

        _ if LEGS.iter().any(|leg| leg.contains(&joint)) => Cloth::Trousers,
        _ if ARMS.iter().any(|[arm, _]| joint == *arm) => Cloth::Shirt,
        _ if ARMS.iter().any(|[_, forearm]| joint == *forearm) => Cloth::Skin,
        _ => Cloth::Gloves,
    }
}

fn dyed(built: &mut Built, from: usize, cloth: Cloth) {
    let across = (cloth as usize as f32 + 0.5) / CLOTHS.len() as f32;

    for within in &mut built.within[from..] {
        *within = Vec2::new(across, 0.5);
    }
}

pub fn dressed() -> Built {
    let mut built = Built::default();

    for (joint, from, to, thick) in LIMBS {
        let first = built.places.len();

        limb(&mut built, joint, [from, to], thick);
        dyed(&mut built, first, wears(joint));
    }

    let first = built.places.len();

    shod(&mut built);
    dyed(&mut built, first, Cloth::Shoes);

    let first = built.places.len();
    let (from, to, thick) = HEAD_OF_HAIR;

    limb(&mut built, HEAD, [from, to], thick);
    dyed(&mut built, first, Cloth::Hair);

    for ([least, most], cloth) in [(PACK, Cloth::Pack), (POCKET, Cloth::Strap)] {
        let first = built.places.len();

        block(&mut built, CHEST, least, most);
        dyed(&mut built, first, cloth);
    }

    built
}
