use std::{fs, time::Duration};

use laurus_runtime::{Capture, Filming, Game, Size, Stage, captured};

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
