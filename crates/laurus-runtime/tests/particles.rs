use std::{fs, time::Duration};

use laurus_asset::Plain;
use laurus_runtime::{Capture, Filming, Game, Size, Stage, captured};
use laurus_scene::{Effect, EffectFile, Part, Particles};
use toml::{Table, Value};

use crate::{
    gpu_is_skipped,
    sprites::sized_picture_into,
    staging::{Scratch, gpu, shown},
};

const ACROSS: usize = 64;
const TWO_FRAMES: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = -40.0

[entities.eyes]
view = { field = 30.0 }

[entities.one]
place.at = [0.0, 0.0, -10.0]

[entities.one.particles]
a_second = 0.0
burst = 1
already_going = false
life = 2.0
varies = 0.0
from = "point"
speed = 0.0
drag = 0.0
young_size = 3.0
ripe_size = 3.0
old_size = 3.0
young_colour = [1.0, 1.0, 1.0]
ripe_colour = [1.0, 1.0, 1.0]
old_colour = [1.0, 1.0, 1.0]
young_opacity = 1.0
ripe_opacity = 1.0
old_opacity = 1.0
young_nits = 1000.0
ripe_nits = 1000.0
old_nits = 1000.0
picture = "sheet.png"
columns = 2
"#;

#[test]
fn a_sheet_of_frames_is_played_once_over_a_life_and_nothing_is_left_after_it() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();
    let scratch = Scratch::with_a_scene();
    let into = scratch.path("shown.png");

    fs::write(scratch.path("scene.toml"), TWO_FRAMES).expect("a scene");
    sized_picture_into(&scratch.path("sheet.png"), [128, 64], |across, down| {
        let solid = if (8..56).contains(&(across % 64)) && (8..56).contains(&down) {
            255
        } else {
            0
        };

        if across < 64 {
            [255, 0, 0, solid]
        } else {
            [0, 0, 255, solid]
        }
    });

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    stage.wait_for_what_is_coming();

    assert!(stage.missing().is_empty(), "{:?}", stage.missing());

    let mut seen_after = |passed: Duration| {
        let mut left = passed;

        while !left.is_zero() {
            let each = left.min(Duration::from_millis(50));

            stage.advance(each);
            left -= each;
        }

        let capture = Capture {
            view: Some("eyes"),
            size: Size {
                width: ACROSS as u32,
                height: ACROSS as u32,
            },
            frames: 2,
            filming: Filming::Settled,
            hdr: false,
            upscalers: None,
            accounts: false,
            counts_rays: false,
            peeks_at: None,
            into: &into,
        };

        captured(&gpu, &mut stage, &capture).expect("a capture");

        let pixels = shown(&into).1;
        let at = |column: usize, row: usize| {
            let first = (row * ACROSS + column) * 3;

            [pixels[first], pixels[first + 1], pixels[first + 2]]
        };

        (at(ACROSS / 2, ACROSS / 2), at(3, 3))
    };

    let (first, aside) = seen_after(Duration::from_millis(500));
    let (second, _) = seen_after(Duration::from_secs(1));
    let (gone, _) = seen_after(Duration::from_secs(1));

    assert!(first[0] > 150 && first[2] < first[0], "{first:?}");
    assert!(second[2] > 150 && second[0] < second[2], "{second:?}");
    assert!(aside[0] < 60, "{aside:?}");
    assert!(gone[0] < 60 && gone[2] < 60, "{gone:?}");
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

const SEES_WHAT_GOES: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = -40.0

[wind]
speed = 2.0

[entities.eyes]
place.at = [0.0, 1.0, 5.0]
view = { field = 50.0 }

[entities.ground]
model.file = "models/ground.glb"

"#;

fn smoke() -> Particles {
    Particles {
        a_second: 60.0,
        young_nits: 40.0,
        ripe_nits: 40.0,
        old_nits: 40.0,
        old_colour: [0.2, 0.3, 0.8],
        swirls: 0.6,
        spin: 60.0,
        number: 3,
        ..Particles::default()
    }
}

fn sparks() -> Particles {
    Particles {
        a_second: 5.0,
        burst: 80,
        already_going: false,
        from: "box".to_owned(),
        size: [1.0, 0.2, 1.0],
        speed: 4.0,
        spread: 40.0,
        weight: 1.0,
        drag: 0.2,
        streaks: 0.04,
        strikes: "bounces".to_owned(),
        ripe: 0.6,
        young_size: 0.12,
        ripe_size: 0.1,
        old_size: 0.02,
        young_opacity: 1.0,
        ripe_opacity: 1.0,
        old_opacity: 1.0,
        young_nits: 3000.0,
        ripe_nits: 2000.0,
        ragged: 0.0,
        ..Particles::default()
    }
}

#[test]
fn an_effect_made_of_particles_draws_the_picture_the_particles_drew() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();
    let scratch = Scratch::with_a_scene();
    let into = scratch.path("shown.png");
    let scene = scratch.path("scene.toml");

    let ground = scratch.path("models/ground.glb");

    fs::write(ground, Plain::Ground.as_glb()).expect("a model");

    let drawn = |part: &str, says: Table| {
        let parts = Table::from_iter([(part.to_owned(), Value::Table(says))]);
        let one = Table::from_iter([("one".to_owned(), Value::Table(parts))]);
        let plays = Table::from_iter([("entities".to_owned(), Value::Table(one))]);

        fs::write(&scene, format!("{SEES_WHAT_GOES}{plays}")).expect("a scene");

        let mut stage =
            Stage::open(&gpu, &scene, &scratch.folders(), Game::default()).expect("a scene");

        stage.wait_for_what_is_coming();

        assert!(stage.missing().is_empty(), "{:?}", stage.missing());

        for _ in 0..72 {
            stage.advance(Duration::from_secs(1) / 60);
        }

        let capture = Capture {
            view: Some("eyes"),
            size: Size {
                width: ACROSS as u32,
                height: ACROSS as u32,
            },
            frames: 2,
            filming: Filming::Settled,
            hdr: false,
            upscalers: None,
            accounts: false,
            counts_rays: false,
            peeks_at: None,
            into: &into,
        };

        captured(&gpu, &mut stage, &capture).expect("a capture");

        shown(&into).1
    };

    let passes_through = Particles {
        strikes: "passes".to_owned(),
        ..sparks()
    };

    for (particles, at_most) in [(smoke(), 1), (passes_through, 1), (sparks(), 6)] {
        let effect = EffectFile::of_particles(&particles);

        fs::write(scratch.path("made.toml"), effect.written()).expect("an effect");

        let nothing = drawn(
            "lamp",
            Table::from_iter([("lumens".to_owned(), 0.0.into())]),
        );
        let as_a_part = drawn(Particles::NAME, particles.written());
        let as_an_effect = drawn(
            Effect::NAME,
            Effect {
                file: "made.toml".to_owned(),
                number: particles.number,
                ..Effect::default()
            }
            .written(),
        );
        let apart = |one: &[u8], other: &[u8]| {
            one.iter()
                .zip(other)
                .map(|(one, other)| one.abs_diff(*other))
                .max()
                .expect("pixels")
        };

        assert!(apart(&nothing, &as_a_part) > 60);
        assert!(
            apart(&as_a_part, &as_an_effect) <= at_most,
            "{}",
            apart(&as_a_part, &as_an_effect)
        );
    }

    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}
