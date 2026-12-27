use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fs::{self, File},
    io::BufReader,
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
};

use laurus_asset::{Heights, Library, Made, Pack, Plain, imported};
use laurus_runtime::{
    Content, Error, Exported, Game, LICENCES, Layout, Level, NotShipped, Opened, Shipping, Since,
    SpokenIn, Stage, Unrunnable, exported, exported_with, scene_asked_for,
};

use crate::{
    gpu_is_skipped,
    staging::{GLOWING_SQUARE, Scratch, exported_past_what_is_broken, gpu},
    tagged::as_a_ktx2,
};

const PROJECT: &str =
    "laurus = \"project\"\nversion = 1\nname = \"A Game: of mine\"\nopens = \"first.toml\"\n";
const WITH_AN_ICON: &str = "laurus = \"project\"\nversion = 1\nname = \"Badged\"\nopens = \"first.toml\"\nicon = \"badge.png\"\n";
const SCENE: &str = "laurus = \"scene\"\nversion = 1\n";
const A_SCRIPT: &str = "fn begins() {\n    let tune = \"tune.ogg\";\n    let gone = \"pictures/gone.png\";\n    let other = \"models/ball.glb\";\n    let words = \"not a file, nor a name.\";\n    let help = \"scenes/more.toml\";\n    let key = \"pictures/key.ktx2\";\n}\n";

fn begun(scratch: &Scratch, project: &str) -> PathBuf {
    let folder = scratch.path("project");

    fs::create_dir_all(&folder).expect("a project folder");
    fs::create_dir_all(scratch.path("sources")).expect("a folder of sources");
    fs::write(folder.join("project.toml"), project).expect("a project");
    fs::write(folder.join("first.toml"), SCENE).expect("a scene");
    fs::write(scratch.path("program"), "a program").expect("a program");

    folder
}

fn size_of_a_picture(path: &Path) -> [u32; 2] {
    let reader = png::Decoder::new(BufReader::new(File::open(path).expect("a picture")))
        .read_info()
        .expect("a picture");
    let info = reader.info();

    [info.width, info.height]
}

fn a_badge(path: &Path, side: u32) {
    let mut encoder = png::Encoder::new(File::create(path).expect("a file"), side, side);

    encoder.set_color(png::ColorType::Rgba);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&vec![200; (side * side * 4) as usize]))
        .expect("a picture");
}

#[test]
fn a_file_only_a_script_names_is_packed_from_where_it_is_found_and_one_not_found_is_said() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, PROJECT);
    let into = scratch.path("export");

    fs::write(project.join("turns.rhai"), A_SCRIPT).expect("a script");
    fs::write(scratch.path("sources/tune.ogg"), "a tune").expect("a sound of the person's");
    fs::write(scratch.path("sources/unnamed.glb"), Plain::Ball.as_glb())
        .expect("a model nothing names");
    fs::create_dir_all(scratch.path("sources/models")).expect("a folder");
    fs::write(
        scratch.path("sources/models/ball.glb"),
        Plain::Ball.as_glb(),
    )
    .expect("a model");
    fs::create_dir_all(scratch.path("sources/scenes")).expect("a folder");
    fs::write(scratch.path("sources/scenes/more.toml"), SCENE).expect("a scene of the person's");

    let made = exported(
        &project,
        &into,
        &scratch.folders(),
        &scratch.path("program"),
    )
    .expect("an export");
    let pack = Pack::opened(&into.join("game.laurus")).expect("the pack");
    let named: Vec<&str> = pack.names().collect();

    assert!(named.contains(&"tune.ogg"), "{named:?}");
    assert!(named.contains(&"scenes/more.toml"), "{named:?}");
    assert!(named.contains(&"models/ball.glb"), "{named:?}");
    assert!(!named.contains(&"unnamed.glb"), "{named:?}");
    assert_eq!(
        made.missing.iter().collect::<Vec<_>>(),
        ["pictures/gone.png", "pictures/key.ktx2"]
    );
}

#[test]
fn every_file_of_a_sound_that_has_several_and_of_one_a_script_plays_is_packed() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, PROJECT);
    let into = scratch.path("export");

    fs::write(
        project.join("first.toml"),
        "laurus = \"scene\"\nversion = 1\n\n[entities.steps]\nsound = { file = \"steps/one.ogg\\nsteps/two.ogg\\nsteps/lost.ogg\" }\nscript = { file = \"knocks.rhai\" }\n",
    )
    .expect("a scene");
    fs::write(
        project.join("knocks.rhai"),
        "fn begins() { play(\"knocks/one.ogg\\nknocks/two.ogg\", stands_at(me), 0); }",
    )
    .expect("a script");

    for file in [
        "steps/one",
        "steps/two",
        "steps/three",
        "knocks/one",
        "knocks/two",
    ] {
        let path = scratch.path("sources").join(format!("{file}.ogg"));

        fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        fs::write(path, file).expect("a sound");
    }

    let made = exported_past_what_is_broken(
        &project,
        &into,
        &scratch.folders(),
        &scratch.path("program"),
    )
    .expect("an export");
    let pack = Pack::opened(&into.join("game.laurus")).expect("the pack");
    let named: Vec<&str> = pack.names().collect();

    for packed in [
        "steps/one.ogg",
        "steps/two.ogg",
        "knocks/one.ogg",
        "knocks/two.ogg",
    ] {
        assert!(named.contains(&packed), "{packed} {named:?}");
    }

    assert!(!named.contains(&"steps/three.ogg"), "{named:?}");
    assert_eq!(made.missing.iter().collect::<Vec<_>>(), ["steps/lost.ogg"]);
}

#[test]
fn the_subtitles_beside_a_sound_or_a_video_are_packed_with_it_wherever_it_is_found() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, PROJECT);
    let into = scratch.path("export");
    let said = "WEBVTT\n\n00:00.000 --> 00:01.000\nwords\n";

    fs::write(
        project.join("first.toml"),
        "laurus = \"scene\"\nversion = 1\n\n[entities.voice]\nsound = { file = \"voices/hello.ogg\" }\n\n[entities.cutscene]\nvideo = { file = \"intro.webm\" }\n",
    )
    .expect("a scene");
    fs::create_dir_all(scratch.path("sources/voices")).expect("a folder");
    fs::write(scratch.path("sources/voices/hello.ogg"), "a voice").expect("a voice");
    fs::write(scratch.path("sources/voices/hello.fr.vtt"), said).expect("subtitles");
    fs::write(scratch.path("sources/voices/hello.vtt"), said).expect("subtitles");
    fs::write(scratch.path("sources/voices/other.en.vtt"), said).expect("subtitles");
    fs::write(project.join("intro.webm"), "a film").expect("a film");
    fs::write(project.join("intro.de.vtt"), said).expect("subtitles");

    exported(
        &project,
        &into,
        &scratch.folders(),
        &scratch.path("program"),
    )
    .expect("an export");

    let pack = Pack::opened(&into.join("game.laurus")).expect("the pack");
    let named: Vec<&str> = pack.names().collect();

    for packed in [
        "voices/hello.ogg",
        "voices/hello.fr.vtt",
        "voices/hello.vtt",
        "intro.webm",
        "intro.de.vtt",
    ] {
        assert!(named.contains(&packed), "{packed} {named:?}");
    }

    assert!(!named.contains(&"voices/other.en.vtt"), "{named:?}");
}

#[test]
fn the_voices_of_every_language_are_packed_with_their_line_and_what_each_lacks_is_said() {
    let scratch = Scratch::with_a_scene();
    let into = scratch.path("export");
    let said = "WEBVTT\n\n00:00.000 --> 00:01.000\nwords\n";
    let scene = "laurus = \"scene\"\nversion = 1\n\n[entities.greets]\nsound = { file = \"voices/hello.ogg\\nvoices/bye.ogg\", group = \"voices\" }\n\n[entities.hums]\nsound = { file = \"hum.ogg\" }\n";

    let exported_with = |of_the_project: &str| {
        let project = begun(&scratch, &format!("{PROJECT}{of_the_project}"));

        fs::write(project.join("first.toml"), scene).expect("a scene");
        fs::create_dir_all(scratch.path("sources/voices")).expect("a folder");

        for file in [
            "voices/hello.ogg",
            "voices/hello.de.opus",
            "voices/hello.fr.ogg",
            "voices/bye.ogg",
            "voices/bye.fr.ogg",
            "voices/other.fr.ogg",
            "hum.ogg",
        ] {
            fs::write(scratch.path("sources").join(file), file).expect("a sound");
        }

        fs::write(scratch.path("sources/voices/hello.de.en.vtt"), said).expect("subtitles");

        let made = exported(
            &project,
            &into,
            &scratch.folders(),
            &scratch.path("program"),
        )
        .expect("an export");

        let pack = Pack::opened(&into.join("game.laurus")).expect("the pack");
        let named: BTreeSet<String> = pack
            .names()
            .filter(|name| name.starts_with("voices/"))
            .map(str::to_owned)
            .collect();

        (named, made.voices_lacking)
    };
    let names = |names: &[&str]| -> BTreeSet<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    };

    let (all, lacking_of_all) = exported_with("");
    let (in_french, lacking_of_french) = exported_with("voices = [\"fr\", \"it\"]\n");

    assert_eq!(
        all,
        names(&[
            "voices/bye.fr.ogg",
            "voices/bye.ogg",
            "voices/hello.de.en.vtt",
            "voices/hello.de.opus",
            "voices/hello.fr.ogg",
            "voices/hello.ogg",
        ])
    );
    assert_eq!(
        lacking_of_all,
        BTreeMap::from([("de", names(&["voices/bye.ogg"]))])
    );
    assert!(!in_french.contains("voices/hello.de.opus"));
    assert!(in_french.contains("voices/hello.fr.ogg"));
    assert_eq!(
        lacking_of_french,
        BTreeMap::from([("it", names(&["voices/bye.ogg", "voices/hello.ogg"]))])
    );
}

#[test]
fn a_line_in_a_group_of_the_projects_own_that_is_of_voices_is_owed_a_voice_as_any_line_is() {
    let scratch = Scratch::with_a_scene();
    let project = begun(
        &scratch,
        &format!("{PROJECT}\n[sound]\ngroups = {{ radio = \"voices\", horn = \"effects\" }}\n"),
    );
    let into = scratch.path("export");
    let scene = "laurus = \"scene\"\nversion = 1\n\n[entities.greets]\nsound = { file = \"voices/hello.ogg\", group = \"voices\" }\n\n[entities.calls]\nsound = { file = \"voices/over.ogg\", group = \"radio\" }\n\n[entities.honks]\nsound = { file = \"voices/honk.ogg\", group = \"horn\" }\n";

    fs::write(project.join("first.toml"), scene).expect("a scene");
    fs::create_dir_all(scratch.path("sources/voices")).expect("a folder");

    for file in [
        "voices/hello.ogg",
        "voices/hello.de.ogg",
        "voices/over.ogg",
        "voices/honk.ogg",
    ] {
        fs::write(scratch.path("sources").join(file), file).expect("a sound");
    }

    let made = exported(
        &project,
        &into,
        &scratch.folders(),
        &scratch.path("program"),
    )
    .expect("an export");

    assert_eq!(
        made.voices_lacking,
        BTreeMap::from([("de", BTreeSet::from(["voices/over.ogg".to_owned()]))])
    );
}

#[test]
fn clips_made_of_a_model_are_packed_with_it_and_so_is_the_model_they_are_from() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, PROJECT);
    let into = scratch.path("export");
    let made = "laurus = \"clip\"\nversion = 1\n\n[from]\nclip = \"walk\"\n";
    let from_another = format!("{made}file = \"models/rover.glb\"\n");

    fs::write(
        project.join("first.toml"),
        "laurus = \"scene\"\nversion = 1\n\n[entities.one]\nmodel.file = \"models/figure.glb\"\n",
    )
    .expect("a scene");
    fs::create_dir_all(scratch.path("sources/models/figure.clips")).expect("a folder");
    fs::create_dir_all(project.join("models/figure.clips")).expect("a folder");
    fs::write(
        scratch.path("sources/models/figure.glb"),
        Plain::Figure.as_glb(),
    )
    .expect("a model");
    fs::write(
        scratch.path("sources/models/rover.glb"),
        Plain::Rover.as_glb(),
    )
    .expect("a model");
    fs::write(
        scratch.path("sources/models/figure.clips/strolls.toml"),
        made,
    )
    .expect("a clip");
    fs::write(project.join("models/figure.clips/roams.toml"), from_another).expect("a clip");

    exported(
        &project,
        &into,
        &scratch.folders(),
        &scratch.path("program"),
    )
    .expect("an export");

    let pack = Pack::opened(&into.join("game.laurus")).expect("the pack");
    let named: Vec<&str> = pack.names().collect();

    for packed in [
        "models/figure.glb",
        "models/figure.clips/strolls.toml",
        "models/figure.clips/roams.toml",
        "models/rover.glb",
    ] {
        assert!(named.contains(&packed), "{packed} {named:?}");
    }
}

#[test]
fn the_tables_of_words_and_the_fonts_of_their_scripts_go_with_an_export() {
    let scratch = Scratch::with_a_scene();
    let project = begun(
        &scratch,
        "laurus = \"project\"\nversion = 2\n\nname = \"Letters\"\nopens = \"first.toml\"\nsubtitle_font = \"fonts/film.ttf\"\nfonts = { arabic = \"fonts/arabic.ttf\", hebrew = \"fonts/hebrew.ttf\", thai = \"fonts/thai.ttf\" }\n",
    );
    let into = scratch.path("export");

    for (folder, file, holds) in [
        (
            project.join("words"),
            "ar.toml",
            "laurus = \"words\"\nversion = 1\n",
        ),
        (project.join("fonts"), "arabic.ttf", "a font"),
        (scratch.path("sources/fonts"), "film.ttf", "a font"),
        (scratch.path("sources/fonts"), "hebrew.ttf", "a font"),
    ] {
        fs::create_dir_all(&folder).expect("a folder");
        fs::write(folder.join(file), holds).expect("a file");
    }

    let exported = exported_past_what_is_broken(
        &project,
        &into,
        &scratch.folders(),
        &scratch.path("program"),
    )
    .expect("an export");

    let pack = Pack::opened(&into.join("game.laurus")).expect("the pack");
    let named: Vec<&str> = pack.names().collect();

    for packed in [
        "words/ar.toml",
        "fonts/arabic.ttf",
        "fonts/hebrew.ttf",
        "fonts/film.ttf",
    ] {
        assert!(named.contains(&packed), "{packed} {named:?}");
    }

    assert!(exported.missing.contains("fonts/thai.ttf"));
}

#[test]
fn a_made_up_language_is_spoken_while_a_game_is_made_and_in_no_export_but_one_with_making_aids() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();

    for (project, spoken_in_the_export) in [
        (PROJECT.to_owned(), None),
        (format!("{PROJECT}making_aids = true\n"), Some("en-XA")),
    ] {
        let scratch = Scratch::with_a_scene();
        let folder = begun(&scratch, &project);
        let into = scratch.path("export");

        fs::create_dir_all(folder.join("words")).expect("a folder");
        fs::write(
            folder.join("words/en.toml"),
            "laurus = \"words\"\nversion = 1\nplay = \"Play\"\n",
        )
        .expect("a table");
        exported(&folder, &into, &scratch.folders(), &scratch.path("program")).expect("an export");

        let pack = Pack::opened(&into.join("game.laurus")).expect("the pack");
        let tables: Vec<&str> = pack
            .names()
            .filter(|name| name.starts_with("words/"))
            .collect();

        assert_eq!(tables, ["words/en.toml"]);

        for (opens, spoken) in [
            (folder, Some("en-XA")),
            (into.join("game.laurus"), spoken_in_the_export),
        ] {
            let scene = scene_asked_for(&opens).expect("the scene it opens");
            let mut stage =
                Stage::open(&gpu, &scene, &scratch.folders(), Game::default()).expect("a stage");

            stage.speaks(SpokenIn::This("en-XA"));

            let asked = stage.speech_as_asked().asked();

            assert_eq!(asked.filter(|language| *language == "en-XA"), spoken);
            assert_eq!(stage.speech_as_asked().language(), "en");
        }
    }
}

#[test]
fn tests_and_their_tapes_are_never_packed_and_what_else_lies_beside_them_is() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, PROJECT);
    let into = scratch.path("export");

    fs::create_dir_all(project.join("tests")).expect("a folder");

    for (file, text) in [
        ("tests/gate.rhai", "fn opens() { claim(true); }"),
        (
            "tests/run.tape",
            "laurus = \"tape\"\nversion = 1\nsteps = 1\n",
        ),
        ("tests/arena.toml", SCENE),
        ("tests.rhai", A_SCRIPT),
    ] {
        fs::write(project.join(file), text).expect("a file");
    }

    exported(
        &project,
        &into,
        &scratch.folders(),
        &scratch.path("program"),
    )
    .expect("an export");

    let pack = Pack::opened(&into.join("game.laurus")).expect("the pack");
    let named: Vec<&str> = pack
        .names()
        .filter(|name| name.starts_with("tests"))
        .collect();

    assert_eq!(named, ["tests.rhai", "tests/arena.toml"]);
}

#[test]
fn tools_of_the_editor_and_what_they_use_among_them_are_never_packed() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, PROJECT);
    let into = scratch.path("export");

    fs::create_dir_all(project.join("tools/helps")).expect("a folder");

    for (file, text) in [
        ("tools/ring.rhai", "use \"helps/turns.rhai\";\n"),
        ("tools/helps/turns.rhai", "fn turned() { 1 }"),
        ("tools/arena.toml", SCENE),
        ("tools.rhai", A_SCRIPT),
    ] {
        fs::write(project.join(file), text).expect("a file");
    }

    exported_past_what_is_broken(
        &project,
        &into,
        &scratch.folders(),
        &scratch.path("program"),
    )
    .expect("an export");

    let pack = Pack::opened(&into.join("game.laurus")).expect("the pack");
    let named: Vec<&str> = pack
        .names()
        .filter(|name| name.starts_with("tools"))
        .collect();

    assert_eq!(named, ["tools.rhai", "tools/arena.toml"]);
}

#[test]
fn the_definitions_an_editor_reads_beside_the_scripts_are_never_packed() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, PROJECT);
    let into = scratch.path("export");

    fs::create_dir_all(project.join("definitions")).expect("a folder");
    fs::write(
        project.join("definitions/laurus.d.rhai"),
        "module static;\n",
    )
    .expect("definitions");
    fs::create_dir_all(project.join("scripts/definitions")).expect("a folder");
    fs::write(project.join("scripts/definitions/door.rhai"), A_SCRIPT).expect("a script");

    exported(
        &project,
        &into,
        &scratch.folders(),
        &scratch.path("program"),
    )
    .expect("an export");

    let pack = Pack::opened(&into.join("game.laurus")).expect("the pack");
    let named: Vec<&str> = pack.names().collect();

    assert!(
        !named.iter().any(|name| name.starts_with("definitions/")),
        "{named:?}"
    );
    assert!(
        named.contains(&"scripts/definitions/door.rhai"),
        "{named:?}"
    );
}

#[test]
fn an_exported_folder_holds_its_icons_at_every_usual_size() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, PROJECT);
    let into = scratch.path("export");

    exported(
        &project,
        &into,
        &scratch.folders(),
        &scratch.path("program"),
    )
    .expect("an export");

    for side in [16, 24, 32, 48, 64, 96, 128, 256] {
        let path = into.join(format!("icons/{side}x{side}.png"));

        assert_eq!(size_of_a_picture(&path), [side, side]);
    }
}

#[test]
fn the_icon_a_project_names_is_the_one_its_exported_folder_holds_at_every_usual_size() {
    for in_blocks in [false, true] {
        holds_the_badge_as_its_icon(in_blocks);
    }
}

fn holds_the_badge_as_its_icon(in_blocks: bool) {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, WITH_AN_ICON);
    let into = scratch.path("export");
    let badge = project.join("badge.png");

    a_badge(&badge, 64);

    if in_blocks {
        let drawn = fs::read(&badge).expect("a badge");

        fs::write(&badge, as_a_ktx2(&drawn, 1)).expect("a badge in blocks");
    }

    exported(
        &project,
        &into,
        &scratch.folders(),
        &scratch.path("program"),
    )
    .expect("an export");

    let mut sizes: Vec<_> = fs::read_dir(into.join("icons"))
        .expect("icons")
        .map(|found| {
            found
                .expect("an icon")
                .file_name()
                .into_string()
                .expect("text")
        })
        .collect();

    sizes.sort();

    assert_eq!(sizes, ["16x16.png", "32x32.png", "64x64.png"]);
}

#[test]
fn the_picture_of_the_holes_of_a_terrain_is_packed_beside_its_heights() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, PROJECT);
    let into = scratch.path("export");
    let picture = Heights::made(3, 3, |_, _| 0.0).as_png();
    let scene = format!(
        "{SCENE}\n[entities.hill]\nterrain = {{ heights = \"land/hill.png\", holes = \"land/hill-holes.png\" }}\n"
    );

    fs::create_dir_all(project.join("land")).expect("a folder");
    fs::write(project.join("land/hill.png"), &picture).expect("a picture");
    fs::write(project.join("land/hill-holes.png"), &picture).expect("a picture");
    fs::write(project.join("first.toml"), scene).expect("a scene");

    let made = exported(
        &project,
        &into,
        &scratch.folders(),
        &scratch.path("program"),
    )
    .expect("an export");
    let pack = Pack::opened(&into.join("game.laurus")).expect("the pack");
    let named: Vec<&str> = pack.names().collect();

    assert!(named.contains(&"land/hill.png"), "{named:?}");
    assert!(named.contains(&"land/hill-holes.png"), "{named:?}");
    assert!(made.missing.is_empty());
}

#[test]
fn what_is_laid_along_a_curve_is_packed_with_all_it_names() {
    const NAMED: [&str; 6] = [
        "models/post.gltf",
        "models/first.gltf",
        "models/last.gltf",
        "models/at.gltf",
        "wood.toml",
        "stone.toml",
    ];

    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, PROJECT);
    let into = scratch.path("export");
    let scene = format!(
        "{SCENE}\n[entities.fence]\nrow = {{ model = \"{}\", first = \"{}\", last = \"{}\", at_points = \"{}\", wears = \"{}\" }}\nprofile = {{ material = \"{}\" }}\n",
        NAMED[0], NAMED[1], NAMED[2], NAMED[3], NAMED[4], NAMED[5]
    );

    fs::create_dir_all(project.join("models")).expect("a folder");

    for (at, file) in NAMED.into_iter().enumerate() {
        let written = if at < 4 {
            GLOWING_SQUARE
        } else {
            "laurus = \"material\"\nversion = 1\n"
        };

        fs::write(project.join(file), written).expect("a file");
    }

    fs::copy(
        scratch.path("models/square.bin"),
        project.join("models/square.bin"),
    )
    .expect("a buffer");
    fs::write(project.join("first.toml"), scene).expect("a scene");

    let made = exported(
        &project,
        &into,
        &scratch.folders(),
        &scratch.path("program"),
    )
    .expect("an export");
    let pack = Pack::opened(&into.join("game.laurus")).expect("the pack");
    let named: Vec<&str> = pack.names().collect();

    for file in NAMED {
        assert!(named.contains(&file), "{file} in {named:?}");
    }

    assert!(made.missing.is_empty(), "{:?}", made.missing);
}

#[test]
fn a_model_brought_in_from_another_program_is_packed_cooked_and_without_what_it_was_made_from() {
    const BROUGHT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../laurus-asset/tests/brought");
    const IN_A_SCENE: &str = "models/things.obj";
    const IN_A_SCRIPT: &str = "models/things-plain.obj";
    const THAT_MOVES: &str = "models/moves.fbx";

    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, PROJECT);
    let into = scratch.path("export");

    fs::create_dir_all(project.join("models")).expect("a folder");

    for file in [
        "things.obj",
        "things.mtl",
        "things-plain.obj",
        "things-plain.mtl",
        "checks.png",
        "rough.png",
        "bumps.png",
        "moves.fbx",
    ] {
        fs::copy(
            Path::new(BROUGHT).join(file),
            project.join("models").join(file),
        )
        .expect("a file brought in");
    }

    fs::write(
        project.join("first.toml"),
        format!("{SCENE}\n[entities.things]\nmodel.file = \"{IN_A_SCENE}\"\n\n[entities.figure]\nmodel.file = \"{THAT_MOVES}\"\n"),
    )
    .expect("a scene");
    fs::write(
        project.join("turns.rhai"),
        format!("fn begins() {{\n    let other = \"{IN_A_SCRIPT}\";\n}}\n"),
    )
    .expect("a script");

    let folders = scratch.folders();
    let made = exported(&project, &into, &folders, &scratch.path("program")).expect("an export");

    let pack = into.join("game.laurus");
    let packed = Pack::opened(&pack).expect("the pack");
    let named: Vec<&str> = packed
        .names()
        .filter(|name| name.starts_with("models/"))
        .collect();

    assert!(made.missing.is_empty(), "{:?}", made.missing);
    assert_eq!(named, [THAT_MOVES, IN_A_SCRIPT, IN_A_SCENE]);

    for file in [IN_A_SCENE, IN_A_SCRIPT, THAT_MOVES] {
        let [here, there] = [
            (project.join(file), folders.library.clone()),
            (pack.join(file), pack.join("cooked")),
        ]
        .map(|(model, library)| {
            imported(&model, &Library::in_folder(library)).expect("a cooked model")
        });

        assert_eq!([here.made, there.made], [Made::Before; 2]);
        assert!(here.it == there.it);
    }
}

const THE_WORKSPACE_OF_ITS_OWN: &str = "[workspace]\n";

fn a_stand_in(engine: &str) -> Vec<u8> {
    let machine: u16 = if cfg!(target_arch = "aarch64") {
        183
    } else {
        62
    };
    let mut program = b"\x7fELF\x02\x01\x01\x00".to_vec();

    program.resize(16, 0);
    program.extend(2_u16.to_le_bytes());
    program.extend(machine.to_le_bytes());
    program.extend([0; 40]);

    if !engine.is_empty() {
        program.extend(format!("\x01laurus-engine {engine}\x02").into_bytes());
    }

    program
}

fn a_program(path: &Path, bytes: &[u8], mode: u32) {
    fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
    fs::write(path, bytes).expect("a program");
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).expect("its permissions");
}

fn a_package(folder: &Path, main: &str, build: Option<&str>) {
    fs::create_dir_all(folder.join("src")).expect("a package");
    fs::write(
        folder.join("Cargo.toml"),
        format!("[package]\nname = \"stand-in\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n{THE_WORKSPACE_OF_ITS_OWN}"),
    )
    .expect("a manifest");
    fs::write(folder.join("src/main.rs"), main).expect("a source");

    if let Some(build) = build {
        fs::write(folder.join("build.rs"), build).expect("a build script");
    }
}

fn bytes_in(folder: &Path) -> u64 {
    fs::read_dir(folder)
        .expect("a folder")
        .map(|entry| {
            let entry = entry.expect("an entry");
            let metadata = entry.metadata().expect("what it is");

            if metadata.is_dir() {
                bytes_in(&entry.path())
            } else {
                metadata.len()
            }
        })
        .sum()
}

fn exported_as(
    scratch: &Scratch,
    project: &Path,
    given: Option<&Path>,
) -> (laurus_runtime::Result<Exported>, Vec<String>) {
    let mut told = Vec::new();

    let made = exported_with(
        project,
        &scratch.path("export"),
        &scratch.folders(),
        (&scratch.path("program"), given),
        Shipping {
            layout: Layout::Kept,
            anyway: false,
            one_file: false,
        },
        &mut |line| told.push(line.to_owned()),
    );

    (made, told)
}

fn why_refused(made: laurus_runtime::Result<Exported>) -> NotShipped {
    match made {
        Err(Error::Program(why)) => *why,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_program_of_its_own_is_packed_in_place_of_the_plain_one_with_its_permissions() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, &format!("{PROJECT}program = \"bin/game\"\n"));
    let of_the_project = a_stand_in(env!("CARGO_PKG_VERSION"));
    let given = scratch.path("elsewhere/other");

    a_program(&project.join("bin/game"), &of_the_project, 0o750);
    a_program(&given, &a_stand_in(""), 0o711);

    for (named, bytes, mode) in [
        (None, of_the_project.clone(), 0o750),
        (Some(given.as_path()), a_stand_in(""), 0o711),
    ] {
        let (made, _) = exported_as(&scratch, &project, named);
        let made = made.expect("an export");
        let runs = made.folder.join("a-game-of-mine");
        let pack = Pack::opened(&made.folder.join("game.laurus")).expect("the pack");

        assert_eq!(fs::read(&runs).expect("the program"), bytes);
        assert_eq!(
            fs::metadata(&runs).expect("it").permissions().mode() & 0o777,
            mode
        );
        assert!(!pack.names().any(|name| name == "bin/game"));
    }
}

#[test]
fn what_is_no_program_of_this_engine_is_refused_and_nothing_is_written() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, PROJECT);
    let given = scratch.path("given");

    for (bytes, mode, unrunnable) in [
        (b"a program".to_vec(), 0o755, Some(Unrunnable::NoHeader)),
        (a_stand_in(""), 0o644, Some(Unrunnable::NotExecutable)),
        (a_stand_in("99.0.0"), 0o755, None),
    ] {
        a_program(&given, &bytes, mode);

        let (made, _) = exported_as(&scratch, &project, Some(&given));

        match (why_refused(made), unrunnable) {
            (NotShipped::NotAProgram { why, .. }, Some(expected)) => assert_eq!(why, expected),
            (NotShipped::AnotherEngine { found, .. }, None) => assert_eq!(&*found, "99.0.0"),
            (other, _) => panic!("{other:?}"),
        }

        assert!(!scratch.path("export").exists());
    }

    let (made, _) = exported_as(&scratch, &project, Some(&scratch.path("nothing")));

    assert!(matches!(
        why_refused(made),
        NotShipped::NotAProgram {
            why: Unrunnable::NoFile,
            ..
        }
    ));
}

#[test]
fn a_program_the_project_names_outside_its_folder_is_refused() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, &format!("{PROJECT}program = \"../program\"\n"));

    let (made, _) = exported_as(&scratch, &project, None);

    assert!(matches!(made, Err(Error::Project { .. })), "{made:?}");
}

#[test]
fn a_package_the_project_names_is_built_as_it_is_exported_and_not_as_it_is_opened() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, &format!("{PROJECT}program_package = \"game\"\n"));
    let marker = scratch.path("built");

    a_package(
        &project.join("game"),
        "fn main() {}\n",
        Some(&format!(
            "fn main() {{\n    let flags = std::env::var(\"CARGO_ENCODED_RUSTFLAGS\").unwrap();\n    std::fs::write({marker:?}, flags).unwrap();\n}}\n"
        )),
    );

    Opened::at(&project).expect("a project");

    assert!(!marker.exists());
    assert!(!project.join("game/target").exists());

    let (made, told) = exported_as(&scratch, &project, None);
    let made = made.expect("an export");
    let pack = Pack::opened(&made.folder.join("game.laurus")).expect("the pack");

    let flags = fs::read_to_string(&marker).expect("what it was built by");
    let is_said_by_the_person = ["RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS"]
        .iter()
        .any(|name| env::var_os(name).is_some());

    if cfg!(target_arch = "x86_64") && !is_said_by_the_person {
        assert!(flags.contains("target-cpu=x86-64-v3"), "{flags:?}");
    }

    assert!(!told.is_empty());
    assert!(!pack.names().any(|name| name.starts_with("game/")));
    assert_eq!(
        fs::read(made.folder.join("a-game-of-mine")).expect("the program"),
        fs::read(project.join("game/target/release/stand-in")).expect("what was built")
    );
}

#[test]
fn a_package_that_does_not_build_stops_the_export_with_what_cargo_said() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, &format!("{PROJECT}program_package = \"game\"\n"));

    a_package(&project.join("game"), "fn main() { nothing }\n", None);

    let (made, told) = exported_as(&scratch, &project, None);

    assert!(matches!(why_refused(made), NotShipped::BuildFailed { .. }));
    assert!(told.iter().any(|line| line.contains("nothing")), "{told:?}");
    assert!(!scratch.path("export").exists());

    fs::remove_dir_all(project.join("game")).expect("no package");

    let (made, _) = exported_as(&scratch, &project, None);

    assert!(matches!(why_refused(made), NotShipped::NoPackage { .. }));
}

#[test]
fn what_an_export_says_it_holds_adds_up_to_its_folder_and_names_where_it_came_from() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, PROJECT);

    a_badge(&project.join("badge.png"), 64);
    fs::write(
        project.join("first.toml"),
        "laurus = \"scene\"\nversion = 1\n\n[entities.mark]\nsprite = { picture = \"badge.png\" }\n",
    )
    .expect("a scene");
    fs::write(project.join("one.ogg"), "the same tune").expect("a sound");
    fs::write(project.join("two.ogg"), "the same tune").expect("a sound");

    let made = exported_past_what_is_broken(
        &project,
        &scratch.path("export"),
        &scratch.folders(),
        &scratch.path("program"),
    )
    .expect("an export");
    let sizes = &made.sizes;

    assert_eq!(sizes.whole(), bytes_in(&made.folder));
    assert_eq!(
        sizes.by_kind().iter().map(|(_, bytes)| bytes).sum::<u64>(),
        sizes.whole()
    );
    assert!(
        sizes
            .files()
            .is_sorted_by(|one, other| one.bytes >= other.bytes)
    );

    let named = |name: &str| {
        sizes
            .files()
            .iter()
            .find(|file| file.name == name)
            .unwrap_or_else(|| panic!("{name} in {:?}", sizes.files()))
    };

    assert_eq!(named("two.ogg").same_as.as_deref(), Some("one.ogg"));
    assert_eq!(named("a-game-of-mine").kind, Content::Program);
    assert!(sizes.files().iter().any(|file| {
        file.name.starts_with("cooked/")
            && file.kind == Content::Textures
            && file.sources == ["badge.png"]
    }));

    let written = scratch.path("sizes.json");

    sizes.written(&written).expect("written");

    let written: serde_json::Value =
        serde_json::from_slice(&fs::read(written).expect("the sizes")).expect("JSON");

    assert_eq!(written["bytes"], sizes.whole());
    assert_eq!(
        written["files"].as_array().map(Vec::len),
        Some(sizes.files().len())
    );
}

#[test]
fn what_a_table_names_is_packed_with_its_own_files_and_a_ring_of_tables_ends() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, PROJECT);
    let into = scratch.path("export");

    fs::write(
        project.join("first.toml"),
        "laurus = \"scene\"\nversion = 1\n\n[entities.clerk]\nscript = { file = \"reads.rhai\" }\n",
    )
    .expect("a scene");
    fs::write(
        project.join("reads.rhai"),
        "fn begins() {\n    let rows = table_of(\"rows.toml\");\n}\n",
    )
    .expect("a script");
    fs::write(
        project.join("rows.toml"),
        "guard = \"models/things.obj\"\nnext = \"more.toml\"\nwords = \"not a file, nor a name.\"\nlost = \"models/lost.glb\"\n",
    )
    .expect("a table");
    fs::write(
        scratch.path("sources/more.toml"),
        "back = \"rows.toml\"\nagain = \"more.toml\"\nhum = \"hum.ogg\"\n",
    )
    .expect("a table");
    fs::write(scratch.path("sources/hum.ogg"), "a hum").expect("a sound");
    fs::create_dir_all(scratch.path("sources/models")).expect("a folder");

    for (file, bytes) in [
        (
            "things.obj",
            &include_bytes!("../../laurus-asset/tests/brought/things.obj")[..],
        ),
        (
            "things.mtl",
            include_bytes!("../../laurus-asset/tests/brought/things.mtl"),
        ),
        (
            "checks.png",
            include_bytes!("../../laurus-asset/tests/brought/checks.png"),
        ),
        (
            "bumps.png",
            include_bytes!("../../laurus-asset/tests/brought/bumps.png"),
        ),
        (
            "rough.png",
            include_bytes!("../../laurus-asset/tests/brought/rough.png"),
        ),
    ] {
        fs::write(scratch.path("sources/models").join(file), bytes).expect("a file");
    }

    let made = exported(
        &project,
        &into,
        &scratch.folders(),
        &scratch.path("program"),
    )
    .expect("an export");
    let game = into.join("game.laurus");
    let pack = Pack::opened(&game).expect("the pack");
    let named: Vec<&str> = pack.names().collect();

    for name in ["rows.toml", "more.toml", "hum.ogg", "models/things.obj"] {
        assert!(named.contains(&name), "{name}: {named:?}");
    }

    assert_eq!(made.missing.iter().collect::<Vec<_>>(), ["models/lost.glb"]);

    fs::remove_dir_all(scratch.path("sources")).expect("the sources, gone");

    let brought = imported(
        &game.join("models/things.obj"),
        &Library::in_folder(scratch.path("another-library")),
    )
    .expect("the model, from the pack");

    assert!(!brought.it.textures.is_empty());
}

fn noise(seed: u32, bytes: usize) -> Vec<u8> {
    let mut noise = vec![0; bytes];

    blake3::Hasher::new()
        .update(&seed.to_le_bytes())
        .finalize_xof()
        .fill(&mut noise);

    noise
}

fn many_sounds(project: &Path) {
    for number in 0..300u32 {
        let bytes = 20_000 + (number as usize * 997) % 60_000;

        fs::write(
            project.join(format!("{number:03}.ogg")),
            noise(number, bytes),
        )
        .expect("a sound");
    }

    fs::write(project.join("150.ogg"), noise(150, 6_000_000)).expect("a large sound");
}

#[test]
fn an_update_of_an_export_moves_little_more_than_what_changed() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, PROJECT);
    let into = scratch.path("export");

    many_sounds(&project);

    let export = |into: &Path| {
        exported_past_what_is_broken(&project, into, &scratch.folders(), &scratch.path("program"))
            .expect("an export")
    };
    let first = export(&into);
    let again = export(&scratch.path("elsewhere"));

    assert_eq!(first.sizes.since(), None);
    assert_eq!(
        fs::read(into.join("game.laurus")).expect("a pack"),
        fs::read(again.folder.join("game.laurus")).expect("a pack")
    );

    let moved = |what: &str, new_at_most: u64, blocks_at_most: u64| {
        let Some(Since::Moved(changed)) = export(&into).sizes.since() else {
            panic!("{what}: nothing is said of the last export");
        };

        println!(
            "{what}: {} new bytes, {}/{} blocks",
            changed.bytes, changed.blocks, changed.of_blocks
        );

        assert!(changed.bytes <= new_at_most, "{what}: {changed:?}");
        assert!(changed.blocks <= blocks_at_most, "{what}: {changed:?}");
    };
    let whole = first.bytes;
    let one_in_fifty = whole / 50;

    moved("nothing", 0, 0);

    fs::write(project.join("050.ogg"), noise(9050, 30_100)).expect("a small change");
    moved("small", one_in_fifty, 4);

    fs::write(project.join("150.ogg"), noise(9150, 6_000_500)).expect("a large change");

    let a_hole_left_behind = 1 << 20;

    moved("large", 6_000_500 + a_hole_left_behind + one_in_fifty, 10);

    fs::write(project.join("0005.ogg"), noise(77, 40_000)).expect("one more");
    moved("added", one_in_fifty, 4);

    fs::remove_file(project.join("010.ogg")).expect("one fewer");
    moved("removed", one_in_fifty, 4);

    let pack = Pack::opened(&into.join("game.laurus")).expect("the pack");

    assert!(pack.bytes_of("010.ogg").is_none());

    let anew = exported_with(
        &project,
        &into,
        &scratch.folders(),
        (&scratch.path("program"), None),
        Shipping {
            layout: Layout::Anew,
            anyway: true,
            one_file: false,
        },
        &mut |_| {},
    )
    .expect("an export laid out anew");
    let fresh = export(&scratch.path("fresh"));

    assert!(anew.sizes.since().is_some());
    assert_eq!(
        fs::read(into.join("game.laurus")).expect("a pack"),
        fs::read(fresh.folder.join("game.laurus")).expect("a pack")
    );
}

fn given_anyway(
    scratch: &Scratch,
    project: &Path,
    given: Option<&Path>,
) -> laurus_runtime::Result<Exported> {
    exported_with(
        project,
        &scratch.path("export"),
        &scratch.folders(),
        (&scratch.path("program"), given),
        Shipping {
            layout: Layout::Kept,
            anyway: true,
            one_file: false,
        },
        &mut |_| {},
    )
}

#[test]
fn the_engines_fonts_are_credited_in_an_export_of_a_project_that_takes_in_no_pack() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, PROJECT);

    let (made, told) = exported_as(&scratch, &project, None);
    let made = made.expect("an export");
    let licences = fs::read_to_string(made.folder.join(LICENCES)).expect("the licences");

    for said in [
        "Inter:",
        "The Inter Project Authors",
        "Noto Emoji:",
        "Copyright 2013 Google Inc.",
        "SIL OPEN FONT LICENSE",
        "emoji-icon-font:",
        "Copyright (c) 2014 John Slegers",
    ] {
        assert!(licences.contains(said), "{said}: {licences}");
    }

    assert!(!licences.contains("JetBrains"));
    assert!(
        told.iter().any(|line| line.contains("which profile")),
        "{told:?}"
    );
}

#[test]
fn an_export_says_which_processors_its_program_runs_on_and_refuses_none() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, PROJECT);
    let given = scratch.path("given");

    let cases = [
        ("sse,sse2,avx2,fma", Level::V3, Vec::<&str>::new()),
        ("sse2,avx512f", Level::V4, vec!["avx512f"]),
        ("sse2,sha,avx2", Level::Alone, vec!["sha"]),
    ];

    for (needs, level, past) in cases {
        let mut bytes = a_stand_in("");

        bytes.extend(format!("\x01laurus-needs {needs}\x02").into_bytes());
        a_program(&given, &bytes, 0o755);

        let (made, told) = exported_as(&scratch, &project, Some(&given));
        let runs_on = made.expect("an export").runs_on.expect("what it needs");

        assert_eq!(runs_on.level, level, "{needs}");
        assert_eq!(runs_on.past_the_baseline, past, "{needs}");
        assert!(
            !told.iter().any(|line| line.contains("which processors")),
            "{told:?}"
        );
    }

    let (made, told) = exported_as(&scratch, &project, None);

    assert_eq!(made.expect("an export").runs_on, None);
    assert_eq!(
        told.iter().any(|line| line.contains("which processors")),
        cfg!(target_arch = "x86_64"),
        "{told:?}"
    );
}

#[test]
fn a_project_with_a_script_that_does_not_read_is_refused_and_exported_only_anyway() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, PROJECT);

    fs::write(project.join("turns.rhai"), "fn begins( {").expect("a script");

    let (made, _) = exported_as(&scratch, &project, None);

    match made {
        Err(Error::ExportOfTheBroken { found }) => {
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].at.file, "turns.rhai");
        }

        other => panic!("{other:?}"),
    }

    assert!(!scratch.path("export").exists());

    let made = given_anyway(&scratch, &project, None).expect("an export");

    assert!(made.folder.join("game.laurus").is_file());
}

#[test]
fn a_program_built_by_dev_or_quick_is_refused_and_exported_only_anyway() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch, PROJECT);
    let given = scratch.path("given");

    for (stamp, profile) in [("debug", "dev"), ("quick", "quick")] {
        let mut bytes = a_stand_in("");

        bytes.extend(format!("\x01laurus-built {stamp}\x02").into_bytes());
        a_program(&given, &bytes, 0o755);

        let (made, _) = exported_as(&scratch, &project, Some(&given));

        assert!(
            matches!(&made, Err(Error::ProgramNotReleased { profile: found, .. }) if **found == *profile),
            "{made:?}"
        );
        assert!(!scratch.path("export").exists());

        fs::write(scratch.path("program"), &bytes).expect("the plain program");

        let (made, _) = exported_as(&scratch, &project, None);

        assert!(
            matches!(made, Err(Error::ProgramNotReleased { .. })),
            "{made:?}"
        );
        assert!(!scratch.path("export").exists());
    }

    let made = given_anyway(&scratch, &project, Some(&given)).expect("an export");

    assert_eq!(
        fs::read(made.folder.join("a-game-of-mine")).expect("the program"),
        fs::read(&given).expect("what was given")
    );
}
