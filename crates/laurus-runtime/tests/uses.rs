use std::{
    fs,
    path::{Path, PathBuf},
};

use laurus_asset::{Picture, Plain, as_small_webp};
use laurus_runtime::{Finding, Found, Tie, Uses, cooked_ahead, pack_made};

use crate::staging::Scratch;

const PLAYED: u32 = 48_000;
const PROJECT: &str = r#"laurus = "project"
version = 2
name = "Mill"
opens = "scenes/mill.toml"
icon = "icon.webp"
subtitle_font = "fonts/small.ttf"
fonts.arabic = "fonts/arabic.ttf"
"#;
const WORDS: &str = "laurus = \"words\"\nversion = 1\n\n[mill]\ntitle = \"The mill\"\n";

struct Made {
    scratch: Scratch,
    folder: PathBuf,
}

fn wave(rate: u32, samples: usize) -> Vec<u8> {
    let bytes = samples as u32 * 2;

    [
        &b"RIFF"[..],
        &(36 + bytes).to_le_bytes(),
        b"WAVEfmt ",
        &16_u32.to_le_bytes(),
        &1_u16.to_le_bytes(),
        &1_u16.to_le_bytes(),
        &rate.to_le_bytes(),
        &(rate * 2).to_le_bytes(),
        &2_u16.to_le_bytes(),
        &16_u16.to_le_bytes(),
        b"data",
        &bytes.to_le_bytes(),
        &vec![0; bytes as usize],
    ]
    .concat()
}

fn picture(across: u32) -> Vec<u8> {
    let picture = Picture {
        width: across,
        height: 2,
        pixels: vec![[90, 120, 60, 255]; across as usize * 2],
    };

    as_small_webp(&picture, 50).expect("a picture")
}

fn scene(entities: &str) -> String {
    format!("laurus = \"scene\"\nversion = 1\n{entities}")
}

impl Made {
    fn empty() -> Self {
        let scratch = Scratch::with_a_scene();
        let folder = scratch.path("mill");

        Self { scratch, folder }
    }

    fn with(files: &[(&str, &[u8])]) -> Self {
        let made = Self::empty();

        made.write("project.toml", PROJECT.as_bytes());
        made.write("icon.webp", &picture(64));
        made.write("fonts/small.ttf", b"a font");
        made.write("fonts/arabic.ttf", b"another font");

        for (file, bytes) in files {
            made.write(file, bytes);
        }

        made
    }

    fn of_a_scene(entities: &str, files: &[(&str, &[u8])]) -> Self {
        let made = Self::with(files);

        made.write("scenes/mill.toml", scene(entities).as_bytes());
        made
    }

    fn write(&self, file: &str, bytes: &[u8]) {
        let path = self.folder.join(file);

        fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        fs::write(path, bytes).expect("a file");
    }

    fn checked_at(&self, asked: &Path) -> Uses {
        Uses::of(asked, &self.scratch.folders()).expect("what uses what")
    }

    fn checked(&self) -> Uses {
        self.checked_at(&self.folder)
    }

    fn told(&self) -> Vec<String> {
        said(&self.checked().found)
    }
}

fn said(found: &[Found]) -> Vec<String> {
    found.iter().map(Found::to_string).collect()
}

fn namers(uses: &Uses, file: &str) -> Vec<String> {
    uses.who_names(&[file])
        .into_iter()
        .map(|namer| match (&namer.at.entity, namer.tie) {
            (Some(entity), _) => format!("{} {entity}", namer.at),
            (None, Tie::Names) => namer.at.to_string(),
            (None, Tie::GoesWith) => format!("with {}", namer.at),
        })
        .collect()
}

#[test]
fn each_of_several_entities_a_field_names_is_looked_for() {
    let made = Made::of_a_scene(
        r#"
[flat]
high = 9.0

[entities.miller]
place.at = [1.0, 0.0, 0.0]

[entities.eyes]
view = {}
pans.follows = "miller\nhelper"
"#,
        &[],
    );

    assert_eq!(
        made.told(),
        ["scenes/mill.toml:12: eyes: pans.follows names helper, and no entity is called that"]
    );
}

#[test]
fn what_is_named_and_not_there_is_told_with_its_line_and_whose_it_is() {
    let made = Made::of_a_scene(
        r#"
[sky]
picture = "skies/noon.hdr"

[entities.wheel]
model.file = "models/wheel.glb"
model.wears = '''
models/oak.toml
rim: models/iron.toml
'''
sound.file = """creak.ogg
groan.ogg"""

[entities.miller]
model.file = "models/figure.glb"
motion.clip = "walk"
motion.next = "yawn"
gaze.at = "nobody"

[entities.sign]
words.key = "mill.title"

[entities.notice]
words = { key = "mill.closed", says = "Closed" }

[entities.sack]
from = "prefabs/sack.toml"

[entities."sack/rope"]
model.file = "models/box.glb"
"#,
        &[
            ("models/figure.glb", &Plain::Figure.as_glb()),
            ("models/box.glb", &Plain::Box.as_glb()),
            ("words/en.toml", WORDS.as_bytes()),
            (
                "prefabs/sack.toml",
                scene("\n[entities.cloth]\nmodel.file = \"models/box.glb\"\n").as_bytes(),
            ),
        ],
    );

    let uses = made.checked();

    assert_eq!(
        said(&uses.found),
        [
            "scenes/mill.toml:5: skies/noon.hdr is named and is not there",
            "scenes/mill.toml:8: wheel: models/wheel.glb is named and is not there",
            "scenes/mill.toml:10: wheel: models/oak.toml is named and is not there",
            "scenes/mill.toml:11: wheel: models/iron.toml is named and is not there",
            "scenes/mill.toml:13: wheel: creak.ogg is named and is not there",
            "scenes/mill.toml:14: wheel: groan.ogg is named and is not there",
            "scenes/mill.toml:19: miller: yawn is no clip of models/figure.glb",
            "scenes/mill.toml:20: miller: gaze.at names nobody, and no entity is called that",
            "scenes/mill.toml:26: notice: mill.closed is a key of words that no table has",
            "scenes/mill.toml:31: sack/rope: sack/rope is changed here and is not in what is placed here",
        ]
    );
    assert_eq!(uses.how_many_are_broken(), uses.found.len());
}

#[test]
fn what_other_files_than_scenes_name_and_is_not_there_is_told_with_its_line() {
    let made = Made::of_a_scene(
        r#"
[entities.wheel]
model.file = "models/wheel.gltf"
model.wears = "models/oak.toml"
script.file = "scripts/turns.rhai"
effect.file = "effects/dust.toml"
"#,
        &[
            (
                "models/wheel.gltf",
                br#"{"asset":{"version":"2.0"},"images":[{"uri":"rim.png"}]}"#,
            ),
            (
                "models/oak.toml",
                b"laurus = \"material\"\nversion = 1\n\ncolour_picture = \"grain.webp\"\ncode = \"oak.slang\"\n",
            ),
            (
                "models/oak.slang",
                b"import laurus;\nimport rings;\n",
            ),
            (
                "effects/dust.toml",
                b"laurus = \"effect\"\nversion = 1\n",
            ),
            (
                "scripts/turns.rhai",
                b"use \"gears.rhai\";\n\nfn starts() {\n    go_to(\"end.toml\");\n}\n",
            ),
            (
                "project.toml",
                format!("{PROJECT}waiting = \"wait.webp\"\npacks = [\"trees\"]\n").as_bytes(),
            ),
        ],
    );

    assert_eq!(
        made.told(),
        [
            "models/oak.slang:2: rings is named and is not there",
            "models/oak.toml:4: grain.webp is named and is not there",
            "models/wheel.gltf: models/rim.png is named and is not there",
            "project.toml:8: wait.webp is named and is not there",
            "project.toml:9: the pack trees is used and is not there",
            "scripts/turns.rhai:1: gears.rhai is named and is not there",
            "scripts/turns.rhai:4: end.toml is named and is not there",
        ]
    );
}

#[test]
fn what_does_not_read_is_told_with_why_on_one_line() {
    let named = r#"
[entities.all]
model.file = "bent.glb"
sound.file = "bent.ogg"
sprite.picture = "bent.png"
script.file = "bent.rhai"
model.wears = "bent-material.toml"

[entities.placed]
from = "bent-scene.toml"

[entities.other]
from = "of-no-kind.toml"
"#;
    let made = Made::of_a_scene(
        named,
        &[
            ("bent.glb", b"no model"),
            ("bent.ogg", b"no sound"),
            ("bent.png", b"no picture"),
            ("bent.rhai", b"fn starts() {\n    let a = ;\n}\n"),
            (
                "bent-material.toml",
                b"laurus = \"material\"\nversion = 1\n\ncolour = \"red\"\n",
            ),
            (
                "bent-scene.toml",
                b"laurus = \"scene\"\nversion = 1\n\n[entities.lamp]\nlamp.lumens = \"many\"\n",
            ),
            ("of-no-kind.toml", b"a = 1\n"),
            (
                "words/en.toml",
                b"laurus = \"words\"\nversion = 1\nopen = [\n",
            ),
        ],
    );

    let uses = made.checked();
    let files: Vec<(String, Option<usize>)> = uses
        .found
        .iter()
        .filter(|found| matches!(found.is, Finding::DoesNotRead { .. }))
        .map(|found| (found.at.file.clone(), found.at.line))
        .collect();

    assert_eq!(
        files,
        [
            ("bent-material.toml".to_owned(), None),
            ("bent-scene.toml".to_owned(), Some(4)),
            ("bent.glb".to_owned(), None),
            ("bent.ogg".to_owned(), None),
            ("bent.png".to_owned(), None),
            ("bent.rhai".to_owned(), Some(2)),
            ("of-no-kind.toml".to_owned(), None),
            ("words/en.toml".to_owned(), Some(3)),
        ]
    );
    assert_eq!(uses.how_many_are_broken(), files.len());
    assert!(
        said(&uses.found).iter().all(|line| !line.contains('\n')),
        "{:?}",
        said(&uses.found)
    );
}

#[test]
fn what_nothing_names_is_told_and_fails_no_check() {
    let made = Made::of_a_scene(
        "\n[entities.speaker]\nscript.file = \"scripts/says.rhai\"\n",
        &[
            (
                "scripts/says.rhai",
                b"// \"remarked.ogg\"\nfn starts() {\n    play(\"sounds/\" + 1 + \".ogg\", me.place.at, 60.0);\n}\n",
            ),
            ("sounds/1.ogg", &wave(PLAYED, 8)),
            ("sounds/remarked.wav", &wave(PLAYED, 8)),
            ("models/box.glb", &Plain::Box.as_glb()),
            ("scenes/attic.toml", scene("").as_bytes()),
            ("scripts/old.rhai", b"fn starts() {}\n"),
            ("tests/mill.rhai", b"fn it_turns() {}\n"),
            ("tests/turns.tape", b""),
            ("tests/spare.wav", &wave(PLAYED, 8)),
            (
                "models/oak.toml",
                b"laurus = \"material\"\nversion = 1\nafter = \"models/oak.toml\"\n",
            ),
        ],
    );

    let uses = made.checked();

    assert_eq!(
        said(&uses.found),
        [
            "models/box.glb: nothing names it",
            "models/oak.toml: nothing names it",
            "scenes/attic.toml: nothing names it",
            "scripts/old.rhai: nothing names it",
            "sounds/1.ogg: nothing names it",
            "sounds/remarked.wav: nothing names it",
            "tests/spare.wav: nothing names it",
        ]
    );
    assert_eq!(uses.how_many_are_broken(), 0);
}

#[test]
fn what_is_larger_than_it_need_be_is_told_only_where_it_is_so_for_certain() {
    let loud = wave(PLAYED, 40_000);
    let made = Made::of_a_scene(
        r#"
[entities.a]
sound.file = "sounds/fast.wav"

[entities.b]
sound.file = "sounds/one.wav"

[entities.c]
sound.file = "sounds/two.wav"

[entities.d]
sound.file = "sounds/short-one.wav"

[entities.e]
sound.file = "sounds/short-two.wav"

[entities.f]
spot.picture = "gels/leaves.webp"

[entities.g]
spot.picture = "gels/shown.webp"
sprite.picture = "gels/shown.webp"
"#,
        &[
            ("sounds/fast.wav", &wave(96_000, 8)),
            ("sounds/one.wav", &loud),
            ("sounds/two.wav", &loud),
            ("sounds/short-one.wav", &wave(PLAYED, 8)),
            ("sounds/short-two.wav", &wave(PLAYED, 8)),
            ("gels/leaves.webp", &picture(4096)),
            ("gels/shown.webp", &picture(4095)),
        ],
    );

    let uses = made.checked();

    assert_eq!(
        said(&uses.found),
        [
            "gels/leaves.webp: is 4096 pixels along its longer side, and where it is named no more than 2048 are shown",
            "sounds/fast.wav: is recorded at 96000 samples a second, and 48000 are played",
            "sounds/two.wav: holds the same 80044 bytes as sounds/one.wav",
        ]
    );
    assert_eq!(uses.how_many_are_broken(), 0);
}

#[test]
fn what_goes_along_with_a_file_that_is_named_is_not_told_to_be_named_by_nothing() {
    let made = Made::of_a_scene(
        r#"
[entities.wheel]
model.file = "models/wheel.gltf"
sound.file = "voices/miller.ogg"

[entities.figure]
model.file = "models/figure.glb"
motion.clip = "bows"
"#,
        &[
            (
                "models/wheel.gltf",
                br#"{"asset":{"version":"2.0"},"images":[{"uri":"textures/rim%20red.webp"}]}"#,
            ),
            ("models/textures/rim red.webp", &picture(16)),
            ("models/figure.glb", &Plain::Figure.as_glb()),
            (
                "models/figure.clips/bows.toml",
                b"laurus = \"clip\"\nversion = 1\nlasts = 1.0\n",
            ),
            ("voices/miller.ogg", &wave(PLAYED, 8)),
            ("voices/miller.de.ogg", &wave(PLAYED, 8)),
            ("voices/miller.vtt", b"WEBVTT\n"),
            ("voices/miller.pl.vtt", b"WEBVTT\n"),
            ("words/en.toml", WORDS.as_bytes()),
            ("README.md", b"What this is.\n"),
            ("LICENCE.txt", b"Take it.\n"),
            (".cache/held.ogg", b"hidden"),
            ("definitions/laurus.d.rhai", b"fn starts() {}\n"),
            ("within/project.toml", PROJECT.as_bytes()),
            ("within/scenes/other.toml", scene("").as_bytes()),
        ],
    );
    let uses = made.checked();

    assert_eq!(said(&uses.found), <[String; 0]>::default());
    assert_eq!(
        namers(&uses, "voices/miller.de.ogg"),
        ["with voices/miller.ogg"]
    );
    assert_eq!(
        namers(&uses, "models/figure.clips/bows.toml"),
        ["with models/figure.glb"]
    );
}

#[test]
fn what_a_pack_laid_over_holds_is_there_and_none_of_it_is_told_to_be_unused() {
    let made = Made::of_a_scene(
        "\n[entities.box]\nmodel.file = \"packs/shapes/box.glb\"\n",
        &[(
            "project.toml",
            format!("{PROJECT}packs = [\"shapes\"]\n").as_bytes(),
        )],
    );
    let shapes = made.scratch.path("shapes");

    fs::create_dir_all(&shapes).expect("a folder");
    fs::create_dir_all(made.folder.join("packs")).expect("a folder");

    for (file, plain) in [("box.glb", Plain::Box), ("ball.glb", Plain::Ball)] {
        fs::write(shapes.join(file), plain.as_glb()).expect("a model");
    }

    for name in ["shapes", "spare"] {
        pack_made(
            &shapes,
            Some(name),
            Some(&made.folder.join(format!("packs/{name}.laurus"))),
            &made.scratch.folders(),
        )
        .expect("a pack");
    }

    assert_eq!(made.told(), ["packs/spare.laurus: nothing names it"]);
}

#[test]
fn what_a_prefab_names_around_itself_is_looked_for_wherever_it_is_placed() {
    let door = scene(
        r#"
[entities.leaf]
gaze.at = "keeper"

[entities.bell]
gaze.at = "nowhere"
"#,
    );
    let made = Made::of_a_scene(
        "\n[entities.door]\nfrom = \"prefabs/door.toml\"\n\n[entities.keeper]\n",
        &[
            ("prefabs/door.toml", door.as_bytes()),
            (
                "scenes/attic.toml",
                scene("\n[entities.door]\nfrom = \"prefabs/door.toml\"\n").as_bytes(),
            ),
        ],
    );

    assert_eq!(
        made.told(),
        [
            "prefabs/door.toml:8: bell: gaze.at names nowhere, and no entity is called that",
            "scenes/attic.toml: nothing names it",
        ]
    );
}

#[test]
fn clips_are_looked_for_in_the_model_a_layer_or_an_act_plays_them_over() {
    let made = Made::of_a_scene(
        r#"
[entities.figure]
model.file = "models/figure.glb"
motion.clip = "gaits"

[entities.waves]
parent = "figure"
motion.clip = "walk"
over = { from = "hums" }

[entities.gait]
parent = "figure"
gait = { of = "gaits", clip = "walk" }

[entities.scene]
cutscene = {}

[entities.act]
parent = "scene"
act = { of = "figure", clip = "curtsies" }

[entities.sits]
parent = "figure"
landing = { clip = "sits-down" }

[entities.lone]
motion.clip = "of-no-model"
"#,
        &[("models/figure.glb", &Plain::Figure.as_glb())],
    );

    assert_eq!(
        made.told(),
        [
            "scenes/mill.toml:11: waves: hums is no clip of models/figure.glb",
            "scenes/mill.toml:22: act: curtsies is no clip of models/figure.glb",
            "scenes/mill.toml:26: sits: sits-down is no clip of models/figure.glb",
        ]
    );
}

#[test]
fn who_names_a_file_or_anything_in_a_folder_is_said_with_their_lines() {
    let made = Made::of_a_scene(
        r#"
[entities.wheel]
model.file = "models/box.glb"
model.wears = "models/oak.toml"
script.file = "scripts/turns.rhai"
script.crate_file = "models/box.glb"
"#,
        &[
            ("models/box.glb", &Plain::Box.as_glb()),
            (
                "models/oak.toml",
                b"laurus = \"material\"\nversion = 1\ncolour_picture = \"models/grain.webp\"\n",
            ),
            ("models/grain.webp", &picture(16)),
            (
                "scripts/turns.rhai",
                b"const BOX = \"models/box.glb\";\nfn starts() {}\n",
            ),
        ],
    );
    let uses = made.checked();

    assert_eq!(
        namers(&uses, "models/box.glb"),
        [
            "scenes/mill.toml:5 wheel",
            "scenes/mill.toml:8 wheel",
            "scripts/turns.rhai:1"
        ]
    );
    assert_eq!(namers(&uses, "models/grain.webp"), ["models/oak.toml:3"]);
    assert_eq!(
        namers(&uses, "models"),
        [
            "scenes/mill.toml:5 wheel",
            "scenes/mill.toml:6 wheel",
            "scenes/mill.toml:8 wheel",
            "scripts/turns.rhai:1"
        ]
    );
    assert!(namers(&uses, "model").is_empty());

    let of_all_that_goes: Vec<String> = uses
        .who_names(&["models", "scenes", "scripts"])
        .into_iter()
        .map(ToString::to_string)
        .collect();

    assert_eq!(of_all_that_goes, ["project.toml:4"]);
}

#[test]
fn a_lone_scene_is_checked_with_all_it_reaches_and_nothing_else() {
    let made = Made::with(&[
        (
            "scenes/mill.toml",
            scene("\n[entities.a]\nfrom = \"prefabs/a.toml\"\n").as_bytes(),
        ),
        (
            "prefabs/a.toml",
            scene("\n[entities.box]\nmodel.file = \"models/gone.glb\"\n").as_bytes(),
        ),
        (
            "scenes/other.toml",
            scene("\n[entities.box]\nmodel.file = \"models/lost.glb\"\n").as_bytes(),
        ),
    ]);

    let uses = made.checked_at(&made.folder.join("scenes/mill.toml"));

    assert_eq!(
        said(&uses.found),
        ["prefabs/a.toml:5: box: models/gone.glb is named and is not there"]
    );
}

#[test]
fn a_scene_in_no_project_is_checked_beside_its_own_folder() {
    let made = Made::empty();

    made.write(
        "lone.toml",
        scene("\n[entities.a]\nmodel.file = \"box.glb\"\nsound.file = \"hum.ogg\"\n").as_bytes(),
    );
    made.write("box.glb", &Plain::Box.as_glb());

    assert_eq!(
        said(&made.checked_at(&made.folder.join("lone.toml")).found),
        ["lone.toml:6: a: hum.ogg is named and is not there"]
    );
    assert!(Uses::of(&made.folder.join("none.toml"), &made.scratch.folders()).is_err());
}

fn sources_that_are_fetched_apart(found: &Found) -> bool {
    const FETCHED_APART: [&str; 4] = ["bistro/", "NewSponza/", "Sponza/", "valley/"];

    matches!(
        &found.is,
        Finding::NoSuchFile { file } if FETCHED_APART.iter().any(|kept| file.starts_with(kept))
    )
}

#[test]
fn nothing_in_the_scenes_of_this_repository_is_broken() {
    let scenes = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes");
    let scratch = Scratch::with_a_scene();
    let projects = fs::read_dir(&scenes)
        .expect("the scenes")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join("project.toml").is_file());

    let mut looked_at = 0;

    for place in projects.chain([scenes.clone()]) {
        let uses = Uses::of(&place, &scratch.folders()).expect("what uses what");
        let broken: Vec<Found> = uses
            .found
            .into_iter()
            .filter(|found| {
                let is_new_to_say = matches!(
                    found.is,
                    Finding::NoEntitySeemsSought { .. } | Finding::NotKnownUntilCooked
                );

                (found.is.is_broken() || is_new_to_say) && !sources_that_are_fetched_apart(found)
            })
            .collect();

        assert!(
            broken.is_empty(),
            "{}: {:#?}",
            place.display(),
            said(&broken)
        );

        looked_at += 1;
    }

    assert!(looked_at > 4);
}

const A_READER: &str = "fn begins() {\n    let rows = table_of(\"rows.toml\");\n}\n";
const ROWS: &str = r#"guard = "models/box.glb"
next = "more.toml"
words = "not a file, nor a name."
bare = "models/nowhere.glb"

[miller]
model.file = "models/gone.glb"
"#;
const MORE_ROWS: &str = r#"back = "rows.toml"

[[waves]]
sound.file = """groan.ogg
lost.ogg"""
"#;
const WEARS_A_SCRIPT: &str = "\n[entities.clerk]\nscript.file = \"reads.rhai\"\n";

fn the_figure_and_its_clips(clips: &[(&str, &str)]) -> Made {
    let made = Made::of_a_scene(
        "\n[entities.miller]\nmodel.file = \"models/figure.glb\"\n",
        &[("models/figure.glb", &Plain::Figure.as_glb())],
    );

    for (name, text) in clips {
        made.write(&format!("models/figure.clips/{name}.toml"), text.as_bytes());
    }

    made
}

fn clip(said: &str) -> String {
    format!("laurus = \"clip\"\nversion = 1\n{said}")
}

impl Made {
    fn cooked(&self) {
        let cooked = cooked_ahead(&self.folder, &self.scratch.folders(), |_| {}).expect("cooked");

        assert_eq!(cooked.failed, 0);
    }
}

#[test]
fn what_a_table_a_script_reads_names_is_used_and_is_missed_only_where_a_field_holds_it() {
    let made = Made::of_a_scene(
        WEARS_A_SCRIPT,
        &[
            ("scenes/reads.rhai", A_READER.as_bytes()),
            ("scenes/rows.toml", ROWS.as_bytes()),
            ("scenes/more.toml", MORE_ROWS.as_bytes()),
            ("models/box.glb", &Plain::Box.as_glb()),
            ("sounds/groan.ogg", b"a groan"),
            ("scenes/groan.ogg", b"a groan"),
        ],
    );

    let uses = made.checked();
    let broken: Vec<String> = said(&uses.found)
        .into_iter()
        .filter(|said| said.ends_with("is not there"))
        .collect();

    assert_eq!(
        broken,
        [
            "scenes/more.toml:5: lost.ogg is named at waves.0.sound.file and is not there",
            "scenes/rows.toml:7: models/gone.glb is named at miller.model.file and is not there",
        ]
    );
    assert_eq!(namers(&uses, "models/box.glb"), ["scenes/rows.toml:1"]);
    assert_eq!(namers(&uses, "scenes/groan.ogg"), ["scenes/more.toml:4"]);
    assert_eq!(
        namers(&uses, "scenes/rows.toml"),
        ["scenes/more.toml:1", "scenes/reads.rhai:2"]
    );
}

#[test]
fn a_table_nothing_reads_names_nothing_that_is_missed() {
    let made = Made::of_a_scene("", &[("scenes/rows.toml", ROWS.as_bytes())]);

    let told = made.told();

    assert!(
        !told.iter().any(|said| said.ends_with("is not there")),
        "{told:#?}"
    );
}

#[test]
fn a_made_clip_is_checked_for_the_clip_it_is_made_of_and_the_joints_it_names_once_cooked() {
    let made = the_figure_and_its_clips(&[
        (
            "leans",
            &clip(
                "lasts = 1.0\ntravels = \"nose\"\n\n[pairs]\n\"left arm\" = \"right wing\"\n\n[joints.tail]\nturn = \"0 0 0 0\"\n",
            ),
        ),
        ("hops", &clip("from = { clip = \"moonwalk\" }\n")),
        (
            "walks",
            &clip("from = { clip = \"walk\" }\n\n[joints.\"left arm\"]\nturn = \"0 0 0 0\"\n"),
        ),
        (
            "borrows",
            &clip("from = { file = \"models/box.glb\", clip = \"walk\" }\n"),
        ),
    ]);

    made.write("models/box.glb", &Plain::Box.as_glb());

    let before = made.told();

    assert!(
        before.iter().any(|said| said
            == "models/figure.glb: what clips and joints it has is not known until it is cooked"),
        "{before:#?}"
    );
    assert!(
        !before.iter().any(|said| said.contains("no joint")),
        "{before:#?}"
    );
    assert!(
        before.contains(
            &"models/figure.clips/hops.toml:3: moonwalk is no clip of models/figure.glb".to_owned()
        ),
        "{before:#?}"
    );
    assert!(
        before.contains(
            &"models/figure.clips/borrows.toml:3: walk is no clip of models/box.glb".to_owned()
        ),
        "{before:#?}"
    );

    made.cooked();

    let uses = made.checked();
    let of_joints: Vec<String> = said(&uses.found)
        .into_iter()
        .filter(|said| said.contains("no joint") || said.contains("until it is cooked"))
        .collect();

    assert_eq!(
        of_joints,
        [
            "models/figure.clips/leans.toml:4: nose is no joint of models/figure.glb",
            "models/figure.clips/leans.toml:7: right wing is no joint of models/figure.glb",
            "models/figure.clips/leans.toml:9: tail is no joint of models/figure.glb",
        ]
    );
}

#[test]
fn the_clips_of_an_fbx_are_told_to_be_unknown_until_it_is_cooked_and_checked_after() {
    let made = Made::of_a_scene(
        r#"
[entities.miller]
model.file = "models/moves.fbx"
motion.clip = "Walk"
motion.next = "Leap"

[entities.other]
model.file = "models/moves.fbx"
motion.clip = "Fly"
"#,
        &[(
            "models/moves.fbx",
            include_bytes!("../../laurus-asset/tests/brought/moves.fbx"),
        )],
    );

    let before = made.checked();

    assert_eq!(
        before.how_many_are_broken(),
        0,
        "{:#?}",
        said(&before.found)
    );
    assert_eq!(
        said(&before.found)
            .into_iter()
            .filter(|said| said.contains("cooked"))
            .collect::<Vec<_>>(),
        ["models/moves.fbx: what clips and joints it has is not known until it is cooked"]
    );

    made.cooked();

    let after: Vec<String> = made
        .told()
        .into_iter()
        .filter(|said| said.contains("clip"))
        .collect();

    assert_eq!(
        after,
        [
            "scenes/mill.toml:7: miller: Leap is no clip of models/moves.fbx",
            "scenes/mill.toml:11: other: Fly is no clip of models/moves.fbx",
        ]
    );
}

fn sought(script: &str, more: &[(&str, &[u8])]) -> Vec<String> {
    let scene = "\n[entities.clerk]\nscript.file = \"reads.rhai\"\n\n[entities.lamp]\nplace = {}\nknown_as = { names = [\"light\"] }\n\n[entities.sack]\nfrom = \"prefabs/sack.toml\"\n";
    let made = Made::of_a_scene(
        scene,
        &[
            ("scenes/reads.rhai", script.as_bytes()),
            (
                "prefabs/sack.toml",
                self::scene("\n[entities.cloth]\nplace = {}\n").as_bytes(),
            ),
        ],
    );

    for (file, bytes) in more {
        made.write(file, bytes);
    }

    made.told()
        .into_iter()
        .filter(|said| said.contains("find asks for"))
        .collect()
}

#[test]
fn an_id_a_worn_script_finds_that_nothing_is_called_is_told_and_fails_no_check() {
    let script = "fn begins() {\n    find(\"lamp\");\n    find(\"light\");\n    find(\"cloth\");\n    find(\"sack/cloth\");\n    find(\"marker\");\n    find(\"made-3\");\n    make(\"marker\");\n    find(\"lampp\");\n}\n";

    let told = sought(script, &[]);

    assert_eq!(
        told,
        ["scenes/reads.rhai:9: find asks for lampp, and no entity seems to be called that"]
    );
}

#[test]
fn an_id_is_left_alone_where_it_may_be_worked_out_or_the_script_is_worn_by_nothing() {
    let worked_out =
        "fn begins() {\n    let n = 1;\n    make(`ball-${n}`);\n    find(\"lampp\");\n}\n";
    let brought = "fn begins() {\n    let file = \"x.toml\";\n    bring(file, vec(0, 0, 0));\n    find(\"lampp\");\n}\n";
    let unworn = "fn begins() {\n    find(\"lampp\");\n}\n";

    assert!(sought(worked_out, &[]).is_empty());
    assert!(sought(brought, &[]).is_empty());
    assert!(
        sought(
            "fn begins() {}\n",
            &[("scenes/spare.rhai", unworn.as_bytes())]
        )
        .is_empty()
    );
}

#[test]
fn a_name_a_mind_watches_all_of_is_told_where_no_entity_is_known_as_it() {
    let made = Made::of_a_scene(
        r#"
[entities.guard]
mind.watches_all = "thief"

[entities.porter]
mind.watches_all = "nobody"

[entities.burglar]
known_as.names = ["thief"]
"#,
        &[],
    );

    let told = made.told();

    assert!(
        told.contains(
            &"scenes/mill.toml:8: porter: mind.watches_all names nobody, and no entity is known as that"
                .to_owned()
        ),
        "{told:#?}"
    );
    assert!(!told.iter().any(|said| said.contains("names thief")));
}
