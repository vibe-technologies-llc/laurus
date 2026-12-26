use std::{
    fs,
    path::{Path, PathBuf},
};

use laurus_fuzz::Scratch;
use laurus_runtime::{Folders, Opened, PrefabFiles};
use laurus_scene::{Id, Registry, Value};

use crate::{bench::Bench, document::Document, log::Messages};

const SCENE: &str = "laurus = \"scene\"
version = 1

[entities.box]
model.file = \"models/box.glb\"
";
const PROJECT: &str =
    "laurus = \"project\"\nversion = 2\nname = \"Mill\"\nopens = \"scene.toml\"\n";
const MODEL: &[u8] = b"glTF\x02\x00\x00\x00box\xff";
const CLIP: &str = "laurus = \"clip\"\nversion = 1\nlasts = 1.0\n";
const FIRST: &str = "first";
const SECOND: &str = "second";

struct Mill {
    folder: PathBuf,
    _scratch: Scratch,
    bench: Bench,
}

impl Mill {
    fn new(named: &str) -> Self {
        let scratch = Scratch::named(&format!("laurus-deleting-{named}"));
        let folder = scratch.folder().to_path_buf();
        let project = folder.join("game");

        for within in ["models/box.clips", "sounds/deep"] {
            fs::create_dir_all(project.join(within)).expect("a folder");
        }

        for (file, bytes) in [
            ("project.toml", PROJECT.as_bytes()),
            ("scene.toml", SCENE.as_bytes()),
            ("models/box.glb", MODEL),
            ("models/box.clips/turns.toml", CLIP.as_bytes()),
            ("sounds/hum.ogg", FIRST.as_bytes()),
            ("sounds/deep/drip.ogg", SECOND.as_bytes()),
            ("tune.ogg", FIRST.as_bytes()),
        ] {
            fs::write(project.join(file), bytes).expect("a file");
        }

        let folders = Folders {
            sources: folder.join("sources"),
            library: folder.join("library"),
            settings: folder.join("settings"),
            saves: folder.join("saves"),
            upscalers: folder.join("data"),
            packs: folder.join("packs"),
        };
        let path = project.join("scene.toml");
        let registry = Registry::default();

        let mut prefabs = PrefabFiles::beside(&path, &folders);

        let scene = prefabs.opened(&path, &registry).expect("a scene");

        let mut bench = Bench::new(Messages::default(), folders);

        bench.document = Some(Document::of(&path, scene, prefabs, registry));
        bench.project = Some(Opened::at(&project).expect("a project"));

        Self {
            folder,
            _scratch: scratch,
            bench,
        }
    }

    fn path(&self, file: &str) -> PathBuf {
        self.folder.join("game").join(file)
    }

    fn document(&mut self) -> &mut Document {
        self.bench.document.as_mut().expect("a document")
    }

    fn deletes(&mut self, files: &[&str]) {
        let files: Vec<String> = files.iter().map(|&file| file.to_owned()).collect();
        let deleting = self.bench.would_delete(&files).expect("it may go");
        let goes: Vec<_> = deleting.all().cloned().collect();

        self.bench.deletes(&goes);
    }

    fn undoes(&mut self) {
        self.document().undo();
        self.bench.does_what_was_undone();
    }

    fn redoes(&mut self) {
        self.document().redo();
        self.bench.does_what_was_undone();
    }

    fn says_of_the_box(&mut self, name: &str) {
        self.document().set(
            &[Id::new("box").expect("an id")].into(),
            "model",
            "file",
            &Value::Text(name.to_owned()),
            None,
        );
    }

    fn model_of_the_box(&mut self) -> String {
        let written = &self.document().scene().entities[&Id::new("box").expect("an id")];

        written.parts["model"]["file"]
            .as_str()
            .expect("a name")
            .to_owned()
    }

    fn reads(&self, file: &str) -> Option<Vec<u8>> {
        fs::read(self.path(file)).ok()
    }

    fn lies_in_the_trash(&self) -> [usize; 2] {
        ["files", "info"].map(|within| {
            fs::read_dir(self.folder.join("Trash").join(within)).map_or(0, |all| all.count())
        })
    }

    fn was_told(&self, words: &str) -> bool {
        let messages = &self.bench.messages;

        messages
            .among(0..messages.count())
            .iter()
            .any(|message| message.said.contains(words))
    }
}

#[test]
fn a_file_a_folder_and_a_model_with_its_clips_are_put_back_byte_for_byte_and_the_trash_keeps_nothing()
 {
    let mut mill = Mill::new("whole");

    mill.deletes(&["models/box.glb", "sounds", "tune.ogg"]);

    for file in ["models/box.glb", "models/box.clips", "sounds", "tune.ogg"] {
        assert!(!mill.path(file).exists(), "{file}");
    }

    assert_eq!(mill.lies_in_the_trash(), [4, 4]);

    mill.undoes();

    assert_eq!(mill.reads("models/box.glb").as_deref(), Some(MODEL));
    assert_eq!(
        mill.reads("models/box.clips/turns.toml").as_deref(),
        Some(CLIP.as_bytes())
    );
    assert_eq!(
        mill.reads("sounds/hum.ogg").as_deref(),
        Some(FIRST.as_bytes())
    );
    assert_eq!(
        mill.reads("sounds/deep/drip.ogg").as_deref(),
        Some(SECOND.as_bytes())
    );
    assert_eq!(mill.reads("tune.ogg").as_deref(), Some(FIRST.as_bytes()));
    assert_eq!(mill.lies_in_the_trash(), [0, 0]);
    assert!(mill.document().can_undo().is_none());
}

#[test]
fn what_was_put_back_is_thrown_away_again_by_redo_and_put_back_once_more() {
    let mut mill = Mill::new("again");

    mill.deletes(&["models/box.glb"]);

    for _ in 0..2 {
        mill.undoes();

        assert_eq!(mill.reads("models/box.glb").as_deref(), Some(MODEL));
        assert_eq!(mill.lies_in_the_trash(), [0, 0]);

        mill.redoes();

        assert!(!mill.path("models/box.glb").exists());
        assert!(!mill.path("models/box.clips").exists());
        assert_eq!(mill.lies_in_the_trash(), [2, 2]);
    }
}

#[test]
fn two_deletions_of_one_name_each_give_back_what_they_took() {
    let mut mill = Mill::new("twice");

    mill.deletes(&["tune.ogg"]);
    fs::write(mill.path("tune.ogg"), SECOND).expect("a file");
    mill.deletes(&["tune.ogg"]);
    mill.undoes();

    assert_eq!(mill.reads("tune.ogg").as_deref(), Some(SECOND.as_bytes()));

    fs::rename(mill.path("tune.ogg"), mill.path("aside.ogg")).expect("a move");
    mill.undoes();

    assert_eq!(mill.reads("tune.ogg").as_deref(), Some(FIRST.as_bytes()));
    assert_eq!(mill.lies_in_the_trash(), [0, 0]);
}

#[test]
fn what_is_new_where_something_was_is_kept_and_told_and_the_rest_is_put_back() {
    let mut mill = Mill::new("blocked");

    mill.deletes(&["tune.ogg", "sounds/hum.ogg"]);
    fs::write(mill.path("tune.ogg"), SECOND).expect("a file");
    mill.undoes();

    assert_eq!(mill.reads("tune.ogg").as_deref(), Some(SECOND.as_bytes()));
    assert_eq!(
        mill.reads("sounds/hum.ogg").as_deref(),
        Some(FIRST.as_bytes())
    );
    assert!(mill.was_told("something else is at"));
    assert_eq!(mill.lies_in_the_trash(), [1, 1]);

    mill.redoes();

    assert_eq!(mill.reads("tune.ogg").as_deref(), Some(SECOND.as_bytes()));
    assert!(!mill.path("sounds/hum.ogg").exists());

    fs::remove_file(mill.path("tune.ogg")).expect("a file taken away");
    mill.undoes();

    assert_eq!(mill.reads("tune.ogg").as_deref(), Some(FIRST.as_bytes()));
    assert_eq!(
        mill.reads("sounds/hum.ogg").as_deref(),
        Some(FIRST.as_bytes())
    );
}

#[test]
fn an_emptied_trash_is_told_and_the_rest_of_the_history_still_works() {
    let mut mill = Mill::new("emptied");

    mill.says_of_the_box("models/other.glb");
    mill.deletes(&["tune.ogg"]);
    fs::remove_dir_all(mill.folder.join("Trash")).expect("an emptied trash");
    mill.undoes();

    assert!(!mill.path("tune.ogg").exists());
    assert!(mill.was_told("is no longer in the trash"));

    mill.undoes();

    assert_eq!(mill.model_of_the_box(), "models/box.glb");

    mill.redoes();
    mill.redoes();

    assert_eq!(mill.model_of_the_box(), "models/other.glb");
    assert!(mill.document().can_redo().is_none());
    assert_eq!(mill.lies_in_the_trash(), [0, 0]);
}

#[test]
fn a_folder_gone_since_is_made_again_for_what_is_put_back() {
    let mut mill = Mill::new("remade");

    mill.deletes(&["sounds/deep/drip.ogg"]);
    fs::remove_dir_all(mill.path("sounds")).expect("a folder taken away");
    mill.undoes();

    assert_eq!(
        mill.reads("sounds/deep/drip.ogg").as_deref(),
        Some(SECOND.as_bytes())
    );
}

#[test]
fn edits_before_and_after_a_deletion_are_undone_each_in_its_turn() {
    let mut mill = Mill::new("turns");

    mill.says_of_the_box("models/before.glb");
    mill.deletes(&["tune.ogg"]);
    mill.says_of_the_box("models/after.glb");

    mill.undoes();

    assert_eq!(mill.model_of_the_box(), "models/before.glb");
    assert!(!mill.path("tune.ogg").exists());

    mill.undoes();

    assert_eq!(mill.model_of_the_box(), "models/before.glb");
    assert!(mill.path("tune.ogg").exists());

    mill.undoes();

    assert_eq!(mill.model_of_the_box(), "models/box.glb");
}

#[test]
fn a_deletion_alone_leaves_the_scene_as_saved_and_undoing_it_does_too() {
    let mut mill = Mill::new("saved");

    mill.deletes(&["tune.ogg"]);

    assert!(!mill.document().is_unsaved());

    mill.says_of_the_box("models/other.glb");

    assert!(mill.document().is_unsaved());

    mill.document().save().expect("a scene written");
    mill.deletes(&["sounds/hum.ogg"]);

    assert!(!mill.document().is_unsaved());

    mill.undoes();

    assert!(!mill.document().is_unsaved());

    mill.undoes();

    assert!(mill.document().is_unsaved());
}

#[test]
fn a_deletion_with_no_document_open_still_goes_into_the_trash() {
    let mut mill = Mill::new("closed");
    let files = ["tune.ogg".to_owned()];

    let deleting = mill.bench.would_delete(&files).expect("it may go");
    let goes: Vec<_> = deleting.all().cloned().collect();

    mill.bench.document = None;
    mill.bench.deletes(&goes);

    assert!(!Path::new(&mill.path("tune.ogg")).exists());
    assert_eq!(mill.lies_in_the_trash(), [1, 1]);
}
