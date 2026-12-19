use glam::Vec3;
use laurus_color::{
    Primaries,
    spectrum::{gathered, of_a_black_body, whole},
};
use laurus_vk::Shared;

use crate::{scene::Sky, shaders};

const BANDS: usize = 8;
const SHORTEST: f64 = 390.0;
const NANOMETRES_A_BAND: f64 = 40.0;

const GROUND: f64 = 6360.0;
const TOP: f64 = 6460.0;
const HEIGHT_OF_THE_EYE: f64 = 0.2;

const RAYLEIGH_AT_550: f64 = 13.558e-3;
const RAYLEIGH_HEIGHT: f64 = 8.0;
const MIE: f64 = 3.996e-3;
const MIE_TAKEN: f64 = 4.40e-3;
const MIE_HEIGHT: f64 = 1.2;
const FORWARDNESS: f64 = 0.8;
const OZONE_AT_550: f64 = 1.881e-3;
const OZONE_MIDDLE: f64 = 25.0;
const OZONE_REACH: f64 = 15.0;
const OZONE_CROSS_SECTION_AT_550: f64 = 3.3;
const OZONE_CROSS_SECTIONS: [f64; BANDS] = [0.02, 0.2, 0.85, 2.4, 4.4, 4.5, 2.5, 1.0];

const STEPS: u32 = 64;

type Bands = [f64; BANDS];

fn middle(band: usize) -> f64 {
    SHORTEST + NANOMETRES_A_BAND * (band as f64 + 0.5)
}

fn rayleigh() -> Bands {
    std::array::from_fn(|band| RAYLEIGH_AT_550 * (550.0 / middle(band)).powi(4))
}

fn ozone() -> Bands {
    OZONE_CROSS_SECTIONS.map(|held| OZONE_AT_550 * held / OZONE_CROSS_SECTION_AT_550)
}

fn working_light_of_each(kelvin: f64) -> [Bands; 3] {
    let sun = |nanometres| of_a_black_body(kelvin, nanometres);
    let bright = whole(sun)[1];
    let mut working = [[0.0; BANDS]; 3];

    let Some(from_xyz) = Primaries::WORKING.from_xyz() else {
        return working;
    };

    for band in 0..BANDS {
        let from = SHORTEST + NANOMETRES_A_BAND * band as f64;
        let light = from_xyz * gathered(sun, from, from + NANOMETRES_A_BAND);

        for (row, part) in working.iter_mut().zip(light) {
            row[band] = part / bright;
        }
    }

    working
}

fn passed_by(sky: &Sky, sine: f64) -> Bands {
    let from = GROUND + HEIGHT_OF_THE_EYE;
    let nearest = from * sine;

    let horizon = nearest.mul_add(nearest, GROUND.mul_add(GROUND, -(from * from)));

    if nearest < 0.0 && horizon >= 0.0 {
        return [0.0; BANDS];
    }

    let far = -nearest
        + (nearest * nearest - from * from + TOP * TOP)
            .max(0.0)
            .sqrt();
    let step = far / f64::from(STEPS);
    let (mut thin, mut low, mut high) = (0.0, 0.0, 0.0);

    for index in 0..STEPS {
        let along = step * (f64::from(index) + 0.5);
        let above = (from * from + along * along + 2.0 * along * nearest).sqrt() - GROUND;

        thin += (-above / RAYLEIGH_HEIGHT).exp() * step;
        low += (-above / MIE_HEIGHT).exp() * step;
        high += (1.0 - (above - OZONE_MIDDLE).abs() / OZONE_REACH).max(0.0) * step;
    }

    let haze = MIE_TAKEN * f64::from(sky.haze) * low;
    let (rayleigh, ozone) = (rayleigh(), ozone());

    std::array::from_fn(|band| (-(rayleigh[band] * thin + ozone[band] * high + haze)).exp())
}

fn halves(bands: Bands) -> [[f32; 4]; 2] {
    [0, 4].map(|from| std::array::from_fn(|band| bands[from + band] as f32))
}

pub fn sunlight_at_the_ground(sky: &Sky) -> Vec3 {
    let sine = f64::from(sky.toward_the_sun.normalize_or(Vec3::Y).y);
    let passed = passed_by(sky, sine);
    let working = working_light_of_each(f64::from(sky.kelvin));
    let light = working.map(|row| {
        row.iter()
            .zip(passed)
            .map(|(part, passed)| part * passed)
            .sum::<f64>()
    });

    (Vec3::from(light.map(|part| part as f32)) * sky.lux_above_the_air).max(Vec3::ZERO)
}

pub fn dome(sky: &Sky, exposure: f32) -> Shared {
    let [rayleigh_low, rayleigh_high] = halves(rayleigh());
    let [ozone_low, ozone_high] = halves(ozone());
    let lux = f64::from(sky.lux_above_the_air * exposure);
    let [
        [red_low, red_high],
        [green_low, green_high],
        [blue_low, blue_high],
    ] = working_light_of_each(f64::from(sky.kelvin)).map(|row| halves(row.map(|part| part * lux)));

    Shared::of(
        &shaders::Dome {
            rayleigh_low,
            rayleigh_high,
            ozone_low,
            ozone_high,
            red_low,
            red_high,
            green_low,
            green_high,
            blue_low,
            blue_high,
            toward_the_sun: sky.toward_the_sun.normalize_or(Vec3::Y).to_array(),
            ground: GROUND as f32,
            top: TOP as f32,
            height_of_the_eye: HEIGHT_OF_THE_EYE as f32,
            rayleigh_height: RAYLEIGH_HEIGHT as f32,
            mie_height: MIE_HEIGHT as f32,
            mie: MIE as f32 * sky.haze,
            mie_taken: MIE_TAKEN as f32 * sky.haze,
            forwardness: FORWARDNESS as f32,
            ozone_middle: OZONE_MIDDLE as f32,
            ozone_reach: OZONE_REACH as f32,
            reflectance: sky.ground_reflectance,
        }
        .bytes(),
    )
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::sunlight_at_the_ground;
    use crate::scene::Sky;

    fn sun_at(degrees: f32) -> Vec3 {
        let (sine, cosine) = degrees.to_radians().sin_cos();

        sunlight_at_the_ground(&Sky {
            toward_the_sun: Vec3::new(cosine, sine, 0.0),
            ..Sky::default()
        })
    }

    #[test]
    fn the_sun_dims_and_reddens_as_it_sinks_and_is_gone_below_the_ground() {
        let [high, low, setting, set] = [60.0, 10.0, 1.0, -2.0].map(sun_at);

        assert!((75_000.0..115_000.0).contains(&high.y), "{high}");
        assert!(high.y > low.y && low.y > setting.y && setting.y > 0.0);
        assert!(low.x / low.z > high.x / high.z);
        assert!(setting.x / setting.y > low.x / low.y);
        assert_eq!(set, Vec3::ZERO);
    }
}
