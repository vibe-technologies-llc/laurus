use std::{iter::repeat_n, time::Duration};

use glam::{DVec3, Vec3};
use laurus_color::{ImageDescription, Transfer};
use laurus_platform::Size;
use laurus_render::{
    Area, Corner, Cover, Effort, Exposure, EyeId, Eyes, Filmed, Glance, Lit as Lighting, Outlines,
    Overlay, Piece, Placings, Scene, SheetId, Sheets, Shot, Shows, View,
};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, NO_STOPS, Square, held, matt},
};

const PICTURE: Size = Size {
    width: 128,
    height: 96,
};
const SRGB: ImageDescription = ImageDescription {
    transfer: Transfer::Srgb,
    ..ImageDescription::UNDESCRIBED
};
const DARK_NITS: f32 = 0.06;
const BRIGHT_NITS: f32 = 0.5;
const STEPS_OF_A_BYTE: f32 = 255.0;
const PLAIN: SheetId = SheetId(1);
const OTHER: EyeId = EyeId(1);

fn ahead() -> View {
    held(DVec3::new(0.0, 0.0, 2.0), Vec3::NEG_Z, Vec3::Y, NO_STOPS)
}

fn grey(nits: f32) -> Lit {
    Lit::of(&[Square {
        centre: Vec3::ZERO,
        right: Vec3::X * 3.0,
        up: Vec3::Y * 3.0,
        material: matt(0.0, nits),
    }])
}

fn shot(placings: &Placings, view: View, grain: f32) -> Shot<'_> {
    Shot {
        scene: Scene {
            placings,
            sky: NIGHT,
            grain,
            ..Scene::default()
        },
        view,
        effort: Effort::REFERENCE,
        size: PICTURE,
        since_the_last: Duration::MAX,
        reveals: None,
    }
}

fn filmed(lit: &mut Lit, shot: Shot<'_>, frames: usize) -> Filmed {
    lit.studio
        .filmed(&lit.world, repeat_n(shot, frames), &SRGB)
        .expect("frames that ran")
}

fn pictured(lit: &mut Lit, grain: f32, frames: usize) -> Vec<[f32; 4]> {
    let placings = lit.placings.clone();

    filmed(lit, shot(&placings, ahead(), grain), frames).developed
}

fn mean(of: &[[f32; 4]]) -> f32 {
    of.iter()
        .map(|[red, green, blue, _]| (red + green + blue) / 3.0)
        .sum::<f32>()
        / of.len() as f32
}

fn spread(of: &[[f32; 4]]) -> f32 {
    let mean = mean(of);
    let squares = of
        .iter()
        .map(|[red, green, blue, _]| ((red + green + blue) / 3.0 - mean).powi(2))
        .sum::<f32>();

    (squares / of.len() as f32).sqrt()
}

#[test]
fn with_no_strength_the_picture_is_the_same_to_the_bit_in_every_frame() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = grey(BRIGHT_NITS).seen_at(PICTURE);

    let first = pictured(&mut lit, 0.0, 1);
    let later = pictured(&mut lit, 0.0, 5);

    assert!(spread(&first) * STEPS_OF_A_BYTE < 0.5);
    assert_eq!(first, later);

    lit.heard_nothing();
}

#[test]
fn grain_keeps_the_mean_of_a_grey_within_a_step_dark_or_bright() {
    if gpu_is_skipped() {
        return;
    }

    for nits in [DARK_NITS, BRIGHT_NITS] {
        let mut lit = grey(nits).seen_at(PICTURE);

        let plain = pictured(&mut lit, 0.0, 1);
        let grained = pictured(&mut lit, 1.0, 1);

        let moved = (mean(&grained) - mean(&plain)) * STEPS_OF_A_BYTE;

        assert!(
            mean(&plain) > 0.02 && mean(&plain) < 0.9,
            "{}",
            mean(&plain)
        );
        assert!(spread(&grained) * STEPS_OF_A_BYTE > 2.0);
        assert!(moved.abs() < 1.0, "{moved} steps at {nits} nits");

        lit.heard_nothing();
    }
}

#[test]
fn grain_is_new_every_frame_and_the_same_for_the_same_frame() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = grey(BRIGHT_NITS).seen_at(PICTURE);

    let first = pictured(&mut lit, 1.0, 1);
    let again = pictured(&mut lit, 1.0, 1);
    let next = pictured(&mut lit, 1.0, 2);

    assert_eq!(first, again);
    assert_ne!(first, next);

    lit.heard_nothing();
}

#[test]
fn what_is_black_stays_black_under_any_grain() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[]).seen_at(PICTURE);

    let found = pictured(&mut lit, 4.0, 1);

    assert!(found.iter().all(|pixel| pixel[..3] == [0.0; 3]));

    lit.heard_nothing();
}

#[test]
fn the_light_the_meter_reads_has_no_grain() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = grey(BRIGHT_NITS).seen_at(PICTURE);

    let placings = lit.placings.clone();
    let metered = View {
        exposure: Exposure::Metered { brighter: 1.0 },
        ..ahead()
    };

    let plain = filmed(&mut lit, shot(&placings, metered, 0.0), 3);
    let grained = filmed(&mut lit, shot(&placings, metered, 1.0), 3);

    assert_eq!(plain.light, grained.light);
    assert_ne!(plain.developed, grained.developed);

    lit.heard_nothing();
}

#[test]
fn what_is_lit_by_raster_has_the_grain_too() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = grey(BRIGHT_NITS).seen_at(PICTURE);

    let placings = lit.placings.clone();
    let rasterized = |grain| Shot {
        effort: Effort {
            lit: Lighting::Rasterized,
            ..Effort::REFERENCE
        },
        ..shot(&placings, ahead(), grain)
    };

    let plain = filmed(&mut lit, rasterized(0.0), 1).developed;
    let grained = filmed(&mut lit, rasterized(1.0), 1).developed;

    assert!(spread(&grained) > spread(&plain) + 2.0 / STEPS_OF_A_BYTE);

    lit.heard_nothing();
}

#[test]
fn what_is_laid_over_the_world_has_no_grain() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = grey(BRIGHT_NITS).seen_at(PICTURE);

    let placings = lit.placings.clone();
    let mut sheets = Sheets::new(&lit.gpu);

    sheets
        .put(
            PLAIN,
            Size {
                width: 1,
                height: 1,
            },
            &[[255; 4]],
        )
        .expect("a sheet");

    let half = PICTURE.width as f32 / 2.0;
    let foot = PICTURE.height as f32;

    let corners = [[0.0, 0.0], [half, 0.0], [half, foot], [0.0, foot]].map(|at| Corner {
        at,
        within: [0.5, 0.5],
        colour: [0.4, 0.4, 0.4, 1.0],
    });
    let pieces = [Piece {
        first_index: 0,
        indices: 6,
        shows: Shows::Sheet(PLAIN),
        within: Area::whole(PICTURE),
        stands: None,
    }];

    let cover = Cover {
        world_in: Area::whole(PICTURE),
        overlays: &[Overlay {
            corners: &corners,
            indices: &[0, 1, 2, 0, 2, 3],
            pieces: &pieces,
            sheets: &sheets,
        }],
        outlines: Outlines::default(),
        helped: None,
        glances: &[],
    };

    let mut covered = |grain| {
        lit.studio
            .filmed_under(
                &lit.world,
                [shot(&placings, ahead(), grain)],
                &SRGB,
                Some((&cover, PICTURE)),
            )
            .expect("a picture")
            .developed
    };

    let plain = covered(0.0);
    let grained = covered(1.0);

    let halves = |found: &[[f32; 4]]| -> [Vec<[f32; 4]>; 2] {
        let across = PICTURE.width as usize;

        [0, across / 2].map(|from| {
            found
                .chunks(across)
                .flat_map(|line| &line[from..from + across / 2])
                .copied()
                .collect()
        })
    };
    let [under_it, beside_it] = halves(&plain);
    let [grained_under_it, grained_beside_it] = halves(&grained);

    assert_eq!(under_it, grained_under_it);
    assert_ne!(beside_it, grained_beside_it);

    lit.heard_nothing();
}

#[test]
fn what_another_eye_sees_has_no_grain() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = grey(BRIGHT_NITS).seen_at(PICTURE);

    let placings = lit.placings.clone();

    let mut seen = |grain| {
        let mut others = Eyes::new();
        let glances = [Glance {
            eye: OTHER,
            world: None,
            shot: shot(&placings, ahead(), grain),
            one_frame_in: 1,
            rests_after: None,
        }];

        lit.studio
            .sees_beside(&lit.world, &mut others, &glances, &SRGB)
            .expect("what another sees");

        lit.studio
            .seen_in_halves_by(&others, OTHER)
            .expect("a graph that ran")
            .expect("a picture")
    };

    let plain = seen(0.0);
    let grained = seen(4.0);

    assert_eq!(plain, grained);

    lit.heard_nothing();
}
