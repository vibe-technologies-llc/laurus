use std::{
    fmt::Write as _,
    fs::{self, File},
    time::{Duration, Instant},
};

use laurus_runtime::{Game, Stage, Validation, without_a_window};

use crate::staging::Scratch;

const A_FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);

const COUNTS: [usize; 2] = [1_000, 30_000];
const FRAMES: u32 = 30;
const SPRITES: usize = 10_000;
const SIDE_OF_A_PICTURE: u32 = 16;

#[test]
#[ignore = "it measures and proves nothing"]
fn what_it_costs_to_stage_thousands_that_stand_still() {
    let gpu = without_a_window(Validation::Off).expect("a device that can trace rays");

    for count in COUNTS {
        let scratch = Scratch::with_a_scene();
        let mut scene = String::from("laurus = \"scene\"\nversion = 1\n");

        for number in 0..count {
            writeln!(
                scene,
                "[entities.thing-{number}]\nplace.at = [{}, 0.0, {}]\nmodel.file = \"models/square.gltf\"",
                number % 200,
                number / 200
            )
            .expect("a line");
        }

        fs::write(scratch.path("many.toml"), scene).expect("a scene");

        let mut stage = Stage::open(
            &gpu,
            &scratch.path("many.toml"),
            &scratch.folders(),
            Game::default(),
        )
        .expect("a stage");

        stage.wait_for_what_is_coming();

        let begun = Instant::now();

        for _ in 0..FRAMES {
            stage.advance(A_FRAME);
        }

        println!("{count}: {:?} a frame", begun.elapsed() / FRAMES);
    }
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_it_costs_to_stage_ten_thousand_sprites_that_stand_still() {
    let gpu = without_a_window(Validation::Off).expect("a device that can trace rays");
    let scratch = Scratch::with_a_scene();
    let mut scene = String::from("laurus = \"scene\"\nversion = 1\n\n[flat]\nhigh = 200.0\n");

    for number in 0..SPRITES {
        writeln!(
            scene,
            "[entities.sprite-{number}]\nplace.at = [{}, {}, 0.0]\nsprite = {{ picture = \"white.png\" }}",
            number % 100,
            number / 100
        )
        .expect("a line");
    }

    let picture = File::create(scratch.path("white.png")).expect("a file");
    let mut encoder = png::Encoder::new(picture, SIDE_OF_A_PICTURE, SIDE_OF_A_PICTURE);

    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| {
            writer.write_image_data(&vec![
                230;
                (SIDE_OF_A_PICTURE * SIDE_OF_A_PICTURE * 4) as usize
            ])
        })
        .expect("a picture");
    fs::write(scratch.path("sprites.toml"), scene).expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("sprites.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a stage");

    stage.wait_for_what_is_coming();

    let begun = Instant::now();

    for _ in 0..FRAMES {
        stage.advance(A_FRAME);
    }

    println!("{SPRITES} sprites: {:?} a frame", begun.elapsed() / FRAMES);
}
