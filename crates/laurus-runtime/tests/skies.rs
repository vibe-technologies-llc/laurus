use std::{collections::BTreeMap, fs, path::PathBuf, time::SystemTime};

use laurus_asset::{
    COOKED, Library, Made, Pack, Packing, Plain, Since,
    files::{self, Laying},
};
use laurus_runtime::{Game, Lighting, Stage, cooked_ahead, exported, pack_made};

use crate::{
    cooking::on_the_shelves,
    decals::{is_red_at, opened, pixel_at, seen, until, with_models},
    gpu_is_skipped,
    staging::{Scratch, gpu},
};

const HIGH: usize = 128;
const WIDE: usize = 2 * HIGH;
const EVEN: [f32; 3] = [1.0; 3];
const RED: [f32; 3] = [1.0, 0.01, 0.01];
const ROW_OF_THE_SUN: usize = HIGH / 4;
const COLUMN_OF_THE_EAST: usize = WIDE * 3 / 4;
const TIMES_AS_BRIGHT_AS_THE_SKY: f32 = 8000.0;
const EAST: [f64; 2] = [1.2, 0.0];
const WEST: [f64; 2] = [-1.2, 0.0];
const NORTH: [f64; 2] = [0.0, -1.2];
const SOUTH: [f64; 2] = [0.0, 1.2];

const PROJECT: &str = r#"
laurus = "project"
version = 1
name = "Dusk"
opens = "dusk.toml"
"#;

const YARD: &str = r#"
laurus = "scene"
version = 1

[entities.ground]
place.at = [0.0, -0.25, 0.0]
model.file = "models/ground.glb"
"#;

const CRATE: &str = r#"
[entities.crate]
place.at = [0.0, 0.5, 0.0]
model.file = "models/crate.glb"
"#;

const FROM_ABOVE: &str = r#"
[entities.looking]
name = "looking"
place = { at = [0.0, 40.0, 0.0], pitch = -90.0 }
view.field = 11.42
"#;

fn coded([red, green, blue]: [f32; 3]) -> [u8; 4] {
    let exponent = red.max(green).max(blue).log2().floor() as i32 + 1;
    let part = |light: f32| (light * 2.0_f32.powi(8 - exponent)) as u8;

    [part(red), part(green), part(blue), (exponent + 128) as u8]
}

fn radiance_of(light: impl Fn(usize, usize) -> [f32; 3]) -> Vec<u8> {
    let light = &light;
    let texels = (0..HIGH)
        .flat_map(|row| (0..WIDE).map(move |column| light(row, column)))
        .flat_map(coded);

    format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {HIGH} +X {WIDE}\n")
        .into_bytes()
        .into_iter()
        .chain(texels)
        .collect()
}

fn with_a_sun_in_the_east() -> Vec<u8> {
    let is_the_sun = |row, column| {
        (ROW_OF_THE_SUN..ROW_OF_THE_SUN + 2).contains(&row)
            && (COLUMN_OF_THE_EAST..COLUMN_OF_THE_EAST + 2).contains(&column)
    };

    radiance_of(|row, column| {
        if is_the_sun(row, column) {
            [TIMES_AS_BRIGHT_AS_THE_SKY; 3]
        } else {
            EVEN
        }
    })
}

fn under(sky: &str) -> String {
    format!("{YARD}{CRATE}\n[sky]\npicture = \"dusk.hdr\"\nnits = 1000.0\n{sky}\n")
}

fn brightness_about(pixels: &[u8], [east, south]: [f64; 2]) -> f64 {
    let steps = || (-3..=3).map(|step| f64::from(step) / 16.0);

    steps()
        .flat_map(|aside| steps().map(move |down| [east + aside, south + down]))
        .flat_map(|at| pixel_at(pixels, at))
        .sum()
}

#[test]
fn a_sun_in_the_picture_of_a_sky_casts_its_shadow_the_right_way_in_either_lighting() {
    const SHADOWED: f64 = 0.8;
    const EVENLY_LIT: f64 = 0.9;

    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();
    let scratch = with_models();

    fs::write(scratch.path("dusk.hdr"), with_a_sun_in_the_east()).expect("a picture");

    for (sky, lit, shaded) in [
        ("", EAST, Some(WEST)),
        ("turned = 90.0", SOUTH, Some(NORTH)),
        ("shines = \"neither\"", EAST, None),
        (
            "shines = \"scene\"\nsun_height = 45.0\nsun_bearing = 270.0",
            WEST,
            Some(EAST),
        ),
    ] {
        let mut stage = opened(&gpu, &scratch, &under(sky));

        stage.wait_for_what_is_coming();

        for lighting in [Lighting::Traced, Lighting::Rasterized] {
            stage.lit_by(Some(lighting));

            let pixels = seen(&mut stage, &gpu, &scratch);
            let lit = brightness_about(&pixels, lit);

            match shaded {
                Some(shaded) => {
                    let shaded = brightness_about(&pixels, shaded);

                    assert!(
                        shaded < SHADOWED * lit,
                        "{sky:?} {lighting:?}: {shaded} of {lit}"
                    );
                }

                None => {
                    for around in [WEST, NORTH, SOUTH] {
                        let there = brightness_about(&pixels, around);

                        assert!(
                            there > EVENLY_LIT * lit && lit > EVENLY_LIT * there,
                            "{lighting:?}: {there} and {lit}"
                        );
                    }
                }
            }
        }
    }

    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn a_sky_is_worked_out_until_its_picture_is_there_and_follows_it_as_it_is_written_again() {
    const BESIDE: [f64; 2] = [2.0, 2.0];

    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();
    let scratch = with_models();
    let picture = scratch.path("dusk.hdr");

    let mut stage = opened(&gpu, &scratch, &under(""));

    stage.wait_for_what_is_coming();

    assert!(
        stage.missing().contains("dusk.hdr"),
        "{:?}",
        stage.missing()
    );
    assert!(!is_red_at(&seen(&mut stage, &gpu, &scratch), BESIDE));

    fs::write(&picture, radiance_of(|_, _| RED)).expect("a picture");

    assert!(until(&mut stage, |stage| stage.missing().is_empty()));

    stage.wait_for_what_is_coming();

    assert!(is_red_at(&seen(&mut stage, &gpu, &scratch), BESIDE));

    fs::write(&picture, "no picture at all").expect("a file");

    assert!(until(&mut stage, |stage| !stage.missing().is_empty()));
    assert!(!is_red_at(&seen(&mut stage, &gpu, &scratch), BESIDE));
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn the_picture_of_a_sky_is_cooked_ahead_and_carried_in_an_export() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();
    let scratch = with_models();
    let project = scratch.path("project");
    let program = scratch.path("program");
    let into = scratch.path("export");
    let folders = scratch.folders();

    fs::create_dir_all(project.join("models")).expect("a folder");
    fs::write(&program, "a program").expect("a program");
    fs::write(project.join("project.toml"), PROJECT).expect("a project");
    fs::write(
        project.join("dusk.toml"),
        format!("{YARD}{FROM_ABOVE}\n[sky]\npicture = \"dusk.hdr\"\n"),
    )
    .expect("a scene");
    fs::write(project.join("dusk.hdr"), radiance_of(|_, _| RED)).expect("a picture");
    fs::write(project.join("models/ground.glb"), Plain::Ground.as_glb()).expect("a model");

    let ahead = cooked_ahead(&project, &folders, |_| {}).expect("a project to cook");
    let shelves: BTreeMap<PathBuf, Option<SystemTime>> = on_the_shelves(&folders.library);

    assert_eq!([ahead.made, ahead.failed], [2, 0]);
    assert!(ahead.missing.is_empty(), "{:?}", ahead.missing);
    assert!(
        shelves
            .keys()
            .any(|path| path.starts_with(folders.library.join("panoramas")))
    );

    exported(&project, &into, &folders, &program).expect("an export");

    let elsewhere = with_models();
    let carried = elsewhere.path("game.laurus");

    fs::copy(into.join("game.laurus"), &carried).expect("the pack, taken elsewhere");

    let mut stage = Stage::open(
        &gpu,
        &carried.join("dusk.toml"),
        &elsewhere.folders(),
        Game::default(),
    )
    .expect("the packed scene");

    assert!(stage.missing().is_empty(), "{:?}", stage.missing());
    assert!(is_red_at(&seen(&mut stage, &gpu, &elsewhere), EAST));
    assert!(!elsewhere.path("library").exists());
    assert_eq!(on_the_shelves(&folders.library), shelves);
}

#[test]
fn an_export_and_a_pack_carry_a_skys_note_and_a_mod_sky_wins_over_it() {
    let scratch = Scratch::with_a_scene();
    let project = scratch.path("project");
    let program = scratch.path("program");
    let into = scratch.path("export");
    let folders = scratch.folders();
    let red = radiance_of(|_, _| RED);
    let blue = radiance_of(|_, _| [0.01, 0.01, 1.0]);

    assert_eq!(red.len(), blue.len());

    fs::create_dir_all(project.join("models")).expect("a folder");
    fs::write(&program, "a program").expect("a program");
    fs::write(project.join("project.toml"), PROJECT).expect("a project");
    fs::write(
        project.join("dusk.toml"),
        format!("{YARD}{FROM_ABOVE}\n[sky]\npicture = \"dusk.hdr\"\n"),
    )
    .expect("a scene");
    fs::write(project.join("dusk.hdr"), &red).expect("a sky");
    fs::write(project.join("models/ground.glb"), Plain::Ground.as_glb()).expect("a model");

    exported(&project, &into, &folders, &program).expect("an export");

    let game = into.join("game.laurus");
    let packed = Pack::opened(&game).expect("game pack");
    let names: Vec<&str> = packed.names().collect();

    assert!(
        names
            .iter()
            .any(|name| name.starts_with(&format!("{COOKED}/notes/"))),
        "{names:?}"
    );
    assert!(
        names
            .iter()
            .any(|name| name.starts_with(&format!("{COOKED}/panoramas/"))),
        "{names:?}"
    );

    let of_the_game = Library::in_folder(game.join(COOKED));
    let opened_red = of_the_game
        .levels_of_a_sky(&game.join("dusk.hdr"), Since::Level(0))
        .expect("packed sky");

    assert_eq!(opened_red.made, Made::Before);

    let blue_file = scratch.path("blue.hdr");

    fs::write(&blue_file, &blue).expect("mod sky");

    let mod_pack = scratch.path("blue-sky.laurus");

    Pack::written(
        &mod_pack,
        &[Packing {
            name: "dusk.hdr".to_owned(),
            from: blue_file,
        }],
    )
    .expect("mod pack");

    assert!(
        files::lay(
            &game,
            &[Laying {
                under: PathBuf::new(),
                pack: mod_pack,
            }],
        )
        .is_empty()
    );

    let opened_blue = of_the_game
        .levels_of_a_sky(&game.join("dusk.hdr"), Since::Level(0))
        .expect("mod sky wins");

    assert_ne!(opened_blue.name, opened_red.name);

    files::lay(&game, &[]);

    let pack_out = scratch.path("skies.laurus");

    pack_made(&project, Some("Skies"), Some(&pack_out), &folders).expect("a pack");

    let made_pack = Pack::opened(&pack_out).expect("made pack");
    let pack_names: Vec<&str> = made_pack.names().collect();

    assert!(
        pack_names
            .iter()
            .any(|name| name.starts_with(&format!("{COOKED}/notes/"))),
        "{pack_names:?}"
    );

    let from_made = Library::in_folder(pack_out.join(COOKED))
        .levels_of_a_sky(&pack_out.join("dusk.hdr"), Since::Level(0))
        .expect("packed sky opens");

    assert_eq!(from_made.made, Made::Before);
    assert_eq!(from_made.name, opened_red.name);
}
