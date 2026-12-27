use std::{iter::repeat_n, sync::Arc, time::Duration};

use glam::{DVec2, DVec3, Mat3, Vec2, Vec3};
use laurus_color::ImageDescription;
use laurus_platform::Size;
use laurus_render::{
    Clouds, Effort, Finish, Flash, Lamp, Lit as LitBy, Material, Patch, Placing, Placings, Scene,
    Shot, Sky, Stillness, Track, View, Weather,
};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, NO_STOPS, Square, floor, held, matt, mean_nits},
};

const RASTERIZED: Effort = Effort {
    lit: LitBy::Rasterized,
    ..Effort::LIVE
};
const WAYS_OF_LIGHTING: [Effort; 3] = [Effort::REFERENCE, Effort::LIVE, RASTERIZED];
const FRAMES: usize = 48;
const LESS_COMES_BACK_FROM_A_WET_WALL: f32 = 0.06;
const HALF_A_ROOF: f32 = 4.0;
const HIGH: f32 = 3.0;
const SOAKED: Weather = Weather {
    wet: 1.0,
    ..NOTHING
};
const POURS: Weather = Weather {
    rain: 1.0,
    seconds: 40.0,
    ..NOTHING
};
const DEEP: Weather = Weather {
    lies: 0.2,
    ..NOTHING
};
const NOTHING: Weather = Weather {
    rain: 0.0,
    snow: 0.0,
    wet: 0.0,
    pools: 0.0,
    puddles: 0.5,
    lies: 0.0,
    seconds: 0.0,
    blown: DVec2::ZERO,
    wind: Vec2::ZERO,
    flash: None,
};
const DAY: Sky = Sky {
    lux_above_the_air: 128.0,
    toward_the_sun: Vec3::new(0.3, 0.8, 0.2),
    ground_reflectance: 0.2,
    ..NIGHT
};
const DIM_DAY: Sky = Sky {
    lux_above_the_air: 6.0,
    ..DAY
};
const A_PICTURE: Size = Size {
    width: 96,
    height: 96,
};

fn roof() -> Square {
    Square {
        centre: Vec3::Y * HIGH,
        right: Vec3::X * HALF_A_ROOF,
        up: Vec3::NEG_Z * HALF_A_ROOF,
        material: matt(0.5, 0.0),
    }
}

fn with(squares: &[Square], stillness: Stillness) -> Lit {
    let mut lit = Lit::of(squares);

    lit.placings = standing(&lit.placings, stillness);

    lit
}

fn standing(placings: &Placings, stillness: Stillness) -> Placings {
    placings
        .all()
        .map(|(_, placing)| Placing {
            stillness,
            ..placing.clone()
        })
        .collect()
}

fn lamp_over(x: f64) -> Lamp {
    Lamp {
        at: DVec3::new(x + 0.4, 1.5, 0.0),
        toward: Vec3::NEG_Y,
        candela: Vec3::splat(160.0),
        radius: 0.01,
        cone: None,
        pattern: None,
    }
}

fn down_at(x: f64) -> View {
    held(DVec3::new(x, 1.0, 0.0), Vec3::NEG_Y, Vec3::Z, NO_STOPS)
}

fn nits(lit: &mut Lit, weather: Option<Weather>, effort: Effort, x: f64) -> f32 {
    lit.weather = weather;

    mean_nits(&lit.filmed(&[lamp_over(x)], NIGHT, effort, repeat_n(down_at(x), FRAMES)))
        .element_sum()
}

fn darkened(lit: &mut Lit, weather: Weather, effort: Effort, x: f64) -> f32 {
    nits(lit, Some(weather), effort, x) / nits(lit, None, effort, x)
}

#[test]
fn a_weather_of_nothing_is_the_same_picture_to_the_bit_and_a_little_of_one_is_not() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = with(&[floor(0.5), roof()], Stillness::Stands).seen_at(A_PICTURE);
    let view = held(
        DVec3::new(9.0, 1.5, 9.0),
        Vec3::new(-0.6, -0.1, -0.6),
        Vec3::Y,
        NO_STOPS,
    );

    for effort in WAYS_OF_LIGHTING {
        let mut seen = |weather| {
            lit.weather = weather;

            lit.filmed(&[lamp_over(8.0)], DAY, effort, repeat_n(view, 4))
        };

        let without = seen(None);

        assert_eq!(without, seen(Some(NOTHING)), "{:?}", effort.lit);

        for some in [
            Weather {
                wet: 0.1,
                ..NOTHING
            },
            Weather {
                lies: 0.02,
                ..NOTHING
            },
            POURS,
        ] {
            assert_ne!(without, seen(Some(some)), "{some:?} by {:?}", effort.lit);
        }
    }

    lit.heard_nothing();
}

#[test]
fn what_is_under_a_roof_stays_dry_and_bare_and_what_is_beside_it_does_not_within_half_a_metre() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = with(&[floor(0.5), roof()], Stillness::Stands);
    let edge = f64::from(HALF_A_ROOF);

    for effort in WAYS_OF_LIGHTING {
        for x in [0.0, edge - 0.55] {
            for weather in [SOAKED, DEEP] {
                let left = darkened(&mut lit, weather, effort, x);

                assert!(
                    (left - 1.0).abs() < 0.02,
                    "{left} at {x} by {:?}",
                    effort.lit
                );
            }
        }

        for x in [edge + 0.55, 9.0, 18.0] {
            let wet = darkened(&mut lit, SOAKED, effort, x);
            let white = darkened(&mut lit, DEEP, effort, x);

            assert!(
                (0.4..0.65).contains(&wet),
                "{wet} at {x} by {:?}",
                effort.lit
            );
            assert!(
                (1.5..1.9).contains(&white),
                "{white} at {x} by {:?}",
                effort.lit
            );
        }
    }

    let mut open = with(&[floor(0.5)], Stillness::Stands);

    assert!(darkened(&mut open, SOAKED, Effort::REFERENCE, 0.0) < 0.65);

    lit.heard_nothing();
}

#[test]
fn a_wall_is_wetted_and_bears_no_snow_and_the_underside_of_a_roof_neither() {
    if gpu_is_skipped() {
        return;
    }

    let wall = Square {
        centre: Vec3::new(0.0, 0.0, -2.0),
        right: Vec3::X * 6.0,
        up: Vec3::Y * 2.0,
        material: matt(0.5, 0.0),
    };
    let mut lit = with(&[wall, roof_far_up()], Stillness::Stands);
    let lamp = Lamp {
        at: DVec3::new(0.4, 0.2, 0.0),
        toward: Vec3::NEG_Z,
        ..lamp_over(0.0)
    };
    let ways = [Vec3::NEG_Z, Vec3::Y];

    for effort in WAYS_OF_LIGHTING {
        let [at_the_wall, upward] = ways.map(|way| {
            let view = held(DVec3::new(0.0, 0.2, 0.0), way, Vec3::X, NO_STOPS);
            let mut seen = |weather| {
                lit.weather = weather;

                mean_nits(&lit.filmed(&[lamp], NIGHT, effort, repeat_n(view, FRAMES))).element_sum()
            };

            let bare = seen(None);

            [SOAKED, DEEP].map(|weather| seen(Some(weather)) / bare)
        });

        assert!(at_the_wall[0] < 0.75, "{at_the_wall:?} by {:?}", effort.lit);
        assert!((at_the_wall[1] - 1.0).abs() < 0.02, "{at_the_wall:?}");
        assert!(
            upward
                .iter()
                .all(|share| (share - 1.0).abs() < LESS_COMES_BACK_FROM_A_WET_WALL),
            "{upward:?}"
        );
    }

    lit.heard_nothing();
}

fn roof_far_up() -> Square {
    Square {
        centre: Vec3::new(0.0, 3.0, 2.5),
        right: Vec3::X * 6.0,
        up: Vec3::NEG_Z * 3.0,
        material: matt(0.5, 0.0),
    }
}

fn metal(roughness: f32) -> Material {
    Material {
        finish: Finish::MetalAndRoughness {
            metalness: 1.0,
            roughness,
            texture: None,
        },
        ..matt(1.0, 0.0)
    }
}

fn dull() -> Material {
    Material {
        finish: Finish::MetalAndRoughness {
            metalness: 0.0,
            roughness: 0.8,
            texture: None,
        },
        ..matt(0.05, 0.0)
    }
}

#[test]
fn wet_ground_is_smoother_by_either_way_of_lighting_and_shows_a_lamp_it_was_too_rough_to_show() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = with(
        &[Square {
            material: dull(),
            ..floor(0.0)
        }],
        Stillness::Stands,
    );
    let across = Lamp {
        at: DVec3::new(0.0, 1.5, -4.0),
        ..lamp_over(0.0)
    };
    let view = held(
        DVec3::new(0.0, 1.5, 4.0),
        Vec3::new(0.0, -1.5, -4.0),
        Vec3::Y,
        NO_STOPS,
    );

    for effort in WAYS_OF_LIGHTING {
        let mut seen = |weather| {
            lit.weather = weather;

            mean_nits(&lit.filmed(&[across], NIGHT, effort, repeat_n(view, FRAMES))).element_sum()
        };

        let [dry, wet] = [None, Some(SOAKED)].map(&mut seen);

        assert!(wet > dry * 1.5, "{wet} against {dry} by {:?}", effort.lit);
    }

    lit.heard_nothing();
}

#[test]
fn a_mirror_shows_the_ground_wet_and_white_as_the_eye_sees_it() {
    if gpu_is_skipped() {
        return;
    }

    let mirror = Square {
        centre: Vec3::new(0.0, 1.0, -1.0),
        right: Vec3::X,
        up: Vec3::Y,
        material: metal(0.0),
    };
    let squares = [floor(0.5), mirror];
    let toward = Vec3::new(0.0, -1.0, 1.0);
    let straight = held(DVec3::new(0.0, 1.0, 1.0), toward, Vec3::Y, NO_STOPS);
    let by_the_mirror = held(
        DVec3::new(0.0, 1.5, 0.5),
        Vec3::new(0.0, -0.5, -1.5),
        Vec3::Y,
        NO_STOPS,
    );

    for effort in [Effort::REFERENCE, Effort::LIVE] {
        for weather in [SOAKED, DEEP] {
            let [eye, mirrored] = [straight, by_the_mirror].map(|view| {
                let seen = |weather| {
                    let mut lit = with(&squares, Stillness::Stands);

                    lit.weather = weather;

                    let found = lit.filmed(&[], DIM_DAY, effort, repeat_n(view, FRAMES));

                    lit.heard_nothing();

                    mean_nits(&found).element_sum()
                };

                let bare = seen(None);

                seen(Some(weather)) / bare
            });

            assert!((eye - 1.0).abs() > 0.3, "{eye}");
            assert!((eye - mirrored).abs() < 0.08, "{eye} against {mirrored}");
        }
    }
}

#[test]
fn rain_and_snow_are_seen_in_the_open_and_none_of_it_under_a_roof() {
    if gpu_is_skipped() {
        return;
    }

    let backdrop = |z: f32| Square {
        centre: Vec3::new(0.0, 1.5, z),
        right: Vec3::X * 30.0,
        up: Vec3::Y * 1.5,
        material: matt(0.02, 0.0),
    };
    let mut lit =
        with(&[floor(0.02), roof(), backdrop(-3.9)], Stillness::Stands).seen_at(A_PICTURE);
    let mut open = with(&[floor(0.02), backdrop(-3.9)], Stillness::Stands).seen_at(A_PICTURE);
    let view = held(DVec3::new(0.0, 1.5, 3.6), Vec3::NEG_Z, Vec3::Y, NO_STOPS);
    let lamp = Lamp {
        at: DVec3::new(0.0, 2.5, 0.0),
        candela: Vec3::splat(900.0),
        ..lamp_over(0.0)
    };
    let snows = Weather {
        rain: 0.0,
        snow: 1.0,
        ..POURS
    };

    for effort in WAYS_OF_LIGHTING {
        for weather in [POURS, snows] {
            let changed = |lit: &mut Lit| {
                let mut seen = |weather| {
                    lit.weather = weather;

                    lit.filmed(&[lamp], NIGHT, effort, repeat_n(view, 1))
                };

                let bare = seen(None);

                seen(Some(weather))
                    .iter()
                    .zip(&bare)
                    .filter(|(now, bare)| (now[1] - bare[1]).abs() > bare[1] * 0.05)
                    .count()
            };

            let [under, outside] = [&mut lit, &mut open].map(changed);

            assert!(outside > 25, "{outside} by {:?} in {weather:?}", effort.lit);
            assert_eq!(under, 0, "by {:?} in {weather:?}", effort.lit);
        }
    }

    lit.heard_nothing();
    open.heard_nothing();
}

fn nits_of_a_cart(went: &[(f64, f64)], weather: Weather) -> f32 {
    let deck = Square {
        centre: Vec3::ZERO,
        right: Vec3::X,
        up: Vec3::NEG_Z,
        material: matt(0.5, 0.0),
    };
    let mut lit = with(&[floor(0.5), roof(), deck], Stillness::Stands);

    let stood: Vec<Placing> = lit.placings.all().map(|(_, one)| one.clone()).collect();
    let standing: Vec<Placings> = went
        .iter()
        .map(|(_, x)| {
            let cart = Placing {
                whose: 7 << 32,
                at: DVec3::new(*x, 0.5, 0.0),
                stillness: Stillness::Moves,
                ..stood[2].clone()
            };

            [stood[0].clone(), stood[1].clone(), cart]
                .into_iter()
                .collect()
        })
        .collect();
    let lamps: Vec<[Lamp; 1]> = went.iter().map(|(_, x)| [lamp_over(*x)]).collect();

    let shots = went.iter().enumerate().map(|(turn, (seconds, x))| Shot {
        scene: Scene {
            placings: &standing[turn],
            lamps: &lamps[turn],
            sky: NIGHT,
            weather: Some(Weather {
                seconds: *seconds,
                ..weather
            }),
            ..Scene::default()
        },
        view: down_at(*x),
        effort: Effort::REFERENCE,
        size: A_PICTURE,
        since_the_last: Duration::MAX,
        reveals: None,
    });

    mean_nits(
        &lit.studio
            .filmed(&lit.world, shots, &ImageDescription::UNDESCRIBED)
            .expect("frames that ran")
            .light,
    )
    .element_sum()
}

#[test]
fn what_is_driven_out_from_under_a_roof_is_wet_only_after_a_while() {
    if gpu_is_skipped() {
        return;
    }

    let while_out: Vec<(f64, f64)> = [(0.0, 0.0)]
        .into_iter()
        .chain((1..=9).map(|second| (f64::from(second), 10.0)))
        .collect();

    let dry = nits_of_a_cart(&[(0.0, 10.0)], NOTHING);
    let left_out = nits_of_a_cart(&[(0.0, 10.0)], SOAKED) / dry;
    let just_out = nits_of_a_cart(&[(0.0, 0.0), (0.1, 10.0)], SOAKED) / dry;
    let out_long = nits_of_a_cart(&while_out, SOAKED) / dry;
    let out_a_while = nits_of_a_cart(&while_out[..5], SOAKED) / dry;

    assert!(left_out < 0.65, "{left_out}");
    assert!(just_out > 0.95, "{just_out}");
    assert!(
        out_a_while < 0.9 && out_a_while > left_out + 0.1,
        "{out_a_while}"
    );
    assert!((out_long - left_out).abs() < 0.03, "{out_long}");
}

#[test]
fn snow_is_shaken_off_what_moves_and_lies_on_it_again_once_it_rests() {
    if gpu_is_skipped() {
        return;
    }

    let dusted = Weather {
        lies: 0.03,
        ..NOTHING
    };
    let driving: Vec<(f64, f64)> = (0..=20)
        .map(|tenth| (f64::from(tenth) * 0.1, 10.0 + f64::from(tenth) * 0.2))
        .collect();
    let parked: Vec<(f64, f64)> = driving
        .iter()
        .copied()
        .chain((3..=24).map(|second| (f64::from(second), 14.0)))
        .collect();

    let bare = nits_of_a_cart(&[(0.0, 10.0)], NOTHING);
    let stood = nits_of_a_cart(&[(0.0, 10.0), (0.1, 10.0)], dusted) / bare;
    let shaken = nits_of_a_cart(&driving, dusted) / bare;
    let snowed_in = nits_of_a_cart(&parked, dusted) / bare;

    assert!(stood > 1.4, "{stood}");
    assert!(shaken < 1.2, "{shaken}");
    assert!((snowed_in - stood).abs() < 0.03, "{snowed_in}");
}

#[test]
fn a_steep_bank_is_as_wet_at_its_foot_as_higher_up() {
    if gpu_is_skipped() {
        return;
    }

    let up_the_bank = Vec3::new(0.0, 0.91, -0.41).normalize();
    let out_of_it = up_the_bank.cross(Vec3::NEG_X).normalize();
    let bank = Square {
        centre: up_the_bank * 2.0,
        right: Vec3::X * 6.0,
        up: up_the_bank * 2.0,
        material: matt(0.5, 0.0),
    };
    let ground = Square {
        centre: Vec3::Z * 3.0,
        up: Vec3::NEG_Z * 3.0,
        ..floor(0.0)
    };

    let mut lit = with(&[bank, ground], Stillness::Stands);

    assert!(out_of_it.y > 0.4, "{out_of_it}");

    for effort in WAYS_OF_LIGHTING {
        let [foot, higher] = [0.3, 2.4].map(|along| {
            let from = (up_the_bank * along + out_of_it).as_dvec3();
            let view = held(from, -out_of_it, Vec3::X, NO_STOPS);
            let lamp = Lamp {
                at: from,
                toward: -out_of_it,
                ..lamp_over(0.0)
            };

            let mut seen = |weather| {
                lit.weather = weather;

                mean_nits(&lit.filmed(&[lamp], NIGHT, effort, repeat_n(view, FRAMES))).element_sum()
            };

            let bare = seen(None);

            seen(Some(SOAKED)) / bare
        });

        assert!(higher < 0.75, "{higher} by {:?}", effort.lit);
        assert!((foot - higher).abs() < 0.03, "{foot} against {higher}");
    }

    lit.heard_nothing();
}

#[test]
fn trodden_snow_lies_lower_and_darker_where_it_was_trodden_and_nowhere_else() {
    if gpu_is_skipped() {
        return;
    }

    let along = |from: f64, to: f64, y: f64| Track {
        from: DVec3::new(from, y, -3.0),
        to: DVec3::new(to, y, 3.0),
        radius: 0.6,
        pressed: 0.1,
    };
    let half_filled = Weather {
        lies: 0.1,
        ..NOTHING
    };
    let mut lit = with(&[floor(0.5)], Stillness::Stands);

    for effort in WAYS_OF_LIGHTING {
        let mut seen = |x: f64, tracks: &[Track]| {
            lit.tracks = Some(Arc::from(tracks));

            nits(&mut lit, Some(half_filled), effort, x)
        };

        for x in [0.0, 12.0] {
            let bare = seen(x, &[]);
            let on_it = seen(x, &[along(x, x, 0.0)]) / bare;
            let beside_it = seen(x, &[along(x + 2.0, x + 2.0, 0.0)]) / bare;
            let above_it = seen(x, &[along(x, x, 2.0)]) / bare;

            assert!(on_it < 0.9, "{on_it} at {x} by {:?}", effort.lit);
            assert!((beside_it - 1.0).abs() < 0.02, "{beside_it} at {x}");
            assert!((above_it - 1.0).abs() < 0.02, "{above_it} at {x}");
        }
    }

    lit.heard_nothing();
}

fn clear() -> Material {
    Material {
        finish: Finish::MetalAndRoughness {
            metalness: 0.0,
            roughness: 0.0,
            texture: None,
        },
        transmission: 1.0,
        ..matt(1.0, 0.0)
    }
}

#[test]
fn drops_stand_and_run_on_a_pane_under_the_open_sky_and_on_none_under_a_roof() {
    if gpu_is_skipped() {
        return;
    }

    let upright = |z: f32, half: f32, material: Material| Square {
        centre: Vec3::new(0.0, 1.0, z),
        right: Vec3::X * half,
        up: Vec3::Y * half,
        material,
    };
    let panes = [upright(-0.6, 1.0, clear()), upright(-0.9, 1.0, glowing())];
    let mut open = with(&panes, Stillness::Stands).seen_at(A_PICTURE);
    let [pane, behind] = panes;

    let mut under = with(&[pane, behind, roof()], Stillness::Stands).seen_at(A_PICTURE);
    let view = View {
        vertical_field: 0.3,
        ..held(DVec3::new(0.0, 1.0, 0.0), Vec3::NEG_Z, Vec3::Y, NO_STOPS)
    };

    let darker = |lit: &mut Lit, effort: Effort, seconds: f64| {
        let mut seen = |weather| {
            lit.weather = weather;

            lit.filmed(&[], NIGHT, effort, repeat_n(view, FRAMES))
        };

        let bare = seen(None);

        seen(Some(Weather {
            wet: 1.0,
            seconds,
            ..POURS
        }))
        .iter()
        .zip(&bare)
        .map(|(now, bare)| now[1] < bare[1] * 0.9)
        .collect::<Vec<bool>>()
    };

    for effort in WAYS_OF_LIGHTING {
        let [first, later] = [40.0, 41.0].map(|seconds| darker(&mut open, effort, seconds));
        let covers = first.iter().filter(|is_darker| **is_darker).count();

        let moved = first.iter().zip(&later).filter(|(a, b)| a != b).count();

        assert!(
            (200..6000).contains(&covers),
            "{covers} by {:?}",
            effort.lit
        );
        assert!(moved > 60, "{moved} by {:?}", effort.lit);
        assert!(!darker(&mut under, effort, 40.0).contains(&true));
    }

    open.heard_nothing();
    under.heard_nothing();
}

fn glowing() -> Material {
    matt(0.0, 10.0)
}

#[test]
fn a_flash_lights_the_clouds_about_it_and_the_ground_under_them_and_not_a_clear_sky() {
    if gpu_is_skipped() {
        return;
    }

    let overcast = Clouds {
        covers: 1.0,
        base: 1500.0,
        thick: 800.0,
        lost_a_metre: 0.05,
        across: 2500.0,
        number: 0,
    };
    let flashes = |x: f64| Weather {
        rain: 1e-6,
        flash: Some(Flash {
            at: DVec3::new(x, 1700.0, 0.0),
            nits: 20_000.0,
        }),
        ..NOTHING
    };
    let up = held(DVec3::new(0.0, 1.5, 0.0), Vec3::Y, Vec3::X, NO_STOPS);
    let mut lit = with(&[floor(0.5)], Stillness::Stands);

    for effort in WAYS_OF_LIGHTING {
        let mut seen = |clouds, weather, view| {
            lit.clouds = clouds;
            lit.weather = Some(weather);

            mean_nits(&lit.filmed(&[], NIGHT, effort, repeat_n(view, FRAMES))).element_sum()
        };

        let overhead = seen(Some(overcast), flashes(0.0), up);
        let far_off = seen(Some(overcast), flashes(6000.0), up);
        let beneath = seen(Some(overcast), flashes(0.0), down_at(0.0));

        assert!(overhead > 1000.0, "{overhead} by {:?}", effort.lit);
        assert!(far_off < overhead * 0.05, "{far_off} by {:?}", effort.lit);
        assert!(beneath > 20.0, "{beneath} by {:?}", effort.lit);
        assert!(seen(None, flashes(0.0), up) < 1.0);
    }

    lit.heard_nothing();
}

fn patch(x: f64, half: f32) -> Patch {
    Patch {
        at: DVec3::new(x, 0.0, 0.0),
        turned: Mat3::IDENTITY,
        half: Vec3::new(half, 0.5, half),
        fades: 0.25,
        wet: None,
        pools: None,
        lies: None,
    }
}

#[test]
fn a_patch_wets_a_dry_scene_within_it_and_nothing_outside_and_holds_under_a_roof() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = with(&[floor(0.5), roof()], Stillness::Stands);
    let wetted = |x| Patch {
        wet: Some(1.0),
        ..patch(x, 2.0)
    };

    for effort in WAYS_OF_LIGHTING {
        lit.patches.clear();

        let dry = [0.0, 9.0, 18.0].map(|x| nits(&mut lit, None, effort, x));

        lit.patches = vec![wetted(0.0), wetted(9.0)];

        let [under, open, outside] = [0.0, 9.0, 18.0].map(|x| nits(&mut lit, None, effort, x));

        for left in [under / dry[0], open / dry[1]] {
            assert!((0.4..0.65).contains(&left), "{left} by {:?}", effort.lit);
        }

        let left = outside / dry[2];

        assert!((left - 1.0).abs() < 0.02, "{left} by {:?}", effort.lit);
    }

    lit.heard_nothing();
}

#[test]
fn a_patch_takes_the_snow_off_a_path_and_drifts_it_under_a_roof_and_the_smallest_has_the_last_word()
{
    if gpu_is_skipped() {
        return;
    }

    let mut lit = with(&[floor(0.5), roof()], Stillness::Stands);
    let lying = |x, half, lies| Patch {
        lies: Some(lies),
        ..patch(x, half)
    };

    for effort in WAYS_OF_LIGHTING {
        lit.patches.clear();

        let bare = [0.0, 9.0].map(|x| nits(&mut lit, None, effort, x));

        lit.patches = vec![lying(9.0, 2.0, 0.0), lying(0.0, 2.0, 0.2)];

        let under = nits(&mut lit, Some(DEEP), effort, 0.0) / bare[0];
        let cleared = nits(&mut lit, Some(DEEP), effort, 9.0) / bare[1];

        assert!((1.5..1.9).contains(&under), "{under} by {:?}", effort.lit);
        assert!(
            (cleared - 1.0).abs() < 0.02,
            "{cleared} by {:?}",
            effort.lit
        );

        lit.patches = vec![lying(9.0, 2.0, 0.2), lying(9.0, 6.0, 0.0)];

        let within = nits(&mut lit, Some(DEEP), effort, 9.0) / bare[1];

        assert!((1.5..1.9).contains(&within), "{within} by {:?}", effort.lit);
    }

    lit.heard_nothing();
}

#[test]
fn a_patch_fills_puddles_under_a_roof_where_the_scene_has_none() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = with(&[floor(0.5), roof()], Stillness::Stands).seen_at(A_PICTURE);
    let view = down_at(0.0);

    let mut seen = |patches: Vec<Patch>| {
        lit.patches = patches;

        lit.filmed(
            &[lamp_over(0.0)],
            NIGHT,
            Effort::REFERENCE,
            repeat_n(view, 4),
        )
    };

    let dry = seen(Vec::new());
    let flooded = seen(vec![Patch {
        pools: Some(1.0),
        ..patch(0.0, 3.0)
    }]);

    assert_ne!(dry, flooded);

    lit.heard_nothing();
}

#[test]
fn a_patch_that_says_nothing_is_the_same_picture_to_the_bit_as_none() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = with(&[floor(0.5), roof()], Stillness::Stands).seen_at(A_PICTURE);
    let view = held(
        DVec3::new(9.0, 1.5, 9.0),
        Vec3::new(-0.6, -0.1, -0.6),
        Vec3::Y,
        NO_STOPS,
    );

    for effort in WAYS_OF_LIGHTING {
        for weather in [None, Some(SOAKED), Some(DEEP)] {
            let mut seen = |patches: Vec<Patch>| {
                lit.weather = weather;
                lit.patches = patches;

                lit.filmed(&[lamp_over(8.0)], DAY, effort, repeat_n(view, 4))
            };

            let without = seen(Vec::new());

            assert_eq!(without, seen(vec![patch(8.0, 4.0)]), "{weather:?}");

            if weather.is_some() {
                let far = Patch {
                    wet: Some(0.0),
                    lies: Some(0.0),
                    ..patch(400.0, 1.0)
                };

                assert_eq!(without, seen(vec![far]), "{weather:?} by {:?}", effort.lit);
            }
        }
    }

    lit.heard_nothing();
}
