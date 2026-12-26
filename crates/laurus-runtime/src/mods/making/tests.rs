use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use laurus_asset::{
    Layout,
    files::{self, Lies},
};
use laurus_fuzz::Scratch;
use laurus_scene::{Id, Known, Lamp, Manifest, Place, Registry};

use super::{
    super::{
        Goes, LeftOut, ModsOfAGame, ModsPlayed, Note, lays_the_mods_anew, lays_the_mods_of,
        tries_the_mod,
    },
    GameToMod, KeptAs, holds_whole, is_a_mods_folder, lets_go_of_the_game,
    looks_again_at_what_it_changes, notes_of_the_mod, saved_over_a_game,
};
use crate::{
    error::Error,
    export::{Shipping, exported_with},
    game::Game,
    packs::{manifest_of, pack_made},
    prefabs::PrefabFiles,
    project::{Opened, begin_a_scene},
    scenario::Scenario,
    stage::Folders,
    uses::{Finding, Uses},
};

const PROJECT: &str = "laurus = \"project\"\nversion = 1\nname = \"Walk\"\nopens = \"first.toml\"\nrelease = \"1.5\"\ntakes_mods = true\n";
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
const WORDS: &str = "[greet]\nhello = \"Hello\"\nbye = \"Goodbye\"\n";

type Untouched = BTreeMap<PathBuf, (Vec<u8>, Option<SystemTime>)>;

struct Making {
    scratch: Scratch,
    registry: Registry,
}

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn all_in(folder: &Path, found: &mut Untouched) {
    for entry in fs::read_dir(folder).expect("a folder").flatten() {
        let path = entry.path();
        let written = fs::metadata(&path).and_then(|about| about.modified()).ok();

        if path.is_dir() {
            found.insert(path.clone(), (Vec::new(), written));
            all_in(&path, found);
        } else {
            let bytes = fs::read(&path).expect("a file");

            found.insert(path, (bytes, written));
        }
    }
}

impl Making {
    fn of(project: &str) -> Self {
        let scratch = Scratch::made();

        for (file, text) in [
            ("walk/project.toml", project),
            ("walk/first.toml", FIRST),
            ("walk/hut.toml", HUT),
            ("walk/words/en.toml", WORDS),
            ("program", "a program"),
            ("sources/none", ""),
        ] {
            let path = scratch.path(file);

            fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
            fs::write(path, text).expect("a file");
        }

        let making = Self {
            scratch,
            registry: Game::default().registry().clone(),
        };

        exported_with(
            &making.path("walk"),
            &making.path("game"),
            &making.folders(),
            (&making.path("program"), None),
            Shipping {
                layout: Layout::Kept,
                anyway: true,
                one_file: false,
            },
            &mut |_| {},
        )
        .expect("an export");

        making
    }

    fn begun() -> Self {
        let making = Self::of(PROJECT);
        let game = making.game();

        game.begins_a_mod(&making.path("camp"), "Camp")
            .expect("a mod");
        making.is_laid();

        making
    }

    fn path(&self, name: &str) -> PathBuf {
        self.scratch.path(name)
    }

    fn game(&self) -> GameToMod {
        GameToMod::in_folder(&self.path("game")).expect("a game that takes mods")
    }

    fn folders(&self) -> Folders {
        Folders {
            sources: self.path("sources"),
            library: self.path("library"),
            settings: self.path("settings"),
            saves: self.path("person/saves"),
            upscalers: self.path("upscalers"),
            packs: self.path("packs"),
        }
    }

    fn is_laid(&self) -> Vec<LeftOut> {
        self.game()
            .is_laid_beneath(&self.path("camp"), &self.folders(), &self.registry)
            .expect("the game lies beneath")
    }

    fn saves(&self, name: &str, text: &str) -> KeptAs {
        saved_over_a_game(&self.path("camp").join(name), text)
            .expect("it is of a mod")
            .expect("it is saved")
    }

    fn reads(&self, name: &str) -> String {
        files::read_to_string(&self.path("camp").join(name)).expect("a file")
    }

    fn has(&self, name: &str) -> bool {
        self.path("camp").join(name).exists()
    }

    fn is_packed(&self) -> PathBuf {
        let into = self.path("camp.laurus");

        pack_made(&self.path("camp"), None, Some(&into), &self.folders()).expect("a pack");

        into
    }

    fn plays(&self) -> Scenario {
        let scene = self.game().root.join("first.toml");

        self.opens(&scene)
    }

    fn opens(&self, scene: &Path) -> Scenario {
        let mut scenario = Scenario::open_undrawn(scene, &self.folders(), None, Game::default())
            .expect("it opens");

        scenario.advance(Duration::from_millis(17), &[]);

        scenario
    }

    fn what_is_of_the_game(&self) -> Untouched {
        let mut found = Untouched::new();

        all_in(&self.path("game"), &mut found);

        found
    }
}

fn part<T: bevy_ecs::component::Component + Clone>(scenario: &Scenario, text: &str) -> T {
    let world = &scenario.game.world;
    let entity = world
        .resource::<Known>()
        .entity(&id(text))
        .expect("it is there");

    world.get::<T>(entity).expect("the part").clone()
}

#[test]
fn what_a_mod_changes_is_kept_as_changes_packed_and_found_in_the_game_which_stays_as_it_was() {
    let making = Making::begun();
    let camp = making.path("camp");
    let as_it_was = making.what_is_of_the_game();

    let mut prefabs = PrefabFiles::beside(&camp.join("first.toml"), &making.folders());

    let mut scene = prefabs
        .opened(&camp.join("first.toml"), &making.registry)
        .expect("the game's scene");

    let lamp = scene.entities[&id("lamp")].clone();

    scene.entities.insert(id("beacon"), lamp);
    scene
        .entities
        .get_mut(&id("lamp"))
        .and_then(|lamp| lamp.parts.get_mut("lamp"))
        .expect("the lamp")
        .insert("lumens".to_owned(), 90.0.into());
    prefabs
        .save(&scene, &camp.join("first.toml"), &making.registry)
        .expect("it is saved");

    let hut = making.saves("hut.toml", &HUT.replace("7.0", "9.0"));
    let words = making.saves("words/en.toml", &WORDS.replace("Hello", "Good day"));

    begin_a_scene(&camp.join("own.toml")).expect("a scene of its own");

    let changes = fs::read_to_string(camp.join("first.changes.toml")).expect("changes");

    assert_eq!([hut, words], [KeptAs::Changes; 2]);
    assert!(!making.has("first.toml") && !making.has("hut.toml"));
    assert!(changes.contains("[added.beacon"), "{changes}");
    assert!(
        !changes.contains("kelvin = 2000.0\n\n[entities"),
        "{changes}"
    );
    assert!(making.reads("words/en.toml").contains("Good day"));
    assert!(making.reads("words/en.toml").contains("Goodbye"));
    assert_eq!(notes_of_the_mod(&camp), []);

    let in_the_editor = making.opens(&camp.join("first.toml"));

    assert!((part::<Lamp>(&in_the_editor, "lamp").lumens - 90.0).abs() < 1e-6);
    assert!((part::<Lamp>(&in_the_editor, "hut/stove").lumens - 9.0).abs() < 1e-6);

    drop(in_the_editor);

    let pack = making.is_packed();
    let held = laurus_asset::Pack::opened(&pack).expect("a pack");
    let names: Vec<&str> = held.names().collect();

    assert_eq!(
        names,
        [
            "first.changes.toml",
            "hut.changes.toml",
            "own.toml",
            "pack.toml",
            "words/en.changes.toml"
        ]
    );
    assert_eq!(making.what_is_of_the_game(), as_it_was);

    fs::create_dir_all(making.path("game/added")).expect("a folder");
    fs::copy(&pack, making.path("game/added/camp.laurus")).expect("it is given to the game");

    let scene = making.game().root.join("first.toml");
    let mut mods = ModsOfAGame::around(&scene, &making.folders()).expect("a game that takes mods");

    mods.turns(0);

    lays_the_mods_of(&scene, &making.folders(), || Ok(making.registry.clone()))
        .expect("the mods, laid")
        .went_well();

    let played = making.plays();
    let notes: Vec<Vec<Note>> = ModsPlayed::over(&making.game().root)
        .expect("what is played")
        .all()
        .iter()
        .map(|one| one.notes.clone())
        .collect();

    assert_eq!(notes, [Vec::new()]);
    assert!((part::<Lamp>(&played, "lamp").lumens - 90.0).abs() < 1e-6);
    assert!((part::<Lamp>(&played, "beacon").lumens - 40.0).abs() < 1e-6);
    assert!((part::<Lamp>(&played, "hut/stove").lumens - 9.0).abs() < 1e-6);
    assert_eq!(part::<Place>(&played, "lamp").at[1], 2.0);
}

#[test]
fn saving_what_the_game_has_writes_nothing_and_taking_every_change_back_leaves_no_file() {
    let making = Making::begun();
    let changes = making.path("camp/first.changes.toml");

    assert_eq!(making.saves("first.toml", FIRST), KeptAs::TheGameHasIt);
    assert!(!changes.exists());

    let brighter = FIRST.replace("40.0", "90.0");

    assert_eq!(making.saves("first.toml", &brighter), KeptAs::Changes);

    let long_ago = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);

    fs::File::options()
        .write(true)
        .open(&changes)
        .and_then(|file| file.set_modified(long_ago))
        .expect("the time it was written");

    let again = making.reads("first.toml");

    assert_eq!(making.saves("first.toml", &again), KeptAs::Changes);
    assert_eq!(
        fs::metadata(&changes)
            .and_then(|about| about.modified())
            .ok(),
        Some(long_ago)
    );
    assert_eq!(making.saves("first.toml", FIRST), KeptAs::TheGameHasIt);
    assert!(!changes.exists());
}

#[test]
fn changes_that_find_nothing_are_told_and_kept_and_ones_that_do_not_read_are_never_lost() {
    let making = Making::begun();
    let camp = making.path("camp");
    let changes = camp.join("first.changes.toml");
    let gone = "laurus = \"changes\"\nversion = 1\n\n[entities.nobody]\ngone = true\n";

    fs::write(&changes, gone).expect("changes made by hand");

    assert!(looks_again_at_what_it_changes(&camp));
    assert!(!looks_again_at_what_it_changes(&camp));
    assert!(matches!(notes_of_the_mod(&camp)[..], [Note::Met { .. }]));

    making.saves("first.toml", &FIRST.replace("40.0", "90.0"));

    let kept = fs::read_to_string(&changes).expect("changes");

    assert!(kept.contains("nobody") && kept.contains("90"), "{kept}");

    fs::write(&changes, "laurus = \"changes\"").expect("garbled changes");

    assert!(looks_again_at_what_it_changes(&camp));
    assert!(matches!(
        notes_of_the_mod(&camp)[..],
        [Note::ChangesUnread { .. }]
    ));
    assert!(matches!(
        saved_over_a_game(&camp.join("first.toml"), FIRST),
        Some(Err(Error::ChangesOfAMod { .. }))
    ));

    fs::write(
        &changes,
        "laurus = \"changes\"\nversion = 1\nof_version = 9\n\n[entities.lamp]\ngone = true\n",
    )
    .expect("changes for another version");

    assert!(matches!(
        saved_over_a_game(&camp.join("first.toml"), FIRST),
        Some(Err(Error::ChangesOfAnotherVersion { .. }))
    ));
}

#[test]
fn the_check_of_a_mod_says_what_its_changes_miss_and_what_no_game_lets_in() {
    let making = Making::begun();
    let camp = making.path("camp");

    let found = || {
        Uses::of(&camp, &making.folders())
            .expect("a check")
            .found
            .into_iter()
            .map(|found| (found.at.file, found.is))
            .collect::<Vec<_>>()
    };

    making.saves("first.toml", &FIRST.replace("40.0", "90.0"));

    let of_a_sound_one = found();

    assert!(of_a_sound_one.is_empty(), "{of_a_sound_one:?}");

    fs::write(
        camp.join("hut.changes.toml"),
        "laurus = \"changes\"\nversion = 1\n\n[entities.nobody]\ngone = true\n",
    )
    .expect("changes made by hand");
    fs::write(camp.join("glow.slang"), "").expect("code");
    looks_again_at_what_it_changes(&camp);

    let amiss = found();
    let has = |file: &str, is: fn(&Note) -> bool| {
        amiss
            .iter()
            .any(|(at, found)| at == file && matches!(found, Finding::OfAMod { note } if is(note)))
    };

    assert!(
        has("hut.toml", |note| matches!(note, Note::Met { .. })),
        "{amiss:?}"
    );
    assert!(
        has("glow.slang", |note| *note == Note::BringsCodeForTheCard),
        "{amiss:?}"
    );
}

#[test]
fn what_changes_have_no_words_for_and_what_the_game_has_not_is_a_whole_file() {
    let making = Making::begun();
    let camp = making.path("camp");

    assert_eq!(making.saves("own.toml", FIRST), KeptAs::AWhole);
    assert_eq!(
        making.saves("words/en.toml", FIRST),
        KeptAs::AWholeSinceNoChangesSayIt
    );
    assert_eq!(files::lies(&camp.join("own.toml")), Some(Lies::InTheFolder));
    assert_eq!(making.saves("words/en.toml", WORDS), KeptAs::AWhole);
    assert_eq!(
        making.saves("hut.toml", &HUT.replace("7.0", "9.0")),
        KeptAs::Changes
    );
    assert!(matches!(holds_whole(&camp.join("hut.toml")), Some(Ok(()))));
    assert!(matches!(
        holds_whole(&camp.join("project.toml")),
        Some(Err(Error::NotLetIntoAMod { .. }))
    ));
    assert!(making.has("hut.toml") && !making.has("hut.changes.toml"));
    assert!(making.reads("hut.toml").contains("9.0"));
    assert!(making.has("words/en.toml") && !making.has("words/en.changes.toml"));

    for (file, note) in [
        ("glow.slang", Note::BringsCodeForTheCard),
        ("project.toml", Note::BringsAProject),
    ] {
        let refused = saved_over_a_game(&camp.join(file), "");

        assert!(
            matches!(&refused, Some(Err(Error::NotLetIntoAMod { note: why, .. })) if *why == note),
            "{refused:?}"
        );
        assert!(!making.has(file));
    }

    let opened = Opened::at(&camp).expect("the game's project");

    assert_eq!(opened.project.name, "Walk");
    assert!(matches!(opened.save(), Err(Error::ProjectOfTheGame { .. })));
    assert!(matches!(
        begin_a_scene(&camp.join("first.toml")),
        Err(Error::AlreadyThere { .. })
    ));
    assert_eq!(
        saved_over_a_game(&making.path("elsewhere.toml"), FIRST).map(|kept| kept.is_ok()),
        None
    );
}

#[test]
fn a_mod_is_begun_only_over_an_exported_game_that_takes_mods_and_outside_its_folder() {
    let making = Making::of(&PROJECT.replace("takes_mods = true", "takes_mods = false"));

    let refused = GameToMod::in_folder(&making.path("game"));
    let unexported = GameToMod::in_folder(&making.path("walk"));

    assert!(matches!(&refused, Err(Error::TakesNoMods { game }) if game == "Walk"));
    assert!(matches!(unexported, Err(Error::NoExportedGame { .. })));

    fs::write(making.path("game/game.laurus"), "no pack at all").expect("a broken game");

    assert!(GameToMod::in_folder(&making.path("game")).is_err());

    let making = Making::of(PROJECT);
    let game = making.game();
    let camp = making.path("camp");

    assert!(matches!(
        game.begins_a_mod(&making.path("game/mine/camp"), "Camp"),
        Err(Error::WithinTheGame { .. })
    ));
    assert!(matches!(
        game.begins_a_mod(&camp, " !"),
        Err(Error::NoNameForAPack { .. })
    ));
    assert!(!camp.exists());

    game.begins_a_mod(&camp, "Camp").expect("a mod");

    let manifest: Manifest = manifest_of(&camp).expect("what it says of itself");

    assert!(is_a_mods_folder(&camp) && !is_a_mods_folder(&making.path("walk")));
    assert_eq!(manifest.name, "Camp");
    assert_eq!(manifest.credit.by, None);
    assert!(
        !manifest
            .written()
            .contains(&*making.path("game").to_string_lossy())
    );
    assert!(matches!(
        game.begins_a_mod(&camp, "Another"),
        Err(Error::AlreadyThere { .. })
    ));

    let full = making.path("full");

    fs::create_dir_all(&full).expect("a folder");
    fs::write(full.join("notes.txt"), "kept").expect("a file");

    assert!(matches!(
        game.begins_a_mod(&full, "Full"),
        Err(Error::AlreadyThere { .. })
    ));

    let empty = making.path("empty");

    fs::create_dir_all(&empty).expect("an empty folder");
    game.begins_a_mod(&empty, "Empty").expect("a mod");

    assert!(is_a_mods_folder(&empty));

    let from_project = GameToMod::at(&making.path("walk")).expect("a project that takes mods");
    let over_project = making.path("over-project");

    assert!(matches!(
        from_project.begins_a_mod(&making.path("walk/nested"), "Nested"),
        Err(Error::WithinTheGame { .. })
    ));

    from_project
        .begins_a_mod(&over_project, "Over")
        .expect("a mod over a project");

    assert!(is_a_mods_folder(&over_project));

    let without_mods = Making::of(&PROJECT.replace("takes_mods = true", "takes_mods = false"));

    assert!(matches!(
        GameToMod::at(&without_mods.path("walk")),
        Err(Error::TakesNoMods { game }) if game == "Walk"
    ));

    assert_eq!(making.is_laid(), []);

    lets_go_of_the_game(&camp);

    assert!(!files::is_file(&camp.join("first.toml")));

    let said = fs::read_to_string(camp.join("pack.toml")).expect("what it says");

    fs::write(
        camp.join("pack.toml"),
        said.replace(
            "from_release = \"1.5\"",
            "from_release = \"2.0\"\nneeds = [\"Fire\"]",
        ),
    )
    .expect("what it says");

    assert!(matches!(
        making.is_laid()[..],
        [LeftOut::ForOtherReleases { .. }, LeftOut::Lacks { .. }]
    ));
}

#[test]
fn a_mod_is_tried_alone_and_what_the_person_chose_stays_as_it_was() -> io::Result<()> {
    let making = Making::begun();

    making.saves("first.toml", &FIRST.replace("40.0", "90.0"));

    let pack = making.is_packed();
    let scene = making.game().root.join("first.toml");
    let registry = || Ok(making.registry.clone());

    fs::create_dir_all(making.path("game/added"))?;

    for name in ["Loud", "Quiet"] {
        let folder = making.path(name);

        making
            .game()
            .begins_a_mod(&folder, name)
            .expect("another mod");
        pack_made(
            &folder,
            None,
            Some(&making.path(&format!("game/added/{name}.laurus"))),
            &making.folders(),
        )
        .expect("a pack");
    }

    let mut chosen = ModsOfAGame::around(&scene, &making.folders()).expect("its mods");

    chosen.turns(0);
    chosen.goes(0, Goes::Later);

    let kept = making.path("settings/games/Walk/mods.toml");
    let before = fs::read_to_string(&kept)?;

    tries_the_mod(&pack);

    for turn in 0..2 {
        let laid = if turn == 0 {
            lays_the_mods_of(&scene, &making.folders(), registry)
        } else {
            lays_the_mods_anew(&scene, &making.folders(), registry)
        };

        laid.expect("it is tried").went_well();

        let played = ModsPlayed::over(&making.game().root).expect("what is played");
        let names: Vec<&str> = played.named().map(|named| named.name.as_str()).collect();

        assert_eq!(names, ["Camp"]);
        assert_eq!(fs::read_to_string(&kept)?, before);
    }

    assert!((part::<Lamp>(&making.plays(), "lamp").lumens - 90.0).abs() < 1e-6);

    let said = fs::read_to_string(making.path("camp/pack.toml"))?;

    fs::write(
        making.path("camp/pack.toml"),
        said.replace("from_release = \"1.5\"", "from_release = \"2.0\""),
    )?;
    making.is_packed();

    assert!(matches!(
        lays_the_mods_of(&scene, &making.folders(), registry),
        Err(Error::ModNotTried { .. })
    ));

    Ok(())
}
