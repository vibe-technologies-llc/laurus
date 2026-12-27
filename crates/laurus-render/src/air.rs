use std::f64::consts::TAU;

use glam::{Quat, Vec3};
use laurus_color::{
    Chromaticity, Primaries,
    spectrum::{gathered, of_a_black_body, whole},
};
use laurus_vk::Shared;

use crate::{
    scene::{Moon, Sky},
    shaders,
};

const PI: f32 = std::f32::consts::PI;
const BANDS: usize = 8;
const SHORTEST: f64 = 390.0;
const NANOMETRES_A_BAND: f64 = 40.0;

const GROUND: f64 = 6360.0;
const TOP: f64 = 6460.0;
const LOWEST_EYE: f64 = 0.001;
const HIGHEST_EYE: f64 = TOP - GROUND - 0.1;
const METRES_IN_A_KILOMETRE: f64 = 1000.0;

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

const HIGHEST_THAT_IS_LIT: f64 = 10.0;
const SINE_OF_THE_SUN_WHEN_ITS_LIGHT_IS_GONE: f32 = -0.342;
const SINE_OF_THE_SUN_WHEN_STARS_COME_OUT: f32 = -0.05;

const MAGNITUDES_FROM_THE_SUN_TO_A_FULL_MOON: f32 = 14.0;
const KELVIN_OF_MOONLIGHT: f64 = 4100.0;
const WIDEST_PHASE_OF_THE_MOON: f32 = 3.13;
const LEAST_SINE_ACROSS: f64 = 1e-4;

const NITS_OF_THE_NIGHT: f32 = 2.4e-4;
const KELVIN_OF_THE_NIGHT: f64 = 5600.0;
const LUX_OF_THE_FAINTEST_STAR: f32 = 6.4e-9;
const KELVIN_OF_A_WARM_STAR: f64 = 4000.0;
const KELVIN_OF_A_COOL_STAR: f64 = 12_000.0;
const POLE_OF_THE_BAND: Vec3 = Vec3::new(0.62, 0.48, 0.62);
const MIDDLE_OF_THE_BAND: Vec3 = Vec3::new(0.61, 0.0, -0.61);

type Bands = [f64; BANDS];

#[derive(Clone, Copy)]
struct Shining {
    toward: Vec3,
    lux: f32,
    working: [Bands; 3],
    angle_across: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Moonlit {
    pub toward: Vec3,
    pub toward_the_sun: Vec3,
    pub cosine: f32,
    pub sine: f32,
    pub light: Vec3,
    pub over_its_disc: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Starlit {
    pub warm: Vec3,
    pub cool: Vec3,
    pub turned: [f32; 4],
}

#[derive(Clone, Copy, Debug)]
pub struct Lost {
    pub by_the_air: Vec3,
    pub air_thins: f32,
    pub by_the_haze: f32,
    pub haze_thins: f32,
    pub haze_gives_back: f32,
    pub forwardness: f32,
}

pub struct Heavens {
    kilometres: f64,
    sky: Sky,
    sun: Shining,
    moon: Option<Shining>,
    main: Shining,
    other: Option<Shining>,
    pub moon_shines: bool,
    pub sun_shines: bool,
}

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

fn evened(working: [Bands; 3]) -> [Bands; 3] {
    working.map(|row| {
        let together: f64 = row.iter().sum();

        row.map(|part| part / together)
    })
}

fn seen(working: &[Bands; 3], light: Bands) -> Vec3 {
    let seen = working.each_ref().map(|row| {
        row.iter()
            .zip(light)
            .map(|(part, light)| part * light)
            .sum::<f64>() as f32
    });

    Vec3::from(seen).max(Vec3::ZERO)
}

fn passed_by(haze: f32, above: f64, sine: f64) -> Bands {
    let from = GROUND + above;
    let nearest = from * sine;
    let horizon = above * (2.0 * GROUND + above);

    if nearest < 0.0 && nearest * nearest >= horizon {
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

    let haze = MIE_TAKEN * f64::from(haze) * low;
    let (rayleigh, ozone) = (rayleigh(), ozone());

    std::array::from_fn(|band| (-(rayleigh[band] * thin + ozone[band] * high + haze)).exp())
}

fn halves(bands: Bands) -> [[f32; 4]; 2] {
    [0, 4].map(|from| std::array::from_fn(|band| bands[from + band] as f32))
}

fn spread(working: &[Bands; 3], lux: f32) -> shaders::Spread {
    let [
        [red_low, red_high],
        [green_low, green_high],
        [blue_low, blue_high],
    ] = working
        .each_ref()
        .map(|row| halves(row.map(|part| part * f64::from(lux))));

    shaders::Spread {
        red_low,
        red_high,
        green_low,
        green_high,
        blue_low,
        blue_high,
    }
}

fn of_one_nit(kelvin: f64) -> Vec3 {
    Primaries::WORKING
        .light_of(Chromaticity::of_a_black_body(kelvin))
        .map_or(Vec3::ONE, |light| {
            Vec3::from(light.map(|part| part as f32)).max(Vec3::ZERO)
        })
}

pub fn share_of_a_full_moon(phase: f32) -> f32 {
    let degrees = phase.to_degrees();

    10.0_f32.powf(-0.4 * 4.0e-9_f32.mul_add(degrees.powi(4), 0.026 * degrees))
}

fn of_a_dusty_ball(phase: f32) -> f32 {
    let half = phase.clamp(0.0, WIDEST_PHASE_OF_THE_MOON) * 0.5;

    if half < 1e-3 {
        return 1.0;
    }

    1.0 + half.sin() * half.tan() * (half * 0.5).tan().ln()
}

impl Shining {
    fn of_the_sun(sky: &Sky) -> Self {
        Self {
            toward: sky.toward_the_sun.normalize_or(Vec3::Y),
            lux: sky.lux_above_the_air,
            working: working_light_of_each(f64::from(sky.kelvin)),
            angle_across: sky.angle_across_the_sun,
        }
    }

    fn of_the_moon(sky: &Sky) -> Option<Self> {
        let moon = sky.moon?;

        let full = 10.0_f32.powf(-0.4 * MAGNITUDES_FROM_THE_SUN_TO_A_FULL_MOON);

        Some(Self {
            toward: moon.toward.normalize_or(Vec3::Y),
            lux: sky.lux_above_the_air * full * share_of_a_full_moon(phase_of(sky, moon)),
            working: working_light_of_each(KELVIN_OF_MOONLIGHT),
            angle_across: moon.angle_across,
        })
    }

    fn reaches(&self, haze: f32, above: f64) -> Vec3 {
        if self.lux <= 0.0 {
            return Vec3::ZERO;
        }

        let passed = passed_by(haze, above, f64::from(self.toward.y));

        seen(&self.working, passed) * self.lux
    }

    fn half_across(&self) -> f64 {
        (f64::from(self.angle_across) * 0.5)
            .sin()
            .max(LEAST_SINE_ACROSS)
    }

    fn written(&self, exposure: f32) -> shaders::Body {
        shaders::Body {
            light: spread(&self.working, self.lux * exposure),
            toward: self.toward.to_array(),
        }
    }
}

fn phase_of(sky: &Sky, moon: Moon) -> f32 {
    let between = sky
        .toward_the_sun
        .normalize_or(Vec3::Y)
        .dot(moon.toward.normalize_or(Vec3::Y));

    PI - between.clamp(-1.0, 1.0).acos()
}

fn solid_angle(half_across: f64) -> f32 {
    let cosine = half_across.mul_add(-half_across, 1.0).sqrt();

    (TAU * half_across * half_across / (1.0 + cosine)) as f32
}

impl Heavens {
    pub fn over(sky: &Sky, eye: f64) -> Self {
        let kilometres =
            ((eye + sky.above_the_sea) / METRES_IN_A_KILOMETRE).clamp(LOWEST_EYE, HIGHEST_EYE);
        let highest = kilometres.max(HIGHEST_THAT_IS_LIT);
        let shines = |body: &Shining| body.reaches(sky.haze, highest) != Vec3::ZERO;

        let sun = Shining::of_the_sun(sky);
        let moon = Shining::of_the_moon(sky);

        let by_night = moon.filter(shines).filter(|_| !shines(&sun));
        let main = by_night.unwrap_or(sun);

        Self {
            kilometres,
            sky: *sky,
            sun,
            moon,
            main,
            other: by_night
                .and(Some(sun).filter(|sun| sun.toward.y > SINE_OF_THE_SUN_WHEN_ITS_LIGHT_IS_GONE)),
            moon_shines: by_night.is_some(),
            sun_shines: sky.shows_a_sun_of_its_picture() || shines(&main),
        }
    }

    pub const fn kilometres(&self) -> f64 {
        self.kilometres
    }

    pub const fn toward(&self) -> Vec3 {
        self.main.toward
    }

    pub fn cosine(&self) -> f32 {
        let half = self.main.half_across();

        half.mul_add(-half, 1.0).sqrt() as f32
    }

    pub fn solid_angle(&self) -> f32 {
        solid_angle(self.main.half_across())
    }

    pub fn metres_above_the_sea(&self) -> f32 {
        (self.kilometres * METRES_IN_A_KILOMETRE) as f32
    }

    pub const fn radius_of_the_ground() -> f32 {
        (GROUND * METRES_IN_A_KILOMETRE) as f32
    }

    pub fn dip_of_the_horizon(&self) -> f32 {
        let share = self.kilometres / GROUND;

        (share * (2.0 + share)).sqrt().atan() as f32
    }

    pub fn moon(&self, exposure: f32) -> Option<Moonlit> {
        let moon = self.moon?;
        let half = moon.half_across();
        let phase = phase_of(&self.sky, self.sky.moon?);

        Some(Moonlit {
            toward: moon.toward,
            toward_the_sun: self.sky.toward_the_sun.normalize_or(Vec3::Y),
            cosine: half.mul_add(-half, 1.0).sqrt() as f32,
            sine: half as f32,
            light: moon.reaches(self.sky.haze, self.kilometres) * exposure,
            over_its_disc: 1.0 / (solid_angle(half) * of_a_dusty_ball(phase)),
        })
    }

    fn brightness_of_the_stars(&self) -> f32 {
        self.sky
            .stars
            .filter(|_| {
                self.sky.toward_the_sun.normalize_or(Vec3::Y).y
                    < SINE_OF_THE_SUN_WHEN_STARS_COME_OUT
            })
            .map_or(0.0, |stars| stars.brightness)
    }

    pub fn stars(&self, exposure: f32) -> Option<Starlit> {
        let faintest = LUX_OF_THE_FAINTEST_STAR * self.brightness_of_the_stars() * exposure;

        if faintest <= 0.0 {
            return None;
        }

        let turned = self.sky.stars?.turned.to_array();

        Some(Starlit {
            warm: of_one_nit(KELVIN_OF_A_WARM_STAR) * faintest,
            cool: of_one_nit(KELVIN_OF_A_COOL_STAR) * faintest,
            turned,
        })
    }

    pub fn lost(&self) -> Lost {
        let a_metre = METRES_IN_A_KILOMETRE as f32;

        Lost {
            by_the_air: seen(&evened(self.sun.working), rayleigh()) / a_metre,
            air_thins: 1.0 / (RAYLEIGH_HEIGHT as f32 * a_metre),
            by_the_haze: MIE_TAKEN as f32 * self.sky.haze / a_metre,
            haze_thins: 1.0 / (MIE_HEIGHT as f32 * a_metre),
            haze_gives_back: MIE as f32 * self.sky.haze / a_metre,
            forwardness: FORWARDNESS as f32,
        }
    }

    pub fn dome(&self, exposure: f32) -> Shared {
        let sky = &self.sky;
        let [rayleigh_low, rayleigh_high] = halves(rayleigh());
        let [ozone_low, ozone_high] = halves(ozone());
        let main = self.main.written(exposure);
        let stars = self.brightness_of_the_stars() * exposure;
        let from_the_stars = sky
            .stars
            .map_or(Quat::IDENTITY, |stars| stars.turned)
            .inverse();

        Shared::of(
            &shaders::Dome {
                rayleigh_low,
                rayleigh_high,
                ozone_low,
                ozone_high,
                evenly: spread(&evened(self.sun.working), 1.0),
                bodies: [
                    main,
                    self.other.map_or(main, |other| other.written(exposure)),
                ],
                shining: 1 + u32::from(self.other.is_some()),
                ground: GROUND as f32,
                top: TOP as f32,
                above: self.kilometres as f32,
                rayleigh_height: RAYLEIGH_HEIGHT as f32,
                mie_height: MIE_HEIGHT as f32,
                mie: MIE as f32 * sky.haze,
                mie_taken: MIE_TAKEN as f32 * sky.haze,
                forwardness: FORWARDNESS as f32,
                ozone_middle: OZONE_MIDDLE as f32,
                ozone_reach: OZONE_REACH as f32,
                reflectance: sky.ground_reflectance,
                glow: (of_one_nit(KELVIN_OF_THE_NIGHT) * NITS_OF_THE_NIGHT * stars).to_array(),
                faintest_star: (of_one_nit(KELVIN_OF_THE_NIGHT) * LUX_OF_THE_FAINTEST_STAR * stars)
                    .to_array(),
                pole_of_the_band: (from_the_stars * POLE_OF_THE_BAND.normalize()).to_array(),
                middle_of_the_band: (from_the_stars * MIDDLE_OF_THE_BAND.normalize()).to_array(),
            }
            .bytes(),
        )
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::{Heavens, Shining, share_of_a_full_moon};
    use crate::scene::{Moon, Sky};

    const ALLENS_LAW_OF_PHASE: [(f32, f32); 8] = [
        (0.0, 1.0),
        (10.0, 0.809),
        (30.0, 0.483),
        (60.0, 0.225),
        (90.0, 0.089),
        (120.0, 0.027),
        (140.0, 0.009),
        (150.0, 0.004),
    ];

    fn at(degrees: f32) -> Vec3 {
        let (sine, cosine) = degrees.to_radians().sin_cos();

        Vec3::new(cosine, sine, 0.0)
    }

    fn sun_at(degrees: f32) -> Vec3 {
        let sky = Sky {
            toward_the_sun: at(degrees),
            ..Sky::default()
        };

        Shining::of_the_sun(&sky).reaches(sky.haze, 0.2)
    }

    fn night(sun: f32, moon: f32) -> Sky {
        Sky {
            toward_the_sun: at(sun),
            moon: Some(Moon {
                toward: at(moon),
                ..Moon::default()
            }),
            ..Sky::default()
        }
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

    #[test]
    fn a_moon_wanes_by_the_published_law_of_its_phase() {
        for (degrees, published) in ALLENS_LAW_OF_PHASE {
            let found = share_of_a_full_moon(degrees.to_radians());

            assert!(
                (found - published).abs() <= 0.05 * published + 5e-4,
                "{found} against {published} at {degrees}"
            );
        }
    }

    #[test]
    fn the_moon_shines_once_the_sun_is_gone_from_the_highest_peaks() {
        let by_day = Heavens::over(&night(20.0, 60.0), 0.0);
        let at_dusk = Heavens::over(&night(-8.0, 60.0), 0.0);
        let at_night = Heavens::over(&night(-40.0, 60.0), 0.0);
        let neither = Heavens::over(&night(-40.0, -20.0), 0.0);

        assert!(by_day.sun_shines && !by_day.moon_shines && by_day.other.is_none());
        assert!(at_dusk.moon_shines && at_dusk.other.is_some());
        assert!(at_night.moon_shines && at_night.other.is_none());
        assert!(!neither.moon_shines && !neither.sun_shines);
    }
}
