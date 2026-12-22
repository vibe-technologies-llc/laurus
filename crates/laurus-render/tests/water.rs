use std::{iter::repeat_n, time::Duration};

use glam::{DVec2, DVec3, Mat3, Vec2, Vec3};
use laurus_core::sea::{Sea, SeaNow};
use laurus_platform::Size;
use laurus_render::{
    Effort, Exposure, Eye, Finish, Inside, Material, Placing, Pose, Scene, Shot, Sighting, Sky,
    Stillness, Swell, View, Wind,
};

use crate::{
    gpu_is_skipped,
    lighting::{Chamber, Lit, NIGHT, NO_STOPS, Square, floor, held, matt, mean_nits, near},
    staying::of_a_half,
};

const SETTLED: usize = 256;
const LIVED: usize = 64;

const BREEZE: Wind = Wind {
    toward: Vec2::X,
    metres_a_second: 6.0,
    blown: DVec2::ZERO,
    seconds: 100.0,
};

const FROM_ABOVE: Size = Size {
    width: 512,
    height: 512,
};
const NEAREST: f64 = 0.02;

fn of_water(transmission: f32, waves: f32) -> Material {
    Material {
        finish: Finish::MetalAndRoughness {
            metalness: 0.0,
            roughness: 0.0,
            texture: None,
        },
        transmission,
        index: 1.333,
        inside: Inside::Filled {
            left: Vec3::ONE,
            after_metres: 1.0,
        },
        waves,
        ..matt(1.0, 0.0)
    }
}

fn water(transmission: f32, waves: f32) -> Square {
    Square {
        centre: Vec3::ZERO,
        right: Vec3::X * 60.0,
        up: Vec3::NEG_Z * 60.0,
        material: of_water(transmission, waves),
    }
}

fn swelling(half: Vec2, at: DVec3, turned: Mat3) -> Lit {
    let mut lit = Lit::with(|loader| {
        let material = loader.material(&of_water(0.9, 1.0)).expect("a material");

        vec![(
            loader.sheet_of_water(half, material).expect("a sheet"),
            Vec3::ZERO,
        )]
    });

    let lying = lit.placings.get(0).expect("a sheet").clone();

    lit.placings.change(
        0,
        Placing {
            at,
            turned,
            pose: Some(Pose::swelling(Swell {
                half,
                strength: 1.0,
            })),
            stillness: Stillness::Moves,
            ..lying
        },
    );

    lit
}

fn seen_from(lit: &mut Lit, eye: &mut Eye, wind: Wind, view: View) -> Sighting {
    let shot = Shot {
        scene: Scene {
            placings: &lit.placings,
            wind: Some(wind),
            ..Scene::default()
        },
        view,
        effort: Effort::LIVE,
        size: FROM_ABOVE,
        since_the_last: Duration::from_secs_f64(1.0 / 60.0),
        reveals: None,
    };

    lit.studio
        .sighted(&lit.world, eye, &shot)
        .expect("a frame that ran")
}

fn straight_down(at: DVec3, field: f32) -> View {
    View {
        vertical_field: field,
        ..held(at, Vec3::NEG_Y, Vec3::NEG_Z, NO_STOPS)
    }
}

fn places_seen(sighting: &Sighting, view: &View) -> Vec<DVec3> {
    let across = FROM_ABOVE.width as usize;
    let half = f64::from(view.vertical_field * 0.5).tan();

    sighting
        .depth
        .iter()
        .enumerate()
        .filter(|(_, depth)| **depth > 0.0)
        .map(|(pixel, depth)| {
            let ahead = NEAREST / f64::from(*depth);
            let [right, down] = [pixel % across, pixel / across]
                .map(|part| ((part as f64 + 0.5) / across as f64 * 2.0 - 1.0) * half * ahead);

            view.position + DVec3::new(right, -ahead, down)
        })
        .collect()
}

fn farthest_from(sea: &SeaNow, level: f64, places: &[DVec3]) -> (f64, f64) {
    places.iter().fold((0.0, 0.0), |(off, high), place| {
        let felt = sea.lifted(DVec2::new(place.x, place.z), 0.0, 1.0).height;

        (
            f64::max(off, (place.y - level - felt).abs()),
            f64::max(high, felt.abs()),
        )
    })
}

fn in_a_glowing_room(sheet: Square) -> Lit {
    let walls = Chamber {
        half: 8.0,
        material: matt(0.0, 3.0),
    };

    Lit::of(
        &walls
            .squares()
            .into_iter()
            .chain([sheet])
            .collect::<Vec<_>>(),
    )
}

fn over_a_floor(waves: f32) -> Lit {
    let bed = floor(0.5);

    Lit::of(&[
        Square {
            centre: Vec3::NEG_Y * 1.5,
            right: bed.right * 10.0,
            up: bed.up * 10.0,
            ..bed
        },
        water(0.9, waves),
    ])
}

#[test]
fn waves_in_a_room_that_glows_evenly_cannot_be_told_from_the_room() {
    if gpu_is_skipped() {
        return;
    }

    let looking = Vec3::new(0.1, -0.35, -1.0).normalize();

    for transmission in [1.0, 0.8] {
        let mut lit = in_a_glowing_room(water(transmission, 1.0));

        lit.wind = Some(BREEZE);

        for above in [0.5, 4.0] {
            for effort in [Effort::REFERENCE, Effort::LIVE] {
                let views = repeat_n(held(DVec3::Y * above, looking, Vec3::Y, NO_STOPS), LIVED);
                let found = mean_nits(&lit.filmed(&[], NIGHT, effort, views));

                assert!(
                    near(found, 3.0, 0.03),
                    "{transmission} from {above}: {found}"
                );
            }
        }

        lit.heard_nothing();
    }
}

#[test]
fn water_with_no_wind_over_it_is_as_flat_as_water_that_has_no_waves() {
    if gpu_is_skipped() {
        return;
    }

    let view = held(
        DVec3::Y,
        Vec3::new(0.0, -0.4, -1.0).normalize(),
        Vec3::Y,
        Exposure::Held { stops: 14.0 },
    );

    let [flat, still, blown] =
        [(0.0, None), (1.0, None), (1.0, Some(BREEZE))].map(|(waves, wind)| {
            let mut lit = over_a_floor(waves);

            lit.wind = wind;

            let found = lit.shot(&[], Sky::default(), view, SETTLED as u32);

            lit.heard_nothing();

            found
        });
    let apart = |one: &[[f32; 4]], other: &[[f32; 4]]| {
        one.iter()
            .zip(other)
            .map(|(one, other)| (one[1] - other[1]).abs())
            .sum::<f32>()
            / one.iter().map(|pixel| pixel[1]).sum::<f32>()
    };

    assert!(near(mean_nits(&still) / mean_nits(&flat), 1.0, 0.03));
    assert!(apart(&blown, &still) > 2.0 * apart(&still, &flat));
}

#[test]
fn waves_played_live_are_as_bright_as_waves_traced_to_the_end() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = over_a_floor(1.0);
    let sky = Sky {
        toward_the_sun: Vec3::new(1.0, 1.0, 0.4),
        ..Sky::default()
    };
    let deep_enough = Effort {
        bounces: Effort::LIVE.bounces,
        ..Effort::REFERENCE
    };

    lit.wind = Some(BREEZE);

    for (above, down) in [(1.0, -0.6), (5.0, -0.2), (60.0, -0.4)] {
        let view = held(
            DVec3::Y * above,
            Vec3::new(0.0, down, -1.0).normalize(),
            Vec3::Y,
            Exposure::Held { stops: 14.0 },
        );
        let truth = mean_nits(&lit.filmed(&[], sky, deep_enough, repeat_n(view, SETTLED)));

        for seconds_a_frame in [0.0, 1.0 / 60.0] {
            lit.seconds_a_frame = seconds_a_frame;

            let found = mean_nits(&lit.filmed(&[], sky, Effort::LIVE, repeat_n(view, LIVED)));

            lit.seconds_a_frame = 0.0;

            assert!(
                (found / truth - 1.0).abs().max_element() < 0.06,
                "from {above} with {seconds_a_frame} a frame: {found} against {truth}"
            );
        }
    }

    lit.heard_nothing();
}

#[test]
fn the_water_that_is_drawn_stands_as_high_as_the_water_that_is_felt() {
    if gpu_is_skipped() {
        return;
    }

    let at = DVec3::new(7300.0, 40.0, -2100.0);
    let mut lit = swelling(Vec2::new(200.0, 90.0), at, Mat3::from_rotation_y(0.7));

    for (metres_a_second, aside, seconds) in [
        (4.0, DVec3::ZERO, 3.0),
        (10.0, DVec3::new(30.0, 0.0, -21.0), 5000.0),
        (18.0, DVec3::new(-60.0, 0.0, 41.0), 86_400.0),
    ] {
        let wind = Wind {
            toward: Vec2::new(0.6, 0.8),
            metres_a_second,
            blown: DVec2::ZERO,
            seconds,
        };
        let view = straight_down(at + aside + DVec3::Y * 12.0, 1.0);

        let seen = seen_from(&mut lit, &mut Eye::new(), wind, view);
        let places = places_seen(&seen, &view);
        let sea = Sea::raised_by(wind.toward, metres_a_second).at(seconds);

        let (off, high) = farthest_from(&sea, at.y, &places);

        assert_eq!(places.len(), seen.depth.len());
        assert!(high > 0.05, "{high}");
        assert!(
            off < 0.015 + 0.02 * high,
            "{off} of {high} at {metres_a_second}"
        );
    }

    lit.heard_nothing();
}

#[test]
fn a_wave_tells_how_far_it_went_since_the_frame_before() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = swelling(Vec2::splat(80.0), DVec3::ZERO, Mat3::IDENTITY);
    let mut eye = Eye::new();
    let view = straight_down(DVec3::Y * 12.0, 1.0);
    let wind = Wind {
        toward: Vec2::X,
        metres_a_second: 12.0,
        blown: DVec2::ZERO,
        seconds: 40.0,
    };

    seen_from(&mut lit, &mut eye, wind, view);

    let later = Wind {
        seconds: 40.0 + 1.0 / 60.0,
        ..wind
    };
    let seen = seen_from(&mut lit, &mut eye, later, view);
    let sea = Sea::raised_by(wind.toward, wind.metres_a_second);

    let [before, now] = [wind, later].map(|wind| sea.at(wind.seconds));
    let pixels = f64::from(FROM_ABOVE.width) * 0.5 / f64::from(view.vertical_field * 0.5).tan();
    let mut farthest: f64 = 0.0;
    let mut most_off: f64 = 0.0;

    for (place, motion) in places_seen(&seen, &view).iter().zip(&seen.motion_in_halves) {
        let across = DVec2::new(place.x, place.z);
        let [before, now] = [&before, &now].map(|sea| {
            let height = sea.lifted(across, 0.0, 1.0).height;

            across * (pixels / (view.position.y - height))
        });
        let told = DVec2::from([motion[0], motion[1]].map(|half| f64::from(of_a_half(half))));

        farthest = farthest.max((before - now).length());

        most_off = most_off.max(((before - now) - told).length());
    }

    assert!(farthest > 0.3, "{farthest}");
    assert!(most_off < 0.1, "{most_off} of {farthest}");

    lit.heard_nothing();
}
