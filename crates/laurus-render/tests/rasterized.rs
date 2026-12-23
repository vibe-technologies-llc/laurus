use std::{iter::repeat_n, time::Duration};

use glam::{DVec3, Mat3, Vec3};
use laurus_color::ImageDescription;
use laurus_core::Coding;
use laurus_platform::Size;
use laurus_render::{
    Cone, Cut, Effort, Exposure, Eye, Flat, Grading, Lamp, LampsLit, Lens, Lit as Lighting,
    Material, Placing, Placings, Scene, Shot, Shutter, Sky, Stillness, Texels, Textured, View,
};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, Square, floor, loaded, matt, mean_nits},
};

const PICTURE: Size = Size {
    width: 64,
    height: 64,
};
const FRAMES: usize = 16;
const PIXELS_ABOUT_A_POINT: i32 = 2;
const SHARE_THE_SHADOW_MAY_MISS_THE_SUN_BY: f32 = 0.02;
const SHARE_TOLD_APART: f32 = 0.02;
const SHARE_LIVE_AND_SETTLED_MAY_DIFFER_BY: f32 = 0.02;
const SHARE_TRACED_AND_RASTERIZED_MAY_DIFFER_BY_IN_FULL_SUN: f32 = 0.05;
const IN_THE_SHADOW: DVec3 = DVec3::new(-1.0, 0.0, 0.0);
const IN_THE_SUN: DVec3 = DVec3::new(-4.0, 0.0, 0.0);

const UNDER_A_HOLE: DVec3 = DVec3::new(-2.0, 0.0, 1.875);
const UNDER_THE_SHEET: DVec3 = DVec3::new(-2.0, 0.0, -1.875);
const BEFORE_THE_WALL: DVec3 = DVec3::new(2.0, 0.0, 1.0);
const BEHIND_THE_WALL: DVec3 = DVec3::new(-2.0, 0.0, 0.0);
const PAST_THE_SHADOW_OF_THE_WALL: DVec3 = DVec3::new(-4.0, 0.0, 0.0);
const SHARE_THE_LIGHT_OF_A_LAMP_MAY_DIFFER_BY: f32 = 0.03;
const LIT_BY_THEIR_LAMPS: RoomsDiffer = RoomsDiffer {
    pixels: 5,
    a_room: 0.08,
    all: 0.015,
};
const LIT_THROUGH_GLASS: RoomsDiffer = RoomsDiffer {
    pixels: 1,
    a_room: 0.4,
    all: 0.1,
};
const SHARE_THE_LIGHT_IN_A_PENUMBRA_MAY_DIFFER_BY: f32 = 0.12;
const SHARE_THE_LIGHT_OF_WHAT_GLOWS_MAY_DIFFER_BY: f32 = 0.02;
const PLACES_ACROSS_AN_EDGE: u32 = 21;
const METRES_BETWEEN_PLACES: f64 = 0.15;
const FRAMES_OF_A_PENUMBRA: usize = 64;
const ROOMS_ACROSS: u32 = 13;
const ROOMS_DOWN: u32 = 9;
pub(crate) const PICTURE_OF_LAMPS: Size = Size {
    width: 256,
    height: 256,
};
const PICTURE_OF_THE_ROOMS: Size = Size {
    width: 208,
    height: 144,
};
const FRAMES_OF_THE_ROOMS: usize = 200;
const SIDES_OF_A_POINT: u32 = 6;
const PIXELS_OF_A_BLOCK: usize = 16;
const SHARE_THE_LIGHT_OF_A_BLOCK_MAY_DIFFER_BY: f32 = 0.05;
const LIGHT_LEFT_OUT_PAST_THE_REACH_OF_LAMPS: f32 = 3e-4;

pub(crate) const RASTERIZED: Effort = Effort {
    lit: Lighting::Rasterized,
    bounces: 0,
    ..Effort::REFERENCE
};
pub(crate) const LIVE_AND_RASTERIZED: Effort = Effort {
    lit: Lighting::Rasterized,
    bounces: 0,
    ..Effort::LIVE
};
pub(crate) const SUN_ALONE: Effort = Effort {
    bounces: 0,
    ..Effort::REFERENCE
};
const SUN_AND_SKY: Effort = Effort {
    bounces: 1,
    ..Effort::REFERENCE
};

fn morning() -> Sky {
    Sky {
        toward_the_sun: Vec3::new(1.0, 1.0, 0.0).normalize(),
        ..Sky::default()
    }
}

fn from_above() -> View {
    View {
        position: DVec3::new(0.0, 10.0, 0.0),
        toward: Vec3::NEG_Y,
        up: Vec3::Z,
        vertical_field: 1.0,
        exposure: Exposure::Held { stops: 14.0 },
        white: None,
        flat: None,
        grade: Grading::NONE,
        lens: Lens::NONE,
        shutter: Shutter::NONE,
    }
}

fn roof() -> Square {
    Square {
        centre: Vec3::new(2.0, 3.0, 0.0),
        right: Vec3::X,
        up: Vec3::NEG_Z,
        material: matt(0.5, 0.0),
    }
}

fn about(light: &[[f32; 4]], place: DVec3) -> f32 {
    about_in(
        light,
        (&from_above(), PICTURE),
        (place, PIXELS_ABOUT_A_POINT),
    )
}

fn about_in(
    light: &[[f32; 4]],
    (view, picture): (&View, Size),
    (place, pixels): (DVec3, i32),
) -> f32 {
    let at = view
        .on_screen(place, picture)
        .expect("a place in view")
        .at
        .map(|part| part as i32);
    let around = -pixels..=pixels;

    let pixels: Vec<[f32; 4]> = around
        .clone()
        .flat_map(|down| {
            around
                .clone()
                .map(move |across| [at[0] + across, at[1] + down])
        })
        .map(|[x, y]| light[(y * picture.width as i32 + x) as usize])
        .collect();

    mean_nits(&pixels).y
}

fn filmed(lit: &mut Lit, effort: Effort) -> Vec<[f32; 4]> {
    lit.filmed(&[], morning(), effort, repeat_n(from_above(), FRAMES))
}

#[test]
fn the_shadow_of_a_roof_takes_the_sun_away_and_leaves_the_sky() {
    if gpu_is_skipped() {
        return;
    }

    let mut open = Lit::of(&[floor(0.5)]).seen_at(PICTURE);
    let mut roofed = Lit::of(&[floor(0.5), roof()]).seen_at(PICTURE);

    let sun = about(&filmed(&mut open, SUN_ALONE), IN_THE_SHADOW);
    let unshaded = about(&filmed(&mut open, RASTERIZED), IN_THE_SHADOW);
    let rasterized = filmed(&mut roofed, RASTERIZED);
    let live = filmed(&mut roofed, LIVE_AND_RASTERIZED);

    let [shaded, sunlit] = [IN_THE_SHADOW, IN_THE_SUN].map(|place| about(&rasterized, place));
    let [shaded_live, sunlit_live] = [IN_THE_SHADOW, IN_THE_SUN].map(|place| about(&live, place));

    assert!(sun > 0.0 && shaded > 0.0, "{sun} {shaded}");
    assert!(
        (unshaded - shaded - sun).abs() <= sun * SHARE_THE_SHADOW_MAY_MISS_THE_SUN_BY,
        "the shadow took {} of a sun of {sun}",
        unshaded - shaded
    );
    assert!(
        (sunlit - unshaded).abs() <= unshaded * SHARE_THE_SHADOW_MAY_MISS_THE_SUN_BY,
        "{sunlit} in the sun beside a roof and {unshaded} under none"
    );
    assert!(
        (shaded_live - shaded).abs() <= shaded * SHARE_LIVE_AND_SETTLED_MAY_DIFFER_BY
            && (sunlit_live - sunlit).abs() <= sunlit * SHARE_LIVE_AND_SETTLED_MAY_DIFFER_BY,
        "{shaded_live} and {sunlit_live} live against {shaded} and {sunlit}"
    );

    open.heard_nothing();
    roofed.heard_nothing();
}

#[test]
fn ground_in_full_sun_is_as_bright_rasterized_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    let mut roofed = Lit::of(&[floor(0.5), roof()]).seen_at(PICTURE);

    let traced = about(&filmed(&mut roofed, SUN_AND_SKY), IN_THE_SUN);
    let rasterized = about(&filmed(&mut roofed, RASTERIZED), IN_THE_SUN);

    assert!(
        (rasterized - traced).abs()
            <= traced * SHARE_TRACED_AND_RASTERIZED_MAY_DIFFER_BY_IN_FULL_SUN,
        "{rasterized} rasterized against {traced} traced"
    );

    roofed.heard_nothing();
}

fn by_a_lamp(light: &[[f32; 4]], place: DVec3) -> f32 {
    about_in(
        light,
        (&at_night(), PICTURE_OF_LAMPS),
        (place, PIXELS_ABOUT_A_POINT),
    )
}

pub(crate) fn at_night() -> View {
    View {
        exposure: Exposure::Held { stops: 5.0 },
        ..from_above()
    }
}

pub(crate) fn wall() -> Square {
    Square {
        centre: Vec3::new(1.0, 1.0, 0.0),
        right: Vec3::Z * 3.0,
        up: Vec3::Y,
        material: matt(0.5, 0.0),
    }
}

fn point(at: DVec3, candela: f32) -> Lamp {
    Lamp {
        at,
        toward: Vec3::NEG_Y,
        candela: Vec3::splat(candela),
        radius: 0.02,
        cone: None,
        pattern: None,
    }
}

fn beam(at: DVec3, toward: Vec3, outer: f32) -> Lamp {
    Lamp {
        toward: toward.normalize(),
        cone: Some(Cone {
            inner: outer * 0.95,
            outer,
        }),
        ..point(at, 1000.0)
    }
}

fn shot<'a>(placings: &'a Placings, lamps: &'a [Lamp], view: View, effort: Effort) -> Shot<'a> {
    Shot {
        scene: Scene {
            placings,
            lamps,
            sky: NIGHT,
            ..Scene::default()
        },
        view,
        effort,
        size: PICTURE_OF_LAMPS,
        since_the_last: Duration::MAX,
        reveals: None,
    }
}

fn lamps_lit(
    lit: &mut Lit,
    eye: &mut Eye,
    (placings, lamps): (&Placings, &[Lamp]),
    view: View,
) -> LampsLit {
    lit.studio
        .sighted(&lit.world, eye, &shot(placings, lamps, view, RASTERIZED))
        .expect("a frame that ran")
        .lamps
        .expect("lamps lit by raster")
}

fn moved(placing: &Placing, by: DVec3) -> Placing {
    Placing {
        at: placing.at + by,
        ..placing.clone()
    }
}

#[test]
fn a_wall_takes_the_light_of_a_lamp_from_the_floor_behind_it_as_it_does_traced() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5), wall()]).seen_at(PICTURE_OF_LAMPS);

    let above = DVec3::new(3.0, 3.0, 0.0);
    let lamps = [
        point(above, 1000.0),
        beam(above, Vec3::new(-1.0, -0.8, 0.0), 0.95),
        beam(above, Vec3::new(-0.3, -1.0, 0.0), 1.4),
    ];

    for lamp in lamps {
        let mut seen = |effort| {
            let [with, without] = [&[lamp][..], &[]]
                .map(|lamps| lit.filmed(lamps, NIGHT, effort, repeat_n(at_night(), FRAMES)));

            [
                BEFORE_THE_WALL,
                BEHIND_THE_WALL,
                PAST_THE_SHADOW_OF_THE_WALL,
            ]
            .map(|place| by_a_lamp(&with, place) - by_a_lamp(&without, place))
        };

        let traced = seen(SUN_ALONE);
        let rasterized = seen(RASTERIZED);
        let live = seen(LIVE_AND_RASTERIZED);

        assert!(
            traced[0] > 0.0 && traced[1] == 0.0 && traced[2] > 0.0,
            "{traced:?}"
        );

        for found in [rasterized, live] {
            for (found, traced) in found.into_iter().zip(traced) {
                assert!(
                    (found - traced).abs() <= traced * SHARE_THE_LIGHT_OF_A_LAMP_MAY_DIFFER_BY,
                    "{found} rasterized against {traced} traced by {:?}",
                    lamp.cone
                );
            }
        }
    }

    lit.heard_nothing();
}

#[test]
fn the_shadow_of_a_wall_is_as_soft_as_the_lamp_it_is_thrown_by_is_large_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5), wall()]).seen_at(PICTURE_OF_LAMPS);

    let above = DVec3::new(3.0, 3.0, 0.0);
    let across_the_edge = (0..PLACES_ACROSS_AN_EDGE)
        .map(|place| DVec3::new(-1.5 - f64::from(place) * METRES_BETWEEN_PLACES, 0.0, 0.0))
        .collect::<Vec<_>>();

    for radius in [0.05, 0.3] {
        let large = Lamp {
            radius,
            ..point(above, 1000.0)
        };
        let beaming = Lamp {
            radius,
            ..beam(above, Vec3::new(-1.0, -0.8, 0.0), 0.95)
        };

        for lamp in [large, beaming] {
            let mut seen = |effort, frames| {
                let light = lit.filmed(&[lamp], NIGHT, effort, repeat_n(at_night(), frames));

                across_the_edge
                    .iter()
                    .map(|place| by_a_lamp(&light, *place))
                    .collect::<Vec<_>>()
            };

            let traced = seen(SUN_ALONE, FRAMES_OF_A_PENUMBRA);
            let rasterized = seen(RASTERIZED, FRAMES_OF_A_PENUMBRA);
            let live = seen(LIVE_AND_RASTERIZED, FRAMES);
            let whole = traced.iter().copied().fold(0.0, f32::max);

            for found in [rasterized, live] {
                let astray = found
                    .iter()
                    .zip(&traced)
                    .map(|(found, traced)| (found - traced).abs() / whole)
                    .fold(0.0, f32::max);

                assert!(
                    astray <= SHARE_THE_LIGHT_IN_A_PENUMBRA_MAY_DIFFER_BY,
                    "{astray} astray by {lamp:?}: {found:?} rasterized against {traced:?} traced"
                );
            }
        }
    }

    lit.heard_nothing();
}

#[test]
fn the_shadow_of_a_large_lamp_is_as_hard_as_that_of_a_small_one_where_a_scene_is_seen_straight_on()
{
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5), wall()]).seen_at(PICTURE_OF_LAMPS);

    let mut places_apart = |flat| {
        let view = View { flat, ..at_night() };
        let [small, large] = [0.05, 0.3].map(|radius| {
            let lamp = Lamp {
                radius,
                ..point(DVec3::new(3.0, 3.0, 0.0), 1000.0)
            };

            lit.filmed(&[lamp], NIGHT, RASTERIZED, repeat_n(view, FRAMES))
        });
        let brightest = small
            .iter()
            .flat_map(|pixel| &pixel[..3])
            .copied()
            .fold(0.0, f32::max);

        small
            .iter()
            .flat_map(|pixel| &pixel[..3])
            .zip(large.iter().flat_map(|pixel| &pixel[..3]))
            .filter(|(small, large)| (*small - *large).abs() > brightest * SHARE_TOLD_APART)
            .count()
    };

    let straight_on = places_apart(Some(Flat { high: 10.0 }));
    let otherwise = places_apart(None);

    assert_eq!(straight_on, 0);
    assert!(otherwise > 1000, "{otherwise}");

    lit.heard_nothing();
}

#[test]
fn what_glows_throws_the_shadow_of_a_wall_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    let panel = |half: Vec3, nits| Square {
        centre: Vec3::new(3.0, 3.0, 0.0),
        right: Vec3::X * half.x,
        up: Vec3::Z * half.z,
        material: matt(0.5, nits),
    };
    let across_the_edge = (0..PLACES_ACROSS_AN_EDGE)
        .map(|place| DVec3::new(-1.5 - f64::from(place) * METRES_BETWEEN_PLACES, 0.0, 0.0))
        .chain([
            BEFORE_THE_WALL,
            DVec3::new(3.0, 0.0, 2.0),
            DVec3::new(5.0, 0.0, -1.0),
            DVec3::new(3.0, 0.0, 0.0),
        ])
        .collect::<Vec<_>>();

    for (half, nits) in [
        (Vec3::splat(0.2), 10_000.0),
        (Vec3::new(0.02, 0.0, 0.6), 30_000.0),
    ] {
        for bounces in [0, 1] {
            let mut lit =
                Lit::of(&[floor(0.5), wall(), panel(half, nits)]).seen_at(PICTURE_OF_LAMPS);

            let mut seen = |effort: Effort| {
                let light = lit.filmed(
                    &[],
                    NIGHT,
                    Effort { bounces, ..effort },
                    repeat_n(at_night(), FRAMES_OF_A_PENUMBRA),
                );

                across_the_edge
                    .iter()
                    .map(|place| by_a_lamp(&light, *place))
                    .collect::<Vec<_>>()
            };

            let traced = seen(SUN_ALONE);
            let rasterized = seen(RASTERIZED);

            let whole = traced[..PLACES_ACROSS_AN_EDGE as usize]
                .iter()
                .copied()
                .fold(0.0, f32::max);

            for (place, (found, traced)) in rasterized.iter().zip(&traced).enumerate() {
                let most = if place < PLACES_ACROSS_AN_EDGE as usize {
                    whole * SHARE_THE_LIGHT_IN_A_PENUMBRA_MAY_DIFFER_BY
                } else {
                    traced * SHARE_THE_LIGHT_OF_WHAT_GLOWS_MAY_DIFFER_BY
                };

                assert!(
                    (found - traced).abs() <= most,
                    "{found} rasterized against {traced} traced at {} with {bounces} bounces",
                    across_the_edge[place]
                );
            }

            lit.heard_nothing();
        }
    }
}

#[test]
fn a_lamp_shines_through_the_holes_of_a_cut_out_sheet_onto_the_floor_as_it_does_traced() {
    if gpu_is_skipped() {
        return;
    }

    let striped = [[255, 255, 255, 0], [255, 255, 255, 255]]
        .concat()
        .repeat(2);
    let mut lit = Lit::with(|loader| {
        let texture = loader
            .texture(&Texels {
                coding: Coding::FourCurvedBytes,
                size: Size {
                    width: 4,
                    height: 1,
                },
                levels: &[striped],
            })
            .expect("a texture");
        let mut material = matt(0.5, 0.0);

        material.colour.texture = Some(texture);
        material.cut = Cut::Below(0.5);

        let sheet = Square { material, ..wall() };
        let ground = floor(0.5);

        vec![
            (loaded(loader, &sheet), sheet.centre),
            (loaded(loader, &ground), ground.centre),
        ]
    })
    .seen_at(PICTURE_OF_LAMPS);

    let lamps = [point(DVec3::new(3.0, 3.0, 0.0), 1000.0)];
    let mut seen = |effort| {
        let [with, without] = [&lamps[..], &[]]
            .map(|lamps| lit.filmed(lamps, NIGHT, effort, repeat_n(at_night(), FRAMES)));

        [UNDER_A_HOLE, UNDER_THE_SHEET]
            .map(|place| by_a_lamp(&with, place) - by_a_lamp(&without, place))
    };

    let [through, behind] = seen(SUN_ALONE);
    let rasterized = seen(RASTERIZED);
    let live = seen(LIVE_AND_RASTERIZED);

    assert!(through > 0.0 && behind == 0.0, "{through} {behind}");

    for [found_through, found_behind] in [rasterized, live] {
        assert!(
            (found_through - through).abs() <= through * SHARE_THE_LIGHT_OF_A_LAMP_MAY_DIFFER_BY,
            "{found_through} rasterized against {through} traced under a hole"
        );
        assert!(
            found_behind.abs() <= through * SHARE_THE_LIGHT_OF_A_LAMP_MAY_DIFFER_BY,
            "{found_behind} rasterized under the sheet, {through} under a hole"
        );
    }

    lit.heard_nothing();
}

struct RoomsDiffer {
    pixels: i32,
    a_room: f32,
    all: f32,
}

struct Rooms {
    squares: Vec<Square>,
    rooms: Vec<DVec3>,
    lamps: Vec<Lamp>,
    view: View,
}

impl Rooms {
    fn of_their_own_lamps() -> Self {
        let corner = Vec3::new(ROOMS_ACROSS as f32, 0.0, ROOMS_DOWN as f32) * -0.5;
        let walls = |count: u32, along: Vec3, across: Vec3, long: f32| {
            (0..=count).map(move |number| Square {
                centre: Vec3::new(0.0, 0.5, 0.0) + along * (corner.dot(along) + number as f32),
                right: across * long * 0.5,
                up: Vec3::Y * 0.5,
                material: matt(0.5, 0.0),
            })
        };
        let squares: Vec<Square> = walls(ROOMS_ACROSS, Vec3::X, Vec3::Z, ROOMS_DOWN as f32)
            .chain(walls(ROOMS_DOWN, Vec3::Z, Vec3::X, ROOMS_ACROSS as f32))
            .chain([floor(0.5)])
            .collect();
        let rooms: Vec<DVec3> = (0..ROOMS_ACROSS * ROOMS_DOWN)
            .map(|room| {
                let [across, down] = [room % ROOMS_ACROSS, room / ROOMS_ACROSS];

                (corner + Vec3::new(across as f32 + 0.5, 0.0, down as f32 + 0.5)).as_dvec3()
            })
            .collect();
        let lamps: Vec<Lamp> = rooms
            .iter()
            .zip(0_u32..)
            .map(|(room, number)| {
                point(
                    *room + DVec3::new(0.3, 0.8, 0.0),
                    20.0 * (1 + number % 5) as f32,
                )
            })
            .collect();
        let view = View {
            position: DVec3::new(0.0, 16.0, 0.0),
            vertical_field: 0.6,
            ..at_night()
        };

        Self {
            squares,
            rooms,
            lamps,
            view,
        }
    }
}

fn are_lit_as_traced(
    (rooms, view): (&[DVec3], &View),
    [rasterized, traced]: [&[[f32; 4]]; 2],
    most: &RoomsDiffer,
) {
    let mut together = [0.0; 2];

    for room in rooms {
        let [found, wanted] = [rasterized, traced]
            .map(|light| about_in(light, (view, PICTURE_OF_THE_ROOMS), (*room, most.pixels)));

        assert!(
            wanted > 0.0 && (found - wanted).abs() <= wanted * most.a_room,
            "{found} rasterized against {wanted} traced in the room at {room}"
        );

        together = [together[0] + found, together[1] + wanted];
    }

    assert!(
        (together[0] - together[1]).abs() <= together[1] * most.all,
        "{together:?}"
    );
}

#[test]
fn a_hundred_lamps_and_more_each_light_the_floor_of_their_own_room_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    let Rooms {
        squares,
        rooms,
        lamps,
        view,
    } = Rooms::of_their_own_lamps();

    let mut lit = Lit::of(&squares).seen_at(PICTURE_OF_THE_ROOMS);
    let mut eye = Eye::new();

    let traced = lit.filmed(
        &lamps,
        NIGHT,
        SUN_ALONE,
        repeat_n(view, FRAMES_OF_THE_ROOMS),
    );
    let rasterized = lit.filmed(&lamps, NIGHT, RASTERIZED, repeat_n(view, FRAMES));
    let placings = lit.placings.clone();
    let told = (0..FRAMES)
        .map(|_| lamps_lit(&mut lit, &mut eye, (&placings, &lamps), view))
        .collect::<Vec<_>>();

    let [first, .., last] = told[..] else {
        unreachable!("more than one frame");
    };

    assert!(lamps.len() > 100);
    assert_eq!(
        last,
        LampsLit {
            lit: lamps.len() as u32,
            with_maps: lamps.len() as u32,
            ..LampsLit::default()
        }
    );
    assert_eq!(
        (first.lit + first.waiting, first.without_room),
        (lamps.len() as u32, 0)
    );
    assert_eq!(
        told.iter().map(|told| told.maps_drawn).sum::<u32>(),
        lamps.len() as u32 * SIDES_OF_A_POINT
    );

    are_lit_as_traced((&rooms, &view), [&rasterized, &traced], &LIT_BY_THEIR_LAMPS);

    lit.heard_nothing();
}

#[test]
fn every_one_of_a_hundred_lamps_shines_through_coloured_glass_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    let Rooms {
        mut squares,
        rooms,
        lamps,
        view,
    } = Rooms::of_their_own_lamps();

    squares.extend(rooms.iter().map(|room| Square {
        centre: room.as_vec3() + Vec3::new(0.225, 0.6, 0.0),
        right: Vec3::X * 0.1,
        up: Vec3::Z * 0.1,
        material: Material {
            colour: Textured {
                factor: [0.9, 0.3, 0.2, 1.0],
                texture: None,
            },
            transmission: 1.0,
            ..matt(0.0, 0.0)
        },
    }));

    let from_afar = View {
        position: DVec3::Y * 100.0,
        vertical_field: 0.096,
        ..view
    };

    let mut lit = Lit::of(&squares).seen_at(PICTURE_OF_THE_ROOMS);

    let mut seen = |effort| {
        lit.filmed(
            &lamps,
            NIGHT,
            effort,
            repeat_n(from_afar, FRAMES_OF_THE_ROOMS),
        )
    };

    let [rasterized, traced] = [RASTERIZED, SUN_ALONE].map(&mut seen);

    are_lit_as_traced(
        (&rooms, &from_afar),
        [&rasterized, &traced],
        &LIT_THROUGH_GLASS,
    );
    lit.heard_nothing();
}

#[test]
fn the_shadow_of_what_moves_is_where_it_moved_in_that_very_frame() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5), wall()]).seen_at(PICTURE_OF_LAMPS);

    let lamps = [point(DVec3::new(3.0, 3.0, 0.0), 1000.0)];
    let view = at_night();
    let before = lit.placings.clone();
    let mut after = before.clone();

    after.change(1, moved(before.get(1).expect("the wall"), DVec3::Z * -40.0));

    let mut last_of = |placings: &[&Placings], lamps: &[Lamp]| {
        let shots = placings
            .iter()
            .map(|placings| shot(placings, lamps, view, RASTERIZED));
        let light = lit
            .studio
            .filmed(&lit.world, shots, &ImageDescription::UNDESCRIBED)
            .expect("frames that ran")
            .light;

        by_a_lamp(&light, BEHIND_THE_WALL)
    };

    let unlit = last_of(&[&before], &[]);
    let shaded = last_of(&[&before, &before], &lamps);
    let open = last_of(&[&after], &lamps);
    let gone_from = last_of(&[&before, &before, &after], &lamps);
    let come_back = last_of(&[&before, &after, &before], &lamps);

    assert!(
        shaded == unlit && open > 2.0 * unlit,
        "{unlit} {shaded} {open}"
    );
    assert!(
        (gone_from - open).abs() <= open * SHARE_THE_LIGHT_OF_A_LAMP_MAY_DIFFER_BY,
        "{gone_from} once the wall went and {open} where it never was"
    );
    assert_eq!(come_back, shaded);

    lit.heard_nothing();
}

#[test]
fn a_map_is_drawn_again_only_where_something_moved_in_the_light_of_its_lamp() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5), wall()]).seen_at(PICTURE_OF_LAMPS);
    let mut eye = Eye::new();

    let near = point(DVec3::new(3.0, 1.0, 0.0), 0.05);
    let far = point(DVec3::new(-4.5, 1.0, 0.0), 0.05);

    let lamps = [near, far];
    let turned_about = [far, near];
    let view = at_night();
    let still = lit.placings.clone();
    let mut changed = still.clone();

    changed.change(1, moved(still.get(1).expect("the wall"), DVec3::X));

    let mut drawn = |placings: &Placings, lamps: &[Lamp], view: View| {
        lamps_lit(&mut lit, &mut eye, (placings, lamps), view).maps_drawn
    };
    let aside = |metres: f64| View {
        position: view.position + DVec3::X * metres,
        ..view
    };

    let at_first = drawn(&still, &lamps, view);
    let standing = [(); 3].map(|()| drawn(&still, &lamps, view));
    let passing = [0.1, 0.2, 0.3].map(|metres| drawn(&still, &lamps, aside(metres)));
    let listed_otherwise = drawn(&still, &turned_about, view);
    let one_moved = drawn(&changed, &turned_about, view);
    let standing_again = drawn(&changed, &turned_about, view);

    assert_eq!(at_first, 2 * SIDES_OF_A_POINT);
    assert_eq!((standing, passing), ([0; 3], [0; 3]));
    assert_eq!(listed_otherwise, 0);
    assert_eq!((one_moved, standing_again), (SIDES_OF_A_POINT, 0));

    lit.heard_nothing();
}

#[test]
fn no_tile_and_no_slice_of_the_view_leaves_out_a_lamp_that_lights_what_is_in_it() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]).seen_at(PICTURE_OF_LAMPS);

    let lamps: Vec<Lamp> = (0..14)
        .map(|number| {
            let along = f64::from(number);
            let at = DVec3::new((along * 2.4).sin() * 0.3 * along, 0.6, 17.0 - along * 2.4);

            if number % 3 == 0 {
                Lamp {
                    candela: Vec3::splat(3.0),
                    ..beam(at, Vec3::new(0.4, -0.5, -0.4), 0.8)
                }
            } else {
                point(at, 1.0)
            }
        })
        .collect();
    let view = View {
        position: DVec3::new(0.0, 1.5, 19.0),
        toward: Vec3::new(0.1, -0.25, -1.0).normalize(),
        up: Vec3::Y,
        ..at_night()
    };

    let mut blocks = |lamps: &[Lamp], effort: Effort, frames: usize| -> Vec<f32> {
        let light = lit.filmed(lamps, NIGHT, effort, repeat_n(view, frames));
        let across = PICTURE_OF_LAMPS.width as usize;

        (0..across * across / (PIXELS_OF_A_BLOCK * PIXELS_OF_A_BLOCK))
            .map(|block| {
                let blocks_across = across / PIXELS_OF_A_BLOCK;
                let corner = [block % blocks_across, block / blocks_across];
                let pixels: Vec<[f32; 4]> = (0..PIXELS_OF_A_BLOCK)
                    .flat_map(|row| {
                        let first = (corner[1] * PIXELS_OF_A_BLOCK + row) * across
                            + corner[0] * PIXELS_OF_A_BLOCK;

                        light[first..first + PIXELS_OF_A_BLOCK].iter().copied()
                    })
                    .collect();

                mean_nits(&pixels).y
            })
            .collect()
    };

    let traced = blocks(&lamps, SUN_ALONE, FRAMES_OF_THE_ROOMS);
    let traced_unlit = blocks(&[], SUN_ALONE, FRAMES);
    let rasterized = blocks(&lamps, RASTERIZED, FRAMES);
    let unlit = blocks(&[], RASTERIZED, FRAMES);

    let mut lit_well = 0;

    for (block, (wanted, unlit)) in traced
        .iter()
        .zip(&traced_unlit)
        .map(|(lit, unlit)| lit - unlit)
        .zip(&unlit)
        .enumerate()
    {
        let found = rasterized[block] - unlit;

        assert!(
            (found - wanted).abs()
                <= wanted * SHARE_THE_LIGHT_OF_A_BLOCK_MAY_DIFFER_BY
                    + LIGHT_LEFT_OUT_PAST_THE_REACH_OF_LAMPS,
            "{found} rasterized against {wanted} traced in block {block}"
        );

        lit_well += usize::from(wanted > 10.0 * LIGHT_LEFT_OUT_PAST_THE_REACH_OF_LAMPS);
    }

    assert!(lit_well > 40, "{lit_well}");

    lit.heard_nothing();
}

#[test]
fn glass_that_takes_another_colour_has_the_maps_of_the_lamps_about_it_drawn_again() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]).seen_at(PICTURE_OF_LAMPS);
    let mut eye = Eye::new();
    let mut loader = lit.world.loader();

    let glass = |reflects: f32| Material {
        transmission: 1.0,
        ..matt(reflects, 0.0)
    };
    let pane = Square {
        material: glass(1.0),
        ..wall()
    };

    lit.placings.stand(Placing {
        whose: 1,
        mesh: loaded(&mut loader, &pane),
        turned: Mat3::IDENTITY,
        at: pane.centre.as_dvec3(),
        pose: None,
        stillness: Stillness::Moves,
    });

    let parcel = loader.parcel().expect("a parcel");
    let parcel = lit.world.take_in(parcel).expect("it is taken in");
    let lamps = [point(DVec3::new(3.0, 3.0, 0.0), 1000.0)];
    let placings = lit.placings.clone();

    let mut drawn =
        |lit: &mut Lit| lamps_lit(lit, &mut eye, (&placings, &lamps), at_night()).maps_drawn;

    let at_first = drawn(&mut lit);
    let standing = drawn(&mut lit);

    lit.world
        .redress(parcel, &[glass(0.2)])
        .expect("it is redressed");

    let coloured = drawn(&mut lit);
    let standing_again = drawn(&mut lit);

    assert_eq!(
        [at_first, standing, coloured, standing_again],
        [SIDES_OF_A_POINT, 0, SIDES_OF_A_POINT, 0]
    );

    lit.heard_nothing();
}

#[test]
fn glass_throws_no_shadow_of_a_lamp() {
    if gpu_is_skipped() {
        return;
    }

    let pane = Square {
        material: Material {
            transmission: 1.0,
            ..matt(1.0, 0.0)
        },
        ..wall()
    };
    let lamps = [point(DVec3::new(3.0, 3.0, 0.0), 1000.0)];

    let [bare, glazed, walled] = [
        vec![floor(0.5)],
        vec![floor(0.5), pane],
        vec![floor(0.5), wall()],
    ]
    .map(|squares| {
        let mut lit = Lit::of(&squares).seen_at(PICTURE_OF_LAMPS);

        let light = lit.filmed(&lamps, NIGHT, RASTERIZED, repeat_n(at_night(), FRAMES));

        lit.heard_nothing();

        by_a_lamp(&light, BEHIND_THE_WALL)
    });

    assert_eq!(glazed, bare);
    assert!(walled < bare * 0.1, "{walled} {bare}");
}
