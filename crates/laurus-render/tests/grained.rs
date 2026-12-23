use std::{iter::repeat_n, time::Duration};

use glam::{DVec3, Vec3};
use laurus_color::{ImageDescription, Luminances, Primaries, Transfer};
use laurus_platform::Size;
use laurus_render::{
    Effort, Exposure, Filmed, Grading, Lens, Lit as Lighting, Placings, Scene, Shot, Shutter, Sky,
    Until, View,
};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, Shaders, Square, checks_too, floor, matt},
};

const PICTURE: Size = Size {
    width: 256,
    height: 192,
};
const PIXELS_ACROSS_A_BLOCK: usize = 8;
const FRAMES_OF_THE_TRUTH: u32 = 1500;
const MOST_FRAMES: u32 = 1500;
const FINE: f32 = 4.0;
const TIMES_THE_ESTIMATE_MAY_MISS_BY: f32 = 1.3;
const LEAST_FRAMES_UNTIL_CLEAN: u32 = 73;
const SRGB: ImageDescription = ImageDescription {
    transfer: Transfer::Srgb,
    ..ImageDescription::UNDESCRIBED
};
const PQ: ImageDescription = ImageDescription {
    primaries: Primaries::BT2020,
    transfer: Transfer::Pq,
    luminances: Luminances {
        minimum: 0.005,
        maximum: 1000.0,
        reference: 203.0,
    },
    target: None,
};
const UNTIL_CLEAN: Until = Until {
    frames: MOST_FRAMES,
    grain: Some(FINE),
};

struct Place {
    lit: Lit,
    sky: Sky,
}

fn aslant() -> View {
    View {
        position: DVec3::new(0.0, 2.0, 5.0),
        toward: Vec3::new(0.0, -0.3, -1.0).normalize(),
        up: Vec3::Y,
        vertical_field: 0.8,
        exposure: Exposure::Metered { brighter: 1.0 },
        white: None,
        flat: None,
        grade: Grading::NONE,
        lens: Lens::NONE,
        shutter: Shutter::NONE,
    }
}

fn still(placings: &Placings, sky: Sky, effort: Effort) -> Shot<'_> {
    Shot {
        scene: Scene {
            placings,
            sky,
            ..Scene::default()
        },
        view: aslant(),
        effort,
        size: PICTURE,
        since_the_last: Duration::MAX,
        reveals: None,
    }
}

fn wall() -> Square {
    Square {
        centre: Vec3::new(0.0, 1.0, -3.0),
        right: Vec3::X * 2.0,
        up: Vec3::Y,
        material: matt(0.6, 0.0),
    }
}

impl Place {
    fn by_day() -> Self {
        Self {
            lit: Lit::of(&[floor(0.5), wall()]).seen_at(PICTURE),
            sky: Sky {
                toward_the_sun: Vec3::new(1.0, 1.0, 1.0).normalize(),
                ..Sky::default()
            },
        }
    }

    fn by_a_small_ember_at_night() -> Self {
        let ember = Square {
            centre: Vec3::new(-0.5, 0.6, -1.0),
            right: Vec3::X * 0.03,
            up: Vec3::Y * 0.03,
            material: matt(0.0, 50_000.0),
        };

        Self {
            lit: Lit::of(&[floor(0.5), wall(), ember]).seen_at(PICTURE),
            sky: NIGHT,
        }
    }

    fn settled(&mut self, until: Until, (effort, pixels): (Effort, &ImageDescription)) -> Filmed {
        let shot = still(&self.lit.placings, self.sky, effort);

        self.lit
            .studio
            .settled_under(&self.lit.world, &shot, until, pixels, None)
            .expect("frames that ran")
    }

    fn traced(&mut self, until: Until) -> Filmed {
        self.settled(until, (Effort::REFERENCE, &SRGB))
    }
}

fn apart_in_steps(found: &Filmed, truth: &Filmed) -> f32 {
    let squares: Vec<f32> = found
        .developed
        .iter()
        .zip(&truth.developed)
        .map(|(found, truth)| {
            (0..3)
                .map(|part| ((found[part] - truth[part]) * 255.0).powi(2))
                .sum::<f32>()
                / 3.0
        })
        .collect();
    let across = PICTURE.width as usize;
    let blocks_across = across / PIXELS_ACROSS_A_BLOCK;

    let mut blocks = vec![0.0; blocks_across * PICTURE.height as usize / PIXELS_ACROSS_A_BLOCK];

    for (pixel, square) in squares.iter().enumerate() {
        let [x, y] = [pixel % across, pixel / across].map(|at| at / PIXELS_ACROSS_A_BLOCK);

        blocks[y * blocks_across + x] += square / PIXELS_ACROSS_A_BLOCK.pow(2) as f32;
    }

    blocks.sort_by(f32::total_cmp);
    blocks[blocks.len() * 99 / 100].sqrt()
}

fn hidden_by_being_part_of_the_truth(frames: u32) -> f32 {
    (1.0 - frames as f32 / FRAMES_OF_THE_TRUTH as f32)
        .sqrt()
        .recip()
}

#[test]
fn the_grain_told_is_how_far_the_picture_is_from_one_of_many_more_frames() {
    if gpu_is_skipped() {
        return;
    }

    for (mut place, name) in [
        (Place::by_day(), "by day"),
        (Place::by_a_small_ember_at_night(), "by an ember"),
    ] {
        let truth = place.traced(Until::after(FRAMES_OF_THE_TRUTH));

        for frames in [73, 250] {
            let found = place.traced(Until::after(frames));

            let told = found.spent.grain.expect("grain told");
            let apart = apart_in_steps(&found, &truth) * hidden_by_being_part_of_the_truth(frames);

            assert_eq!(found.spent.frames, frames);
            assert!(
                told <= apart * TIMES_THE_ESTIMATE_MAY_MISS_BY
                    && apart <= told * TIMES_THE_ESTIMATE_MAY_MISS_BY,
                "{told} told and {apart} apart after {frames} frames {name}"
            );
        }

        place.lit.heard_nothing();
    }
}

#[test]
fn what_is_lit_by_a_small_thing_is_filmed_for_longer_than_what_the_day_lights() {
    if gpu_is_skipped() {
        return;
    }

    checks_too(Shaders::ThoseUsed);

    let by_day = Place::by_day().traced(UNTIL_CLEAN).spent;
    let by_an_ember = Place::by_a_small_ember_at_night().traced(UNTIL_CLEAN).spent;

    assert_eq!(by_day.frames, LEAST_FRAMES_UNTIL_CLEAN);
    assert!(by_an_ember.frames > 2 * by_day.frames);
    assert!(by_an_ember.frames < MOST_FRAMES);
    assert!(by_day.grain.is_some_and(|grain| grain <= FINE));
    assert!(by_an_ember.grain.is_some_and(|grain| grain <= FINE));
}

#[test]
fn what_does_not_come_clean_ends_at_the_most_frames_and_tells_the_grain_it_has() {
    if gpu_is_skipped() {
        return;
    }

    let until = Until {
        frames: 150,
        grain: Some(0.01),
    };

    let spent = Place::by_a_small_ember_at_night().traced(until).spent;

    assert_eq!(spent.frames, 150);
    assert!(spent.grain.is_some_and(|grain| grain > 0.01));
}

#[test]
fn a_count_asked_for_is_the_picture_it_was_before_grain_was_told() {
    if gpu_is_skipped() {
        return;
    }

    let mut place = Place::by_a_small_ember_at_night();

    for frames in [1, 2, 3, 80] {
        let shot = still(&place.lit.placings, place.sky, Effort::REFERENCE);
        let shots = repeat_n(shot, frames as usize);

        let plain = place
            .lit
            .studio
            .filmed(&place.lit.world, shots, &SRGB)
            .expect("frames that ran");
        let told = place.traced(Until::after(frames));

        assert_eq!(told.spent.frames, frames);
        assert_eq!(plain.spent.frames, frames);
        assert_eq!(told.spent.grain.is_some(), frames > 2);
        assert!(told.developed == plain.developed, "{frames} frames");
    }
}

#[test]
fn a_still_picture_comes_clean_as_soon_with_grain_laid_over_it() {
    if gpu_is_skipped() {
        return;
    }

    let mut place = Place::by_day();

    let mut still_of = |grain| {
        let shot = still(&place.lit.placings, place.sky, Effort::REFERENCE);
        let shot = Shot {
            scene: Scene {
                grain,
                ..shot.scene
            },
            ..shot
        };

        place
            .lit
            .studio
            .settled_under(&place.lit.world, &shot, UNTIL_CLEAN, &SRGB, None)
            .expect("frames that ran")
    };

    let plain = still_of(0.0);
    let grained = still_of(4.0);

    assert_eq!(grained.spent.frames, plain.spent.frames);
    assert_eq!(grained.spent.grain, plain.spent.grain);
    assert!(grained.developed != plain.developed);
}

#[test]
fn what_is_lit_by_raster_is_clean_as_soon_as_its_edges_are_covered() {
    if gpu_is_skipped() {
        return;
    }

    let rasterized = Effort {
        lit: Lighting::Rasterized,
        ..Effort::REFERENCE
    };

    let spent = Place::by_day()
        .settled(UNTIL_CLEAN, (rasterized, &SRGB))
        .spent;

    assert!(spent.frames <= 2 * LEAST_FRAMES_UNTIL_CLEAN);
    assert!(spent.grain.is_some_and(|grain| grain <= FINE));
}

#[test]
fn grain_is_told_in_the_same_steps_on_a_brighter_display() {
    if gpu_is_skipped() {
        return;
    }

    let mut place = Place::by_a_small_ember_at_night();

    let [plain, brighter] = [&SRGB, &PQ].map(|pixels| {
        place
            .settled(Until::after(100), (Effort::REFERENCE, pixels))
            .spent
            .grain
            .expect("grain told")
    });

    assert!(
        (0.8..1.25).contains(&(brighter / plain)),
        "{brighter} against {plain}"
    );
}
