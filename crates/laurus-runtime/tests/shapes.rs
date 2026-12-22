use std::fs;

use laurus_runtime::{Game, Lighting, Stage, captured};

use crate::{
    gpu_is_skipped,
    sprites::{capture_of, channels_over},
    staging::{Scratch, gpu, shown},
};

const SHAPES: &str = r#"
laurus = "scene"
version = 1

[flat]
high = 4.0

[sky]
sun_height = 60.0
sun_bearing = 180.0

[entities.wall]
place.at = [0.0, 0.0, -0.5]
shape = { wide = 6.0, high = 5.0, colour = [0.02, 0.02, 0.02] }

[entities.disc]
place.at = [-1.5, 1.0, 0.0]
shape = { form = "disc", wide = 1.6, high = 1.6, colour = [0.9, 0.05, 0.05] }

[entities.triangle]
place.at = [0.5, 0.2, 0.0]
shape = { form = "polygon", points = "0 0, 1.6 0, 0 1.6", colour = [0.05, 0.9, 0.05] }

[entities.line]
place.at = [-2.2, -1.0, 0.0]
shape = { form = "line", points = "0 0, 1.6 0, 1.6 -0.6", width = 0.3, round = 0.2, colour = [0.05, 0.05, 0.9] }

[entities.beneath]
place.at = [1.3, -1.0, 0.0]
shape = { wide = 1.2, high = 1.2, colour = [0.9, 0.05, 0.05] }

[entities.atop]
place.at = [1.3, -1.0, 0.0]
shape = { wide = 0.6, high = 0.6, colour = [0.05, 0.9, 0.05], layer = 1 }

[entities.looking]
name = "looking"
place = {}
view = {}
"#;

const RED: usize = 0;
const GREEN: usize = 1;
const BLUE: usize = 2;

#[test]
fn a_flat_shape_shows_its_form_and_its_colour_and_nothing_beside_it_under_either_lighting() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");

    fs::write(scratch.path("scene.toml"), SHAPES).expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    let filled = [
        ("disc", RED, [-1.7, -1.3], [0.8, 1.2]),
        ("the top of the disc", RED, [-1.55, -1.45], [1.6, 1.75]),
        ("triangle", GREEN, [0.55, 0.9], [0.3, 0.8]),
        ("line", BLUE, [-2.1, -1.0], [-1.1, -0.9]),
        ("the end of the line", BLUE, [-0.7, -0.5], [-1.55, -1.3]),
        ("what lies beneath", RED, [0.75, 0.95], [-1.2, -0.8]),
        ("what lies atop", GREEN, [1.1, 1.5], [-1.2, -0.8]),
    ];
    let empty = [
        ("a corner of the disc", [-0.85, -0.72], [1.68, 1.8]),
        ("past the slope of the triangle", [1.7, 2.1], [1.2, 1.8]),
        ("below the line", [-2.1, -1.0], [-1.6, -1.3]),
    ];

    for lighting in [Lighting::Traced, Lighting::Rasterized] {
        stage.lit_by(Some(lighting));

        captured(&gpu, &mut stage, &capture_of(&into)).expect("a capture");

        let (_, pixels) = shown(&into);

        for (which, colour, across, up) in filled {
            let seen = channels_over(&pixels, across, up);
            let others: f64 = (0..3).filter(|at| *at != colour).map(|at| seen[at]).sum();

            assert!(
                seen[colour] > 80.0 && seen[colour] > others,
                "{lighting:?}: {which} shows {seen:?}"
            );
        }

        for (which, across, up) in empty {
            let seen = channels_over(&pixels, across, up);

            let most = seen.into_iter().fold(0.0, f64::max);
            let least = seen.into_iter().fold(f64::INFINITY, f64::min);

            assert!(
                least > most * 0.7,
                "{lighting:?}: {which} is not the grey of the wall but {seen:?}"
            );
        }
    }

    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}
