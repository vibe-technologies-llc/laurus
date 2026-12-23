use std::f32::consts::PI;

use glam::Vec3;
use laurus_core::Coding;
use laurus_platform::Size;
use laurus_render::{Exposure, PicturedSky, Sky, Texels, World};

pub const HELD: Exposure = Exposure::Held { stops: 9.0 };

const HIGH: u32 = 64;
const NITS_OF_THE_WALLS: f32 = 190.0;
const WALLS: [f32; 3] = [0.22, 0.5, 1.0];
const BOXES: [SoftBox; 2] = [
    SoftBox {
        toward: Vec3::new(-0.7, 0.9, 0.8),
        across: 0.42,
        times: 22.0,
    },
    SoftBox {
        toward: Vec3::new(1.0, 0.35, -0.5),
        across: 0.3,
        times: 11.0,
    },
];
const BITS_OF_A_PART: i32 = 9;
const BIAS_OF_THE_EXPONENT: i32 = 15;

struct SoftBox {
    toward: Vec3,
    across: f32,
    times: f32,
}

impl SoftBox {
    fn shines(&self, toward: Vec3) -> f32 {
        let apart = toward.angle_between(self.toward);
        let within = ((self.across - apart) / (self.across * 0.25)).clamp(0.0, 1.0);

        self.times * within * within * (3.0 - 2.0 * within)
    }
}

fn light_from(toward: Vec3) -> f32 {
    let [floor, wall, ceiling] = WALLS;

    let walls = if toward.y < 0.0 {
        wall + (floor - wall) * -toward.y
    } else {
        wall + (ceiling - wall) * toward.y
    };

    walls + BOXES.iter().map(|light| light.shines(toward)).sum::<f32>()
}

fn shared_exponent(grey: f32) -> [u8; 4] {
    let exponent = (grey.log2().floor() as i32 + BIAS_OF_THE_EXPONENT + 1).clamp(0, 31);
    let scale = 2.0_f32.powi(BIAS_OF_THE_EXPONENT + BITS_OF_A_PART - exponent);

    let part = ((grey * scale).round() as u32).min((1 << BITS_OF_A_PART) - 1);

    (part | part << 9 | part << 18 | (exponent as u32) << 27).to_le_bytes()
}

fn toward([x, y]: [u32; 2], [width, height]: [u32; 2]) -> Vec3 {
    let (east, north) = ((x as f32 + 0.5) / width as f32 * 2.0 * PI - PI).sin_cos();
    let (away, up) = ((y as f32 + 0.5) / height as f32 * PI).sin_cos();

    Vec3::new(east * away, up, -north * away)
}

pub fn lit_evenly(world: &mut World) -> laurus_render::Result<Sky> {
    let levels: Vec<Vec<u8>> = (0..=HIGH.ilog2() + 1)
        .map(|level| {
            let sides = [(HIGH * 2) >> level, (HIGH >> level).max(1)];

            (0..sides[1])
                .flat_map(|y| (0..sides[0]).map(move |x| [x, y]))
                .flat_map(|at| shared_exponent(light_from(toward(at, sides))))
                .collect()
        })
        .collect();

    let mut loader = world.loader();

    let texture = loader.texture(&Texels {
        coding: Coding::SharedExponent,
        size: Size {
            width: HIGH * 2,
            height: HIGH,
        },
        levels: &levels,
    })?;
    let parcel = world.take_in(loader.parcel()?)?;

    Ok(Sky {
        toward_the_sun: Vec3::Y,
        lux_above_the_air: 0.0,
        picture: Some(PicturedSky {
            picture: world.sky_picture(parcel, texture, texture)?,
            nits: NITS_OF_THE_WALLS,
            turned: 0.0,
            sun: None,
        }),
        ..Sky::default()
    })
}
