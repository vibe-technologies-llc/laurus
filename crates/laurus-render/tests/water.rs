use std::{f64::consts::PI, iter::repeat_n, ops::Range, sync::Arc, time::Duration};

use glam::{DVec2, DVec3, Mat3, Vec2, Vec3};
use laurus_core::{
    Besides, Corner, Grid,
    river::rapids::Whitened,
    sea::{
        Sea, SeaNow,
        coast::{Coast, middle_of},
        shore::{Shoals, Soundings},
        surf::{Ashore, Over},
        wake::{LONGEST_FELT, Press, Wake},
    },
};
use laurus_platform::Size;
use laurus_render::{
    Effort, Exposure, Eye, Finish, Inside, Lit as LitBy, Loader, Material, MaterialId, Placing,
    Pose, Scene, Shape, Shot, Sighting, Sky, Stillness, Stir, Stirred, Stirring, Swell, View, Wind,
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
    swelling_of(half, at, turned, |loader, water| loader.material(water))
}

fn swelling_of(
    half: Vec2,
    at: DVec3,
    turned: Mat3,
    laid: impl FnOnce(&mut Loader, &Material) -> laurus_render::Result<MaterialId>,
) -> Lit {
    let mut lit = Lit::with(|loader| {
        let material = laid(loader, &of_water(0.9, 1.0)).expect("a material");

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
    sighted(lit, eye, (Some(wind), None), view)
}

fn sighted(
    lit: &mut Lit,
    eye: &mut Eye,
    of: (Option<Wind>, Option<Stirring<'_>>),
    view: View,
) -> Sighting {
    sighted_as_large(FROM_ABOVE, lit, eye, of, view)
}

fn passes_by(lit: &mut Lit, eye: &mut Eye, past: &[Stirred], view: View) {
    let glance = Size {
        width: 16,
        height: 16,
    };

    sighted_as_large(glance, lit, eye, (None, stirred(past)), view);
}

fn sighted_as_large(
    size: Size,
    lit: &mut Lit,
    eye: &mut Eye,
    (wind, stirring): (Option<Wind>, Option<Stirring<'_>>),
    view: View,
) -> Sighting {
    let shot = Shot {
        scene: Scene {
            placings: &lit.placings,
            wind,
            stirring,
            ..Scene::default()
        },
        view,
        effort: Effort::LIVE,
        size,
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

fn a_bay_under(soundings: &mut Soundings, middle: DVec2) {
    const FAR: f64 = 3000.0;

    let corner = |x: f64, z: f64| DVec3::new(x, -0.07 * x + 0.03 * z, z);
    let [a, b, c, d] = [
        corner(-FAR, -FAR),
        corner(-FAR, FAR),
        corner(FAR, FAR),
        corner(FAR, -FAR),
    ]
    .map(|corner| corner - DVec3::new(middle.x, 0.0, middle.y));

    for triangle in [[a, b, c], [a, c, d]] {
        soundings.meets(triangle, true);
    }
}

fn farthest_from(sea: &SeaNow, level: f64, places: &[DVec3]) -> (f64, f64) {
    places.iter().fold((0.0, 0.0), |(off, high), place| {
        let felt = sea
            .lifted(DVec2::new(place.x, place.z), 0.0, &Over::open(1.0))
            .height;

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

fn running(metres_a_second: f32, waves: f32) -> Square {
    let still = water(0.9, waves);

    Square {
        material: Material {
            runs: Some(metres_a_second),
            ..still.material
        },
        ..still
    }
}

#[test]
fn a_river_in_a_room_that_glows_evenly_cannot_be_told_from_the_room() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = in_a_glowing_room(running(2.0, 1.0));
    let looking = Vec3::new(0.1, -0.35, -1.0).normalize();

    lit.wind = Some(BREEZE);

    for effort in [Effort::REFERENCE, Effort::LIVE] {
        let views = repeat_n(held(DVec3::Y, looking, Vec3::Y, NO_STOPS), LIVED);
        let found = mean_nits(&lit.filmed(&[], NIGHT, effort, views));

        assert!(near(found, 3.0, 0.03), "{found}");
    }

    lit.heard_nothing();
}

#[test]
fn water_within_other_water_is_not_seen_and_dims_nothing() {
    if gpu_is_skipped() {
        return;
    }

    let bed = || {
        let bed = floor(0.6);

        Square {
            centre: Vec3::NEG_Y * 1.5,
            right: bed.right * 10.0,
            up: bed.up * 10.0,
            ..bed
        }
    };
    let face = || water(0.6, 1.0);
    let beneath = || Square {
        centre: Vec3::NEG_Y * 0.6,
        ..running(0.0, 1.0)
    };
    let half_as_wide = || {
        let beneath = beneath();

        Square {
            centre: beneath.centre - Vec3::X * 30.0,
            right: beneath.right * 0.5,
            ..beneath
        }
    };
    let view = held(
        DVec3::Y * 4.0,
        Vec3::new(0.0, -1.0, -0.4).normalize(),
        Vec3::Y,
        Exposure::Held { stops: 14.0 },
    );
    let seen = |squares: &[Square]| {
        let mut lit = Lit::of(squares);

        let found = mean_nits(&lit.shot(&[], Sky::default(), view, SETTLED as u32));

        lit.heard_nothing();
        found
    };

    let alone = seen(&[bed(), face()]);

    for waters in [
        [bed(), face(), beneath()],
        [bed(), beneath(), face()],
        [bed(), face(), half_as_wide()],
    ] {
        let found = seen(&waters);

        assert!(
            (found / alone - 1.0).abs().max_element() < 0.03,
            "{found} against {alone}"
        );
    }
}

#[test]
fn a_river_runs_without_a_wind_and_comes_round_to_where_it_was() {
    const A_ROUND: f64 = 4096.0;

    if gpu_is_skipped() {
        return;
    }

    let view = held(
        DVec3::Y * 1.5,
        Vec3::new(0.0, -0.5, -1.0).normalize(),
        Vec3::Y,
        Exposure::Held { stops: 14.0 },
    );
    let seen_at = |ripples: f32, seconds: f64| {
        let mut lit = Lit::of(&[floor(0.5), running(2.0, ripples)]);

        lit.wind = Some(Wind {
            metres_a_second: 0.0,
            seconds,
            ..BREEZE
        });

        let found = lit.shot(&[], Sky::default(), view, SETTLED as u32);

        lit.heard_nothing();
        found
    };
    let apart = |one: &[[f32; 4]], other: &[[f32; 4]]| {
        one.iter()
            .zip(other)
            .map(|(one, other)| (one[1] - other[1]).abs())
            .sum::<f32>()
            / one.iter().map(|pixel| pixel[1]).sum::<f32>()
    };

    let [now, soon, a_round_later] = [5.0, 5.3, 5.0 + A_ROUND].map(|at| seen_at(1.0, at));
    let [flat, still_flat] = [5.0, 5.3].map(|at| seen_at(0.0, at));

    assert!(now.iter().flatten().all(|part| part.is_finite()));
    assert!(apart(&now, &soon) > 5.0 * apart(&now, &a_round_later));
    assert!(apart(&now, &soon) > 5.0 * apart(&flat, &still_flat));
}

#[test]
fn a_river_is_white_where_it_is_said_to_be_and_nowhere_else() {
    const ACROSS: usize = 81;
    const HALF: f32 = 10.0;

    if gpu_is_skipped() {
        return;
    }

    let to_one_side = Whitened {
        from: DVec2::splat(f64::from(-HALF)),
        apart: 0.25,
        across: ACROSS,
        along: ACROSS,
        places: (0..ACROSS * ACROSS)
            .map(|place| if place % ACROSS > ACROSS / 2 { 255 } else { 0 })
            .collect(),
    };
    let grid = Grid {
        centre: [0.0; 3],
        half: HALF,
    };
    let corners: Vec<u8> = [[-1.0, 1.0], [1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]]
        .into_iter()
        .flat_map(|[x, z]: [f32; 2]| {
            grid.packed(&Corner {
                position: [x * HALF, 0.0, z * HALF],
                normal: [0.0, 1.0, 0.0],
                tangent: [1.0, 0.0, 0.0, 1.0],
                at: [x * HALF, z * HALF],
            })
        })
        .collect();
    let view = View {
        exposure: Exposure::Held { stops: 14.0 },
        ..straight_down(DVec3::Y * 8.0, 1.0)
    };

    let [plain, whitened] = [None, Some(&to_one_side)].map(|whitened| {
        let mut lit = Lit::with(|loader| {
            let river = Material {
                runs: Some(2.0),
                ..of_water(1.0, 1.0)
            };
            let material = match whitened {
                Some(whitened) => loader.water_running_white(&river, whitened),
                None => loader.material(&river),
            }
            .expect("a material");
            let mesh = loader
                .mesh(&Shape {
                    grid,
                    corners: &corners,
                    indices: &[0, 1, 2, 0, 2, 3],
                    material,
                    holds: &[],
                    besides: Besides::NOTHING,
                    morphs: &[],
                })
                .expect("a mesh");

            vec![(mesh, Vec3::ZERO)]
        });

        let seen = lit.shot(&[], Sky::default(), view, SETTLED as u32);
        let across = lit.size.width as usize;

        let shone = |columns: Range<usize>| {
            let count = columns.len() * (seen.len() / across);

            seen.chunks(across)
                .flat_map(|row| &row[columns.clone()])
                .map(|pixel| pixel[1])
                .sum::<f32>()
                / count as f32
        };

        lit.heard_nothing();
        [shone(0..across * 2 / 5), shone(across * 3 / 5..across)]
    });

    let [as_it_was, whiter] = [0, 1].map(|side| whitened[side] / plain[side]);

    assert!((as_it_was - 1.0).abs() < 0.02, "{as_it_was}");
    assert!(whiter > 1.5, "{whiter}");
}

#[test]
fn patches_of_wind_go_over_the_water_with_it_and_change_how_it_leans_and_not_how_high_it_stands() {
    const COMES_ROUND_AFTER: f64 = 5120.0;

    if gpu_is_skipped() {
        return;
    }

    let view = held(
        DVec3::Y * 12.0,
        Vec3::new(0.0, -0.3, -1.0).normalize(),
        Vec3::Y,
        Exposure::Held { stops: 14.0 },
    );
    let blown_by = |metres: f64| Wind {
        metres_a_second: 5.0,
        blown: DVec2::new(metres, 0.0),
        ..BREEZE
    };

    let [here, gone_on, come_round] = [0.0, 45.0, COMES_ROUND_AFTER].map(|metres| {
        let mut lit = Lit::of(&[water(0.9, 1.0)]);

        lit.wind = Some(blown_by(metres));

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

    assert!(apart(&here, &gone_on) > 5.0 * apart(&here, &come_round));
    assert!(apart(&here, &gone_on) > 0.015, "{}", apart(&here, &gone_on));

    let [low, high] = [0.0, 45.0].map(|metres| {
        let mut sheet = swelling(Vec2::splat(60.0), DVec3::ZERO, Mat3::IDENTITY);

        let mut eye = Eye::new();
        let above = straight_down(DVec3::Y * 10.0, 0.9);

        seen_from(&mut sheet, &mut eye, blown_by(metres), above).depth
    });

    assert_eq!(low, high);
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
fn the_surf_that_is_drawn_stands_as_high_as_the_surf_that_is_felt() {
    if gpu_is_skipped() {
        return;
    }

    let half = Vec2::new(70.0, 50.0);
    let turned = 0.5_f64;
    let reach = DVec2::new(
        70.0 * turned.cos() + 50.0 * turned.sin(),
        70.0 * turned.sin() + 50.0 * turned.cos(),
    );
    let at = DVec3::new(-4100.0, 12.0, 900.0);
    let mut soundings = Soundings::over(reach).expect("a sheet that may have a shore");

    a_bay_under(&mut soundings, DVec2::ZERO);

    let shore = soundings.shore().expect("a bay");
    let lit = swelling_of(half, at, Mat3::from_rotation_y(0.5), |loader, water| {
        loader.water_ashore(water, &shore)
    });

    surf_is_drawn_as_it_is_felt(lit, &shore, at);
}

#[test]
fn the_surf_of_a_sheet_sounded_in_tiles_is_drawn_as_it_is_felt_over_their_edges() {
    if gpu_is_skipped() {
        return;
    }

    let at = DVec3::new(-4100.0, 12.0, 900.0);
    let tiles = [[-1, -1], [0, -1], [-1, 0], [0, 0]]
        .into_iter()
        .map(|tile| {
            let mut soundings = Soundings::of_a_tile().expect("a tile");

            a_bay_under(&mut soundings, middle_of(tile));

            (tile, Arc::new(soundings.shore_of(tile).expect("a bay")))
        })
        .collect();
    let coast = Coast { tiles };

    let lit = swelling_of(Vec2::splat(2000.0), at, Mat3::IDENTITY, |loader, water| {
        loader.water_along(water, &coast)
    });

    surf_is_drawn_as_it_is_felt(lit, &coast, at);
}

fn surf_is_drawn_as_it_is_felt(mut lit: Lit, shore: &dyn Shoals, at: DVec3) {
    let mut steepest: f64 = 0.0;

    for (aside, seconds) in [(3.0, 11.0), (8.0, 5000.0), (20.0, 86_400.3)] {
        let wind = Wind {
            toward: Vec2::NEG_X,
            metres_a_second: 11.0,
            blown: DVec2::ZERO,
            seconds,
        };
        let view = straight_down(at + DVec3::new(aside, 12.0, 0.0), 1.0);

        let seen = seen_from(&mut lit, &mut Eye::new(), wind, view);
        let sea = Sea::raised_by(wind.toward, wind.metres_a_second).at(seconds);
        let over = Over {
            strength: 1.0,
            ashore: Some(Ashore {
                shore,
                middle: DVec2::new(at.x, at.z),
            }),
        };
        let mut high: f64 = 0.0;
        let mut squares_off: f64 = 0.0;
        let mut farthest_off: f64 = 0.0;
        let places = places_seen(&seen, &view);

        for place in &places {
            let felt = sea.lifted(DVec2::new(place.x, place.z), 0.0, &over);
            let off = (place.y - at.y - felt.height).abs();

            high = high.max(felt.height.abs());
            steepest = steepest.max(felt.slope.length());
            squares_off += off * off;
            farthest_off = farthest_off.max(off);
        }

        let mostly_off = (squares_off / places.len() as f64).sqrt();

        assert!(high > 0.15, "{high}");
        assert!(mostly_off < 0.005 + 0.01 * high, "{mostly_off} of {high}");
        assert!(
            farthest_off < 0.02 + 0.08 * high,
            "{farthest_off} of {high}"
        );
    }

    assert!(steepest > 0.3, "{steepest}");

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
            let height = sea.lifted(across, 0.0, &Over::open(1.0)).height;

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

const A_STEP: f64 = 1.0 / 60.0;
const DEEP: f32 = 0.3;
const RADIUS: f32 = 1.5;

fn thing(whose: u64, at: DVec2) -> Stir {
    Stir {
        whose,
        at,
        right: Vec2::X,
        half: Vec2::splat(RADIUS),
        carried: Vec2::ZERO,
        draught: DEEP,
        churn: 0.0,
        is_round: true,
    }
}

fn goes_round(step: u64) -> Stir {
    let turned = step as f32 * A_STEP as f32 * 1.2;
    let toward = Vec2::from_angle(turned);

    Stir {
        whose: 7,
        at: (toward * 4.0).as_dvec2(),
        right: toward,
        half: Vec2::new(0.6, 1.6),
        carried: Vec2::ZERO,
        draught: DEEP,
        churn: 0.5,
        is_round: false,
    }
}

fn heights_of(places: &[DVec3]) -> f64 {
    places.iter().map(|place| place.y.abs()).fold(0.0, f64::max)
}

fn stirred(past: &[Stirred]) -> Option<Stirring<'_>> {
    Some(Stirring {
        past,
        seconds_a_step: A_STEP,
        share_of_a_step: 1.0,
    })
}

fn bessel(order: f64, at: f64) -> f64 {
    const PARTS: usize = 200;

    (0..PARTS)
        .map(|part| {
            let angle = (part as f64 + 0.5) / PARTS as f64 * PI;

            (order * angle - at * angle.sin()).cos()
        })
        .sum::<f64>()
        / PARTS as f64
}

fn risen_once_let_go(away: f64, seconds: f64) -> f64 {
    const FINEST: f64 = 0.02;

    let radius = f64::from(RADIUS);

    (0..2000)
        .map(|part| {
            let a_metre = (f64::from(part) + 0.5) * FINEST;
            let turns = (9.81 * a_metre).sqrt();
            let lost = (-seconds * (0.06 + 0.004 * a_metre * a_metre)).exp();

            2.0 * bessel(2.0, a_metre * radius) / a_metre
                * bessel(0.0, a_metre * away)
                * (turns * seconds).cos()
                * lost
                * FINEST
        })
        .sum::<f64>()
        * -f64::from(DEEP)
}

fn spread_as_waves_over_deep_water_do(carried: Vec2) {
    if gpu_is_skipped() {
        return;
    }

    let centre = DVec2::new(51.3, -20.7);
    let middle = DVec3::new(centre.x, 0.0, centre.y);
    let mut lit = swelling(Vec2::splat(80.0), DVec3::ZERO, Mat3::IDENTITY);
    let mut eye = Eye::new();
    let view = straight_down(middle + DVec3::Y * 12.0, 1.0);
    let mut past = vec![
        Stirred {
            step: 0,
            stirs: vec![Stir {
                carried,
                ..thing(1, centre)
            }],
        },
        Stirred {
            step: 1,
            stirs: Vec::new(),
        },
    ];

    sighted(&mut lit, &mut eye, (None, stirred(&past)), view);

    for step in 2..=90 {
        past.push(Stirred {
            step,
            stirs: Vec::new(),
        });

        if ![12, 24, 48, 90].contains(&step) {
            passes_by(&mut lit, &mut eye, &past, view);

            continue;
        }

        let seen = sighted(&mut lit, &mut eye, (None, stirred(&past)), view);

        let seconds = step as f64 * A_STEP;
        let went = carried.as_dvec2() * seconds;
        let mut most_off: f64 = 0.0;
        let mut highest: f64 = 0.0;

        for place in places_seen(&seen, &view).iter().step_by(3511) {
            let away = DVec2::new(place.x, place.z).distance(centre + went);
            let truth = risen_once_let_go(away, seconds);

            most_off = most_off.max((truth - place.y).abs());
            highest = highest.max(truth.abs());
        }

        assert!(most_off < 0.012, "{most_off} of {highest} after {seconds}");
    }

    lit.heard_nothing();
}

#[test]
fn rings_spread_as_waves_over_deep_water_do() {
    spread_as_waves_over_deep_water_do(Vec2::ZERO);
}

#[test]
fn rings_in_a_river_spread_as_in_a_lake_and_go_down_with_it() {
    spread_as_waves_over_deep_water_do(Vec2::new(2.3, -1.1));
}

#[test]
fn a_wake_that_is_drawn_stands_as_high_as_the_wake_that_is_felt() {
    const STEPS: u64 = 240;
    const STEPS_BETWEEN: usize = 6;
    const METRES_A_SECOND: f64 = 4.0;

    if gpu_is_skipped() {
        return;
    }

    let half = Vec2::new(1.0, 3.0);
    let stands = |step: f64| DVec2::new(-3.0, 8.0 - METRES_A_SECOND * step.max(0.0) * A_STEP);
    let mut lit = swelling(Vec2::splat(80.0), DVec3::ZERO, Mat3::IDENTITY);
    let mut eye = Eye::new();
    let view = straight_down(DVec3::Y * 14.0, 1.0);

    let past: Vec<Stirred> = (0..=STEPS)
        .map(|step| Stirred {
            step,
            stirs: vec![Stir {
                half,
                is_round: false,
                ..thing(1, stands(step as f64))
            }],
        })
        .collect();

    for step in 0..past.len() - 1 {
        passes_by(&mut lit, &mut eye, &past[step..=step], view);
    }

    let seen = sighted(
        &mut lit,
        &mut eye,
        (None, stirred(&past[STEPS as usize..])),
        view,
    );
    let pressing = Press {
        half: half.as_dvec2(),
        right: DVec2::X,
        draught: f64::from(DEEP),
        is_round: false,
    }
    .pressing();
    let felt = |place: DVec3| {
        (STEPS_BETWEEN..(LONGEST_FELT / A_STEP) as usize)
            .step_by(STEPS_BETWEEN)
            .map(|ago| {
                let away = DVec2::new(place.x, place.z) - stands(STEPS as f64 - ago as f64);

                pressing.after(ago as f64 * A_STEP).felt(away)
            })
            .fold(Wake::NONE, Wake::and)
            .over(STEPS_BETWEEN as f64 * A_STEP)
    };

    let now = stands(STEPS as f64);
    let (mut off, mut high, mut count) = (0.0, 0.0, 0.0);
    let mut worst: f64 = 0.0;

    for place in places_seen(&seen, &view).into_iter().step_by(307) {
        let away = (DVec2::new(place.x, place.z) - now).abs();

        if away.x < 1.5 && away.y < 4.0 {
            continue;
        }

        let apart = felt(place).height - place.y;

        off += apart * apart;
        high += place.y * place.y;
        count += 1.0;
        worst = worst.max(apart.abs());
    }

    let [off, high] = [off, high].map(|sum: f64| (sum / count).sqrt());

    lit.heard_nothing();

    assert!(high > 0.02, "{high}");
    assert!(off < 0.15 * high, "{off} of {high}, {worst} at worst");
}

#[test]
fn what_a_river_carries_along_leaves_no_wake_and_what_it_runs_past_does() {
    if gpu_is_skipped() {
        return;
    }

    let runs = Vec2::new(2.0, 0.0);

    let [drifts, stays] = [1.0, 0.0].map(|share| {
        let mut lit = swelling(Vec2::splat(80.0), DVec3::ZERO, Mat3::IDENTITY);
        let past: Vec<Stirred> = (0..=120)
            .map(|step| {
                let went = runs.as_dvec2() * (step as f64 - 120.0) * A_STEP * share;

                Stirred {
                    step,
                    stirs: vec![Stir {
                        carried: runs,
                        ..thing(1, went)
                    }],
                }
            })
            .collect();
        let mut eye = Eye::new();
        let view = straight_down(DVec3::Y * 12.0, 1.0);

        for number in 0..past.len() - 1 {
            passes_by(&mut lit, &mut eye, &past[number..=number], view);
        }

        let seen = sighted(&mut lit, &mut eye, (None, stirred(&past[120..])), view);
        let beside: Vec<DVec3> = places_seen(&seen, &view)
            .into_iter()
            .filter(|place| place.with_y(0.0).length() > f64::from(RADIUS) * 1.2)
            .collect();

        lit.heard_nothing();
        heights_of(&beside)
    });

    assert!(stays > 0.05, "{stays}");
    assert!(drifts < 0.2 * stays, "{drifts} beside {stays}");
}

#[test]
fn what_goes_round_and_round_raises_the_water_to_a_bound_and_it_lies_down_once_it_is_gone() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = swelling(Vec2::splat(80.0), DVec3::ZERO, Mat3::IDENTITY);
    let mut eye = Eye::new();
    let view = straight_down(DVec3::Y * 12.0, 1.0);
    let mut highest = Vec::new();

    for step in (0..1800).step_by(4) {
        let past = [Stirred {
            step,
            stirs: (step < 900).then(|| goes_round(step)).into_iter().collect(),
        }];

        if step % 60 != 56 {
            passes_by(&mut lit, &mut eye, &past, view);
        } else {
            let seen = sighted(&mut lit, &mut eye, (None, stirred(&past)), view);

            highest.push(heights_of(&places_seen(&seen, &view)));
        }
    }

    let [early, late] = [&highest[3..8], &highest[9..14]]
        .map(|heights| heights.iter().copied().fold(0.0, f64::max));

    assert!((0.1..0.9).contains(&early), "{highest:?}");
    assert!(late < 1.3 * early, "{highest:?}");
    assert!(highest[29] < 0.02 * early, "{highest:?}");

    lit.heard_nothing();
}

#[test]
fn a_wake_lies_where_it_was_left_as_the_eye_goes_by_and_as_an_eye_that_comes_later_finds_it() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = swelling(Vec2::splat(80.0), DVec3::ZERO, Mat3::IDENTITY);
    let mut goes_by = Eye::new();
    let past: Vec<Stirred> = (0..=180)
        .map(|step| Stirred {
            step,
            stirs: vec![goes_round(step)],
        })
        .collect();

    let views = [0.0, 1.0].map(|share: f64| {
        straight_down(
            DVec3::new(9.3 * (1.0 - share), 12.0, -7.1 * (1.0 - share)),
            1.0,
        )
    });

    for number in 0..past.len() {
        let share = number as f64 / 180.0;
        let view = View {
            position: views[0].position.lerp(views[1].position, share),
            ..views[1]
        };

        passes_by(&mut lit, &mut goes_by, &past[number..=number], view);
    }

    let latest = stirred(&past[180..]);
    let seen = places_seen(
        &sighted(&mut lit, &mut goes_by, (None, latest), views[1]),
        &views[1],
    );
    let kept: Vec<Stirred> = past.iter().step_by(6).cloned().collect();
    let found = places_seen(
        &sighted(&mut lit, &mut Eye::new(), (None, stirred(&kept)), views[1]),
        &views[1],
    );

    let furthest_apart = seen
        .iter()
        .zip(&found)
        .map(|(one, other)| (one.y - other.y).abs())
        .fold(0.0, f64::max);
    let highest = heights_of(&found);

    assert!(highest > 0.1, "{highest}");
    assert!(
        furthest_apart < 0.2 * highest,
        "{furthest_apart} of {highest}"
    );

    lit.heard_nothing();
}

#[test]
fn foam_is_as_bright_in_the_light_as_what_is_as_white_and_thins_until_the_water_is_dark_again() {
    if gpu_is_skipped() {
        return;
    }

    let day = Sky {
        toward_the_sun: Vec3::new(0.3, 1.0, 0.2),
        ..Sky::default()
    };
    let dusk = Sky {
        toward_the_sun: Vec3::new(1.0, -0.02, 0.2),
        ..day
    };
    let view = View {
        exposure: Exposure::Held { stops: 14.0 },
        ..straight_down(DVec3::Y * 6.0, 0.5)
    };
    let churned = |last: u64| -> Vec<Stirred> {
        (0..=last)
            .step_by(30)
            .map(|step| Stirred {
                step,
                stirs: (step <= 60)
                    .then(|| Stir {
                        churn: 1.0,
                        draught: 0.0,
                        half: Vec2::splat(8.0),
                        ..thing(3, DVec2::ZERO)
                    })
                    .into_iter()
                    .collect(),
            })
            .collect()
    };

    for lit_by in [LitBy::Rasterized, LitBy::Traced] {
        let effort = Effort {
            lit: lit_by,
            ..Effort::LIVE
        };
        let mut lit = swelling(Vec2::splat(60.0), DVec3::ZERO, Mat3::IDENTITY);
        let mut white = Lit::of(&[floor(0.8)]);

        let truth = mean_nits(&white.filmed(&[], day, effort, repeat_n(view, LIVED)));
        let mut after = |last: u64| {
            lit.stirred = churned(last);

            mean_nits(&lit.filmed(&[], day, effort, repeat_n(view, LIVED))) / truth
        };

        let [fresh, thinner, gone] = [60, 300, 1500].map(&mut after);

        lit.stirred = Vec::new();

        let bare = mean_nits(&lit.filmed(&[], day, effort, repeat_n(view, LIVED))) / truth;

        assert!(near(fresh, 1.0, 0.03), "{lit_by:?}: {fresh}");
        assert!(
            (thinner - bare).min_element() > 0.02,
            "{lit_by:?}: {thinner} over {bare}"
        );
        assert!(
            thinner.max_element() < 0.7 * fresh.min_element(),
            "{lit_by:?}: {thinner}"
        );
        assert!(
            (gone - bare).abs().max_element() < 0.01,
            "{lit_by:?}: {gone} over {bare}"
        );

        lit.stirred = churned(60);

        let [foamed, white_at_dusk] = [&mut lit, &mut white]
            .map(|lit| mean_nits(&lit.filmed(&[], dusk, effort, repeat_n(view, LIVED))));

        let at_dusk = foamed / white_at_dusk;

        assert!(near(at_dusk, 1.0, 0.05), "{lit_by:?}: {at_dusk} at dusk");

        lit.heard_nothing();
        white.heard_nothing();
    }
}
