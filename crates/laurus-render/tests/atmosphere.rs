use std::{
    f64::consts::{PI, TAU},
    iter::repeat_n,
    time::Duration,
};

use glam::{DVec3, Quat, Vec3};
use laurus_color::{
    ImageDescription, Primaries,
    spectrum::{gathered, of_a_black_body, whole},
};
use laurus_platform::Size;
use laurus_render::{
    Effort, Exposure, Finish, Fog, Material, Moon, Placing, Placings, Scene, Shot, Sky, Stars, View,
};

use crate::{
    gpu_is_skipped,
    lighting::{Chamber, Lit, NIGHT, Square, floor, held, matt, mean_nits, walked},
};

const BANDS: usize = 8;
const NANOMETRES: [f64; BANDS] = [410.0, 450.0, 490.0, 530.0, 570.0, 610.0, 650.0, 690.0];
const ACROSS_A_BAND: f64 = 40.0;
const OZONE: [f64; BANDS] = [0.02, 0.2, 0.85, 2.4, 4.4, 4.5, 2.5, 1.0];
const GROUND: f64 = 6360.0;
const EDGE: f64 = 100.0;
const KELVIN: f64 = 5772.0;
const LUX: f64 = 128_000.0;
const REFLECTANCE: f64 = 0.3;
const STEPS_TO_THE_SUN: usize = 24;
const STEPS_ALONG: usize = 160;
const HEIGHTS: [f64; 9] = [0.0, 0.5, 1.2, 2.5, 5.0, 10.0, 20.0, 45.0, 100.0];
const ABOVE_THE_SEA: f64 = 200.0;
const IN_DAYLIGHT: Exposure = Exposure::Held { stops: 12.0 };
const A_FEW_PIXELS: Size = Size {
    width: 8,
    height: 8,
};
const A_ROOM: Size = Size {
    width: 48,
    height: 48,
};

type Bands = [f64; BANDS];

struct Air {
    scattered_thinly: Bands,
    scattered_by_haze: f64,
    taken: Bands,
}

struct Integrated {
    light: Vec3,
    passed: Vec3,
}

struct Atmosphere {
    toward_the_sun: DVec3,
    working: [Bands; 3],
    around: Vec<Bands>,
}

fn stands_at(lit: &mut Lit, slot: u32, at: DVec3) {
    let placing = lit.placings.get(slot).expect("what stands there").clone();

    lit.placings.change(slot, Placing { at, ..placing });
}

fn bands(of: impl Fn(usize) -> f64) -> Bands {
    std::array::from_fn(of)
}

fn air_at(above: f64) -> Air {
    let (thin, low) = ((-above / 8.0).exp(), (-above / 1.2).exp());
    let ozone = (1.0 - (above - 25.0).abs() / 15.0).max(0.0);
    let scattered_thinly = bands(|band| 13.558e-3 * (550.0 / NANOMETRES[band]).powi(4) * thin);

    Air {
        scattered_thinly,
        scattered_by_haze: 3.996e-3 * low,
        taken: bands(|band| {
            scattered_thinly[band] + 1.881e-3 * OZONE[band] / 3.3 * ozone + 4.40e-3 * low
        }),
    }
}

fn above(place: DVec3) -> f64 {
    (place.length() - GROUND).max(0.0)
}

fn over_the_sea(kilometres: f64) -> DVec3 {
    DVec3::Y * (GROUND + kilometres)
}

fn crossed(from: DVec3, along: DVec3, radius: f64) -> Option<[f64; 2]> {
    let nearest = from.dot(along);
    let squared = nearest * nearest - from.length_squared() + radius * radius;

    (squared >= 0.0).then(|| [-nearest - squared.sqrt(), -nearest + squared.sqrt()])
}

fn to_the_end(from: DVec3, along: DVec3) -> (f64, bool) {
    let ground = crossed(from, along, GROUND)
        .map(|[near, _]| near)
        .filter(|near| *near > 0.0);

    match ground {
        Some(near) => (near, true),
        None => (
            crossed(from, along, GROUND + EDGE).map_or(0.0, |[_, far]| far.max(0.0)),
            false,
        ),
    }
}

fn spaced(far: f64, steps: usize) -> impl Iterator<Item = (f64, f64)> {
    (0..steps).map(move |index| {
        let [from, to] = [index, index + 1].map(|edge| far * (edge as f64 / steps as f64).powi(2));

        (f64::midpoint(from, to), to - from)
    })
}

fn passed_to(from: DVec3, toward: DVec3) -> Bands {
    let (far, is_grounded) = to_the_end(from * (1.0 + 1e-12), toward);

    if is_grounded {
        return [0.0; BANDS];
    }

    let mut depth = [0.0; BANDS];

    for (at, step) in spaced(far, STEPS_TO_THE_SUN) {
        let air = air_at(above(from + toward * at));

        for (sum, taken) in depth.iter_mut().zip(air.taken) {
            *sum += taken * step;
        }
    }

    depth.map(|depth| (-depth).exp())
}

fn thinly(cosine: f64) -> f64 {
    3.0 / (16.0 * PI) * (1.0 + cosine * cosine)
}

fn by_haze(cosine: f64) -> f64 {
    let squared = 0.8 * 0.8;
    let below: f64 = 1.0 + squared - 1.6 * cosine;

    3.0 / (8.0 * PI) * (1.0 - squared) * (1.0 + cosine * cosine)
        / ((2.0 + squared) * below.powf(1.5))
}

fn scattered_again(from: DVec3, sun: DVec3) -> Bands {
    let (rings, ways, steps) = (16, 12, 32);

    let each = 1.0 / f64::from(rings * ways);
    let mut once = [0.0; BANDS];
    let mut again = [0.0; BANDS];

    for ring in 0..rings {
        for way in 0..ways {
            let up = 1.0 - (f64::from(ring) + 0.5) * 2.0 / f64::from(rings);
            let around = (f64::from(way) + 0.5) * TAU / f64::from(ways);
            let out = (1.0 - up * up).sqrt();

            let along = DVec3::new(out * around.cos(), up, out * around.sin());
            let (far, is_grounded) = to_the_end(from, along);
            let mut through = [1.0; BANDS];

            for (at, step) in spaced(far, steps) {
                let place = from + along * at;
                let air = air_at(above(place));
                let lit = passed_to(place, sun);

                for band in 0..BANDS {
                    let left = (-air.taken[band] * step).exp();
                    let kept = through[band]
                        * (air.scattered_thinly[band] + air.scattered_by_haze)
                        * (1.0 - left)
                        / air.taken[band];

                    once[band] += kept * lit[band] / (4.0 * PI) * each;
                    again[band] += kept * each;
                    through[band] *= left;
                }
            }

            if is_grounded {
                let place = from + along * far;
                let falls = place.normalize().dot(sun).max(0.0) * REFLECTANCE / PI;
                let lit = passed_to(place, sun);

                for band in 0..BANDS {
                    once[band] += through[band] * lit[band] * falls * each;
                }
            }
        }
    }

    bands(|band| once[band] / (1.0 - again[band]))
}

impl Atmosphere {
    fn under(toward_the_sun: Vec3) -> Self {
        let toward_the_sun = toward_the_sun.as_dvec3().normalize();
        let sun = |nanometres| of_a_black_body(KELVIN, nanometres);

        let bright = whole(sun)[1];
        let from_xyz = Primaries::WORKING.from_xyz().expect("a working space");
        let mut working = [[0.0; BANDS]; 3];

        for (band, middle) in NANOMETRES.into_iter().enumerate() {
            let half = ACROSS_A_BAND / 2.0;
            let light = from_xyz * gathered(sun, middle - half, middle + half);

            for (row, part) in working.iter_mut().zip(light) {
                row[band] = part / bright;
            }
        }

        Self {
            toward_the_sun,
            working,
            around: HEIGHTS
                .map(|height| scattered_again(over_the_sea(height.max(1e-6)), toward_the_sun))
                .into(),
        }
    }

    fn around(&self, above: f64) -> Bands {
        let upper = HEIGHTS
            .iter()
            .position(|height| *height > above)
            .unwrap_or(HEIGHTS.len() - 1)
            .max(1);
        let [under, over] = [HEIGHTS[upper - 1], HEIGHTS[upper]];

        let share = (above - under) / (over - under);

        bands(|band| {
            self.around[upper - 1][band] * (1.0 - share) + self.around[upper][band] * share
        })
    }

    fn seen(&self, light: Bands) -> Vec3 {
        Vec3::from(self.working.map(|row| {
            row.iter()
                .zip(light)
                .map(|(part, light)| part * light)
                .sum::<f64>() as f32
        }))
    }

    fn along(&self, kilometres: f64, along: Vec3, far: Option<f64>) -> Integrated {
        let along = along.as_dvec3().normalize();
        let from = over_the_sea(kilometres);

        let (end, is_grounded) = to_the_end(from, along);
        let far = far.unwrap_or(end);
        let cosine = along.dot(self.toward_the_sun);
        let mut through = [1.0; BANDS];
        let mut light = [0.0; BANDS];

        for (at, step) in spaced(far, STEPS_ALONG) {
            let place = from + along * at;
            let air = air_at(above(place));
            let direct = passed_to(place, self.toward_the_sun);
            let around = self.around(above(place));

            for band in 0..BANDS {
                let left = (-air.taken[band] * step).exp();
                let [thinly_scattered, hazily] =
                    [air.scattered_thinly[band], air.scattered_by_haze];

                let given = direct[band]
                    * (thinly_scattered * thinly(cosine) + hazily * by_haze(cosine))
                    + around[band] * (thinly_scattered + hazily);

                light[band] += through[band] * given * (1.0 - left) / air.taken[band];
                through[band] *= left;
            }
        }

        if is_grounded && far >= end {
            let place = from + along * far;
            let falls = place.normalize().dot(self.toward_the_sun).max(0.0) / PI;
            let direct = passed_to(place, self.toward_the_sun);
            let around = self.around(0.0);

            for band in 0..BANDS {
                light[band] += through[band] * REFLECTANCE * (direct[band] * falls + around[band]);
            }
        }

        Integrated {
            light: self.seen(light) * LUX as f32,
            passed: self.seen(through) / self.seen([1.0; BANDS]),
        }
    }
}

fn at(height: f32, bearing: f32) -> Vec3 {
    let (up, flat) = height.to_radians().sin_cos();
    let (aside, ahead) = bearing.to_radians().sin_cos();

    Vec3::new(aside * flat, up, -ahead * flat)
}

fn dip(height: f64) -> f32 {
    (GROUND / (GROUND + (height + ABOVE_THE_SEA) / 1000.0))
        .acos()
        .to_degrees() as f32
}

fn day(toward_the_sun: Vec3) -> Sky {
    Sky {
        toward_the_sun,
        ..Sky::default()
    }
}

fn narrow(height: f64, toward: Vec3, exposure: Exposure) -> View {
    View {
        vertical_field: 0.002,
        ..held(
            DVec3::Y * height,
            toward,
            toward.any_orthonormal_vector(),
            exposure,
        )
    }
}

fn wall(toward: Vec3, half: f32, material: Material) -> Square {
    let right = toward.any_orthonormal_vector();

    Square {
        centre: Vec3::ZERO,
        right: right * half,
        up: right.cross(-toward) * half,
        material,
    }
}

fn stops_of(exposure: Exposure) -> f32 {
    match exposure {
        Exposure::Held { stops } | Exposure::Metered { brighter: stops } => stops.exp2(),
    }
}

fn looked_at(lit: &mut Lit, sky: Sky, view: View, effort: Effort, frames: usize) -> Vec3 {
    mean_nits(&lit.filmed(&[], sky, effort, repeat_n(view, frames))) * stops_of(view.exposure)
}

fn apart(found: Vec3, wanted: Vec3) -> f32 {
    ((found - wanted).abs() / wanted.max(Vec3::splat(wanted.max_element() * 0.05))).max_element()
}

#[test]
fn far_things_are_hazed_as_much_as_the_air_before_them_adds_up_to() {
    if gpu_is_skipped() {
        return;
    }

    let toward_the_sun = at(35.0, 70.0);
    let atmosphere = Atmosphere::under(toward_the_sun);
    let sky = day(toward_the_sun);
    let glow = 20_000.0;

    for (toward, height, aside) in [
        (at(0.2, 0.0), 0.0, 0.0),
        (at(0.2, 60.0), 0.0, 9e7),
        (at(-8.0, 200.0), 8000.0, 0.0),
    ] {
        for kilometres in [2.0, 10.0, 40.0_f64] {
            let mut lit = Lit::of(&[
                wall(toward, 1000.0, matt(0.0, 0.0)),
                wall(toward, 1000.0, matt(0.0, glow)),
            ])
            .seen_at(A_FEW_PIXELS);

            let standing = lit.placings.clone();
            let mut view = narrow(height, toward, IN_DAYLIGHT);

            view.position.x = aside;

            let [black, glowing] = [0, 1].map(|which| {
                let placing = standing.get(which).expect("a wall").clone();

                lit.placings = Placings::from_iter([placing]);
                stands_at(
                    &mut lit,
                    0,
                    view.position + toward.as_dvec3() * kilometres * 1000.0,
                );

                looked_at(&mut lit, sky, view, Effort::REFERENCE, 1)
            });
            let wanted =
                atmosphere.along((height + ABOVE_THE_SEA) / 1000.0, toward, Some(kilometres));

            assert!(
                apart(black, wanted.light) < 0.04,
                "{black} against {} over {kilometres} km from {height} m",
                wanted.light
            );
            assert!(
                apart((glowing - black) / glow, wanted.passed) < 0.02,
                "{} against {} left over {kilometres} km from {height} m",
                (glowing - black) / glow,
                wanted.passed
            );

            lit.heard_nothing();
        }
    }
}

#[test]
fn the_sky_is_as_bright_from_any_height_as_the_air_above_it_adds_up_to() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]).seen_at(A_FEW_PIXELS);

    lit.placings = Placings::new();

    for toward_the_sun in [at(35.0, 70.0), at(4.0, 70.0)] {
        let atmosphere = Atmosphere::under(toward_the_sun);

        for (height, tolerance) in [
            (0.0, 0.045),
            (3000.0, 0.045),
            (11_000.0, 0.045),
            (40_000.0, 0.06),
            (70_000.0, 0.09),
        ] {
            for toward in [
                at(70.0, 0.0),
                at(20.0, 40.0),
                at(3.0, 250.0),
                at(-25.0, 10.0),
                at(0.3 - dip(height), 120.0),
                at(0.8 - dip(height), 60.0),
                at(-0.3 - dip(height), 60.0),
                at(0.05 - dip(height), 60.0),
            ] {
                let view = narrow(height, toward, IN_DAYLIGHT);
                let found = looked_at(&mut lit, day(toward_the_sun), view, Effort::REFERENCE, 1);
                let wanted = atmosphere
                    .along((height + ABOVE_THE_SEA) / 1000.0, toward, None)
                    .light;

                assert!(
                    apart(found, wanted) < tolerance,
                    "{found} against {wanted} toward {toward} from {height} m"
                );
            }
        }
    }

    lit.heard_nothing();
}

#[test]
fn a_ridge_at_the_limit_of_sight_melts_into_the_sky_behind_it() {
    if gpu_is_skipped() {
        return;
    }

    for (sun, height) in [
        (at(35.0, 70.0), 0.0),
        (at(3.0, 0.0), 0.0),
        (at(20.0, 180.0), 3000.0),
    ] {
        let toward = at(0.1, 10.0);
        let mut lit = Lit::of(&[wall(toward, 2000.0, matt(0.0, 0.0))]).seen_at(A_FEW_PIXELS);
        let view = narrow(height, toward, IN_DAYLIGHT);

        stands_at(&mut lit, 0, view.position + toward.as_dvec3() * 390_000.0);

        for effort in [Effort::REFERENCE, Effort::LIVE] {
            let ridge = looked_at(&mut lit, day(sun), view, effort, 2);
            let standing = std::mem::take(&mut lit.placings);
            let sky = looked_at(&mut lit, day(sun), view, effort, 2);

            lit.placings = standing;

            assert!(apart(ridge, sky) < 0.05, "{ridge} before {sky}");
        }

        lit.heard_nothing();
    }
}

#[test]
fn a_mirror_shows_far_things_as_hazed_as_they_are() {
    if gpu_is_skipped() {
        return;
    }

    let mirror = Material {
        finish: Finish::MetalAndRoughness {
            metalness: 1.0,
            roughness: 0.0,
            texture: None,
        },
        ..matt(1.0, 0.0)
    };
    let sky = day(at(35.0, 70.0));

    for kilometres in [3.0, 12.0, 30.0] {
        let behind = Vec3::Z;
        let mut lit = Lit::of(&[
            wall(Vec3::NEG_Z, 1.0, mirror),
            wall(behind, 4000.0, matt(0.0, 5000.0)),
        ])
        .seen_at(A_FEW_PIXELS);

        stands_at(&mut lit, 0, DVec3::new(0.0, 0.0, -2.0));
        stands_at(&mut lit, 1, behind.as_dvec3() * kilometres * 1000.0);

        let straight = looked_at(
            &mut lit,
            sky,
            narrow(0.0, behind, IN_DAYLIGHT),
            Effort::REFERENCE,
            1,
        );
        let mirrored = looked_at(
            &mut lit,
            sky,
            narrow(0.0, Vec3::NEG_Z, IN_DAYLIGHT),
            Effort::REFERENCE,
            16,
        );

        assert!(
            apart(mirrored, straight) < 0.05,
            "{mirrored} against {straight} over {kilometres} km"
        );

        lit.heard_nothing();
    }
}

#[test]
fn what_is_far_is_as_bright_live_as_traced_to_the_end_with_air_and_fog_before_it() {
    if gpu_is_skipped() {
        return;
    }

    let mut ground = floor(0.4);

    ground.right *= 1000.0;
    ground.up *= 1000.0;

    let mut lit = Lit::of(&[ground, wall(Vec3::NEG_Z, 3000.0, matt(0.4, 0.0))]).seen_at(Size {
        width: 96,
        height: 96,
    });

    stands_at(&mut lit, 1, DVec3::new(0.0, 0.0, -9000.0));

    let view = View {
        vertical_field: 0.6,
        ..held(DVec3::Y * 200.0, Vec3::NEG_Z, Vec3::Y, IN_DAYLIGHT)
    };
    let deep_enough = Effort {
        bounces: Effort::LIVE.bounces,
        ..Effort::REFERENCE
    };
    let fog = Fog {
        lost_a_metre: 2e-4,
        reflects: Vec3::splat(0.95),
        forward: 0.6,
        level: 0.0,
        thins_over: 300.0,
    };

    for fog in [None, Some(fog)] {
        for sky in [day(at(40.0, 120.0)), day(at(-1.5, 30.0))] {
            lit.fog = fog;

            let wanted = mean_nits(&lit.filmed(&[], sky, deep_enough, repeat_n(view, 256)));

            for step in [DVec3::ZERO, DVec3::X * 0.02] {
                let found = mean_nits(&lit.filmed(&[], sky, Effort::LIVE, walked(view, step, 48)));

                assert!(
                    apart(found, wanted) < 0.03,
                    "{found} against {wanted} with {fog:?} by {step}"
                );
            }
        }
    }

    lit.heard_nothing();
}

fn moonlit(phase: f32, height: f32) -> Sky {
    let moon = at(height, 0.0);
    let away_from_the_sun = (180.0 - phase).to_radians();
    let aside = moon.cross(Vec3::X).normalize();

    Sky {
        toward_the_sun: moon * away_from_the_sun.cos() + aside * away_from_the_sun.sin(),
        moon: Some(Moon {
            toward: moon,
            ..Moon::default()
        }),
        ..Sky::default()
    }
}

#[test]
fn the_moon_lights_the_ground_as_brightly_as_it_is_measured_to() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(1.0)]);
    let view = held(
        DVec3::Y,
        Vec3::NEG_Y,
        Vec3::Z,
        Exposure::Held { stops: -3.0 },
    );

    for (phase, height, published) in [(0.0, 75.0, 0.26), (0.0, 30.0, 0.115), (90.0, 60.0, 0.021)] {
        for effort in [Effort::REFERENCE, Effort::LIVE] {
            let lux = looked_at(&mut lit, moonlit(phase, height), view, effort, 48)
                * std::f32::consts::PI;

            assert!(
                (lux.y / published - 1.0).abs() < 0.2,
                "{lux} lux against {published} at a phase of {phase} and {height} up"
            );
        }
    }

    lit.heard_nothing();
}

#[test]
fn a_moon_shows_the_phase_it_lights_by() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(1.0)]).seen_at(Size {
        width: 128,
        height: 128,
    });

    lit.placings = Placings::new();

    for (phase, share_lit) in [(0.0, 1.0), (90.0, 0.5), (130.0, 0.179)] {
        let sky = moonlit(phase, 20.0);
        let toward = sky.moon.expect("a moon").toward;
        let view = View {
            vertical_field: 0.01,
            ..held(DVec3::Y, toward, Vec3::X, Exposure::Held { stops: 8.0 })
        };

        let picture = lit.filmed(&[], sky, Effort::REFERENCE, repeat_n(view, 1));
        let bright = picture.iter().filter(|pixel| pixel[1] > 0.004).count();
        let disc = PI * (0.0045_f64 / 0.01 * 128.0).powi(2);

        let found = bright as f64 / disc;

        assert!(
            (found - share_lit).abs() < 0.04,
            "{found} of the disc against {share_lit} at a phase of {phase}"
        );
    }

    lit.heard_nothing();
}

fn starlit() -> Sky {
    Sky {
        toward_the_sun: Vec3::NEG_Y,
        stars: Some(Stars::default()),
        ..Sky::default()
    }
}

#[test]
fn a_night_without_a_moon_gives_the_ground_about_a_thousandth_of_a_lux() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(1.0)]);
    let view = held(
        DVec3::Y,
        Vec3::NEG_Y,
        Vec3::Z,
        Exposure::Held { stops: -10.0 },
    );

    let [dark, light] = [NIGHT, starlit()]
        .map(|sky| looked_at(&mut lit, sky, view, Effort::REFERENCE, 128) * std::f32::consts::PI);

    assert!(dark.max_element() < 1e-6, "{dark}");
    assert!((6e-4..1.4e-3).contains(&light.y), "{light} lux");

    lit.heard_nothing();
}

const ACROSS: usize = 240;

fn toward_the_stars(turned: f32) -> View {
    View {
        vertical_field: 0.5,
        ..held(
            DVec3::Y,
            at(55.0, 20.0 + turned),
            Vec3::Y,
            Exposure::Held { stops: -6.0 },
        )
    }
}

fn direction_of(view: &View, [x, y]: [f32; 2]) -> Vec3 {
    let right = view.toward.cross(view.up).normalize();
    let down = view.toward.cross(right);
    let half = (view.vertical_field * 0.5).tan();
    let on = |part: f32| (part / ACROSS as f32 * 2.0 - 1.0) * half;

    (view.toward + right * on(x) + down * on(y)).normalize()
}

fn stars_in(picture: &[[f32; 4]], view: &View) -> Vec<(Vec3, f32)> {
    let mut left: Vec<f32> = picture.iter().map(|pixel| pixel[1]).collect();

    let mut sorted = left.clone();

    sorted.sort_by(f32::total_cmp);

    let between = sorted[sorted.len() / 2];
    let mut found = Vec::new();

    while found.len() < 8 {
        let brightest = (0..left.len())
            .max_by(|one, other| left[*one].total_cmp(&left[*other]))
            .expect("a picture");
        let (column, row) = (brightest % ACROSS, brightest / ACROSS);

        let is_whole = [column, row]
            .iter()
            .all(|part| (4..ACROSS - 4).contains(part));
        let (mut together, mut across, mut down) = (0.0, 0.0, 0.0);

        for y in row.saturating_sub(3)..(row + 4).min(ACROSS) {
            for x in column.saturating_sub(3)..(column + 4).min(ACROSS) {
                let light = (left[y * ACROSS + x] - between).max(0.0);

                together += light;
                across += light * (x as f32 + 0.5);
                down += light * (y as f32 + 0.5);
                left[y * ACROSS + x] = between;
            }
        }

        if is_whole {
            found.push((
                direction_of(view, [across / together, down / together]),
                together,
            ));
        }
    }

    found
}

#[test]
fn stars_stay_where_they_are_and_as_bright_as_the_eye_turns() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(1.0)]).seen_at(Size {
        width: ACROSS as u32,
        height: ACROSS as u32,
    });

    lit.placings = Placings::new();

    let still = toward_the_stars(0.0);
    let first = stars_in(
        &lit.filmed(&[], starlit(), Effort::REFERENCE, repeat_n(still, 64)),
        &still,
    );
    let an_eye_turning = |frames: u32| {
        (0..frames)
            .map(|frame| toward_the_stars(frame as f32 * 0.037))
            .collect::<Vec<_>>()
    };
    let a_pixel = 0.5 / ACROSS as f32;

    for frames in [1, 2, 7, 20] {
        let views = an_eye_turning(frames);
        let last = views[views.len() - 1];

        let found = stars_in(&lit.filmed(&[], starlit(), Effort::LIVE, views), &last);

        let met = first
            .iter()
            .filter_map(|(toward, light)| {
                let (nearest, now) = found.iter().min_by(|one, other| {
                    one.0
                        .angle_between(*toward)
                        .total_cmp(&other.0.angle_between(*toward))
                })?;

                (nearest.angle_between(*toward) < a_pixel * 2.0)
                    .then(|| (nearest.angle_between(*toward) / a_pixel, now / light))
            })
            .collect::<Vec<_>>();

        assert!(met.len() >= 6, "{} of 8 after {frames}", met.len());

        for (pixels, brightness) in met {
            assert!(pixels < 0.3, "{pixels} pixels off after {frames}");
            assert!(
                (brightness - 1.0).abs() < 0.1,
                "{brightness} as bright after {frames}"
            );
        }
    }

    lit.heard_nothing();
}

#[test]
fn stars_turned_about_an_axis_that_is_not_the_vertical_move_and_keep_their_light() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(1.0)]).seen_at(Size {
        width: ACROSS as u32,
        height: ACROSS as u32,
    });

    lit.placings = Placings::new();

    let view = toward_the_stars(0.0);
    let turned = Quat::from_axis_angle(Vec3::new(1.0, 0.0, 0.4).normalize(), 0.06);
    let tilted = Sky {
        stars: Some(Stars {
            turned,
            ..Stars::default()
        }),
        ..starlit()
    };
    let a_pixel = 0.5 / ACROSS as f32;

    let [still, moved] = [starlit(), tilted].map(|sky| {
        stars_in(
            &lit.filmed(&[], sky, Effort::REFERENCE, repeat_n(view, 64)),
            &view,
        )
    });

    let met = still
        .iter()
        .filter_map(|(toward, light)| {
            let there = turned.inverse() * *toward;
            let (nearest, now) = moved.iter().min_by(|one, other| {
                one.0
                    .angle_between(there)
                    .total_cmp(&other.0.angle_between(there))
            })?;

            (nearest.angle_between(there) < a_pixel * 2.0).then(|| {
                (
                    nearest.angle_between(there) / a_pixel,
                    there.angle_between(*toward) / a_pixel,
                    now / light,
                )
            })
        })
        .collect::<Vec<_>>();

    assert!(met.len() >= 5, "{} of 8", met.len());

    for (pixels, moved_by, brightness) in met {
        assert!(pixels < 0.5, "{pixels} pixels off");
        assert!(moved_by > 10.0, "moved by {moved_by} pixels alone");
        assert!(
            (brightness - 1.0).abs() < 0.15,
            "{brightness} as bright when turned"
        );
    }

    lit.heard_nothing();
}

#[test]
fn a_room_is_shown_alike_on_every_frame_while_the_sun_sinks_outside_of_it() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(
        &Chamber {
            half: 2.0,
            material: matt(0.5, 3.0),
        }
        .squares(),
    );
    let view = held(
        DVec3::ZERO,
        Vec3::NEG_Z,
        Vec3::Y,
        Exposure::Metered { brighter: 0.0 },
    );

    let mut shown_after = |frames: u16| {
        let shots = (0..frames).map(|frame| Shot {
            scene: Scene {
                placings: &lit.placings,
                sky: Sky {
                    stars: Some(Stars::default()),
                    ..day(at(-5.0 - 0.5 * f32::from(frame), 0.0))
                },
                ..Scene::default()
            },
            view,
            effort: Effort::LIVE,
            size: A_ROOM,
            since_the_last: Duration::from_millis(16),
            reveals: None,
        });
        let pixels = lit
            .studio
            .filmed(&lit.world, shots, &ImageDescription::UNDESCRIBED)
            .expect("frames that ran")
            .developed;

        pixels.iter().map(|pixel| pixel[1]).sum::<f32>() / pixels.len() as f32
    };

    let first = shown_after(1);

    for frames in 2..26 {
        let now = shown_after(frames);

        assert!(
            (now / first - 1.0).abs() < 0.02,
            "{now} after {frames} frames against {first}"
        );
    }

    lit.heard_nothing();
}
