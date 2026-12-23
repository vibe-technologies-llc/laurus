use std::fs;

use laurus_runtime::{Game, Lighting, Stage, captured};

use crate::{
    gpu_is_skipped,
    sprites::{brightness_over, capture_of, sized_picture_into},
    staging::{Scratch, gpu, shown},
};

const FOUR_METRES_ON: &str = r#"
laurus = "scene"
version = 1

[flat]
high = 4.0

[sky]
sun_height = 45.0
sun_bearing = 180.0

[entities.wall]
place.at = [0.0, 0.0, -1.0]
shape = { wide = 40.0, high = 20.0, colour = [0.0, 0.0, 0.0] }

[entities.fence]
parallax = { across = 0.25, up = 1.0, again_across = 2.0 }

[entities.post]
parent = "fence"
place.at = [0.0, 1.2, 0.0]
shape = { wide = 0.4, high = 0.4 }

[entities.cloud]
place.at = [0.5, 0.0, 0.0]
sprite = { picture = "white.png", wide = 0.4, high = 0.4 }
parallax = { across = 0.5, up = 1.0 }

[entities.stars]
place.at = [-1.0, -1.0, 0.0]
tilemap = { tileset = "white.png", metres = 0.5, tiles = "0" }
parallax = { across = 0.0, up = 0.0, again_across = 1.5, again_up = 9.0 }

[entities.looking]
name = "looking"
place.at = [4.0, 0.0, 0.0]
view = {}
"#;

const BRIGHT: f64 = 600.0;
const DARK: f64 = 420.0;

#[test]
fn layers_are_drawn_where_they_have_gone_by_to_and_again_from_edge_to_edge_under_either_lighting() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");

    sized_picture_into(&scratch.path("white.png"), [16, 16], |_, _| {
        [230, 230, 230, 255]
    });
    fs::write(scratch.path("scene.toml"), FOUR_METRES_ON).expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    for lighting in [Lighting::Traced, Lighting::Rasterized] {
        stage.lit_by(Some(lighting));

        captured(&gpu, &mut stage, &capture_of(&into)).expect("a picture");

        let (_, pixels) = shown(&into);
        let around =
            |x: f64, y: f64| brightness_over(&pixels, [x - 0.1, x + 0.1], [y - 0.1, y + 0.1]);

        for (what, bright, dark, up) in [
            ("post", &[-1.0, 1.0][..], &[-2.0, 0.0, 2.0][..], 1.2),
            ("cloud", &[-1.5], &[-2.2, 0.5, 1.5], 0.0),
            (
                "stars",
                &[-2.25, -0.75, 0.75, 2.25],
                &[-1.5, 0.0, 1.5],
                -1.25,
            ),
        ] {
            for x in bright {
                assert!(
                    around(*x, up) > BRIGHT,
                    "{lighting:?} {what} {x} {}",
                    around(*x, up)
                );
            }

            for x in dark {
                assert!(
                    around(*x, up) < DARK,
                    "{lighting:?} {what} {x} {}",
                    around(*x, up)
                );
            }
        }
    }

    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}
