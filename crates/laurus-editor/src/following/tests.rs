use std::{env, fs, path::PathBuf, process};

use laurus_runtime::{Folders, Game, Opened, PrefabFiles};
use laurus_scene::{Id, Piece, Registry, Scene};

use super::Following;
use crate::{
    document::{Document, Texts},
    error::Error,
};

const PROJECT: &str = "laurus = \"project\"\nversion = 1\n\nname = \"Huts\"\n";
const HUT: &str = "laurus = \"scene\"
version = 1

[entities.lamp]
parent = \"shelf\"
lamp.lumens = 100.0

[entities.lamp-post]

[entities.shelf]
place.at = [0.0, 1.0, 0.0]
gaze.at = \"lamp\"
";
pub(super) const STREET: &str = "laurus = \"scene\"
version = 1

[entities.first]
from = \"hut.toml\"

[entities.\"first/lamp\"]
lamp = { lumens = 40.0 }

[entities.\"first/shelf\"]
reach = { at = \"lamp\" }

[entities.guard]
parent = \"first/lamp\"
gaze = { at = \"second/lamp\" }
script = { file = \"guard.rhai\", says = \"lamp\", watches = \"first/lamp\" }

[entities.second]
from = \"hut.toml\"
";
pub(super) const TOWN: &str = "# laid out by hand
laurus = \"scene\"
version = 1
[entities.street]
from = \"street.toml\"
[entities.\"street/second/lamp\"]
gone = true
[entities.eyes]
gaze.at = \"street/first/lamp\"
";
const PLACES_ALONE: &str = "laurus = \"scene\"
version = 1

[entities.hut]
from = \"hut.toml\"
place.at = [1.0, 0.0, 0.0]
";
const BROKEN: &str = "laurus = \"scene\"
version = 1

[entities.hut]
from = \"hut.toml\"
[entities.\"hut/lamp\"
";
pub(super) struct Village {
    pub(super) folder: PathBuf,
    folders: Folders,
    registry: Registry,
}

pub(super) fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

impl Village {
    pub(super) fn of(named: &str, files: &[(&str, &str)]) -> Self {
        let folder = env::temp_dir().join(format!("laurus-following-{named}-{}", process::id()));
        let within = |name: &str| folder.join("beside").join(name);

        let village = Self {
            folders: Folders {
                sources: within("sources"),
                library: within("library"),
                settings: within("settings"),
                saves: within("saves"),
                upscalers: within("data"),
                packs: within("packs"),
            },
            folder: folder.join("huts"),
            registry: Game::default().registry().clone(),
        };

        fs::create_dir_all(&village.folder).expect("a folder");

        for (file, text) in [("project.toml", PROJECT), ("hut.toml", HUT)]
            .iter()
            .chain(files)
        {
            fs::write(village.folder.join(file), text).expect("a file");
        }

        village
    }

    pub(super) fn hut(&self) -> Document {
        self.opened("hut.toml")
    }

    fn opened(&self, file: &str) -> Document {
        let path = self.folder.join(file);
        let mut prefabs = PrefabFiles::beside(&path, &self.folders);

        let scene = prefabs.opened(&path, &self.registry).expect("a scene");

        Document::of(&path, scene, prefabs, self.registry.clone())
    }

    fn project(&self) -> Opened {
        Opened::at(&self.folder).expect("a project")
    }

    fn text(&self, file: &str) -> String {
        fs::read_to_string(self.folder.join(file)).expect("a file")
    }

    pub(super) fn looked_into(&self, file: &str) -> laurus_runtime::Result<Scene> {
        let path = self.folder.join(file);

        PrefabFiles::beside(&path, &self.folders).looked_into(&path, &self.registry)
    }

    fn unfolded(&self, file: &str) -> Scene {
        self.looked_into(file).expect("a scene")
    }

    pub(super) fn following(&self, document: &Document) -> Following {
        Following::of(document, Some(&self.project()), &self.folders)
    }
}

impl Drop for Village {
    fn drop(&mut self) {
        fs::remove_dir_all(self.folder.parent().expect("the scratch folder")).ok();
    }
}

#[test]
fn an_id_that_changes_is_followed_into_every_scene_that_places_it_however_deep() {
    let village = Village::of(
        "deep",
        &[
            ("street.toml", STREET),
            ("town.toml", TOWN),
            ("alone.toml", PLACES_ALONE),
            ("broken.toml", BROKEN),
            (
                "words.toml",
                "laurus = \"words\"\nversion = 1\nlamp = \"Lampe\"\n",
            ),
        ],
    );
    let before = village.unfolded("town.toml");
    let mut document = village.hut();

    document.calls(&id("lamp"), &id("lantern"));

    let following = village.following(&document);
    let named: Vec<_> = following
        .follows
        .iter()
        .map(|one| (one.named.as_str(), one.is_laid_out_anew))
        .collect();
    let left: Vec<&str> = following.left.iter().map(|left| &*left.named).collect();

    assert_eq!(named, [("street.toml", false), ("town.toml", true)]);
    assert_eq!(left, ["broken.toml"]);
    assert_eq!(following.follows[0].lines, 5);
    assert_eq!(village.text("street.toml"), STREET);

    document.save().expect("a save");

    for follows in &following.follows {
        follows.is_written().expect("it is written");
    }

    assert_eq!(
        village.text("street.toml"),
        STREET
            .replace("first/lamp", "first/lantern")
            .replace("second/lamp", "second/lantern")
            .replace("at = \"lamp\"", "at = \"lantern\"")
    );
    assert_eq!(village.text("alone.toml"), PLACES_ALONE);
    assert_eq!(village.text("broken.toml"), BROKEN);

    let after = village.unfolded("town.toml");
    let anew = |id: &Id| Id::new(&id.as_str().replace("/lamp", "/lantern")).expect("an id");

    assert_eq!(
        village.text("town.toml"),
        "laurus = \"scene\"
version = 1

[entities.eyes]
gaze = { at = \"street/first/lantern\" }

[entities.street]
from = \"street.toml\"

[entities.\"street/second/lantern\"]
gone = true
"
    );
    assert!(after.strays.is_empty(), "{:?}", after.strays);
    assert_eq!(
        after.entities.keys().cloned().collect::<Vec<_>>(),
        before
            .entities
            .keys()
            .map(|id| if id.as_str().ends_with("lamp") {
                anew(id)
            } else {
                id.clone()
            })
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
    );
    assert_eq!(
        after.entities[&id("eyes")].parts["gaze"]["at"].as_str(),
        Some("street/first/lantern")
    );
}

#[test]
fn an_id_that_came_back_is_followed_nowhere_and_two_that_changed_places_are_each_followed() {
    let village = Village::of("swapped", &[("street.toml", STREET)]);
    let mut document = village.hut();

    document.calls(&id("lamp"), &id("lantern"));
    document.undo();

    assert!(document.called_since_it_was_saved().is_empty());
    assert!(village.following(&document).is_nothing());

    document.redo();
    document.calls(&id("lamp-post"), &id("lamp"));
    document.calls(&id("lantern"), &id("lamp-post"));

    let following = village.following(&document);

    assert_eq!(following.left, []);

    document.save().expect("a save");
    following.follows[0].is_written().expect("it is written");

    let street = village.unfolded("street.toml");
    let lumens = |of: &str| {
        street.entities[&id(of)]
            .parts
            .get("lamp")
            .and_then(|lamp| lamp["lumens"].as_float())
    };

    assert_eq!(lumens("first/lamp-post"), Some(40.0));
    assert_eq!(lumens("second/lamp-post"), Some(100.0));
    assert_eq!(lumens("first/lamp"), None);
    assert_eq!(
        street.entities[&id("guard")].parent,
        Some(id("first/lamp-post"))
    );

    document.undo();
    document.undo();
    document.undo();

    let back = village.following(&document);

    document.save().expect("a save");
    back.follows[0].is_written().expect("it is written");

    assert_eq!(village.text("street.toml"), STREET);
}

#[test]
fn what_cannot_be_told_apart_or_was_written_meanwhile_stays_as_it_is() {
    const SAYS_ANOTHER: &str = "laurus = \"scene\"
version = 1

[entities.hut]
from = \"hut.toml\"

[entities.\"hut/lamp\"]
lamp.lumens = 40.0

[entities.\"hut/lamp-post\"]
name = \"a post\"
";
    const PLACES_IT: &str = "laurus = \"scene\"
version = 1

[entities.of]
from = \"another.toml\"

[entities.\"of/hut/lamp\"]
lamp.kelvin = 3000.0
";

    let village = Village::of(
        "apart",
        &[
            ("another.toml", SAYS_ANOTHER),
            ("placing.toml", PLACES_IT),
            ("street.toml", STREET),
        ],
    );
    let mut document = village.hut();

    document.delete(&[id("lamp-post")].into());
    document.calls(&id("lamp"), &id("lamp-post"));

    let following = village.following(&document);
    let left: Vec<_> = following
        .left
        .iter()
        .map(|left| (left.named.as_str(), left.why.as_str()))
        .collect();

    assert_eq!(
        left,
        [
            ("another.toml", "it says something of hut/lamp-post already"),
            (
                "placing.toml",
                "it places another.toml, which stays as it is"
            ),
        ]
    );

    document.save().expect("a save");
    fs::write(village.folder.join("street.toml"), PLACES_ALONE).expect("another text");

    let written = following.follows[0].is_written();

    assert!(
        matches!(&written, Err(Error::WrittenMeanwhile { path }) if path.ends_with("street.toml")),
        "{written:?}"
    );
    assert_eq!(village.text("street.toml"), PLACES_ALONE);
    assert_eq!(village.text("another.toml"), SAYS_ANOTHER);
    assert_eq!(village.text("placing.toml"), PLACES_IT);
}

#[test]
fn one_that_stands_in_another_of_the_same_file_is_followed_within_the_id_the_outer_one_gets() {
    const ONE_IN_ANOTHER: &str = "laurus = \"scene\"
version = 1

[entities.outer]
from = \"hut.toml\"

[entities.\"outer/lamp\"]
from = \"hut.toml\"

[entities.\"outer/lamp/lamp\"]
lamp = { lumens = 3.0 }
";

    let village = Village::of("within-itself", &[("street.toml", ONE_IN_ANOTHER)]);
    let mut document = village.hut();

    document.calls(&id("lamp"), &id("lantern"));

    let following = village.following(&document);

    document.save().expect("a save");
    following.follows[0].is_written().expect("it is written");

    assert_eq!(
        village.text("street.toml"),
        ONE_IN_ANOTHER
            .replace("outer/lamp", "outer/lantern")
            .replace("lantern/lamp", "lantern/lantern")
    );
}

fn is_followed(village: &Village, document: &mut Document) {
    let following = village.following(document);

    assert_eq!(following.left, []);

    document.save().expect("a save");

    for follows in &following.follows {
        follows.is_written().expect("it is written");
    }
}

fn looks_at(scene: &Scene) -> Option<&str> {
    scene.entities[&id("eyes")].parts["gaze"]["at"].as_str()
}

#[test]
fn what_parted_from_its_prefab_is_followed_into_a_scene_that_names_something_inside_it() {
    let village = Village::of("parted", &[("street.toml", STREET), ("town.toml", TOWN)]);
    let before = village.unfolded("town.toml");
    let mut document = village.opened("street.toml");

    for placed in ["first", "second"] {
        document
            .parts_from_its_prefab(&id(placed), &Texts::new())
            .expect("it parts");
    }

    is_followed(&village, &mut document);

    let town = village.unfolded("town.toml");

    assert!(town.strays.is_empty(), "{:?}", town.strays);
    assert_eq!(looks_at(&town), Some("street/first-lamp"));
    assert_eq!(town.entities.len(), before.entities.len());
    assert!(town.entities.contains_key(&id("street/second-shelf")));
    assert!(!town.entities.contains_key(&id("street/second-lamp")));
}

#[test]
fn what_went_into_a_prefab_is_followed_into_a_scene_that_names_it() {
    let town = TOWN.replace(
        "street/first/lamp",
        "street/guard\"\n[entities.\"street/guard\"]\nname = \"The guard",
    );
    let street = STREET.replace("at = \"second/lamp\"", "at = \"first/shelf\"");

    let village = Village::of("entered", &[("street.toml", &street), ("town.toml", &town)]);
    let mut document = village.opened("street.toml");

    document
        .writes_into_its_prefab(
            &id("first"),
            &[Piece::Entity(id("guard"))],
            &Texts::new(),
            &village.folder,
        )
        .expect("the files are read")
        .expect("it goes in");

    is_followed(&village, &mut document);

    let town = village.unfolded("town.toml");

    assert!(town.strays.is_empty(), "{:?}", town.strays);
    assert_eq!(looks_at(&town), Some("street/first/guard"));
    assert_eq!(
        town.entities[&id("street/first/guard")].name.as_deref(),
        Some("The guard")
    );
    assert!(!town.entities.contains_key(&id("street/second/guard")));
}
