use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
    thread,
    time::{Duration, SystemTime},
};

use laurus_asset::{Heights, Pack, Plain, files as asset_files};
use laurus_fuzz::Scratch;
use laurus_runtime::{
    Folders, Game, GameToMod, Opened, PrefabFiles, Scenario, exported, lets_go_of_the_game,
    manifest_of,
};
use laurus_scene::{Known, Lamp, MadeClip, MaterialFile, Value};
use tracing::Level;

use super::{Driven, SCENE, id};
use crate::{
    bench::Ask,
    dialog::{Answer, Dialog, Sought, ToMod},
    document::{Document, Stands},
    dragging::Refused,
    editor::Editor,
    error::{Error, Result},
    files::{Files, OfTheGame},
    hub::MAKES_A_MOD,
    log::Messages,
    shaping::{Cannot, Sculpt, drawn_into},
};

const PROJECT: &str = "laurus = \"project\"\nversion = 1\nname = \"Walk\"\nopens = \"first.toml\"\nrelease = \"1.5\"\ntakes_mods = true\n";
const CLOSED: &str = "laurus = \"project\"\nversion = 1\nname = \"Walk\"\nopens = \"first.toml\"\n";
const FIRST: &str = r#"laurus = "scene"
version = 1

[entities.lamp]
place.at = [0.0, 2.0, 0.0]
lamp = { lumens = 40.0, kelvin = 2000.0 }

[entities.hut]
from = "hut.toml"
place.at = [4.0, 0.0, 0.0]
"#;
const HUT: &str = r#"laurus = "scene"
version = 1

[entities.stove]
place.at = [0.0, 0.5, 0.0]
lamp = { lumens = 7.0, kelvin = 1800.0 }
"#;
const HILL: &str = r#"laurus = "scene"
version = 1

[entities.hill]
place.at = [0.0, 0.0, 0.0]
terrain = { heights = "terrain/hills.png", across = 64.0, rises = 8.0 }

[entities.grass]
parent = "hill"
ground = { over = 0.0 }

[entities.rock]
parent = "hill"
ground = { over = 1.0, painted = "terrain/rock.png" }

[entities.moss]
parent = "hill"
ground = { over = 2.0 }
"#;
const HEIGHTS_OF_THE_HILL: &str = "terrain/hills.png";
const WHERE_THE_ROCK_LIES: &str = "terrain/rock.png";
const SAMPLES_OF_THE_HILL: u32 = 65;
const PAINTED: &str = r#"laurus = "material"
version = 1

[nodes.paint]
is = "colour"
usual = [0.02, 0.13, 0.17]

[nodes.look]
is = "surface"
colour = "paint"

[nodes.end]
is = "end"
surface = "look"
"#;
const PLAIN_CLAY: &str = "laurus = \"material\"\nversion = 1\n\nroughness = 0.3\n";
const PATCHED: &str = r#"laurus = "material"
version = 1

[nodes.paint]
is = "colour"
usual = [0.02, 0.13, 0.17]

[nodes.patches]
is = "noise"

[nodes.look]
is = "surface"
colour = "paint"
roughness = "patches"

[nodes.end]
is = "end"
surface = "look"
"#;
const PAINTED_FILE: &str = "materials/painted.toml";
const CLAY_FILE: &str = "materials/clay.toml";
const WORDS: &str = "laurus = \"words\"\nversion = 1\n\n[greet]\nhello = \"Hello\"\n";
const PROGRAM: &str = "#!/bin/sh\necho \"$1\" > ../asked\ncp \"$2\" ../tried.laurus\n";
const MAY_BE_RUN: u32 = 0o755;
const WAITS: usize = 2000;
const BETWEEN_LOOKS: Duration = Duration::from_millis(5);

type Untouched = BTreeMap<PathBuf, (Vec<u8>, SystemTime)>;

struct Modding {
    scratch: Scratch,
    editor: Editor,
}

fn written(root: &Path, files: &[(&str, &str)]) {
    for (file, text) in files {
        let path = root.join(file);

        fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        fs::write(path, text).expect("a file");
    }
}

fn folders_in(root: &Path) -> Folders {
    Folders {
        sources: root.join("sources"),
        library: root.join("library"),
        settings: root.join("settings"),
        saves: root.join("saves"),
        upscalers: root.join("data"),
        packs: root.join("packs"),
    }
}

fn exports(root: &Path, project: &str) {
    written(
        root,
        &[
            ("walk/project.toml", project),
            ("walk/first.toml", FIRST),
            ("walk/hut.toml", HUT),
            ("walk/words/en.toml", WORDS),
            ("walk/materials/painted.toml", PAINTED),
            ("walk/materials/clay.toml", PLAIN_CLAY),
            ("walk/hill.toml", HILL),
            ("program", PROGRAM),
        ],
    );

    let hills = Heights::of_hills(SAMPLES_OF_THE_HILL, 1);

    fs::create_dir_all(root.join("walk/terrain")).expect("a folder");

    for (file, picture) in [
        (HEIGHTS_OF_THE_HILL, hills.as_png()),
        (WHERE_THE_ROCK_LIES, hills.filled_like(0.0).as_png()),
    ] {
        fs::write(root.join("walk").join(file), picture).expect("a picture");
    }

    fs::set_permissions(root.join("program"), fs::Permissions::from_mode(MAY_BE_RUN))
        .expect("a program that runs");
    exported(
        &root.join("walk"),
        &root.join("game"),
        &folders_in(root),
        &root.join("program"),
    )
    .expect("an export");
}

fn everything_in(folder: &Path, found: &mut Untouched) {
    for entry in fs::read_dir(folder).expect("a folder").flatten() {
        let path = entry.path();
        let changed = fs::metadata(&path)
            .and_then(|about| about.modified())
            .expect("a time");

        if path.is_dir() {
            everything_in(&path, found);
            found.insert(path, (Vec::new(), changed));
        } else {
            let bytes = fs::read(&path).expect("a file");

            found.insert(path, (bytes, changed));
        }
    }
}

impl Modding {
    fn over(project: &str) -> Self {
        let scratch = Scratch::made();

        exports(scratch.folder(), project);

        let editor = Editor::new(Messages::default(), folders_in(scratch.folder())).remembering();

        Self { scratch, editor }
    }

    fn begun() -> Self {
        let mut modding = Self::over(PROJECT);

        modding.begins();

        let first = modding.editor.take_what_to_open().expect("a scene to open");

        assert_eq!(first, modding.camp().join("first.toml"));

        modding.opens("first.toml");

        modding
    }

    fn begins(&mut self) {
        let asked = ToMod {
            game: self.path("game").display().to_string(),
            name: "Camp".to_owned(),
            within: self.scratch.folder().display().to_string(),
            why_not: None,
        };
        let folder = self.camp();

        self.editor.answered(Answer::NewMod { asked, folder });
    }

    fn path(&self, name: &str) -> PathBuf {
        self.scratch.path(name)
    }

    fn camp(&self) -> PathBuf {
        self.path("camp")
    }

    fn opens(&mut self, file: &str) {
        let camp = self.camp();
        let path = camp.join(file);
        let registry = Game::default().registry().clone();
        let mut prefabs = PrefabFiles::beside(&path, &folders_in(self.scratch.folder()));

        let scene = prefabs.opened(&path, &registry).expect("a scene");
        let bench = &mut self.editor.bench;

        bench.project = Opened::around(&path);
        bench.files = Files::within(&[&camp]);
        bench.document = Some(Document::of(&path, scene, prefabs, registry));
    }

    fn document(&mut self) -> &mut Document {
        self.editor.bench.document.as_mut().expect("a document")
    }

    fn takes_in_a_material(&mut self, file: &str) -> MaterialFile {
        let stands = Stands {
            file: file.to_owned(),
            path: self.camp().join(file),
        };

        self.document()
            .takes_in_a_material(&stands)
            .expect("a material");

        self.document().material(file).cloned().expect("it is held")
    }

    fn has_the_material_say(&mut self, file: &str, material: &MaterialFile) -> Result<()> {
        self.document()
            .has_a_material_say("change a material", None, file, material)
    }

    fn would_draw_into(
        &mut self,
        entity: &str,
        sculpt: Sculpt,
    ) -> std::result::Result<Option<PathBuf>, Cannot> {
        let camp = self.camp();

        self.editor.bench.foremost = Some(id(entity));

        drawn_into(&self.editor.bench, |file| Some(camp.join(file)), sculpt)
            .map(|drawn| drawn.of_the_game)
    }

    fn brightens(&mut self, lumens: f64) {
        let lamp = BTreeSet::from([id("lamp")]);

        self.document()
            .set(&lamp, "lamp", "lumens", &Value::Number(lumens), None);
    }

    fn saves(&mut self) {
        self.document().save().expect("it is saved");
    }

    fn has(&self, file: &str) -> bool {
        self.camp().join(file).exists()
    }

    fn waits_for_what_is_made(&mut self) {
        for _ in 0..WAITS {
            self.editor.finishes_exporting();

            if self.editor.bench.exporting.going_into().is_none()
                && !self.editor.bench.exporting.is_tried()
            {
                return;
            }

            thread::sleep(BETWEEN_LOOKS);
        }

        panic!("it went on for good");
    }

    fn what_is_of_the_game(&self) -> Untouched {
        let mut found = Untouched::new();

        everything_in(&self.path("game"), &mut found);

        found
    }

    fn starts_anew(&mut self) {
        lets_go_of_the_game(&self.camp());
        self.editor =
            Editor::new(Messages::default(), folders_in(self.scratch.folder())).remembering();
    }

    fn last_said(&self) -> (Level, String) {
        let last = self.editor.bench.messages.last().expect("a message");

        (last.level, last.said.clone())
    }
}

#[test]
fn a_session_over_a_finished_game_changes_saves_undoes_deletes_plays_and_leaves_it_untouched() {
    let mut modding = Modding::over(PROJECT);

    let as_it_was = modding.what_is_of_the_game();
    let camp = modding.camp();

    modding.begins();

    assert!(
        modding.editor.dialog.is_none(),
        "{:?}",
        modding.editor.dialog
    );
    assert_eq!(
        modding.editor.take_what_to_open(),
        Some(camp.join("first.toml"))
    );

    modding.opens("first.toml");
    modding.saves();

    assert!(!modding.has("first.changes.toml") && !modding.has("first.toml"));

    modding.brightens(90.0);
    modding.saves();

    assert!(modding.has("first.changes.toml") && !modding.has("first.toml"));

    modding.document().undo();
    modding.saves();

    assert!(!modding.has("first.changes.toml") && !modding.has("first.toml"));

    modding.document().redo();
    modding.saves();
    modding.opens("first.toml");

    let lamp = modding.document().scene().entities[&id("lamp")]
        .part::<Lamp>()
        .expect("a lamp");

    assert_eq!(lamp.lumens, 90.0);

    modding
        .document()
        .save_as(&camp.join("mine.toml"))
        .expect("a scene of its own");

    assert!(modding.has("mine.toml") && !modding.has("mine.changes.toml"));

    modding.opens("first.toml");

    let mine = vec!["mine.toml".to_owned()];
    let of_the_game = vec!["hut.toml".to_owned()];
    let deleting = modding
        .editor
        .bench
        .would_delete(&mine)
        .expect("its own file");

    modding.editor.bench.deletes(&deleting.goes);

    assert!(!modding.has("mine.toml"));
    assert_eq!(
        modding.editor.bench.would_delete(&of_the_game).err(),
        Some(Refused::OfTheGame("hut.toml".to_owned()))
    );
    assert_eq!(
        modding
            .editor
            .bench
            .would_move("hut.toml", Some("words"))
            .err(),
        Some(Refused::OfTheGame("hut.toml".to_owned()))
    );
    assert_eq!(
        modding
            .editor
            .bench
            .would_move("first.changes.toml", None)
            .err(),
        Some(Refused::ChangesStayWithTheirFile)
    );

    let folders = folders_in(modding.scratch.folder());
    let mut played =
        Scenario::open_undrawn(&camp.join("first.toml"), &folders, None, Game::default())
            .expect("it plays");

    played.advance(Duration::from_millis(17), &[]);

    let world = &played.game.world;
    let lamp = world
        .resource::<Known>()
        .entity(&id("lamp"))
        .expect("a lamp");

    assert_eq!(world.get::<Lamp>(lamp).expect("a lamp").lumens, 90.0);
    assert!(modding.what_is_of_the_game() == as_it_was);
}

#[test]
fn the_files_of_the_game_are_told_from_those_of_the_mod_and_one_is_held_whole_when_asked() {
    let mut modding = Modding::begun();

    modding.brightens(90.0);
    modding.saves();
    written(&modding.camp(), &[("notes.toml", "a = 1\n")]);
    modding.editor.bench.files.look_again();

    let files = &modding.editor.bench.files;

    assert_eq!(files.is_of_the_game("hut.toml"), Some(OfTheGame::AsItIs));
    assert_eq!(files.is_of_the_game("first.toml"), Some(OfTheGame::Changed));
    assert_eq!(files.is_of_the_game("notes.toml"), None);
    assert!(files.is_a_folder_of_the_game_alone("words"));

    modding.editor.holds_whole("hut.toml");

    let files = &modding.editor.bench.files;

    assert_eq!(files.is_of_the_game("hut.toml"), None);
    assert!(modding.has("hut.toml"));
}

#[test]
fn a_brush_over_ground_of_the_game_asks_to_change_the_picture_whole_before_it_draws() {
    let mut modding = Modding::begun();

    modding.opens("hill.toml");

    let heights = modding.camp().join(HEIGHTS_OF_THE_HILL);
    let rock = modding.camp().join(WHERE_THE_ROCK_LIES);

    assert_eq!(
        modding.would_draw_into("hill", Sculpt::Raise),
        Ok(Some(heights.clone()))
    );
    assert_eq!(
        modding.would_draw_into("rock", Sculpt::Paint),
        Ok(Some(rock))
    );
    assert_eq!(modding.would_draw_into("moss", Sculpt::Paint), Ok(None));
    assert_eq!(modding.would_draw_into("hill", Sculpt::Pierce), Ok(None));

    modding.editor.bench.asks.clear();
    modding.editor.bench.asks_to_hold_whole(&heights);

    assert!(matches!(
        modding.editor.bench.asks.as_slice(),
        [Ask::AsksToHoldWhole(file)] if file == HEIGHTS_OF_THE_HILL
    ));
    assert!(!modding.has(HEIGHTS_OF_THE_HILL));

    modding
        .editor
        .answered(Answer::HoldsWhole(HEIGHTS_OF_THE_HILL.to_owned()));

    assert!(modding.has(HEIGHTS_OF_THE_HILL));
    assert_eq!(modding.would_draw_into("hill", Sculpt::Raise), Ok(None));
}

#[test]
fn a_mod_makes_no_surface_of_nodes_that_the_game_was_not_cooked_with() {
    let mut modding = Modding::begun();

    let painted = modding.takes_in_a_material(PAINTED_FILE);
    let clay = modding.takes_in_a_material(CLAY_FILE);
    let patched = MaterialFile::read(PATCHED).expect("a material of nodes");

    let mut moved = painted.clone();

    let mut nodes = moved.nodes().expect("nodes").clone();

    nodes.each.get_mut(&id("paint")).expect("the paint").lies = Some([-400.0, 96.0]);
    moved.is_made_of(Some(nodes));

    let repainted = MaterialFile::read(&PAINTED.replace("0.17", "0.9")).expect("another colour");

    for over in [&painted, &clay] {
        let file = if over == &painted {
            PAINTED_FILE
        } else {
            CLAY_FILE
        };

        assert!(matches!(
            modding.has_the_material_say(file, &patched),
            Err(Error::SurfaceOfAModsOwn)
        ));
        assert_eq!(modding.document().material(file), Some(over));
    }

    assert_eq!(modding.document().can_undo(), None);

    modding
        .has_the_material_say(PAINTED_FILE, &moved)
        .expect("a node only moves");
    modding
        .has_the_material_say(PAINTED_FILE, &repainted)
        .expect("a number that is read as the material is worn");
    modding
        .has_the_material_say(CLAY_FILE, &MaterialFile::after(PAINTED_FILE))
        .expect("one made after a material of the game");

    modding.editor.bench.makes_a_material_of_nodes(None);

    let (level, said) = modding.last_said();

    assert_eq!(level, Level::ERROR);
    assert_eq!(said, Error::SurfaceOfAModsOwn.to_string());
    assert!(!modding.camp().join("materials").join("nodes.toml").exists());
}

#[test]
fn a_mod_is_packed_into_one_file_but_never_into_the_folder_of_the_game() {
    let mut modding = Modding::begun();

    let as_it_was = modding.what_is_of_the_game();
    let into = modding.path("camp.laurus");

    modding.brightens(90.0);
    modding.saves();

    let within_the_game = modding.path("game/camp.laurus").display().to_string();

    modding
        .editor
        .answered(Answer::PacksTheMod(within_the_game));

    assert_eq!(modding.editor.bench.exporting.going_into(), None);
    assert_eq!(modding.last_said().0, Level::ERROR);

    modding
        .editor
        .answered(Answer::PacksTheMod(into.display().to_string()));
    modding.waits_for_what_is_made();

    let (level, said) = modding.last_said();

    assert_eq!(level, Level::INFO);
    assert!(said.ends_with(&into.display().to_string()), "{said}");
    assert!(asset_files::is_file(&into.join("first.changes.toml")));
    assert!(modding.what_is_of_the_game() == as_it_was);
}

#[test]
fn trying_a_mod_starts_the_finished_game_with_it_for_that_run() {
    let mut modding = Modding::begun();

    let as_it_was = modding.what_is_of_the_game();

    modding.brightens(90.0);
    modding.saves();
    modding.editor.tries_the_mod();

    assert!(modding.editor.bench.exporting.going_into().is_some());

    modding.waits_for_what_is_made();

    let asked = fs::read_to_string(modding.path("asked")).expect("the game ran");
    let tried = manifest_of(&modding.path("tried.laurus")).expect("a pack");

    assert_eq!(asked.trim(), "--mod");
    assert_eq!(tried.name, "Camp");
    assert!(!modding.path("settings/tried/mod.laurus").exists());
    assert!(modding.what_is_of_the_game() == as_it_was);
}

#[test]
fn a_game_that_cannot_be_started_is_said_and_leaves_no_pack_behind() {
    let mut modding = Modding::begun();

    let program = modding.path("game/walk");

    fs::set_permissions(&program, fs::Permissions::from_mode(0o644)).expect("one that cannot run");
    modding.editor.tries_the_mod();
    modding.waits_for_what_is_made();

    assert_eq!(modding.last_said().0, Level::ERROR);
    assert!(!modding.path("settings/tried/mod.laurus").exists());
}

#[test]
fn a_mod_is_opened_again_over_its_game_and_asks_where_one_that_went_elsewhere_is() {
    let mut modding = Modding::begun();

    let camp = modding.camp();
    let first = Some(camp.join("first.toml"));

    modding.starts_anew();
    modding.editor.goes_to(&camp);

    assert!(modding.editor.dialog.is_none());
    assert_eq!(modding.editor.take_what_to_open(), first);

    modding.starts_anew();
    fs::rename(modding.path("game"), modding.path("elsewhere")).expect("it goes elsewhere");
    modding.editor.goes_to(&camp);

    assert_eq!(modding.editor.take_what_to_open(), None);

    let Some(Dialog::WhereTheGameIs(sought)) = modding.editor.dialog.take() else {
        panic!("{:?}", modding.editor.dialog);
    };

    assert_eq!(sought.of, "Walk");
    assert!(sought.why.is_some());

    let elsewhere = modding.path("elsewhere").display().to_string();

    modding.editor.answered(Answer::TheGameIs(Sought {
        game: elsewhere,
        ..sought
    }));

    assert_eq!(modding.editor.take_what_to_open(), first);

    modding.starts_anew();
    modding.editor.goes_to(&camp);

    assert_eq!(modding.editor.take_what_to_open(), first);
}

#[test]
fn a_game_that_takes_no_mods_and_a_folder_with_no_game_are_refused_with_the_reason() {
    let mut closed = Modding::over(CLOSED);
    let mut empty = Modding::over(PROJECT);

    fs::remove_dir_all(empty.path("game")).expect("no game");

    for modding in [&mut closed, &mut empty] {
        modding.begins();

        let Some(Dialog::NewMod(asked)) = &modding.editor.dialog else {
            panic!("{:?}", modding.editor.dialog);
        };

        assert!(asked.why_not.is_some());
        assert_eq!(asked.name, "Camp");
        assert!(!modding.camp().exists());
        assert_eq!(modding.editor.take_what_to_open(), None);
    }
}

#[test]
fn a_mod_begun_from_the_hub_opens_over_its_game_and_holds_a_file_of_it_whole() {
    let Some(mut driven) = Driven::with("modding-hub", |folder| {
        fs::write(folder.join("scene.toml"), SCENE).expect("a scene");
        exports(folder, PROJECT);
    }) else {
        return;
    };

    driven.starts_with_nothing();
    driven.click_on(MAKES_A_MOD);

    assert!(matches!(driven.editor.dialog, Some(Dialog::NewMod(_))));

    let folder = driven.folder.join("camp");
    let asked = ToMod {
        game: driven.folder.join("game").display().to_string(),
        name: "Camp".to_owned(),
        within: driven.folder.display().to_string(),
        why_not: None,
    };

    driven.editor.dialog = None;
    driven.editor.answered(Answer::NewMod { asked, folder });

    let first = driven.editor.take_what_to_open().expect("a scene to open");

    driven.opens(&first);

    let files = &driven.editor.bench.files;

    assert_eq!(files.is_of_the_game("hut.toml"), Some(OfTheGame::AsItIs));

    driven
        .editor
        .bench
        .asks
        .push(Ask::HoldWhole("hut.toml".to_owned()));
    driven.frame(&[]);

    assert!(driven.folder.join("camp/hut.toml").is_file());
}

#[test]
fn a_move_is_refused_where_only_the_game_under_a_mod_imports_the_text() {
    let scratch = Scratch::made();
    let game_folder = scratch.path("game");
    let camp = scratch.path("camp");
    let folders = folders_in(scratch.folder());

    fs::create_dir_all(&game_folder).expect("a game folder");
    Pack::written_with(
        &game_folder.join("game.laurus"),
        &[],
        &[
            ("project.toml", PROJECT.as_bytes()),
            ("first.toml", FIRST.as_bytes()),
            ("hut.toml", HUT.as_bytes()),
            ("looks/moss.slang", b"import noise;\n"),
        ],
    )
    .expect("a game pack");

    let mut as_it_was = Untouched::new();

    everything_in(&game_folder, &mut as_it_was);

    let registry = Game::default().registry().clone();
    let game = GameToMod::in_folder(&game_folder).expect("an exported game");

    game.begins_a_mod(&camp, "Camp").expect("a mod");
    game.is_laid_beneath(&camp, &folders, &registry)
        .expect("laid beneath");

    written(&camp, &[("looks/noise.slang", "")]);
    fs::create_dir_all(camp.join("other")).expect("a folder");

    let first = camp.join("first.toml");
    let mut prefabs = PrefabFiles::beside(&first, &folders);

    let scene = prefabs.opened(&first, &registry).expect("a scene");
    let mut editor = Editor::new(Messages::default(), folders).remembering();

    editor.bench.project = Opened::around(&first);
    editor.bench.files = Files::within(&[&camp]);
    editor.bench.document = Some(Document::of(&first, scene, prefabs, registry));

    let refused = editor.bench.would_move("looks/noise.slang", Some("other"));

    assert_eq!(
        refused,
        Err(Refused::ImportedBy("looks/moss.slang".to_owned()))
    );
    assert!(camp.join("looks/noise.slang").is_file());
    assert!(!camp.join("other/noise.slang").exists());
    assert!(!camp.join("looks/moss.slang").exists());

    let mut after = Untouched::new();

    everything_in(&game_folder, &mut after);

    assert_eq!(after, as_it_was);

    lets_go_of_the_game(&camp);
}

#[test]
fn a_clip_is_not_renamed_under_a_mod_where_the_game_alone_would_have_to_be_written() {
    let mut modding = Modding::begun();

    let camp = modding.camp();

    written(
        &camp,
        &[(
            "figure.clips/wave.toml",
            &MadeClip::from_nothing(1.0).written(),
        )],
    );
    fs::write(camp.join("figure.glb"), Plain::Figure.as_glb()).expect("a model");
    modding.opens("hut.toml");

    modding.document().edit("wave", None, |editing| {
        let stove = editing.entity(&id("stove")).expect("a stove");

        for (part, field, held) in [("model", "file", "figure.glb"), ("motion", "clip", "wave")] {
            let mut table = toml::Table::new();

            table.insert(field.to_owned(), toml::Value::String(held.to_owned()));
            stove.parts.insert(part.to_owned(), table);
        }
    });
    modding.saves();
    modding.opens("first.toml");
    modding.editor.bench.files = Files::within(&[&camp]);

    let as_it_was = modding.what_is_of_the_game();
    let refused = modding
        .editor
        .bench
        .would_rename_a_clip("figure.clips/wave.toml", "hail")
        .err();

    assert_eq!(refused, Some(Refused::OfTheGame("hut.toml".to_owned())));

    modding
        .editor
        .bench
        .renames_a_clip_file("figure.clips/wave.toml", "hail");

    assert!(camp.join("figure.clips/wave.toml").is_file());
    assert!(!camp.join("figure.clips/hail.toml").exists());
    assert_eq!(modding.what_is_of_the_game(), as_it_was);

    lets_go_of_the_game(&camp);
}
