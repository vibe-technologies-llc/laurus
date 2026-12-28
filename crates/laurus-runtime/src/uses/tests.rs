use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    fs,
    path::Path,
};

use laurus_asset::Plain;
use laurus_fuzz::Scratch;
use laurus_scene::{Material, Part as _};

use super::{Finding, Uses};
use crate::{
    cooked_ahead,
    gathered::Gathered,
    named::{FIELDS, NamedAs},
    project::Opened,
    stage::Folders,
};

const fn ends_in(takes: NamedAs) -> &'static str {
    match takes {
        NamedAs::Model => "glb",
        NamedAs::Sound => "ogg",
        NamedAs::Script => "rhai",
        NamedAs::Picture => "png",
        NamedAs::Video => "webm",
        NamedAs::Font => "ttf",
        NamedAs::Sky => "exr",
        NamedAs::Table => "cube",
        NamedAs::Profile => "ies",
        NamedAs::Material | NamedAs::Effect | NamedAs::Story => "toml",
        NamedAs::Shader => "slang",
    }
}

const A_TALK: &str = r#"laurus = "story"
version = 1
cast = "people.toml"
begins = "greets"

[nodes.greets]
is = "talk"
to = "weighs"
lines = [{ who = "mira", key = "talk.greets", says = "Hello", voice = "said.ogg" }]

[nodes.weighs]
is = "if"
when = "gold ~ 3"
to = "gone"
otherwise = "leaves"

[nodes.leaves]
is = "jump"
file = "farewell.toml"
"#;
const PEOPLE: &str = r#"laurus = "cast"
version = 1

[people.mira]
key = "people.mira"
portrait = "face.png"
moods = { glad = "glad.png" }
"#;

#[test]
fn an_export_and_a_check_miss_the_same_files_in_every_field_that_names_one() {
    let mut of_parts: BTreeMap<&str, String> = BTreeMap::new();
    let mut names = BTreeSet::new();

    for of in FIELDS {
        let file = format!("{}-{}.{}", of.part, of.field, ends_in(of.takes));

        writeln!(
            of_parts.entry(of.part).or_default(),
            "{} = \"{file}\"",
            of.field
        )
        .expect("a line");
        names.insert(file);
    }

    let of_a_material = of_parts.remove(Material::NAME).expect("fields");
    let mut scene = "laurus = \"scene\"\nversion = 1\n".to_owned();

    for (part, fields) in &of_parts {
        writeln!(scene, "\n[entities.of-{part}.{part}]\n{fields}").expect("a part");
    }

    scene.push_str(
        "\n[entities.lane]\nlane = { sets = \"picture.file\", keys = '0 \"set.png\"' }\n\
         \n[entities.scripted]\nscript.file = \"turns.rhai\"\n\
         \n[entities.dressed]\nmodel.wears = \"seat: worn.toml\"\n\
         \n[entities.talks]\nstory.file = \"talk.toml\"\n",
    );
    names.extend(
        [
            "set.png",
            "played.ogg",
            "said.ogg",
            "farewell.toml",
            "face.png",
            "glad.png",
        ]
        .map(str::to_owned),
    );

    let scratch = Scratch::made();
    let project = scratch.path("project");
    let sources = scratch.path("sources");

    fs::create_dir_all(project.join("scenes")).expect("a folder");

    scratch.write(
        "project/project.toml",
        b"laurus = \"project\"\nversion = 2\nname = \"Mill\"\nopens = \"scenes/mill.toml\"\n",
    );
    scratch.write("project/scenes/mill.toml", scene.as_bytes());
    scratch.write(
        "project/worn.toml",
        format!("laurus = \"material\"\nversion = 1\n{of_a_material}").as_bytes(),
    );
    scratch.write(
        "project/turns.rhai",
        b"fn starts() {\n    play(\"played.ogg\", me.place.at, 60.0);\n}\n",
    );

    scratch.write("project/talk.toml", A_TALK.as_bytes());
    scratch.write("project/people.toml", PEOPLE.as_bytes());

    let opened = Opened::at(&project).expect("a project");
    let exported = Gathered::of(&opened, &sources, None).expect("what an export takes");
    let checked = missed(&project, &sources);

    assert_eq!(checked, names);
    assert_eq!(exported.missing, names);
}

pub fn folders_with(sources: &Path) -> Folders {
    let beside = |name: &str| sources.join(name);

    Folders {
        sources: sources.to_owned(),
        library: beside("library"),
        settings: beside("settings"),
        saves: beside("saves"),
        upscalers: beside("upscalers"),
        packs: beside("packs"),
    }
}

fn missed(project: &Path, sources: &Path) -> BTreeSet<String> {
    Uses::of(project, &folders_with(sources))
        .expect("what uses what")
        .found
        .into_iter()
        .filter_map(|found| match found.is {
            Finding::NoSuchFile { file } => Some(file),
            _ => None,
        })
        .collect()
}

#[test]
fn a_story_is_checked_for_where_it_leads_what_it_weighs_and_the_words_it_names() {
    let scratch = Scratch::made();
    let project = scratch.path("project");
    let sources = scratch.path("sources");

    fs::create_dir_all(project.join("words")).expect("a folder");

    scratch.write(
        "project/project.toml",
        b"laurus = \"project\"\nversion = 2\nname = \"Mill\"\nopens = \"mill.toml\"\n",
    );
    scratch.write(
        "project/mill.toml",
        b"laurus = \"scene\"\nversion = 1\n[entities.talks]\nstory.file = \"talk.toml\"\n",
    );
    scratch.write(
        "project/words/en.toml",
        b"laurus = \"words\"\nversion = 1\n[people]\nmira = \"Mira\"\n",
    );
    scratch.write("project/talk.toml", A_TALK.as_bytes());
    scratch.write("project/people.toml", PEOPLE.as_bytes());

    let of_the_talk: Vec<String> = Uses::of(&project, &folders_with(&sources))
        .expect("what uses what")
        .found
        .iter()
        .filter(|found| !matches!(found.is, Finding::NoSuchFile { .. }))
        .map(ToString::to_string)
        .collect();

    assert_eq!(
        of_the_talk,
        [
            "talk.toml:9: greets: talk.greets is a key of words that no table has",
            "talk.toml:11: does not read: weighs leads to gone, which is not in the story",
            "talk.toml:13: does not read: the condition gold ~ 3 is never met: gold ~ 3 is no value, not and a value, nor a value, a comparison and a number",
        ]
    );
}

#[test]
fn marks_that_are_not_understood_are_found_in_a_scene_and_in_its_tables() {
    let scratch = Scratch::made();
    let project = scratch.path("project");
    let sources = scratch.path("sources");

    fs::create_dir_all(project.join("words")).expect("a folder");

    scratch.write(
        "project/project.toml",
        b"laurus = \"project\"\nversion = 2\nname = \"Mill\"\nopens = \"mill.toml\"\n",
    );
    scratch.write(
        "project/mill.toml",
        br#"laurus = "scene"
version = 1

[entities.sign]
words = { says = "<c warn>Stop</c> <blink>now</blink>", marked = true, colours = "warn = [1, 0, 0]" }

[entities.gate]
words = { key = "gate", marked = true, colours = "warn = 7" }

[entities.plain]
words.says = "<blink>as it is</blink>"
"#,
    );
    scratch.write(
        "project/words/en.toml",
        b"laurus = \"words\"\nversion = 1\ngate = \"<b>Gate</i>\"\n",
    );

    let found: Vec<String> = Uses::of(&project, &folders_with(&sources))
        .expect("what uses what")
        .found
        .iter()
        .filter(|found| !matches!(found.is, Finding::NoSuchFile { .. }))
        .map(ToString::to_string)
        .collect();

    assert_eq!(
        found,
        [
            "mill.toml:5: sign: </blink> is no mark of words that is understood and is shown as it is written",
            "mill.toml:5: sign: <blink> is no mark of words that is understood and is shown as it is written",
            "mill.toml:8: gate: </i> is no mark of words that is understood and is shown as it is written, in gate in en",
            "mill.toml:8: gate: the colours of marked words do not read: at most 16, a line each, as warn = [1, 0.4, 0.2]",
        ]
    );
}

#[test]
fn a_colour_meant_by_a_name_no_entity_has_is_found() {
    let scratch = Scratch::made();
    let project = scratch.path("project");
    let sources = scratch.path("sources");

    fs::create_dir_all(&project).expect("a folder");

    scratch.write(
        "project/project.toml",
        b"laurus = \"project\"\nversion = 2\nname = \"Mill\"\nopens = \"mill.toml\"\n",
    );
    scratch.write(
        "project/mill.toml",
        b"laurus = \"scene\"\nversion = 1\n[entities.beacon]\ndecal = { means = \"dangre\" }\n",
    );

    let found: Vec<String> = Uses::of(&project, &folders_with(&sources))
        .expect("what uses what")
        .found
        .iter()
        .map(ToString::to_string)
        .collect();

    assert!(
        found.iter().any(|found| found.contains("dangre")),
        "{found:?}"
    );
}

#[test]
fn a_colour_meant_by_what_says_no_colour_is_found() {
    let scratch = Scratch::made();
    let project = scratch.path("project");
    let sources = scratch.path("sources");

    fs::create_dir_all(&project).expect("a folder");

    scratch.write(
        "project/project.toml",
        b"laurus = \"project\"\nversion = 2\nname = \"Mill\"\nopens = \"mill.toml\"\n",
    );
    scratch.write(
        "project/mill.toml",
        br#"laurus = "scene"
version = 1
[entities.danger]
style = {}
words = { colour = [1.0, 0.0, 0.0] }
[entities.worse]
style = { rests_on = "danger" }
[entities.plate]
style = {}
[entities.post]
place = {}
[entities.painted]
decal = { means = "danger" }
[entities.rested]
decal = { means = "worse" }
[entities.blank]
decal = { means = "plate" }
[entities.styleless]
lamp = { means = "post" }
"#,
    );

    let uses = Uses::of(&project, &folders_with(&sources)).expect("what uses what");
    let found: Vec<String> = uses.found.iter().map(ToString::to_string).collect();

    assert_eq!(
        found,
        [
            "mill.toml:17: blank: decal.means names plate, which says no colour, so the written one stays",
            "mill.toml:19: styleless: lamp.means names post, which says no colour, so the written one stays",
        ]
    );
    assert_eq!(uses.how_many_are_broken(), 2);
}

#[test]
fn a_model_ground_or_basin_meaning_nothing_that_says_a_colour_is_found() {
    let scratch = Scratch::made();
    let project = scratch.path("project");
    let sources = scratch.path("sources");

    fs::create_dir_all(&project).expect("a folder");

    scratch.write(
        "project/project.toml",
        b"laurus = \"project\"\nversion = 2\nname = \"Mill\"\nopens = \"mill.toml\"\n",
    );
    scratch.write(
        "project/mill.toml",
        br#"laurus = "scene"
version = 1
[entities.danger]
style = {}
words = { colour = [1.0, 0.0, 0.0] }
[entities.plate]
style = {}
[entities.thing]
model = { means = "plate" }
[entities.hill]
terrain = {}
[entities.turf]
parent = "hill"
ground = { means = "plate" }
[entities.tank]
basin = { means = "plate" }
[entities.good]
model = { means = "danger" }
"#,
    );

    let uses = Uses::of(&project, &folders_with(&sources)).expect("what uses what");
    let found: Vec<String> = uses.found.iter().map(ToString::to_string).collect();

    assert_eq!(
        found,
        [
            "mill.toml:9: thing: model.means names plate, which says no colour, so the written one stays",
            "mill.toml:14: turf: ground.means names plate, which says no colour, so the written one stays",
            "mill.toml:16: tank: basin.means names plate, which says no colour, so the written one stays",
        ]
    );
    assert_eq!(uses.how_many_are_broken(), 3);
}

const A_FIGURE: &str = r#"laurus = "figure"
version = 1

[pictures.sheet]
file = "drawn/person.png"

[joints.root]

[joints.arm]
under = "root"

[pieces.hand]
joints = ["arm"]
shows = { picture = "sheet" }

[pieces.hand.others.open]
picture = "sheet"
within = [0, 0, 4, 4]
"#;

const WAVES: &str = r#"laurus = "clip"
version = 1
lasts = 1.0

[joints.arm]
turn = "0 0 0 0"

[joints.leg]
turn = "0 0 0 0"

[pieces.hand]
shows = "0 \"open\"\n0.5 \"fist\"\n0.7 \"nothing\""

[pieces.tail]
order = "0 1"
"#;

#[test]
fn a_figure_is_checked_for_its_pictures_and_for_the_pieces_its_clips_and_scenes_name() {
    let scratch = Scratch::made();
    let project = scratch.path("project");
    let sources = scratch.path("sources");

    fs::create_dir_all(project.join("figures/person.clips")).expect("a folder");
    fs::create_dir_all(project.join("figures/drawn")).expect("a folder");

    scratch.write(
        "project/project.toml",
        b"laurus = \"project\"\nversion = 2\nname = \"Mill\"\nopens = \"mill.toml\"\n",
    );
    scratch.write(
        "project/mill.toml",
        b"laurus = \"scene\"\nversion = 1\n[entities.one]\nmodel.file = \"figures/person.figure\"\n\
          motion.clip = \"waves\"\nfigure.shows = \"hand: open\\nhand: claw\\nwing: open\"\n",
    );
    scratch.write("project/figures/person.figure", A_FIGURE.as_bytes());
    scratch.write("project/figures/person.clips/waves.toml", WAVES.as_bytes());

    let said = || -> Vec<String> {
        Uses::of(&project, &folders_with(&sources))
            .expect("what uses what")
            .found
            .iter()
            .map(ToString::to_string)
            .collect()
    };

    let missing = "figures/person.figure: figures/drawn/person.png is named and is not there";
    let lacking = [
        "figures/person.clips/waves.toml:8: leg is no joint of figures/person.figure",
        "figures/person.clips/waves.toml:11: fist is no picture of the piece hand of \
         figures/person.figure",
        "figures/person.clips/waves.toml:14: tail is no piece of figures/person.figure",
    ];

    let found = said();

    assert!(found.contains(&missing.to_owned()), "{found:#?}");

    for lacks in lacking {
        assert!(found.contains(&lacks.to_owned()), "{lacks}\n{found:#?}");
    }

    let of_the_scene: Vec<&String> = found
        .iter()
        .filter(|found| found.starts_with("mill.toml"))
        .collect();

    assert_eq!(of_the_scene.len(), 2, "{found:#?}");
    assert!(of_the_scene[0].contains("claw is no picture of the piece hand"));
    assert!(of_the_scene[1].contains("wing is no piece of figures/person.figure"));

    scratch.write("project/figures/drawn/person.png", b"\x89PNG\r\n\x1a\n");

    let opened = Opened::at(&project).expect("a project");
    let exported = Gathered::of(&opened, &sources, None).expect("what an export takes");

    assert!(exported.missing.is_empty(), "{:?}", exported.missing);
    assert!(!said().contains(&missing.to_owned()));
}

#[test]
fn a_shape_a_clip_keys_that_no_mesh_of_its_model_has_is_found() {
    let scratch = Scratch::made();
    let project = scratch.path("project");
    let sources = scratch.path("sources");

    fs::create_dir_all(project.join("face.clips")).expect("a folder");

    scratch.write(
        "project/project.toml",
        b"laurus = \"project\"\nversion = 2\nname = \"Mill\"\nopens = \"mill.toml\"\n",
    );
    scratch.write(
        "project/mill.toml",
        b"laurus = \"scene\"\nversion = 1\n[entities.one]\nmodel.file = \"face.glb\"\n",
    );
    scratch.write("project/face.glb", &Plain::Face.as_glb());
    scratch.write(
        "project/face.clips/grin.toml",
        b"laurus = \"clip\"\nversion = 1\nlasts = 1.0\n\n[shapes]\nsmile = \"0 1\"\n\
          wink = \"0 1\"\n",
    );

    let cooked = cooked_ahead(&project, &folders_with(&sources), |_| {}).expect("cooked");

    assert_eq!(cooked.failed, 0);

    let found: Vec<String> = Uses::of(&project, &folders_with(&sources))
        .expect("what uses what")
        .found
        .iter()
        .map(ToString::to_string)
        .collect();

    assert_eq!(
        found,
        ["face.clips/grin.toml:7: wink is no shape of face.glb"]
    );
}

#[test]
fn a_group_of_sounds_the_project_cannot_have_or_does_not_name_is_told_and_is_broken() {
    let scratch = Scratch::made();
    let project = scratch.path("project");
    let sources = scratch.path("sources");

    fs::create_dir_all(&project).expect("a folder");

    scratch.write(
        "project/project.toml",
        b"laurus = \"project\"\nversion = 2\nname = \"Mill\"\nopens = \"mill.toml\"\n\n[sound.groups]\nhorn = \"radio\"\nradio = \"voices\"\n",
    );
    scratch.write(
        "project/mill.toml",
        b"laurus = \"scene\"\nversion = 1\n\n[entities.line]\ntreats = { group = \"radio\" }\n\n[entities.all]\ntreats = { group = \"all\" }\n\n[entities.quiet]\ngives_way = { group = \"music\", to = \"horn\" }\n\n[entities.motor]\nsound = { group = \"engine\" }\n\n[entities.phone]\ntreats = { group = \"handset\" }\n\n[entities.film]\nvideo = { group = \"reel\" }\n",
    );
    scratch.write(
        "project/people.toml",
        b"laurus = \"cast\"\nversion = 1\n\n[people.mira]\ngroup = \"radio\"\n\n[people.tom]\ngroup = \"intercom\"\n",
    );

    let of_groups: Vec<(bool, String)> = Uses::of(&project, &folders_with(&sources))
        .expect("what uses what")
        .found
        .iter()
        .filter(|found| {
            matches!(
                found.is,
                Finding::NoSuchGroup { .. } | Finding::GroupLeftOut { .. }
            )
        })
        .map(|found| (found.is.is_broken(), found.to_string()))
        .collect();
    let told: Vec<&str> = of_groups.iter().map(|(_, said)| said.as_str()).collect();

    assert!(of_groups.iter().all(|(is_broken, _)| *is_broken));
    assert_eq!(
        told,
        [
            "mill.toml:11: quiet: gives_way.to names horn, and no group of sounds here is called that: it gives no way",
            "mill.toml:14: motor: sound.group names engine, and no group of sounds here is called that: what is heard in it counts as effects",
            "mill.toml:17: phone: treats.group names handset, and no group of sounds here is called that: it treats nothing",
            "mill.toml:20: film: video.group names reel, and no group of sounds here is called that: what is heard in it counts as cutscenes",
            "people.toml:8: tom: group names intercom, and no group of sounds here is called that: what is heard in it counts as voices",
            "project.toml:7: the group of sounds horn is left out: it is of radio, which is none of effects, music, voices, ambience, cutscenes",
        ]
    );
}

fn png_of(width: u32, height: u32, pixels: &[[u8; 4]]) -> Vec<u8> {
    let mut bytes = Vec::new();

    let mut encoder = png::Encoder::new(&mut bytes, width, height);

    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(pixels.as_flattened()))
        .expect("a png");

    bytes
}

#[test]
fn material_pictures_darker_or_brighter_than_real_or_half_metal_are_remarked_on() {
    let scratch = Scratch::made();
    let project = scratch.path("project");
    let sources = scratch.path("sources");

    fs::create_dir_all(&project).expect("a folder");

    let dark = [10, 10, 10, 255];
    let mid = [128, 128, 128, 255];
    let bright = [255, 255, 255, 255];

    scratch.write(
        "project/project.toml",
        b"laurus = \"project\"\nversion = 2\nname = \"Mill\"\nopens = \"mill.toml\"\n",
    );
    scratch.write("project/mill.toml", b"laurus = \"scene\"\nversion = 1\n");
    scratch.write(
        "project/too_dark.png",
        &png_of(4, 1, &[dark, dark, dark, mid]),
    );
    scratch.write(
        "project/too_bright.png",
        &png_of(4, 1, &[bright, bright, bright, mid]),
    );
    scratch.write(
        "project/half_metal.png",
        &png_of(
            4,
            1,
            &[
                [0, 128, 128, 255],
                [0, 128, 128, 255],
                [0, 128, 0, 255],
                [0, 128, 0, 255],
            ],
        ),
    );
    scratch.write(
        "project/dark.toml",
        b"laurus = \"material\"\nversion = 1\ncolour_picture = \"too_dark.png\"\nfinish_picture = \"rough.png\"\n",
    );
    scratch.write("project/rough.png", &png_of(2, 1, &[mid; 2]));
    scratch.write(
        "project/bright.toml",
        b"laurus = \"material\"\nversion = 1\ncolour_picture = \"too_bright.png\"\n",
    );
    scratch.write(
        "project/metal.toml",
        b"laurus = \"material\"\nversion = 1\nmetal = 1.0\nfinish_picture = \"half_metal.png\"\n",
    );

    let uses = Uses::of(&project, &folders_with(&sources)).expect("what uses what");
    let remarks: Vec<&crate::Found> = uses
        .found
        .iter()
        .filter(|found| {
            matches!(
                found.is,
                Finding::DarkerThanReal { .. }
                    | Finding::BrighterThanReal { .. }
                    | Finding::HalfAMetal { .. }
            )
        })
        .collect();
    let said: Vec<String> = remarks.iter().map(ToString::to_string).collect();

    assert!(remarks.iter().all(|found| !found.is.is_broken()));
    assert_eq!(uses.how_many_are_broken(), 0);
    assert_eq!(
        said,
        [
            "half_metal.png: is half a metal over 50% of its texels",
            "too_bright.png: is brighter than anything real over 75% of its texels",
            "too_dark.png: is darker than anything real over 75% of its texels",
        ]
    );
}

#[test]
fn material_pictures_that_are_in_range_or_not_plain_surfaces_are_not_remarked_on() {
    let scratch = Scratch::made();
    let project = scratch.path("project");
    let sources = scratch.path("sources");

    fs::create_dir_all(&project).expect("a folder");

    let dark = [10, 10, 10, 255];
    let mid = [128, 128, 128, 255];
    let bright = [255, 255, 255, 255];
    let clear = [0, 0, 0, 0];

    scratch.write(
        "project/project.toml",
        b"laurus = \"project\"\nversion = 2\nname = \"Mill\"\nopens = \"mill.toml\"\n",
    );
    scratch.write("project/mill.toml", b"laurus = \"scene\"\nversion = 1\n");
    scratch.write("project/dark_metal.png", &png_of(2, 2, &[dark; 4]));
    scratch.write("project/dark_finished.png", &png_of(2, 2, &[dark; 4]));
    scratch.write("project/white_dimmed.png", &png_of(2, 2, &[bright; 4]));
    scratch.write("project/dark_glow.png", &png_of(2, 2, &[dark; 4]));
    scratch.write("project/dark_coded.png", &png_of(2, 2, &[dark; 4]));
    scratch.write("project/shared_bright.png", &png_of(2, 2, &[bright; 4]));
    scratch.write(
        "project/mostly_clear.png",
        &png_of(4, 1, &[clear, clear, clear, mid]),
    );
    scratch.write(
        "project/few_half.png",
        &png_of(
            4,
            1,
            &[
                [0, 128, 128, 255],
                [0, 128, 255, 255],
                [0, 128, 255, 255],
                [0, 128, 255, 255],
            ],
        ),
    );
    scratch.write(
        "project/look.slang",
        b"import laurus;\nSurface surfaceAt(Place place) { Surface s; return s; }\n",
    );
    scratch.write(
        "project/iron.toml",
        b"laurus = \"material\"\nversion = 1\nmetal = 1.0\ncolour_picture = \"dark_metal.png\"\n",
    );
    scratch.write(
        "project/finished.toml",
        b"laurus = \"material\"\nversion = 1\nmetal = 1.0\ncolour_picture = \"dark_finished.png\"\nfinish_picture = \"few_half.png\"\n",
    );
    scratch.write(
        "project/dimmed.toml",
        b"laurus = \"material\"\nversion = 1\ncolour = [0.5, 0.5, 0.5]\ncolour_picture = \"white_dimmed.png\"\n",
    );
    scratch.write(
        "project/lamp.toml",
        b"laurus = \"material\"\nversion = 1\nnits = 5.0\ncolour_picture = \"dark_glow.png\"\n",
    );
    scratch.write(
        "project/coded.toml",
        b"laurus = \"material\"\nversion = 1\ncode = \"look.slang\"\ncolour_picture = \"dark_coded.png\"\n",
    );
    scratch.write(
        "project/edge_metal.toml",
        b"laurus = \"material\"\nversion = 1\nmetal = 1.0\nfinish_picture = \"few_half.png\"\n",
    );
    scratch.write(
        "project/bright_plain.toml",
        b"laurus = \"material\"\nversion = 1\ncolour_picture = \"shared_bright.png\"\n",
    );
    scratch.write(
        "project/bright_dimmed.toml",
        b"laurus = \"material\"\nversion = 1\ncolour = [0.5, 0.5, 0.5]\ncolour_picture = \"shared_bright.png\"\n",
    );
    scratch.write(
        "project/clear.toml",
        b"laurus = \"material\"\nversion = 1\ncolour_picture = \"mostly_clear.png\"\n",
    );

    let uses = Uses::of(&project, &folders_with(&sources)).expect("what uses what");
    let remarks: Vec<String> = uses
        .found
        .iter()
        .filter(|found| {
            matches!(
                found.is,
                Finding::DarkerThanReal { .. }
                    | Finding::BrighterThanReal { .. }
                    | Finding::HalfAMetal { .. }
            )
        })
        .map(ToString::to_string)
        .collect();

    assert!(remarks.is_empty(), "{remarks:#?}");
}

#[test]
fn a_colour_meant_by_a_tilemap_water_river_fog_or_murk_that_names_nothing_is_found() {
    let scratch = Scratch::made();
    let project = scratch.path("project");
    let sources = scratch.path("sources");

    fs::create_dir_all(&project).expect("a folder");

    scratch.write(
        "project/project.toml",
        b"laurus = \"project\"\nversion = 2\nname = \"Mill\"\nopens = \"mill.toml\"\n",
    );
    scratch.write(
        "project/mill.toml",
        br#"laurus = "scene"
version = 1
[fog]
means = "fogged"
[entities.tiles]
tilemap = { means = "tiled" }
[entities.pool]
water = { means = "watered" }
[entities.brook]
river = { means = "flowing" }
[entities.mist]
murk = { means = "misted" }
"#,
    );

    let found: Vec<String> = Uses::of(&project, &folders_with(&sources))
        .expect("what uses what")
        .found
        .iter()
        .map(ToString::to_string)
        .collect();

    for name in ["fogged", "tiled", "watered", "flowing", "misted"] {
        assert!(found.iter().any(|found| found.contains(name)), "{found:?}");
    }
}
