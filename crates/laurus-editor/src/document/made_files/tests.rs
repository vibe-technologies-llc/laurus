use std::{env, fs, path::PathBuf, process};

use laurus_runtime::{Folders, Game, PrefabFiles};
use laurus_scene::{Id, Model, Scene};

use super::{Made, Unmade, is_named_elsewhere};
use crate::{
    document::{Document, Errand},
    filing::Shelves,
    rooms::model_of_blocks,
    trash::Trash,
};

const ROOM: &str = "laurus = \"scene\"\nversion = 1\n\n[entities.hall]\nplace = {}\nblock = { sort = \"box\", size = [4.0, 3.0, 0.3] }\n";

struct Scratch {
    folder: PathBuf,
    folders: Folders,
    document: Document,
}

impl Scratch {
    fn new(named: &str) -> Self {
        let folder = env::temp_dir()
            .join(format!("laurus-made-{named}-{}", process::id()))
            .join("project");
        let path = folder.join("scenes/room.toml");

        fs::create_dir_all(folder.join("scenes")).expect("a scratch folder");
        fs::write(&path, ROOM).expect("a scene");
        fs::write(
            folder.join("project.toml"),
            "laurus = \"project\"\nversion = 1\n\nname = \"Rooms\"\nopens = \"scenes/room.toml\"\n",
        )
        .expect("a project");

        let folder = folder.canonicalize().expect("a folder");
        let path = folder.join("scenes/room.toml");
        let folders = Folders {
            sources: folder.clone(),
            library: folder.with_file_name("library"),
            settings: folder.with_file_name("settings"),
            saves: folder.with_file_name("saves"),
            upscalers: folder.with_file_name("upscalers"),
            packs: folder.with_file_name("packs"),
        };
        let registry = Game::default().registry().clone();

        let mut prefabs = PrefabFiles::beside(&path, &folders);

        let scene: Scene = prefabs.opened(&path, &registry).expect("a scene");

        Self {
            document: Document::of(&path, scene, prefabs, registry),
            folder,
            folders,
        }
    }

    fn trash(&self) -> Trash {
        Trash::beside(&self.folders.upscalers)
    }

    fn makes_a_model(&mut self) -> (String, Made) {
        let hall = Id::new("hall").expect("an id");
        let taken = self
            .document
            .blocks_among(&[hall].into(), None)
            .expect("a block");
        let shelves = Shelves::of(&self.document, &self.folder);

        let file = model_of_blocks(&mut self.document, &shelves, &taken).expect("a model");

        self.document.take_the_errands();
        self.document.undo();

        let Some(Errand::Unmake(made)) = self.document.take_the_errands().pop() else {
            panic!("undoing takes the model away");
        };

        (file, made)
    }

    fn unmakes(&self, made: &Made) -> Unmade {
        made.unmakes(&self.trash(), |file, path| {
            is_named_elsewhere(&self.document, (&self.folder, &self.folders), (file, path))
        })
        .expect("no trouble")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(self.folder.parent().expect("a folder")).ok();
    }
}

#[test]
fn undoing_a_model_made_of_blocks_takes_its_file_away_and_redoing_brings_it_back() {
    let mut scratch = Scratch::new("back");

    let (_, made) = scratch.makes_a_model();
    let path = made.path();
    let bytes = fs::read(&path).expect("the model");

    assert_eq!(
        scratch.unmakes(&made),
        Unmade::Thrown("models/hall.glb".to_owned())
    );
    assert!(!path.exists());

    scratch.document.redo();

    let Some(Errand::Remake(remade)) = scratch.document.take_the_errands().pop() else {
        panic!("redoing brings the model back");
    };

    remade.remakes().expect("it is still in the trash");

    assert_eq!(fs::read(&path).expect("the model"), bytes);
    assert!(
        scratch.document.scene().entities[&Id::new("hall").expect("an id")]
            .part::<Model>()
            .is_some()
    );
}

#[test]
fn a_model_changed_since_it_was_made_stays_when_its_making_is_undone() {
    let mut scratch = Scratch::new("changed");

    let (_, made) = scratch.makes_a_model();

    fs::write(made.path(), b"painted on").expect("a change");

    assert!(matches!(scratch.unmakes(&made), Unmade::Changed(_)));
    assert!(made.path().exists());
}

#[test]
fn a_model_that_another_scene_names_stays_when_its_making_is_undone() {
    let mut scratch = Scratch::new("named");

    let (file, made) = scratch.makes_a_model();

    fs::write(
        scratch.folder.join("scenes/other.toml"),
        format!("laurus = \"scene\"\nversion = 1\n\n[entities.copy]\nmodel.file = \"{file}\"\n"),
    )
    .expect("a scene");

    assert!(matches!(scratch.unmakes(&made), Unmade::Named(_)));
    assert!(made.path().exists());
}
