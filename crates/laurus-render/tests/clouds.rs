use std::{iter::repeat_n, time::Duration};

use glam::{DVec2, DVec3, Quat, Vec2, Vec3};
use laurus_color::ImageDescription;
use laurus_platform::Size;
use laurus_render::{
    Clouds, Effort, Exposure, Finish, Lit as LitBy, Material, Scene, Shot, Sky, Stars, View, Wind,
};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, Square, floor, held, matt, mean_nits},
};

const IN_DAYLIGHT: Exposure = Exposure::Held { stops: 13.0 };
const AT_THE_SUN: Exposure = Exposure::Held { stops: 24.0 };
const A_FEW_PIXELS: Size = Size {
    width: 8,
    height: 8,
};
const A_PICTURE: Size = Size {
    width: 128,
    height: 128,
};
const RASTERIZED: Effort = Effort {
    lit: LitBy::Rasterized,
    ..Effort::LIVE
};
const STRAIGHT_FROM_THE_SUN: Effort = Effort {
    bounces: 0,
    ..Effort::REFERENCE
};

const FAIR: Clouds = Clouds {
    covers: 0.5,
    base: 1500.0,
    thick: 800.0,
    lost_a_metre: 0.05,
    across: 2500.0,
    number: 0,
};

fn blown(metres: DVec2) -> Option<Wind> {
    Some(Wind {
        toward: Vec2::X,
        metres_a_second: 5.0,
        blown: metres,
        seconds: 0.0,
    })
}

fn day(height: f32) -> Sky {
    let (up, flat) = height.to_radians().sin_cos();

    Sky {
        toward_the_sun: Vec3::new(flat * 0.6, up, flat * 0.8),
        ..Sky::default()
    }
}

fn narrow(toward: Vec3, exposure: Exposure) -> View {
    View {
        vertical_field: 0.002,
        ..held(DVec3::Y, toward, toward.any_orthonormal_vector(), exposure)
    }
}

fn wide(height: f64, toward: Vec3) -> View {
    View {
        vertical_field: 1.0,
        ..held(
            DVec3::Y * height,
            toward.normalize(),
            toward.any_orthonormal_vector(),
            IN_DAYLIGHT,
        )
    }
}

fn apart(one: &[[f32; 4]], other: &[[f32; 4]]) -> f32 {
    let difference: f32 = one
        .iter()
        .zip(other)
        .map(|(one, other)| (one[1] - other[1]).abs())
        .sum();
    let whole: f32 = other.iter().map(|pixel| pixel[1]).sum();

    difference / whole
}

fn passed_to_the_ground(lit: &mut Lit, sky: Sky, clouds: Clouds) -> f32 {
    let down = narrow(Vec3::NEG_Y, IN_DAYLIGHT);
    let [shaded, open] = [Some(clouds), None].map(|clouds| {
        lit.clouds = clouds;

        mean_nits(&lit.filmed(&[], sky, STRAIGHT_FROM_THE_SUN, repeat_n(down, 2))).y
    });

    shaded / open
}

fn passed_to_the_eye(lit: &mut Lit, sky: Sky, clouds: Clouds) -> f32 {
    let toward = narrow(sky.toward_the_sun, AT_THE_SUN);
    let [veiled, open] = [Some(clouds), None].map(|clouds| {
        lit.clouds = clouds;

        mean_nits(&lit.filmed(&[], sky, STRAIGHT_FROM_THE_SUN, repeat_n(toward, 16))).y
    });

    veiled / open
}

#[test]
fn clouds_that_cover_nothing_hide_nothing_or_have_no_height_leave_the_picture_as_it_is() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]).seen_at(A_PICTURE);
    let view = wide(2.0, Vec3::new(0.0, 0.1, -1.0));

    let mut seen = |clouds: Option<Clouds>, effort| {
        lit.clouds = clouds;

        lit.filmed(&[], day(40.0), effort, repeat_n(view, 3))
    };

    for effort in [Effort::REFERENCE, Effort::LIVE] {
        let open = seen(None, effort);

        for nothing in [
            Clouds {
                covers: 0.0,
                ..FAIR
            },
            Clouds {
                lost_a_metre: 0.0,
                ..FAIR
            },
            Clouds { thick: 0.0, ..FAIR },
        ] {
            assert!(seen(Some(nothing), effort) == open, "{nothing:?}");
        }

        assert!(apart(&seen(Some(FAIR), effort), &open) > 0.05);
    }

    lit.heard_nothing();
}

#[test]
fn a_place_is_shaded_by_as_much_cloud_as_is_seen_from_it_before_the_sun() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]).seen_at(A_FEW_PIXELS);
    let thin = Clouds {
        lost_a_metre: 0.004,
        ..FAIR
    };
    let mut found = Vec::new();

    for height in [70.0, 35.0] {
        for place in 0..24 {
            lit.wind = blown(DVec2::new(1.0, 0.37) * 310.0 * f64::from(place));

            let ground = passed_to_the_ground(&mut lit, day(height), thin);
            let eye = passed_to_the_eye(&mut lit, day(height), thin);

            found.push((ground, eye));
        }
    }

    let strayed: f32 = found
        .iter()
        .map(|(ground, eye)| (ground - eye).abs())
        .sum::<f32>()
        / found.len() as f32;

    assert!(strayed < 0.03, "{strayed}: {found:?}");
    assert!(found.iter().any(|(ground, _)| *ground < 0.3), "{found:?}");
    assert!(found.iter().any(|(ground, _)| *ground > 0.95), "{found:?}");

    lit.heard_nothing();
}

#[test]
fn twice_the_cloud_lets_through_the_square_of_what_it_did() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]).seen_at(A_FEW_PIXELS);
    let thin = Clouds {
        covers: 1.0,
        lost_a_metre: 0.002,
        ..FAIR
    };
    let twice = Clouds {
        lost_a_metre: 0.004,
        ..thin
    };

    for passed in [passed_to_the_ground, passed_to_the_eye] {
        let once = passed(&mut lit, day(60.0), thin);
        let again = passed(&mut lit, day(60.0), twice);

        assert!(once > 0.2 && once < 0.8, "{once}");
        assert!((again - once * once).abs() < 0.015, "{once}, {again}");
    }

    lit.heard_nothing();
}

fn clouds_cover_as_much_of_the_ground_as_they_are_asked_to(covers: f32) {
    const PLACES: u32 = 150;
    const TURNS_BETWEEN_TWO: f64 = 2.399_963;
    const METRES_BETWEEN_TWO: f64 = 2600.0;

    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]).seen_at(A_FEW_PIXELS);

    let shaded = (0..PLACES)
        .filter(|place| {
            let turned = f64::from(*place) * TURNS_BETWEEN_TWO;

            lit.wind =
                blown(DVec2::from_angle(turned) * METRES_BETWEEN_TWO * f64::from(*place).sqrt());

            passed_to_the_ground(&mut lit, day(89.0), Clouds { covers, ..FAIR }) < 0.5
        })
        .count();
    let share = shaded as f32 / PLACES as f32;

    assert!((share - covers).abs() < 0.12, "{share} of {covers}");

    lit.heard_nothing();
}

#[test]
fn a_quarter_of_the_ground_is_shaded_where_clouds_cover_so_much() {
    clouds_cover_as_much_of_the_ground_as_they_are_asked_to(0.25);
}

#[test]
fn a_half_of_the_ground_is_shaded_where_clouds_cover_so_much() {
    clouds_cover_as_much_of_the_ground_as_they_are_asked_to(0.5);
}

#[test]
fn three_quarters_of_the_ground_is_shaded_where_clouds_cover_so_much() {
    clouds_cover_as_much_of_the_ground_as_they_are_asked_to(0.75);
}

#[test]
fn all_of_the_ground_is_shaded_where_clouds_cover_so_much() {
    clouds_cover_as_much_of_the_ground_as_they_are_asked_to(1.0);
}

fn a_cloudy_world_is_as_bright_live_as_traced_to_the_end(covers: f32, height: f32) {
    if gpu_is_skipped() {
        return;
    }

    let mut ground = floor(0.4);

    ground.right *= 1000.0;
    ground.up *= 1000.0;

    let mut lit = Lit::of(&[ground]).seen_at(A_PICTURE);
    let deep_enough = Effort {
        bounces: Effort::LIVE.bounces,
        ..Effort::REFERENCE
    };
    let from_the_ground = wide(200.0, Vec3::new(0.0, 0.2, -1.0));
    let at_the_ground = wide(200.0, Vec3::new(0.0, -1.0, -0.4));
    let from_above = wide(6000.0, Vec3::new(0.0, -0.5, -1.0));
    let from_within = wide(1800.0, Vec3::new(0.0, 0.1, -1.0));

    for view in [from_the_ground, at_the_ground, from_above, from_within] {
        lit.clouds = Some(Clouds { covers, ..FAIR });

        let sky = day(height);
        let wanted = mean_nits(&lit.filmed(&[], sky, deep_enough, repeat_n(view, 200)));
        let found = mean_nits(&lit.filmed(&[], sky, Effort::LIVE, repeat_n(view, 40)));

        let apart = ((found - wanted) / wanted).abs().max_element();

        assert!(
            apart < 0.04,
            "{found} against {wanted}, {covers} covered, the sun at {height}, {view:?}"
        );
    }

    lit.heard_nothing();
}

#[test]
fn half_a_sky_of_clouds_by_day_is_as_bright_live_as_traced() {
    a_cloudy_world_is_as_bright_live_as_traced_to_the_end(0.5, 45.0);
}

#[test]
fn half_a_sky_of_clouds_at_dusk_is_as_bright_live_as_traced() {
    a_cloudy_world_is_as_bright_live_as_traced_to_the_end(0.5, 4.0);
}

#[test]
fn a_whole_sky_of_clouds_by_day_is_as_bright_live_as_traced() {
    a_cloudy_world_is_as_bright_live_as_traced_to_the_end(1.0, 45.0);
}

#[test]
fn a_whole_sky_of_clouds_at_dusk_is_as_bright_live_as_traced() {
    a_cloudy_world_is_as_bright_live_as_traced_to_the_end(1.0, 4.0);
}

#[test]
fn a_mirror_shows_the_clouds_that_are_seen_without_it() {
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
    let mut lit = Lit::of(&[Square {
        material: mirror,
        ..floor(0.0)
    }])
    .seen_at(Size {
        width: 64,
        height: 64,
    });
    let up = Vec3::new(0.1, 0.7, -1.0).normalize();
    let look = |toward: Vec3, up| View {
        vertical_field: 0.5,
        ..held(DVec3::Y * 1.5, toward, up, IN_DAYLIGHT)
    };

    lit.clouds = Some(FAIR);

    let seen = lit.filmed(
        &[],
        day(40.0),
        Effort::REFERENCE,
        repeat_n(look(up, Vec3::Y), 64),
    );

    for (effort, strays) in [
        (Effort::REFERENCE, 0.03),
        (Effort::LIVE, 0.1),
        (RASTERIZED, 0.1),
    ] {
        let flipped = lit.filmed(
            &[],
            day(40.0),
            effort,
            repeat_n(look(up * Vec3::new(1.0, -1.0, 1.0), Vec3::Y), 64),
        );
        let mirrored: Vec<[f32; 4]> = flipped.chunks(64).rev().flatten().copied().collect();
        let brighter = mean_nits(&mirrored) / mean_nits(&seen);

        assert!((brighter - 1.0).abs().max_element() < 0.02, "{brighter}");
        assert!(
            apart(&mirrored, &seen) < strays,
            "{}",
            apart(&mirrored, &seen)
        );
    }

    lit.heard_nothing();
}

#[test]
fn clouds_that_drift_leave_no_trail_and_stand_where_the_wind_has_blown_them() {
    const FRAMES: usize = 48;

    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]).seen_at(A_PICTURE);
    let view = wide(2.0, Vec3::new(0.0, 0.6, -1.0));
    let a_frame = DVec2::new(80.0, 20.0) / 60.0;
    let start = DVec2::new(700.0, 200.0);

    lit.clouds = Some(FAIR);
    lit.wind = blown(start);
    lit.blown_a_frame = a_frame;

    let drifting = lit.filmed(&[], day(40.0), Effort::LIVE, repeat_n(view, FRAMES));
    let again = lit.filmed(&[], day(40.0), Effort::LIVE, repeat_n(view, FRAMES));

    lit.wind = blown(start + a_frame * (FRAMES - 1) as f64);
    lit.blown_a_frame = DVec2::ZERO;

    let still = lit.filmed(&[], day(40.0), Effort::LIVE, repeat_n(view, FRAMES));

    lit.wind = blown(start);

    let before = lit.filmed(&[], day(40.0), Effort::LIVE, repeat_n(view, FRAMES));

    assert!(drifting == again);
    assert!(
        apart(&drifting, &still) < 0.015,
        "{}",
        apart(&drifting, &still)
    );
    assert!(apart(&before, &still) > 5.0 * apart(&drifting, &still));

    lit.heard_nothing();
}

#[test]
fn clouds_stand_before_the_stars() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]).seen_at(A_PICTURE);
    let night = Sky {
        toward_the_sun: Vec3::new(0.0, -1.0, 0.2).normalize(),
        stars: Some(Stars {
            brightness: 1.0,
            turned: Quat::IDENTITY,
        }),
        ..Sky::default()
    };
    let view = View {
        exposure: Exposure::Held { stops: -6.0 },
        ..wide(2.0, Vec3::new(0.0, 0.9, -1.0))
    };

    for effort in [Effort::REFERENCE, Effort::LIVE] {
        let [open, covered] = [
            None,
            Some(Clouds {
                covers: 1.0,
                ..FAIR
            }),
        ]
        .map(|clouds| {
            lit.clouds = clouds;

            let seen = lit.filmed(&[], night, effort, repeat_n(view, 16));
            let brightest = seen.iter().map(|pixel| pixel[1]).fold(0.0, f32::max);

            brightest / mean_nits(&seen).y
        });

        assert!(open > 10.0, "{open}");
        assert!(covered < 3.0, "{covered}");
    }

    lit.heard_nothing();
}

#[test]
fn a_meter_keeps_the_clouds_over_a_dark_ground_from_burning_out() {
    if gpu_is_skipped() {
        return;
    }

    let mut dark = floor(0.03);

    dark.right *= 1000.0;
    dark.up *= 1000.0;

    let mut lit = Lit::of(&[dark]);
    let view = View {
        exposure: Exposure::Metered { brighter: 0.0 },
        ..wide(2.0, Vec3::new(0.0, -0.2, -1.0))
    };

    let shot = Shot {
        scene: Scene {
            placings: &lit.placings,
            sky: day(40.0),
            clouds: Some(Clouds {
                covers: 1.0,
                ..FAIR
            }),
            ..Scene::default()
        },
        view,
        effort: Effort::LIVE,
        size: A_PICTURE,
        since_the_last: Duration::MAX,
        reveals: None,
    };
    let developed = lit
        .studio
        .filmed(
            &lit.world,
            repeat_n(shot, 8),
            &ImageDescription::UNDESCRIBED,
        )
        .expect("frames that ran")
        .developed;
    let at = |row: usize| developed[row * A_PICTURE.width as usize + 64][1];
    let (ground, cloud) = (at(10), at(100));

    assert!(cloud > 0.7 && cloud < 0.95, "{cloud}");
    assert!(ground > 0.05, "{ground}");

    lit.heard_nothing();
}
