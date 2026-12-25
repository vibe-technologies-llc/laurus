use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
    process,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread::{sleep, spawn},
    time::{Duration, Instant},
};

use glam::DVec3;
use laurus_asset::{Heights, write_whole};
use laurus_runtime::{Folders, Game, Held, PrefabFiles, Scenario};
use laurus_scene::{
    Id, Lamp, Part as _, Place, Region, Registry, Scene, Sky, Standing, Value, Written,
};

use super::{
    Among, Document, Grid, Hand, Hung, Placing, Refusal, StillSaid, Texts, Unfit, called_after,
    cutting::Cutting, standing_in::ACTS_ON_WHAT_IT_HANGS_FROM,
};
use crate::error::{Error, Result};

mod among;
mod clips;
mod effects;
mod materials;
mod stories;

const HILLS: &str = "hills.png";
const COMES_WITHIN: Duration = Duration::from_secs(20);

struct Gate {
    open: Arc<AtomicBool>,
    refuses: Arc<AtomicBool>,
    began: Arc<AtomicUsize>,
}

impl Gate {
    fn closed() -> Self {
        Self {
            open: Arc::new(AtomicBool::new(false)),
            refuses: Arc::new(AtomicBool::new(false)),
            began: Arc::new(AtomicUsize::new(0)),
        }
    }

    fn lets_through(&self) {
        self.open.store(true, Ordering::SeqCst);
    }

    fn holds_back(&self) {
        self.open.store(false, Ordering::SeqCst);
    }

    fn times_begun(&self) -> usize {
        self.began.load(Ordering::SeqCst)
    }

    fn writer(&self) -> impl Fn(&Path, &Heights) -> laurus_asset::Result<()> + Send + Sync + use<> {
        let (open, refuses, began) = (
            Arc::clone(&self.open),
            Arc::clone(&self.refuses),
            Arc::clone(&self.began),
        );

        move |path, heights| {
            began.fetch_add(1, Ordering::SeqCst);

            while !open.load(Ordering::SeqCst) {
                sleep(Duration::from_millis(1));
            }

            if refuses.load(Ordering::SeqCst) {
                return Err(laurus_asset::Error::Writing {
                    path: path.to_owned(),
                    source: io::ErrorKind::PermissionDenied.into(),
                });
            }

            write_whole(path, &[&heights.as_png()])
        }
    }
}

fn a_document_over_a_picture(scratch: &Scratch, gate: &Gate) -> (Document, Arc<Heights>, PathBuf) {
    let path = scratch.0.join(HILLS);
    let first = Arc::new(Heights::made(65, 65, |_, _| 0.1));
    let mut document = scratch.opened(STREET);

    fs::write(&path, first.as_png()).expect("a picture");
    document
        .takes_in_a_picture(HILLS, &path, || Ok(Arc::clone(&first)))
        .expect("a picture");
    document.writes_pictures_with(gate.writer());

    (document, first, path)
}

fn drawn(document: &mut Document, level: f32) -> Arc<Heights> {
    let before = Arc::clone(document.picture(HILLS).expect("a picture"));
    let heights = Arc::new(before.filled_like(level));

    document.edit("raise", None, |editing| editing.draw(HILLS, &heights));

    heights
}

fn written_in(path: &Path) -> Heights {
    Heights::read(path).expect("a picture")
}

fn finishes_saving(document: &mut Document) -> Result<()> {
    let began = Instant::now();

    loop {
        let finished = document.finishes_saving();

        if let Some(finished) = finished
            && (finished.is_err() || !document.is_saving())
        {
            return finished;
        }

        assert!(began.elapsed() < COMES_WITHIN, "it never finished");

        sleep(Duration::from_millis(1));
    }
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(named: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("laurus-editor-{named}-{}", process::id()));

        fs::create_dir_all(&folder).expect("a scratch folder");

        Self(folder)
    }

    fn opened(&self, text: &str) -> Document {
        let path = self.0.join("scene.toml");

        fs::write(&path, text).expect("a scene");

        self.again()
    }

    fn again(&self) -> Document {
        self.known_to(Registry::default())
    }

    fn folders(&self) -> Folders {
        Folders {
            sources: self.0.clone(),
            library: self.0.clone(),
            settings: self.0.clone(),
            saves: self.0.clone(),
            upscalers: self.0.clone(),
            packs: self.0.join("packs"),
        }
    }

    fn known_to(&self, registry: Registry) -> Document {
        let path = self.0.join("scene.toml");

        let mut prefabs = PrefabFiles::beside(&path, &self.folders());

        let scene = prefabs.opened(&path, &registry).expect("a scene");

        Document::of(&path, scene, prefabs, registry)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn ids(of: &[&str]) -> BTreeSet<Id> {
    of.iter().copied().map(id).collect()
}

fn at(x: f64) -> Place {
    Place {
        at: [x, 0.0, 0.0],
        ..Place::default()
    }
}

const STREET: &str = "laurus = \"scene\"\nversion = 1\n\
     [entities.post]\nplace.at = [1.0, 0.0, 0.0]\nplace.bearing = 90.0\n\
     [entities.lamp]\nparent = \"post\"\nplace.at = [0.0, 2.0, 0.0]\nlamp.lumens = 100.0\n";

#[test]
fn what_was_done_is_undone_and_done_again_and_says_what_the_world_must_follow() {
    let scratch = Scratch::new("undo");
    let mut document = scratch.opened(STREET);

    let opened = document.scene().clone();

    document.set(&ids(&["lamp"]), "lamp", "lumens", &Value::Number(5.0), None);

    let changed = document.take_what_changed().expect("a change");
    let after = document.scene().clone();

    assert_eq!(changed.entities, ids(&["lamp"]));
    assert!(!changed.whole && document.is_unsaved());
    assert_eq!(
        after.entities[&id("lamp")]
            .part::<Lamp>()
            .map(|lamp| lamp.lumens),
        Some(5.0)
    );

    document.delete(&ids(&["post"]));

    assert!(document.scene().entities.is_empty());

    document.undo();

    assert_eq!(document.scene(), &after);

    document.undo();

    assert_eq!(document.scene(), &opened);
    assert!(!document.is_unsaved());
    assert_eq!(
        document.take_what_changed().map(|changed| changed.entities),
        Some(ids(&["lamp", "post"]))
    );

    document.redo();
    document.redo();

    assert!(document.scene().entities.is_empty());

    document.undo();
    document.add("wall", Written::default(), &Among::ByItsId);

    assert_eq!(document.can_redo(), None);
}

#[test]
fn what_one_hand_does_is_one_deed() {
    let scratch = Scratch::new("hand");
    let mut document = scratch.opened(STREET);

    let opened = document.scene().clone();
    let lamp = ids(&["lamp"]);

    for lumens in 1..50 {
        document.set(
            &lamp,
            "lamp",
            "lumens",
            &Value::Number(f64::from(lumens)),
            Some(Hand(7)),
        );
    }

    document.lets_go();
    document.set(&lamp, "lamp", "lumens", &Value::Number(0.0), Some(Hand(7)));
    document.undo();

    assert_eq!(
        document.scene().entities[&id("lamp")]
            .part::<Lamp>()
            .map(|lamp| lamp.lumens),
        Some(49.0)
    );

    document.undo();

    assert_eq!(document.scene(), &opened);
    assert_eq!(document.can_undo(), None);
}

#[test]
fn a_value_that_makes_no_sense_changes_nothing() {
    let scratch = Scratch::new("refused");
    let mut document = scratch.opened(STREET);

    document.set(
        &ids(&["lamp"]),
        "lamp",
        "lumens",
        &Value::Number(-5.0),
        None,
    );
    document.set(&ids(&["lamp"]), "lamp", "lumens", &Value::Flag(true), None);
    document.set(&ids(&["post"]), "lamp", "lumens", &Value::Number(5.0), None);

    assert_eq!(document.can_undo(), None);

    document.edit("sky", None, |editing| {
        editing.whole().insert(
            "sky".to_owned(),
            laurus_scene::Part::written(&Sky::default()),
        );
    });
    document.set(&BTreeSet::new(), "sky", "lux", &Value::Number(7.0), None);

    assert_eq!(document.scene().part::<Sky>().map(|sky| sky.lux), Some(7.0));
    assert!(
        document
            .take_what_changed()
            .is_some_and(|changed| changed.whole)
    );
}

#[test]
fn what_is_hung_elsewhere_stays_where_it_stood() {
    let scratch = Scratch::new("hang");
    let mut document = scratch.opened(STREET);

    let stood = document.standing(&id("lamp"));

    document.hang(&ids(&["post"]), Some(&id("lamp")));

    assert_eq!(document.can_undo(), None);

    document.hang(&ids(&["lamp"]), None);

    assert_eq!(document.scene().entities[&id("lamp")].parent, None);
    assert!(document.standing(&id("lamp")).at.distance(stood.at) < 1e-5);
    assert!(
        document
            .standing(&id("lamp"))
            .turned
            .abs_diff_eq(stood.turned, 1e-5)
    );

    document.hang(&ids(&["lamp"]), Some(&id("post")));

    assert!(
        document
            .standing(&id("lamp"))
            .at
            .distance(DVec3::new(1.0, 2.0, 0.0))
            < 1e-5
    );
}

#[test]
fn prefabs_are_placed_copied_and_written_back_as_what_changes_in_them() {
    let scratch = Scratch::new("prefab");

    fs::write(scratch.0.join("Old Lantern.toml"), STREET).expect("a prefab");

    let mut document = scratch.opened("laurus = \"scene\"\nversion = 1\n");

    let placed = document
        .place_under("Old Lantern.toml", &at(3.0), None, &Among::ByItsId)
        .expect("a prefab")
        .expect("an id");

    assert_eq!(placed, id("old-lantern"));

    document.set(
        &ids(&["old-lantern/lamp"]),
        "lamp",
        "lumens",
        &Value::Number(9.0),
        None,
    );

    let copies = document.duplicate(&ids(&["old-lantern", "old-lantern/lamp"]));

    assert_eq!(copies, ids(&["old-lantern-2"]));

    document.delete(&ids(&["old-lantern-2/post"]));
    document.save().expect("it is saved");

    assert!(!document.is_unsaved());

    let text = fs::read_to_string(document.path()).expect("the scene");
    let again = scratch.again();

    assert!(!text.contains("lumens = 100"), "{text}");
    assert!(text.contains("gone = true"), "{text}");
    assert_eq!(
        again.scene().entities.keys().collect::<Vec<_>>(),
        document.scene().entities.keys().collect::<Vec<_>>()
    );
    assert_eq!(
        again.scene().entities[&id("old-lantern/lamp")]
            .part::<Lamp>()
            .map(|lamp| lamp.lumens),
        Some(9.0)
    );
}

#[test]
fn what_is_remembered_is_bounded_and_what_was_forgotten_is_still_unsaved() {
    let scratch = Scratch::new("bounded");
    let mut document = scratch.opened("laurus = \"scene\"\nversion = 1\n");

    for _ in 0..1100 {
        document.add("wall", Written::default(), &Among::ByItsId);
    }

    while document.can_undo().is_some() {
        document.undo();
    }

    assert_eq!(document.scene().entities.len(), 100);
    assert!(document.is_unsaved());
    assert_ne!(document.scene(), &Scene::default());
}

#[test]
fn what_is_remembered_of_pictures_is_bounded_in_bytes_and_what_is_left_goes_back_exactly() {
    const STROKES: u16 = 40;

    let scratch = Scratch::new("bounded-pictures");
    let path = scratch.0.join("hills.png");
    let mut document = scratch.opened(STREET);

    let first = Arc::new(Heights::made(2049, 2049, |_, _| 0.0));

    document
        .takes_in_a_picture("hills.png", &path, || Ok(Arc::clone(&first)))
        .expect("a picture");

    let drawn: Vec<_> = (1..=STROKES)
        .map(|stroke| Arc::new(first.filled_like(f32::from(stroke) / f32::from(STROKES))))
        .collect();

    for heights in &drawn {
        document.edit("raise", None, |editing| editing.draw("hills.png", heights));
    }

    let mut undone = 0;

    while document.can_undo().is_some() {
        document.undo();
        undone += 1;
    }

    let left = usize::from(STROKES) - 1 - undone;

    assert!((2..30).contains(&undone), "{undone}");
    assert!(
        document
            .picture("hills.png")
            .is_some_and(|picture| Arc::ptr_eq(picture, &drawn[left]))
    );
    assert!(document.is_unsaved());
}

#[test]
fn a_file_gives_its_name_to_what_is_made_of_it() {
    assert_eq!(called_after("models/Old Lantern_02.glb"), "old-lantern-02");
    assert_eq!(called_after("—.glb"), "entity");
}

#[test]
fn what_is_copied_is_text_that_another_scene_takes_in_under_names_of_its_own() {
    let from = Scratch::new("copied-from");
    let into = Scratch::new("copied-into");

    let shelf = "laurus = \"scene\"\nversion = 1\n\n[entities.board]\nname = \"Board\"\n";

    for scratch in [&from, &into] {
        fs::write(scratch.0.join("shelf.toml"), shelf).expect("a prefab");
    }

    let mut document = from.opened(
        r#"laurus = "scene"
version = 1

[entities.room]
place = { at = [10.0, 0.0, 0.0], bearing = 90.0 }

[entities.table]
parent = "room"
place.at = [0.0, 1.0, -2.0]

[entities.cup]
parent = "table"
place.at = [0.0, 1.0, 0.0]
"#,
    );

    let shelf = document
        .place_under("shelf.toml", &at(3.0), None, &Among::ByItsId)
        .expect("a prefab")
        .expect("an id");
    let text = document
        .copied(&BTreeSet::from([id("table"), shelf]))
        .expect("text");

    assert!(text.contains("from = \"shelf.toml\""), "{text}");
    assert!(!text.contains("Board"), "{text}");

    let mut other =
        into.opened("laurus = \"scene\"\nversion = 1\n\n[entities.table]\nname = \"Another\"\n");

    let pasted = other.paste(&text).expect("entities");

    assert_eq!(pasted, ids(&["table-2", "shelf"]));
    assert_eq!(
        other.scene().entities[&id("cup")].parent,
        Some(id("table-2"))
    );
    assert!(other.scene().entities.contains_key(&id("shelf/board")));
    assert!(
        other
            .standing(&id("cup"))
            .at
            .abs_diff_eq(document.standing(&id("cup")).at, 1e-3)
    );

    other.save().expect("it is saved");

    let revision = other.revision();

    assert!(other.paste("a line from a letter").is_err());
    assert_eq!(other.revision(), revision);
    assert_eq!(other.can_undo(), Some("paste"));
}

#[test]
fn what_is_written_elsewhere_is_taken_up_beside_what_is_not_saved_and_can_be_undone() {
    const PLACED: &str = "[entities.lantern]\nfrom = \"lantern.toml\"\n";
    const LANTERN: &str =
        "laurus = \"scene\"\nversion = 1\n[entities.flame]\nlamp.lumens = 100.0\n";

    let scratch = Scratch::new("elsewhere");
    let prefab = scratch.0.join("lantern.toml");
    let scene = scratch.0.join("scene.toml");

    fs::write(&prefab, LANTERN).expect("a prefab");

    let mut document = scratch.opened(&format!("{STREET}{PLACED}"));

    let lumens = |document: &Document, of: &str| {
        document.scene().entities[&id(of)]
            .part::<Lamp>()
            .map(|lamp| lamp.lumens)
    };
    let itself = [scene.to_string_lossy().into_owned()].into();
    let lantern = ["lantern.toml".to_owned()].into();

    document.save().expect("it is saved");

    assert!(!document.follows_its_files(&itself).expect("it follows"));

    fs::write(&prefab, LANTERN.replace("100", "50")).expect("a prefab");

    assert!(document.follows_its_files(&lantern).expect("it follows"));
    assert_eq!(lumens(&document, "lantern/flame"), Some(50.0));
    assert!(!document.is_unsaved());

    document.rename(&id("post"), "a post", Hand(1));

    let text = fs::read_to_string(&scene).expect("the scene");

    fs::write(&scene, "this is no scene").expect("a scene");

    assert!(document.follows_its_files(&itself).is_err());

    fs::write(&scene, text.replace("100", "70")).expect("a scene");

    assert!(document.follows_its_files(&itself).expect("it follows"));
    assert_eq!(lumens(&document, "lamp"), Some(70.0));
    assert_eq!(
        document.scene().entities[&id("post")].name.as_deref(),
        Some("a post")
    );
    assert!(document.is_unsaved());

    document.undo();

    assert_eq!(lumens(&document, "lamp"), Some(100.0));
    assert_eq!(lumens(&document, "lantern/flame"), Some(50.0));
}

#[test]
fn what_nobody_watches_is_taken_up_when_it_is_asked_after() {
    const PLACED: &str = "[entities.lantern]\nfrom = \"lantern.toml\"\n";
    const LANTERN: &str =
        "laurus = \"scene\"\nversion = 1\n[entities.flame]\nlamp.lumens = 100.0\n";

    let scratch = Scratch::new("asked-after");
    let prefab = scratch.0.join("lantern.toml");
    let scene = scratch.0.join("scene.toml");

    fs::write(&prefab, LANTERN).expect("a prefab");

    let mut document = scratch.opened(&format!("{STREET}{PLACED}"));

    let lumens = |document: &Document, of: &str| {
        document.scene().entities[&id(of)]
            .part::<Lamp>()
            .map(|lamp| lamp.lumens)
    };
    let follows = |document: &mut Document| {
        document
            .takes_up_what_was_written_elsewhere()
            .expect("it follows")
    };

    assert!(!follows(&mut document));

    fs::write(&prefab, LANTERN.replace("100", "5000")).expect("a prefab");

    assert!(follows(&mut document));
    assert!(!follows(&mut document));
    assert_eq!(lumens(&document, "lantern/flame"), Some(5000.0));

    document.rename(&id("post"), "a post", Hand(1));
    fs::write(&scene, STREET.replace("100", "70")).expect("a scene");

    assert!(follows(&mut document));
    assert_eq!(lumens(&document, "lamp"), Some(70.0));
    assert!(!document.scene().entities.contains_key(&id("lantern")));
    assert_eq!(
        document.scene().entities[&id("post")].name.as_deref(),
        Some("a post")
    );
}

fn said_to_have_been_called(path: &Path) -> Vec<String> {
    let text = fs::read_to_string(path).expect("a scene");

    text.lines()
        .skip_while(|line| !line.starts_with("called_anew"))
        .skip(1)
        .take_while(|line| *line != "]")
        .map(|line| line.trim().to_owned())
        .collect()
}

#[test]
fn a_scene_says_what_was_called_anew_once_it_is_saved_and_nothing_of_what_was_never_on_disk() {
    let scratch = Scratch::new("says-what-was-called");
    let path = scratch.0.join("scene.toml");

    let mut document = scratch.opened(STREET);

    document.save().expect("a save");

    let untouched = fs::read_to_string(&path).expect("a scene");

    assert!(!untouched.contains("called_anew"), "{untouched}");

    let stone = document
        .add("stone", Written::default().with(&at(4.0)), &Among::ByItsId)
        .expect("a stone");

    document.calls(&stone, &id("rock"));
    document.calls(&id("post"), &id("pole"));
    document.calls(&id("lamp"), &id("lantern"));
    document.undo();

    assert_eq!(said_to_have_been_called(&path), Vec::<String>::new());

    document.save().expect("a save");

    assert_eq!(said_to_have_been_called(&path), ["[\"post\", \"pole\"],"]);

    document.calls(&id("rock"), &id("boulder"));
    document.calls(&id("pole"), &id("post"));
    document.save().expect("a save");

    let all = [
        "[\"post\", \"pole\"],",
        "[\"rock\", \"boulder\"],",
        "[\"pole\", \"post\"],",
    ];

    assert_eq!(said_to_have_been_called(&path), all);

    document.undo();
    document.save().expect("a save");

    assert_eq!(said_to_have_been_called(&path)[..3], all);
    assert_eq!(
        said_to_have_been_called(&path)[3..],
        ["[\"post\", \"pole\"],"]
    );
    assert_eq!(
        document.scene().called_anew,
        scratch.again().scene().called_anew
    );
}

#[test]
fn what_is_played_before_it_is_saved_and_what_is_kept_of_it_say_what_was_called_anew_too() {
    let scratch = Scratch::new("says-it-before-it-is-saved");

    let mut document = scratch.opened(STREET);

    document.calls(&id("post"), &id("pole"));

    let kept = document.put_into_text()().expect("a text");

    assert!(kept.contains("[\"post\", \"pole\"]"), "{kept}");

    let written = fs::read_to_string(scratch.0.join("scene.toml")).expect("a scene");

    fs::write(
        scratch.0.join("scene.toml"),
        written.replace(
            "version = 1\n",
            "version = 1\ncalled_anew = [[\"kerb\", \"lamp\"]]\n",
        ),
    )
    .expect("a scene");
    document
        .takes_up_what_was_written_elsewhere()
        .expect("it follows");

    let kept = document.put_into_text()().expect("a text");

    assert!(
        kept.contains("    [\"kerb\", \"lamp\"],\n    [\"post\", \"pole\"],\n"),
        "{kept}"
    );
}

#[test]
fn many_deeds_gathered_are_undone_and_done_again_as_one() {
    let scratch = Scratch::new("gathered");

    let mut document = scratch.opened(STREET);

    let at_first = document.scene().clone();

    let made = document
        .as_one(|document| -> Result<_> {
            let stone = document.add("stone", Written::default().with(&at(4.0)), &Among::ByItsId);

            document.rename(&id("post"), "a post", Hand(1));
            document.calls(&id("post"), &id("pole"));
            document.calls(&id("pole"), &id("mast"));
            document.hang(&ids(&["stone"]), Some(&id("mast")));

            Ok(stone)
        })
        .expect("all of them");

    let after = document.scene().clone();

    assert_eq!(made, Some(id("stone")));
    assert_eq!(after.entities[&id("lamp")].parent, Some(id("mast")));
    assert_eq!(document.can_undo(), Some("several things at once"));
    assert_eq!(
        document.take_what_is_called_anew(),
        [[id("post"), id("pole")], [id("pole"), id("mast")]]
    );

    document.undo();

    assert_eq!(document.scene(), &at_first);
    assert_eq!(document.can_undo(), None);
    assert!(!document.is_unsaved());
    assert_eq!(
        document.take_what_is_called_anew(),
        [[id("mast"), id("pole")], [id("pole"), id("post")]]
    );

    document.redo();

    assert_eq!(document.scene(), &after);
}

#[test]
fn deeds_gathered_are_all_taken_back_when_one_is_refused_and_none_is_left_of_nothing() {
    let scratch = Scratch::new("refused");

    let mut document = scratch.opened(STREET);

    document.rename(&id("post"), "a post", Hand(1));
    document.undo();

    let at_first = document.scene().clone();

    let refused = document.as_one(|document| {
        document.delete(&ids(&["post"]));
        document.add("stone", Written::default(), &Among::ByItsId);

        Err::<(), _>("enough")
    });

    assert_eq!(refused, Err("enough"));
    assert_eq!(document.scene(), &at_first);
    assert_eq!(document.can_undo(), None);
    assert_eq!(document.can_redo(), Some("rename"));

    let nothing = document.as_one(|document| -> std::result::Result<(), ()> {
        document.add("stone", Written::default(), &Among::ByItsId);
        document.delete(&ids(&["stone"]));

        Ok(())
    });

    assert_eq!(nothing, Ok(()));
    assert_eq!(document.scene(), &at_first);
    assert_eq!(document.can_undo(), None);
    assert_eq!(document.can_redo(), Some("rename"));

    document.redo();

    assert_eq!(
        document.scene().entities[&id("post")].name.as_deref(),
        Some("a post")
    );
}

const HUT: &str = "laurus = \"scene\"\nversion = 1\n\
     [entities.shelf]\nplace.at = [0.0, 1.0, 0.0]\n\
     [entities.lamp]\nparent = \"shelf\"\nlamp.lumens = 100.0\ngaze.at = \"shelf\"\n";

const YARD: &str = "laurus = \"scene\"\nversion = 1\n\
     [entities.hut]\nfrom = \"hut.toml\"\nplace.at = [4.0, 0.0, 0.0]\n\
     [entities.\"hut/lamp\"]\nreach.at = \"guard\"\n\
     [entities.\"hut/bench\"]\nparent = \"hut/shelf\"\ngaze.at = \"hut/lamp\"\n\
     [entities.cup]\nparent = \"hut/shelf\"\n\
     [entities.guard]\ngaze.at = \"hut/lamp\"\nreach.at = \"cup\"\n\
     pans.follows = \"cup\\nhut\\nhut/lamp\"\n\
     script = { file = \"guard.rhai\", watches = \"hut\", says = \"hello\", near = \"hut/shelf\" }\n";

fn a_yard(scratch: &Scratch) -> Document {
    fs::write(scratch.0.join("hut.toml"), HUT).expect("a prefab");
    fs::write(scratch.0.join("scene.toml"), YARD).expect("a scene");
    scratch.known_to(Game::default().registry().clone())
}

#[test]
fn every_place_that_names_an_entity_follows_it_to_another_id_and_comes_back_at_once() {
    let scratch = Scratch::new("called");
    let mut document = a_yard(&scratch);

    let opened = document.scene().clone();
    let word = |document: &Document, of: &str, part: &str, field: &str| {
        document.scene().entities[&id(of)].parts[part][field]
            .as_str()
            .map(str::to_owned)
    };

    assert!(opened.strays.contains_key(&id("hut/bench")));
    assert_eq!(document.may_be_called(&id("hut"), "shed"), Ok(id("shed")));
    assert_eq!(document.calls(&id("hut"), &id("shed")), 2);

    let entities = &document.scene().entities;
    let called: Vec<&str> = entities.keys().map(Id::as_str).collect();

    assert_eq!(called, ["cup", "guard", "shed", "shed/lamp", "shed/shelf"]);
    assert_eq!(entities[&id("cup")].parent, Some(id("shed/shelf")));
    assert_eq!(entities[&id("shed/lamp")].parent, Some(id("shed/shelf")));

    for (of, part, field, says) in [
        ("guard", "gaze", "at", "shed/lamp"),
        ("guard", "reach", "at", "cup"),
        ("guard", "pans", "follows", "cup\nshed\nshed/lamp"),
        ("guard", "script", "watches", "shed"),
        ("guard", "script", "near", "shed/shelf"),
        ("guard", "script", "says", "hello"),
        ("shed/lamp", "gaze", "at", "shelf"),
        ("shed/lamp", "reach", "at", "guard"),
    ] {
        assert_eq!(
            word(&document, of, part, field).as_deref(),
            Some(says),
            "{of}"
        );
    }

    let stray = &document.scene().strays[&id("shed/bench")];

    assert_eq!(stray.parent, Some(id("shed/shelf")));
    assert_eq!(document.scene().strays.len(), 1);
    assert_eq!(
        document.take_what_is_called_anew(),
        [[id("hut"), id("shed")]]
    );

    let renamed = document.scene().clone();

    document.save().expect("a save");

    assert_eq!(
        scratch
            .known_to(Game::default().registry().clone())
            .scene()
            .entities,
        renamed.entities
    );

    document.undo();

    assert_eq!(document.scene().entities, opened.entities);
    assert_eq!(document.scene().strays, opened.strays);
    assert_eq!(
        document.take_what_is_called_anew(),
        [[id("shed"), id("hut")]]
    );

    document.redo();

    assert_eq!(document.scene(), &renamed);

    document.calls(&id("guard"), &id("keeper"));

    assert_eq!(
        word(&document, "shed/lamp", "reach", "at").as_deref(),
        Some("keeper")
    );
}

#[test]
fn an_id_that_cannot_be_given_is_refused_with_the_reason() {
    let scratch = Scratch::new("unfit");
    let mut document = a_yard(&scratch);

    let refused = |document: &Document, of: &str, typed: &str| {
        document
            .may_be_called(&id(of), typed)
            .expect_err("a reason")
    };

    for (of, typed, why) in [
        ("guard", "", Unfit::Nothing),
        ("guard", "Keeper", Unfit::NotAnId),
        ("guard", "the keeper", Unfit::NotAnId),
        ("guard", "hut/keeper", Unfit::SaysItIsInside),
        ("guard", "cup", Unfit::Taken { by: id("cup") }),
        (
            "hut/lamp",
            "lantern",
            Unfit::GivenByItsPrefab { placed: id("hut") },
        ),
        (
            "guard",
            "lamp",
            Unfit::MistakenBy {
                asking: id("hut/lamp"),
            },
        ),
    ] {
        assert_eq!(refused(&document, of, typed), why);
    }

    assert_eq!(document.may_be_called(&id("cup"), "lamp"), Ok(id("lamp")));
    assert_eq!(document.may_be_called(&id("cup"), "cup"), Ok(id("cup")));
    assert!(matches!(
        refused(&document, "hut", &"a".repeat(255)),
        Unfit::TooLongFor { .. }
    ));

    document.edit("take the hut", None, |editing| editing.take(&id("hut")));

    assert!(matches!(
        refused(&document, "cup", "hut"),
        Unfit::Taken { by } if by.is_in(&id("hut"))
    ));
}

#[test]
fn what_a_script_still_says_is_found_by_the_line_for_those_that_carry_it() {
    let scratch = Scratch::new("still-says");
    let document = a_yard(&scratch);
    let texts = BTreeMap::from([(
        "guard.rhai".to_owned(),
        "fn on_begin() {\n    let cup = entity(\"cup\"); // \"hut\"\n    let lamp = entity(\"hut/lamp\");\n    say(\"lamp\");\n}\n"
            .to_owned(),
    )]);

    let said = |asking: &str, from: &str, to: &str| -> Vec<String> {
        document
            .would_still_say(&id(from), &id(to), [&id(asking)], &texts)
            .iter()
            .map(ToString::to_string)
            .collect()
    };

    assert_eq!(
        said("guard", "hut", "shed"),
        ["guard.rhai, line 3, still says \"hut/lamp\", which is \"shed/lamp\" now"]
    );
    assert_eq!(
        said("guard", "cup", "mug"),
        ["guard.rhai, line 2, still says \"cup\", which is \"mug\" now"]
    );
    assert!(said("guard", "guard", "keeper").is_empty());
    assert_eq!(said("hut/shelf", "hut", "shed").len(), 1);
}

#[test]
fn what_a_game_holds_is_kept_tidied_and_never_under_a_parent_the_scene_does_not_have() {
    let scratch = Scratch::new("beside");
    let mut document = scratch.opened(STREET);

    let opened = document.scene().clone();
    let lamp = opened.entities[&id("lamp")].clone();
    let place = *document.registry().part(Place::NAME).expect("places");
    let beside = |document: &Document, held: Held, is_held_by_a_joint| {
        document
            .beside(&id("lamp"), held, is_held_by_a_joint)
            .expect("a lamp")
    };
    let held = |parent: Option<&str>, at: [f64; 3]| Held {
        written: Written {
            parent: parent.map(id),
            ..lamp.clone().with(&Place {
                at,
                ..Place::default()
            })
        },
        ..Held::default()
    };

    let jitters = beside(&document, held(Some("post"), [0.0, 2.000_001, 0.0]), false);

    assert!(!jitters.differs());

    let moved = held(Some("post"), [0.0, 2.500_01, 0.0]);

    assert_eq!(
        beside(&document, moved.clone(), false).field(&place, "at"),
        Some(Value::Three([0.0, 2.5, 0.0]))
    );
    assert!(!beside(&document, moved, true).differs());

    let carried = beside(&document, held(Some("crane"), [0.0, 9.0, 0.0]), false);

    assert_eq!(carried.hung, Hung::FromWhatTheSceneLacks(Some(id("crane"))));
    assert!(!carried.differs());

    let nameless = Held {
        hangs_from_the_nameless: true,
        ..held(None, [0.0, 9.0, 0.0])
    };

    assert!(!beside(&document, nameless, false).differs());

    let let_go = beside(&document, held(None, [1.0, 0.25, 0.0]), false);

    assert_eq!(let_go.hung, Hung::FromAnother(None));
    assert_eq!(let_go.field(&place, "at"), None);

    document
        .keeps([(Some(id("lamp")), let_go.with_everything())])
        .expect("it makes sense");

    let kept = &document.scene().entities[&id("lamp")];

    assert_eq!(kept.parent, None);
    assert_eq!(
        kept.part::<Place>().map(|place| place.at),
        Some([1.0, 0.25, 0.0])
    );

    document.undo();

    assert_eq!(document.scene(), &opened);

    let around_itself = Written {
        parent: Some(id("lamp")),
        ..Written::default()
    };

    assert!(document.keeps([(Some(id("post")), around_itself)]).is_err());
    assert_eq!(document.scene(), &opened);
    assert_eq!(document.can_redo(), None);
}

#[test]
fn a_save_goes_on_beside_the_document_and_the_old_file_is_whole_until_it_is_done() {
    let scratch = Scratch::new("saving-beside");
    let gate = Gate::closed();

    let (mut document, first, path) = a_document_over_a_picture(&scratch, &gate);

    let shaped = drawn(&mut document, 0.6);

    document.save().expect("a save begins");

    assert!(document.is_saving());
    assert!(document.is_unsaved());
    assert_eq!(written_in(&path), *first);

    gate.lets_through();
    finishes_saving(&mut document).expect("a save");

    assert!(!document.is_saving());
    assert!(!document.is_unsaved());
    assert_eq!(written_in(&path), *shaped);
}

#[test]
fn a_save_asked_while_one_goes_on_ends_with_the_newest() {
    let scratch = Scratch::new("saving-again");
    let gate = Gate::closed();

    let (mut document, _, path) = a_document_over_a_picture(&scratch, &gate);

    drawn(&mut document, 0.4);
    document.save().expect("a save begins");

    let newest = drawn(&mut document, 0.8);

    document.save().expect("a save is asked for again");

    assert!(document.is_saving());

    gate.lets_through();
    finishes_saving(&mut document).expect("a save");

    assert_eq!(written_in(&path), *newest);
    assert_eq!(gate.times_begun(), 2);
    assert!(!document.is_unsaved());
}

#[test]
fn a_save_that_fails_leaves_the_document_unsaved_and_the_scene_as_it_was() {
    let scratch = Scratch::new("saving-fails");
    let gate = Gate::closed();

    let (mut document, first, path) = a_document_over_a_picture(&scratch, &gate);

    let shaped = drawn(&mut document, 0.7);

    document.add("wall", Written::default(), &Among::ByItsId);

    let scene = fs::read_to_string(scratch.0.join("scene.toml")).expect("a scene");

    gate.refuses.store(true, Ordering::SeqCst);
    gate.lets_through();
    document.save().expect("a save begins");

    let failed = finishes_saving(&mut document);

    assert!(
        matches!(failed, Err(Error::SavingAPicture { .. })),
        "{failed:?}"
    );
    assert!(document.is_unsaved());
    assert!(!document.is_saving());
    assert_eq!(written_in(&path), *first);
    assert_eq!(
        fs::read_to_string(scratch.0.join("scene.toml")).expect("a scene"),
        scene
    );

    gate.refuses.store(false, Ordering::SeqCst);
    document.save().expect("a save begins");
    finishes_saving(&mut document).expect("a save");

    assert!(!document.is_unsaved());
    assert_eq!(written_in(&path), *shaped);
    assert!(
        fs::read_to_string(scratch.0.join("scene.toml"))
            .expect("a scene")
            .contains("wall")
    );
}

#[test]
fn what_a_save_wrote_is_not_taken_for_what_another_program_wrote() {
    let scratch = Scratch::new("saving-own-write");
    let gate = Gate::closed();

    let (mut document, _, path) = a_document_over_a_picture(&scratch, &gate);

    let shaped = drawn(&mut document, 0.5);
    let files = BTreeSet::from([HILLS.to_owned()]);

    document.save().expect("a save begins");
    gate.lets_through();

    let began = Instant::now();

    while written_in(&path) != *shaped {
        assert!(began.elapsed() < COMES_WITHIN, "it was never written");

        sleep(Duration::from_millis(1));
    }

    let times = document.times_changed();

    assert!(!document.follows_its_files(&files).expect("followed"));
    assert_eq!(document.times_changed(), times);
    assert!(Arc::ptr_eq(
        document.picture(HILLS).expect("a picture"),
        &shaped
    ));

    finishes_saving(&mut document).expect("a save");

    assert!(!document.follows_its_files(&files).expect("followed"));
    assert_eq!(document.times_changed(), times);
    assert!(Arc::ptr_eq(
        document.picture(HILLS).expect("a picture"),
        &shaped
    ));
    assert!(!document.is_unsaved());
}

#[test]
fn a_document_that_is_let_go_of_finishes_what_it_was_writing() {
    let scratch = Scratch::new("saving-let-go");
    let gate = Gate::closed();

    let (mut document, _, path) = a_document_over_a_picture(&scratch, &gate);

    let shaped = drawn(&mut document, 0.9);

    document.save().expect("a save begins");

    let opens = Arc::clone(&gate.open);
    let later = spawn(move || {
        sleep(Duration::from_millis(50));
        opens.store(true, Ordering::SeqCst);
    });

    drop(document);
    later.join().expect("it opens");

    assert_eq!(written_in(&path), *shaped);
    assert_eq!(gate.times_begun(), 1);

    gate.holds_back();
}

const FIELD: &str = "laurus = \"scene\"\nversion = 1\n\
     [entities.eye]\nplace.at = [5.0, 2.0, 5.0]\nview = {}\n\
     [entities.stake]\nplace.at = [15.0, 0.0, 5.0]\nplace.bearing = 40.0\n\
     [entities.rag]\nparent = \"stake\"\nplace.at = [0.0, 1.25, 0.5]\n\
     [entities.crow]\nplace.at = [17.0, 3.0, 2.0]\ngaze.at = \"rag\"\n\
     [entities.well]\nplace.at = [-25.0, -1.5, 35.0]\n\
     [entities.herder]\nplace.at = [-24.0, 0.0, 34.0]\nwalker = {}\ngaze.at = \"bell\"\n\
     [entities.bell]\nplace.at = [-22.0, 0.0, 33.0]\nname = \"The bell\"\n\
     [entities.wide]\nplace.at = [18.0, 0.0, 3.0]\n\
     [entities.wider]\nparent = \"wide\"\nplace.at = [40.0, 0.0, 0.0]\n\
     [entities.manager]\nscript.file = \"manager.rhai\"\n";
const TENS: Grid = Grid {
    across: 10.0,
    seen_from: 30.0,
};

fn cut_by_tens(
    scratch: &Scratch,
    document: &mut Document,
) -> (Cutting, BTreeSet<Id>, BTreeSet<StillSaid>) {
    let cutting = document.cut_by_a_grid(TENS, &Texts::new(), |id| document.room_of(id));

    let (regions, still_said) = document
        .is_cut(&cutting, &Texts::new(), |piece, text| {
            let file = format!("{}.toml", piece.called);

            fs::write(scratch.0.join(&file), text).expect("a file");

            Ok(file)
        })
        .expect("cut");

    (cutting, regions, still_said)
}

#[test]
fn a_scene_is_cut_by_a_grid_in_one_deed_and_all_in_it_stands_where_it_stood_under_the_id_it_had() {
    let scratch = Scratch::new("cut");

    fs::write(scratch.0.join("scene.toml"), FIELD).expect("a scene");

    let mut document = scratch.known_to(Game::default().registry().clone());

    let before = document.scene().clone();
    let stood: BTreeMap<Id, Standing> = before
        .entities
        .keys()
        .map(|id| (id.clone(), document.standing(id)))
        .collect();

    let (cutting, regions, still_said) = cut_by_tens(&scratch, &mut document);

    assert_eq!(
        cutting.stays,
        ids(&["bell", "eye", "herder", "manager", "wide"])
    );
    assert_eq!(regions, ids(&["scene-1-4", "scene-5-1"]));
    assert!(still_said.is_empty());

    let entities = &document.scene().entities;

    for (id, stood) in &stood {
        let now = entities
            .keys()
            .find(|now| *now == id || now.as_str().ends_with(&format!("/{id}")))
            .expect("it kept its id");

        assert!(document.standing(now).at.distance(stood.at) < 1e-4, "{now}");
        assert!(
            document
                .standing(now)
                .turned
                .abs_diff_eq(stood.turned, 1e-5),
            "{now}"
        );
    }

    for region in &regions {
        let reach = entities[region].part::<Region>().expect("a region").reach;
        let stands = document.standing(region).at;
        let farthest = stood
            .iter()
            .filter(|(id, _)| {
                entities.contains_key(&id.within(region).expect("not too long an id"))
            })
            .map(|(_, stood)| stood.at.distance(stands))
            .fold(0.0, f64::max);

        assert!(f64::from(reach) >= 30.0 + farthest - 1e-3);
        assert!(f64::from(reach) <= 31.5 + farthest, "{reach} {farthest}");
    }

    assert_eq!(
        entities[&id("scene-5-1/crow")].parts["gaze"]["at"].as_str(),
        Some("rag")
    );

    let after = document.scene().clone();

    document.undo();

    assert_eq!(document.scene(), &before);
    assert_eq!(document.can_undo(), None);

    document.redo();

    assert_eq!(document.scene(), &after);

    document.save().expect("a save");

    assert_eq!(
        scratch
            .known_to(Game::default().registry().clone())
            .scene()
            .entities,
        after.entities
    );
}

const PLAYED: &str = "laurus = \"scene\"\nversion = 1\n\
     [entities.eye]\nplace.at = [0.0, 2.0, 8.0]\nview = {}\n\
     [entities.floor]\nplace.at = [0.0, -0.5, 0.0]\nsolid.size = [80.0, 1.0, 80.0]\n\
     [entities.crate]\nplace = { at = [-14.0, 3.0, 4.0], bearing = 20.0 }\n\
     solid.size = [1.0, 1.0, 1.0]\nbody = {}\n\
     [entities.wheel]\nplace.at = [23.0, 1.0, -7.0]\nscript.file = \"turns.rhai\"\n\
     [entities.spoke]\nparent = \"wheel\"\nplace.at = [0.0, 0.5, 0.0]\n";
const FRAMES_IT_IS_STILL_FALLING_AFTER: usize = 30;
const FRAMES_IT_LIES_AFTER: usize = 150;
const METRES_APART_IN_THE_AIR: f64 = 1e-6;
const METRES_A_LANDING_MAKES_OF_THE_ORDER_THINGS_CAME_IN: f64 = 0.02;
const TURNS: &str = "fn each_frame(seconds) {\n    let spoke = find(\"spoke\");\n    spoke.place.at.x += seconds;\n    me.place.bearing += 90.0 * seconds;\n}\n";

fn stands_once_played(scratch: &Scratch, frames: usize) -> BTreeMap<String, Standing> {
    let mut scenario = Scenario::open(
        &scratch.0.join("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scenario");

    for _ in 0..frames {
        scenario.advance(Duration::from_nanos(1_000_000_000 / 60), &[]);
    }

    let world = &mut scenario.game.world;

    world
        .query::<(&Id, &Standing)>()
        .iter(world)
        .filter_map(|(id, stands)| {
            let leaf = id.as_str().rsplit('/').next()?;

            Some((leaf.to_owned(), *stands))
        })
        .filter(|(leaf, _)| ["crate", "wheel", "spoke"].contains(&leaf.as_str()))
        .collect()
}

#[test]
fn a_scene_cut_by_a_grid_plays_as_the_whole_did() {
    let scratch = Scratch::new("cut-played");

    fs::write(scratch.0.join("scene.toml"), PLAYED).expect("a scene");
    fs::write(scratch.0.join("turns.rhai"), TURNS).expect("a script");

    let played = || {
        [FRAMES_IT_IS_STILL_FALLING_AFTER, FRAMES_IT_LIES_AFTER]
            .map(|frames| stands_once_played(&scratch, frames))
    };
    let whole = played();
    let mut document = scratch.known_to(Game::default().registry().clone());

    let (cutting, regions, _) = cut_by_tens(&scratch, &mut document);

    assert_eq!(cutting.stays, ids(&["eye", "floor"]));
    assert_eq!(regions.len(), 2);

    document.save().expect("a save");

    let cut = played();
    let [falling, lying] = &whole;

    assert!(
        lying["spoke"].at.distance(lying["wheel"].at) > 2.0,
        "{lying:?}"
    );
    assert!(falling["crate"].at.y > 1.0, "{:?}", falling["crate"]);
    assert!(lying["crate"].at.y < 0.6, "{:?}", lying["crate"]);

    let apart = [
        METRES_APART_IN_THE_AIR,
        METRES_A_LANDING_MAKES_OF_THE_ORDER_THINGS_CAME_IN,
    ];

    for ((whole, cut), apart) in whole.iter().zip(&cut).zip(apart) {
        for (leaf, whole) in whole {
            assert!(
                whole.at.distance(cut[leaf].at) < apart,
                "{leaf}: {whole:?} {:?}",
                cut[leaf]
            );
        }
    }
}

#[test]
fn a_cut_that_cannot_be_leaves_the_scene_as_it_was() {
    let scratch = Scratch::new("cut-not");

    fs::write(scratch.0.join("scene.toml"), FIELD).expect("a scene");

    let mut document = scratch.known_to(Game::default().registry().clone());

    let before = document.scene().clone();
    let cutting = document.cut_out(&ids(&["well", "rag"]), 30.0, |id| document.room_of(id));

    let refused = document.is_cut(&cutting, &Texts::new(), |piece, text| {
        let file = format!("{}.toml", piece.called);

        fs::write(scratch.0.join(&file), text).expect("a file");

        Ok(file)
    });

    assert!(matches!(refused, Err(Refusal::Unstood(_))));
    assert_eq!(document.scene(), &before);
    assert_eq!(document.can_undo(), None);
}

const PORCH: &str = "laurus = \"scene\"\nversion = 1\n\
     [entities.post]\nplace.at = [1.0, 0.0, 0.0]\nplace.bearing = 90.0\n\
     [entities.lamp]\nparent = \"post\"\nplace.at = [0.0, 2.0, 0.0]\nplace.bearing = 30.0\n\
     script = { file = \"lamp.rhai\", watches = \"wick\" }\n\
     [entities.wick]\nparent = \"lamp\"\nplace.at = [0.0, 0.5, 0.0]\nlamp.lumens = 100.0\n\
     [entities.guard]\ngaze.at = \"wick\"\nreach.at = \"lamp\"\n\
     script = { file = \"guard.rhai\", watches = \"lamp\" }\n";

fn made_to_give_way(
    scratch: &Scratch,
    document: &mut Document,
    of: &[&str],
    file: &str,
) -> std::result::Result<(Id, Vec<String>), String> {
    let of = ids(of);
    let text = document.prefab_of(&of).expect("a prefab");

    fs::write(scratch.0.join(file), text).expect("a file");

    let texts = BTreeMap::from([(
        "guard.rhai".to_owned(),
        BTreeMap::from([("guard.rhai".to_owned(), "find(\"wick\")".to_owned())]),
    )]);

    document
        .stands_in(&of, file, &texts, Placing::WHERE_THE_FIRST_STOOD)
        .expect("read")
        .map(|(id, still_said)| (id, still_said.iter().map(ToString::to_string).collect()))
        .map_err(|unstood| unstood.to_string())
}

#[test]
fn a_prefab_stands_where_what_it_was_made_of_stood_and_every_field_that_names_it_follows() {
    let scratch = Scratch::new("stands-in");

    fs::write(scratch.0.join("scene.toml"), PORCH).expect("a scene");

    let mut document = scratch.known_to(Game::default().registry().clone());

    let before = document.scene().clone();
    let stood = [
        document.standing(&id("lamp")),
        document.standing(&id("wick")),
    ];

    let (placed, still_said) =
        made_to_give_way(&scratch, &mut document, &["lamp"], "lantern.toml").expect("given way");

    let entities = &document.scene().entities;
    let said = |of: &str, part: &str, field: &str| {
        entities[&id(of)].parts[part][field]
            .as_str()
            .map(str::to_owned)
    };

    assert_eq!(placed, id("lantern"));
    assert_eq!(entities[&placed].parent, Some(id("post")));
    assert_eq!(entities[&placed].from.as_deref(), Some("lantern.toml"));
    assert!(!entities.contains_key(&id("lamp")) && !entities.contains_key(&id("wick")));
    assert_eq!(said("guard", "gaze", "at").as_deref(), Some("lantern/wick"));
    assert_eq!(
        said("guard", "reach", "at").as_deref(),
        Some("lantern/lamp")
    );
    assert_eq!(
        said("guard", "script", "watches").as_deref(),
        Some("lantern/lamp")
    );
    assert_eq!(
        said("lantern/lamp", "script", "watches").as_deref(),
        Some("wick")
    );
    assert_eq!(still_said.len(), 1, "{still_said:?}");

    for (id, stood) in [id("lantern/lamp"), id("lantern/wick")].iter().zip(stood) {
        let stands = document.standing(id);

        assert!(stands.at.distance(stood.at) < 1e-3, "{id}: {stands:?}");
    }

    let after = document.scene().clone();

    document.save().expect("a save");

    assert_eq!(
        scratch
            .known_to(Game::default().registry().clone())
            .scene()
            .entities,
        after.entities
    );

    document.undo();

    assert_eq!(document.scene(), &before);

    document.redo();

    assert_eq!(document.scene(), &after);
}

#[test]
fn a_prefab_that_is_placed_goes_into_another_with_its_changes_and_what_it_kept() {
    let scratch = Scratch::new("stands-in-nested");
    let mut document = a_yard(&scratch);

    let before = document.scene().clone();

    let (placed, _) =
        made_to_give_way(&scratch, &mut document, &["hut"], "shed.toml").expect("given way");

    let entities = &document.scene().entities;

    assert_eq!(placed, id("shed"));
    assert_eq!(entities[&id("shed/cup")].parent, Some(id("shed/hut/shelf")));
    assert!(!entities.contains_key(&id("cup")));
    assert_eq!(
        entities[&id("shed/hut/lamp")].parts["reach"]["at"].as_str(),
        Some("guard")
    );
    assert_eq!(
        entities[&id("guard")].parts["gaze"]["at"].as_str(),
        Some("shed/hut/lamp")
    );
    assert!(document.scene().strays.is_empty());
    assert!(
        fs::read_to_string(scratch.0.join("shed.toml"))
            .expect("a prefab")
            .contains("hut/bench")
    );

    document.undo();

    assert_eq!(document.scene(), &before);
}

#[test]
fn what_cannot_give_way_to_a_prefab_stays_as_it_is_and_says_why() {
    let scratch = Scratch::new("stands-in-not");
    let mut document = a_yard(&scratch);

    let before = document.scene().clone();

    let of_a_prefab = made_to_give_way(&scratch, &mut document, &["hut/lamp"], "a.toml");
    let apart = made_to_give_way(&scratch, &mut document, &["cup", "guard"], "b.toml");

    assert_eq!(of_a_prefab, Err("hut/lamp is given by a prefab".to_owned()));
    assert_eq!(apart, Err("they hang from different entities".to_owned()));
    assert_eq!(document.scene(), &before);

    fs::write(
        scratch.0.join("scene.toml"),
        PORCH.replace(
            "script = { file = \"lamp.rhai\", watches = \"wick\" }",
            "gaze = {}",
        ),
    )
    .expect("a scene");

    let mut document = scratch.known_to(Game::default().registry().clone());

    let acts = made_to_give_way(&scratch, &mut document, &["lamp"], "c.toml");

    assert_eq!(acts, Err("lamp acts on what it hangs from".to_owned()));
    assert_eq!(document.can_undo(), None);
}

#[test]
fn every_part_said_to_act_on_what_it_hangs_from_is_one_the_engine_declares() {
    let game = Game::default();
    let declared: BTreeSet<&str> = game.registry().parts().map(|part| part.name).collect();

    let unknown: Vec<&str> = ACTS_ON_WHAT_IT_HANGS_FROM
        .into_iter()
        .filter(|part| !declared.contains(part))
        .collect();

    assert_eq!(unknown, Vec::<&str>::new());
}

#[test]
fn a_prefab_does_not_stand_in_where_a_name_of_what_it_takes_could_not_be_said_any_more() {
    let scratch = Scratch::new("stands-in-shadowed");

    for (file, entities) in [
        ("inner.toml", "[entities.lamp]\n"),
        (
            "hut.toml",
            "[entities.lantern]\nfrom = \"inner.toml\"\n[entities.bulb]\n",
        ),
        (
            "scene.toml",
            "[entities.hut]\nfrom = \"hut.toml\"\n\
             [entities.\"hut/bulb\"]\nreach.at = \"lamp\"\n[entities.lamp]\n",
        ),
    ] {
        let text = format!("laurus = \"scene\"\nversion = 1\n{entities}");

        fs::write(scratch.0.join(file), text).expect("a file");
    }

    let mut document = scratch.known_to(Game::default().registry().clone());

    let before = document.scene().clone();

    let stood = made_to_give_way(&scratch, &mut document, &["lamp"], "lantern.toml");

    assert_eq!(
        stood,
        Err("what hut/bulb names could not be said any more".to_owned())
    );
    assert_eq!(document.scene(), &before);
    assert_eq!(document.can_undo(), None);
}

#[test]
fn several_that_hang_from_one_give_way_to_one_prefab_and_stand_where_they_stood() {
    let scratch = Scratch::new("stands-in-several");
    let scene = format!("{PORCH}[entities.crate]\nplace.at = [3.0, 0.0, 2.0]\n");

    fs::write(scratch.0.join("scene.toml"), scene).expect("a scene");

    let mut document = scratch.known_to(Game::default().registry().clone());

    let before = document.standing(&id("crate"));

    let (placed, _) = made_to_give_way(&scratch, &mut document, &["post", "crate"], "stall.toml")
        .expect("given way");

    let stands = document.standing(&id("stall/post"));
    let beside = document.standing(&id("stall/crate"));
    let entities = &document.scene().entities;

    assert_eq!(placed, id("stall"));
    assert_eq!(entities[&placed].parent, None);
    assert!(beside.at.distance(before.at) < 1e-3, "{beside:?}");
    assert!(
        stands.at.distance(DVec3::new(1.0, 0.0, 0.0)) < 1e-3,
        "{stands:?}"
    );
}

#[test]
fn the_voices_a_project_lists_are_one_deed_that_one_undo_takes_back() {
    let scratch = Scratch::new("listed-voices");
    let mut document = scratch.opened("laurus = \"scene\"\nversion = 1\n");
    let listed = vec!["de".to_owned()];

    document.knows_the_voices(Vec::new());
    document.lists_voices(listed.clone());

    assert_eq!(document.take_the_voices_if_changed(), Some(listed.clone()));

    document.lists_voices(listed.clone());

    assert_eq!(document.take_the_voices_if_changed(), None);

    document.undo();

    assert_eq!(document.take_the_voices_if_changed(), Some(Vec::new()));
    assert_eq!(document.can_undo(), None);

    document.redo();

    assert_eq!(document.take_the_voices_if_changed(), Some(listed));
}

fn raised_three_times(scratch: &Scratch) -> Document {
    let mut document = scratch.opened(STREET);

    let post = document
        .scene()
        .entities
        .keys()
        .next()
        .expect("an entity")
        .clone();

    for (named, to) in [("one", 1.0), ("two", 2.0), ("three", 3.0)] {
        document.edit(named, None, |editing| {
            let written = editing.entity(&post).expect("an entity");

            written.parts.insert(
                "place".to_owned(),
                toml::from_str(&format!("at = [{to}, 0.0, 0.0]")).expect("a place"),
            );
        });
    }

    document
}

fn named_and_done(document: &Document) -> Vec<(Option<&str>, bool, bool)> {
    document
        .deeds()
        .into_iter()
        .map(|listed| (listed.named, listed.is_done, listed.is_saved))
        .collect()
}

#[test]
fn going_back_several_deeds_and_forward_again_is_the_same_as_single_steps() {
    let scratch = Scratch::new("deeds-several");
    let other = Scratch::new("deeds-single");
    let mut several = raised_three_times(&scratch);
    let mut single = raised_three_times(&other);

    several.goes_to(1);
    single.undo();
    single.undo();

    assert_eq!(several.scene(), single.scene());
    assert_eq!(several.can_redo(), single.can_redo());

    several.goes_to(3);
    single.redo();
    single.redo();

    assert_eq!(several.scene(), single.scene());
    assert!(several.can_redo().is_none());

    several.goes_to(0);

    assert_eq!(several.scene(), &scratch.opened(STREET).scene().clone());
}

#[test]
fn a_new_deed_after_going_back_drops_what_was_undone_and_the_save_is_marked_on_its_deed() {
    let scratch = Scratch::new("deeds-saved");
    let mut document = raised_three_times(&scratch);

    assert_eq!(
        named_and_done(&document),
        [
            (Some("three"), true, false),
            (Some("two"), true, false),
            (Some("one"), true, false),
            (None, true, true),
        ]
    );

    document.goes_to(2);
    document.save().expect("saved");
    finishes_saving_if_it_is(&mut document);
    document.goes_to(1);

    assert_eq!(
        named_and_done(&document),
        [
            (Some("three"), false, false),
            (Some("two"), false, true),
            (Some("one"), true, false),
            (None, true, false),
        ]
    );
    assert!(document.is_unsaved());

    let first = document
        .scene()
        .entities
        .keys()
        .next()
        .expect("an entity")
        .clone();

    document.edit("four", None, |editing| editing.take(&first));

    assert_eq!(
        named_and_done(&document),
        [
            (Some("four"), true, false),
            (Some("one"), true, false),
            (None, true, false),
        ]
    );
}

fn finishes_saving_if_it_is(document: &mut Document) {
    if document.is_saving() {
        finishes_saving(document).expect("saved");
    }
}
