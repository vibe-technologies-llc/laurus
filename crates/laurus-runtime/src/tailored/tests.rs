use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use laurus_asset::{BROUGHT, Layout, Library, Made, Pack, Role, Since, files, imported};
use laurus_core::Coding;
use laurus_fuzz::Scratch;
use parking_lot::Mutex;

use crate::{
    cook::{OneCooked, cooked_ahead},
    export::{Shipping, exported, exported_with},
    packs::pack_made,
    roots::Roots,
    stage::Folders,
    uses::Uses,
    voices::{HeardIn, Voices, tests::a_tone},
    watch::Eye,
};

const PROJECT: &str =
    "laurus = \"project\"\nversion = 1\nname = \"Walk\"\nopens = \"first.toml\"\n";
const SCENE: &str = r#"laurus = "scene"
version = 1

[entities.field]
terrain = { heights = "land/field.png", across = 64.0, rises = 1.0 }

[entities.rocks]
parent = "field"
ground = { colour = "land/rocks.png", repeats = 4.0 }

[entities.hums]
sound.file = "hum.wav"

[entities.rings]
sound.file = "ring.wav"
"#;
const ASKS: &str = r#"laurus = "brought"
version = 1

[[files]]
named = "hum.wav"
loops_over = 0.5

[[files]]
named = "land/*"
most_across = 16
"#;

struct Ruled {
    scratch: Scratch,
    folders: Folders,
}

fn picture(side: u32, grey: u8) -> Vec<u8> {
    picture_of(side, [grey; 3])
}

fn picture_of(side: u32, pixel: [u8; 3]) -> Vec<u8> {
    let mut bytes = Vec::new();

    let mut encoder = png::Encoder::new(&mut bytes, side, side);

    encoder.set_color(png::ColorType::Rgb);
    encoder
        .write_header()
        .and_then(|mut writer| {
            writer.write_image_data(
                &pixel
                    .into_iter()
                    .cycle()
                    .take((side * side * 3) as usize)
                    .collect::<Vec<_>>(),
            )
        })
        .expect("a picture");

    bytes
}

fn folders_in(scratch: &Scratch, whose: &str) -> Folders {
    let of = |name: &str| scratch.path(&format!("{whose}/{name}"));

    Folders {
        sources: of("sources"),
        library: of("library"),
        settings: of("settings"),
        saves: of("saves"),
        upscalers: of("upscalers"),
        packs: of("packs"),
    }
}

fn lasts(scene: &Path, library: &Path, file: &str) -> f64 {
    let roots = Roots::of(scene, None, &library.join("none"));

    Voices::within(roots, Eye::default())
        .kept_in(library.to_owned())
        .read(file, HeardIn::default(), false)
        .expect("a sound")
        .piece
        .lasts()
        .as_secs_f64()
}

fn names_of(pack: &Path) -> Vec<String> {
    Pack::opened(pack)
        .expect("a pack")
        .names()
        .map(str::to_owned)
        .collect()
}

impl Ruled {
    fn set_up() -> Self {
        let scratch = Scratch::made();
        let folders = folders_in(&scratch, "here");

        let ruled = Self { scratch, folders };

        fs::create_dir_all(ruled.project().join("land")).expect("a folder");
        fs::write(ruled.scratch.path("program"), "a program").expect("a program");

        ruled.holds("project.toml", PROJECT.as_bytes());
        ruled.holds("first.toml", SCENE.as_bytes());
        ruled.holds("hum.wav", &a_tone(2.0, 440.0));
        ruled.holds("ring.wav", &a_tone(1.0, 880.0));
        ruled.holds("land/field.png", &picture(16, 90));
        ruled.holds("land/rocks.png", &picture(64, 140));
        ruled.holds(BROUGHT, ASKS.as_bytes());

        ruled
    }

    fn project(&self) -> PathBuf {
        self.scratch.path("project")
    }

    fn holds(&self, file: &str, bytes: &[u8]) {
        fs::write(self.project().join(file), bytes).expect("a file");
    }

    fn forgets_all_it_was_made_of(&self) {
        fs::remove_dir_all(self.project()).expect("no project");
        fs::remove_dir_all(&self.folders.library).expect("no library");
    }

    fn told(&self) -> Vec<String> {
        Uses::of(&self.project(), &self.folders)
            .expect("what uses what")
            .found
            .iter()
            .map(ToString::to_string)
            .collect()
    }
}

#[test]
fn an_export_holds_what_its_rules_made_and_needs_no_rule_no_source_and_no_library() {
    let ruled = Ruled::set_up();
    let into = ruled.scratch.path("export");

    exported(
        &ruled.project(),
        &into,
        &ruled.folders,
        &ruled.scratch.path("program"),
    )
    .expect("an export");

    ruled.forgets_all_it_was_made_of();

    let pack = into.join("game.laurus");
    let names = names_of(&pack);
    let elsewhere = ruled.scratch.path("elsewhere");
    let scene = pack.join("first.toml");
    let rocks = Library::in_folder(pack.join("cooked"))
        .levels_of_a_picture(&pack.join("land/rocks.png"), Role::Colour, Since::Level(0))
        .expect("the picture, cooked");

    assert!(
        !names.iter().any(|name| name.ends_with(BROUGHT)),
        "{names:?}"
    );
    assert_eq!(rocks.made, Made::Before);
    assert_eq!((rocks.it.width, rocks.it.height), (16, 16));
    assert!((lasts(&scene, &elsewhere, "hum.wav") - 1.5).abs() < 1e-9);
    assert!((lasts(&scene, &elsewhere, "ring.wav") - 1.0).abs() < 1e-9);
    assert!(!elsewhere.exists());
}

#[test]
fn a_pack_taken_in_keeps_what_its_own_rules_made_whatever_the_project_asks_for() {
    let ruled = Ruled::set_up();

    let made = pack_made(&ruled.project(), Some("Yard"), None, &ruled.folders).expect("a pack");
    let game = ruled.scratch.path("game");
    let pack = game.join("packs/yard.laurus");

    fs::create_dir_all(game.join("packs")).expect("a folder");
    fs::copy(&made.path, &pack).expect("the pack, taken in");
    fs::write(game.join("project.toml"), PROJECT).expect("a project");
    fs::write(
        game.join(BROUGHT),
        "laurus = \"brought\"\nversion = 1\n[[files]]\nnamed = \"**\"\nmost_across = 4\nloops_over = 0.1\n",
    )
    .expect("rules of the project");

    ruled.forgets_all_it_was_made_of();

    let theirs = ruled.scratch.path("theirs");
    let names = names_of(&pack);
    let rocks = Library::in_folder(&theirs)
        .levels_of_a_picture(&pack.join("land/rocks.png"), Role::Colour, Since::Level(0))
        .expect("the picture");

    assert!(
        !names.iter().any(|name| name.ends_with(BROUGHT)),
        "{names:?}"
    );
    assert_eq!((rocks.it.width, rocks.it.height), (16, 16));
    assert!((lasts(&pack.join("first.toml"), &theirs, "hum.wav") - 1.5).abs() < 1e-9);
}

#[test]
fn sounds_a_rule_is_for_are_cooked_ahead_and_no_others() {
    let ruled = Ruled::set_up();
    let shelf = ruled.folders.library.join("sounds");
    let cooks = || {
        let made = Mutex::new(BTreeSet::new());

        cooked_ahead(&ruled.project(), &ruled.folders, |one| {
            if let OneCooked::Made { file, .. } = one {
                made.lock().insert(file.to_owned());
            }
        })
        .expect("it is cooked");

        made.into_inner()
    };

    let cooked = cooks();
    let kept = fs::read_dir(&shelf).expect("a shelf").count();

    let again = cooks();

    assert!(cooked.contains("hum.wav"), "{cooked:?}");
    assert!(!cooked.contains("ring.wav"), "{cooked:?}");
    assert!(again.is_empty(), "{again:?}");
    assert_eq!(kept, 1);
    assert_eq!(fs::read_dir(&shelf).expect("a shelf").count(), kept);
}

#[test]
fn a_sound_that_cannot_be_cooked_is_packed_as_it_is() {
    let ruled = Ruled::set_up();
    let into = ruled.scratch.path("export");

    ruled.holds("hum.wav", b"no sound at all");

    exported_with(
        &ruled.project(),
        &into,
        &ruled.folders,
        (&ruled.scratch.path("program"), None),
        Shipping {
            layout: Layout::Kept,
            anyway: true,
            one_file: false,
        },
        &mut |_| {},
    )
    .expect("an export");

    assert_eq!(
        files::read(&into.join("game.laurus/hum.wav")).expect("the file"),
        b"no sound at all"
    );
}

#[test]
fn an_export_of_a_project_with_no_rules_holds_every_sound_byte_for_byte() {
    let ruled = Ruled::set_up();
    let into = ruled.scratch.path("export");

    fs::remove_file(ruled.project().join(BROUGHT)).expect("no rules");

    let hum = fs::read(ruled.project().join("hum.wav")).expect("a sound");

    exported(
        &ruled.project(),
        &into,
        &ruled.folders,
        &ruled.scratch.path("program"),
    )
    .expect("an export");

    assert_eq!(
        files::read(&into.join("game.laurus/hum.wav")).expect("the file"),
        hum
    );
}

#[test]
fn a_sound_quiet_all_through_is_told_of_once_it_is_cooked() {
    let ruled = Ruled::set_up();
    let quiet: Vec<u8> = a_tone(1.0, 0.0);

    ruled.holds("ring.wav", &quiet);
    ruled.holds(
        BROUGHT,
        b"laurus = \"brought\"\nversion = 1\n[[files]]\nnamed = \"*.wav\"\nsilence_under = -60\n",
    );

    let is_told = |told: &[String]| {
        told.iter()
            .filter(|said| said.contains("all through"))
            .cloned()
            .collect::<Vec<_>>()
    };

    assert!(is_told(&ruled.told()).is_empty());

    cooked_ahead(&ruled.project(), &ruled.folders, |_| {}).expect("it is cooked");

    assert_eq!(
        is_told(&ruled.told()),
        ["ring.wav: is quieter than -60 decibels all through, and next to nothing is left of it"]
    );
}

#[test]
fn rules_that_say_what_cannot_be_are_told_of_where_they_say_it() {
    let ruled = Ruled::set_up();

    ruled.holds("film.webm", b"a film");
    ruled.holds("film.de.wav", &a_tone(1.0, 440.0));
    ruled.holds(
        BROUGHT,
        br#"laurus = "brought"
version = 1

[[files]]
named = "land/*"
most_across = 8

[[files]]
named = "gone.wav"
mono = true

[[files]]
named = "ring.wav"
most_across = 8

[[files]]
named = "*.wav"
mono = true
silence_under = 4

[[files]]
named = "hum.wav"
"#,
    );

    let told: Vec<String> = ruled
        .told()
        .into_iter()
        .filter(|said| !said.contains("nothing names it"))
        .filter(|said| !said.contains("film.webm"))
        .collect();

    assert_eq!(
        told,
        [
            "brought.toml:8: a rule is for gone.wav, and no file here is called that",
            "brought.toml:12: most_across means nothing for what ring.wav names",
            "brought.toml:16: silence_under of rule 4 is no number of decibels from -140 to -6",
            "brought.toml:21: rule 5 asks for nothing",
            "film.de.wav: is the voice of a film and is left as it is, to keep in step",
            "land/field.png: is 16 texels across and stays so: where it is named its texels are counted, and it is not held to 8",
        ]
    );
}

#[test]
fn a_file_of_rules_that_does_not_read_is_broken_and_one_that_does_is_never_unused() {
    let ruled = Ruled::set_up();
    let of_rules = |told: Vec<String>| {
        told.into_iter()
            .filter(|said| said.starts_with(BROUGHT))
            .collect::<Vec<_>>()
    };

    assert!(of_rules(ruled.told()).is_empty());

    ruled.holds(BROUGHT, b"laurus = \"brought\"\nversion = 1\nfiles = [\n");

    let uses = Uses::of(&ruled.project(), &ruled.folders).expect("what uses what");
    let broken = uses.how_many_are_broken();

    assert_eq!(of_rules(ruled.told()).len(), 1);
    assert_eq!(broken, 1);

    ruled.holds(BROUGHT, b"laurus = \"scene\"\nversion = 1\n");

    assert_eq!(of_rules(ruled.told()).len(), 1);
}

#[test]
fn an_export_and_a_pack_find_turned_linear_and_unpacked_pictures_without_any_rule() {
    let ruled = Ruled::set_up();
    let scene = format!(
        "{SCENE}\n[entities.ground-too]\nparent = \"field\"\nground = {{ colour = \"land/rocks.png\", relief = \"land/bumps.png\", repeats = 4.0 }}\n"
    );

    ruled.holds("first.toml", scene.as_bytes());
    ruled.holds("land/bumps.png", &picture_of(16, [128, 60, 236]));
    ruled.holds(
        BROUGHT,
        br#"laurus = "brought"
version = 1

[[files]]
named = "land/rocks.png"
as_numbers = true
packs = false

[[files]]
named = "land/bumps.png"
turns_green = true
packs = false
"#,
    );

    let into = ruled.scratch.path("export");

    exported(
        &ruled.project(),
        &into,
        &ruled.folders,
        &ruled.scratch.path("program"),
    )
    .expect("an export");

    let made = pack_made(&ruled.project(), Some("Yard"), None, &ruled.folders).expect("a pack");
    let game = ruled.scratch.path("game");
    let pack = game.join("packs/yard.laurus");

    fs::create_dir_all(game.join("packs")).expect("a folder");
    fs::copy(&made.path, &pack).expect("the pack, taken in");
    fs::write(game.join("project.toml"), PROJECT).expect("a project");
    fs::write(
        game.join(BROUGHT),
        "laurus = \"brought\"\nversion = 1\n[[files]]\nnamed = \"**\"\nturns_green = false\nas_numbers = false\npacks = true\n",
    )
    .expect("rules of the project");

    ruled.forgets_all_it_was_made_of();

    let exported_pack = into.join("game.laurus");
    let theirs = ruled.scratch.path("theirs");

    for (library, root) in [
        (
            Library::in_folder(exported_pack.join("cooked")),
            exported_pack.as_path(),
        ),
        (Library::in_folder(&theirs), pack.as_path()),
    ] {
        let rocks = library
            .levels_of_a_picture(&root.join("land/rocks.png"), Role::Colour, Since::Level(0))
            .expect("rocks");
        let bumps = library
            .levels_of_a_picture(&root.join("land/bumps.png"), Role::Normal, Since::Level(0))
            .expect("bumps");

        assert_eq!(rocks.made, Made::Before);
        assert_eq!(rocks.it.coding, Coding::FourBytes);
        assert_eq!(bumps.made, Made::Before);
        assert_eq!(bumps.it.coding, Coding::FourBytes);
        assert!(bumps.it.held[0][1].abs_diff(195) <= 1);
    }
}

#[test]
fn picture_rules_that_do_nothing_for_a_file_are_told_by_check() {
    let ruled = Ruled::set_up();
    let scene = format!(
        "{SCENE}\n[entities.bumps-ground]\nparent = \"field\"\nground = {{ colour = \"land/rocks.png\", relief = \"land/bumps.png\", repeats = 4.0 }}\n"
    );

    ruled.holds("first.toml", scene.as_bytes());
    ruled.holds("land/bumps.png", &picture_of(16, [128, 60, 236]));
    ruled.holds(
        BROUGHT,
        br#"laurus = "brought"
version = 1

[[files]]
named = "land/field.png"
turns_green = true
as_numbers = true
packs = false

[[files]]
named = "land/rocks.png"
turns_green = true
as_numbers = true
packs = false

[[files]]
named = "land/bumps.png"
turns_green = true
as_numbers = false
packs = false

[[files]]
named = "ring.wav"
turns_green = true
"#,
    );

    let told: Vec<String> = ruled
        .told()
        .into_iter()
        .filter(|said| !said.contains("nothing names it"))
        .collect();

    assert_eq!(
        told,
        [
            "brought.toml:22: turns_green means nothing for what ring.wav names",
            "land/bumps.png: is asked to be read as colour, and is not read as plain numbers",
            "land/field.png: is asked not to be packed into blocks, and is never packed where it is named",
            "land/field.png: is asked to be read as numbers, and is not read as colour",
            "land/field.png: is asked to have its green turned over, and is not read as a normal map",
            "land/rocks.png: is asked to have its green turned over, and is not read as a normal map",
        ]
    );
}

#[test]
fn an_export_and_a_pack_find_a_tailored_model_without_any_rule_and_check_tells_unmatched_nodes() {
    let ruled = Ruled::set_up();
    let obj =
        b"o Main\nv 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\no LOD1\nv 5 0 0\nv 6 0 0\nv 5 1 0\nf 4 5 6\n";
    let scene = format!("{SCENE}\n[entities.box]\nmodel.file = \"box.obj\"\n");

    ruled.holds("first.toml", scene.as_bytes());
    ruled.holds("box.obj", obj);
    ruled.holds(
        BROUGHT,
        br#"laurus = "brought"
version = 1

[[files]]
named = "box.obj"
scale = 3.0
turned = [0, 90, 0]
leaves_out = ["LOD*", "Ghost"]

[[files]]
named = "ring.wav"
scale = 2.0
"#,
    );

    let told: Vec<String> = ruled
        .told()
        .into_iter()
        .filter(|said| !said.contains("nothing names it"))
        .collect();

    assert_eq!(
        told,
        [
            "box.obj: is asked to leave out Ghost, and no node in it is called that",
            "brought.toml:10: scale means nothing for what ring.wav names",
        ]
    );

    ruled.holds(
        BROUGHT,
        br#"laurus = "brought"
version = 1

[[files]]
named = "box.obj"
scale = 3.0
turned = [0, 90, 0]
leaves_out = ["LOD*"]
"#,
    );

    let into = ruled.scratch.path("export");

    exported(
        &ruled.project(),
        &into,
        &ruled.folders,
        &ruled.scratch.path("program"),
    )
    .expect("an export");

    let made = pack_made(&ruled.project(), Some("Yard"), None, &ruled.folders).expect("a pack");
    let game = ruled.scratch.path("game");
    let pack = game.join("packs/yard.laurus");

    fs::create_dir_all(game.join("packs")).expect("a folder");
    fs::copy(&made.path, &pack).expect("the pack, taken in");
    fs::write(game.join("project.toml"), PROJECT).expect("a project");
    fs::write(
        game.join(BROUGHT),
        "laurus = \"brought\"\nversion = 1\n[[files]]\nnamed = \"**\"\nscale = 0.5\n",
    )
    .expect("rules of the project");

    ruled.forgets_all_it_was_made_of();

    let exported_pack = into.join("game.laurus");
    let theirs = ruled.scratch.path("theirs");

    for (library, root) in [
        (
            Library::in_folder(exported_pack.join("cooked")),
            exported_pack.as_path(),
        ),
        (Library::in_folder(&theirs), pack.as_path()),
    ] {
        let model = imported(&root.join("box.obj"), &library).expect("model");

        assert_eq!(model.made, Made::Before);
        assert_eq!(model.it.placings.len(), 1);
        assert!((model.it.placings[0].rows[2][0] + 3.0).abs() < 1e-4);
    }
}
