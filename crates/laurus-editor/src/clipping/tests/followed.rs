use std::fs;

use laurus_asset::Plain;
use laurus_fuzz::Scratch;
use laurus_runtime::{Folders, Game, Opened, PrefabFiles, Template};
use laurus_scene::{Began, MadeClip};

use crate::{bench::Bench, document::Document, dragging::Refused, files::Files, log::Messages};

const SCENE: &str = "laurus = \"scene\"
version = 1

[entities.figure]
model.file = \"figure.glb\"
motion.clip = \"wave\"
repertoire.clips = \"stand, wave\"

[entities.mind]
parent = \"figure\"
state.plays = \"wave\"
";
const ELSEWHERE: &str = "laurus = \"scene\"
version = 1

[entities.other]
model.file = \"figure.glb\"
motion.clip = \"wave\"
";
const SCRIPT: &str = "fn greets() {\n    play(\"wave\");\n}\n";

struct Followed {
    scratch: Scratch,
    bench: Bench,
}

impl Followed {
    fn set_up(written: &[(&str, String)]) -> Self {
        let scratch = Scratch::made();
        let game = scratch.path("game");
        let scene = game.join("scene.toml");

        let folders = Folders {
            sources: scratch.path("sources"),
            library: scratch.path("library"),
            settings: scratch.path("settings"),
            saves: scratch.path("saves"),
            upscalers: scratch.path("upscalers"),
            packs: scratch.path("packs"),
        };

        Opened::begun(&game, "game", Template::Walk).expect("a project");
        fs::create_dir_all(game.join("figure.clips")).expect("a folder");
        fs::create_dir_all(game.join("other.clips")).expect("a folder");
        fs::create_dir_all(game.join("moved")).expect("a folder");
        fs::write(game.join("figure.glb"), Plain::Figure.as_glb()).expect("a model");
        fs::write(&scene, SCENE).expect("a scene");

        for (file, text) in written {
            fs::write(game.join(file), text).expect("a file");
        }

        let registry = Game::default().registry().clone();
        let mut prefabs = PrefabFiles::beside(&scene, &folders);

        let read = prefabs.opened(&scene, &registry).expect("a scene");
        let mut bench = Bench::new(Messages::default(), folders);

        bench.document = Some(Document::of(&scene, read, prefabs, registry));
        bench.project = Some(Opened::at(&game).expect("a project"));
        bench.files = Files::within(&[&game]);

        Self { scratch, bench }
    }

    fn undoes(&mut self) {
        self.bench.document.as_mut().expect("a scene").undo();
        self.bench.does_what_was_undone();
    }

    fn holds(&self, file: &str) -> bool {
        self.scratch.path("game").join(file).is_file()
    }

    fn says(&self, entity: &str, part: &str, field: &str) -> String {
        let document = self.bench.document.as_ref().expect("a scene");
        let parts = document
            .scene()
            .entities
            .iter()
            .find(|(id, _)| id.to_string() == entity)
            .map(|(_, written)| &written.parts)
            .expect("it is there");
        let held = parts.get(part).and_then(|table| table.get(field));

        held.and_then(|value| value.as_str())
            .expect("it is said")
            .to_owned()
    }

    fn named(&self) -> [String; 3] {
        [
            self.says("figure", "motion", "clip"),
            self.says("figure", "repertoire", "clips"),
            self.says("mind", "state", "plays"),
        ]
    }

    fn warned(&self) -> Vec<String> {
        let messages = &self.bench.messages;
        let said = messages.among(0..messages.count());

        said.into_iter().map(|message| message.said).collect()
    }
}

fn waving() -> [(&'static str, String); 2] {
    let clip = MadeClip::from_nothing(1.0).written();

    [
        ("figure.clips/wave.toml", clip),
        ("greets.rhai", SCRIPT.to_owned()),
    ]
}

#[test]
fn a_clip_renamed_is_named_so_by_the_scene_that_names_it_and_the_scripts_are_told() {
    let mut followed = Followed::set_up(&waving());

    let before = followed.named();

    followed
        .bench
        .renames_a_clip_file("figure.clips/wave.toml", "hail");

    assert!(
        followed.holds("figure.clips/hail.toml"),
        "{:?}",
        followed.warned()
    );
    assert!(!followed.holds("figure.clips/wave.toml"));
    assert_eq!(followed.named(), ["hail", "stand, hail", "hail"]);
    assert!(
        followed
            .warned()
            .contains(&"greets.rhai:2 still says wave".to_owned())
    );
    assert_eq!(
        fs::read_to_string(followed.scratch.path("game").join("greets.rhai")).expect("a script"),
        SCRIPT
    );

    followed.undoes();

    assert!(followed.holds("figure.clips/wave.toml"));
    assert_eq!(followed.named(), before);
}

#[test]
fn a_clip_is_not_renamed_to_what_cannot_be_or_where_another_scene_names_it() {
    let [clip, script] = waving();

    let followed = Followed::set_up(&[clip.clone(), script]);
    let refused = |anew: &str| {
        followed
            .bench
            .would_rename_a_clip("figure.clips/wave.toml", anew)
            .err()
    };

    assert_eq!(refused("wave"), Some(Refused::AlreadyThere));
    assert_eq!(
        refused("a/b"),
        Some(Refused::NoFileCalledThat("a/b".to_owned()))
    );

    let elsewhere = Followed::set_up(&[clip, ("elsewhere.toml", ELSEWHERE.to_owned())]);
    let named_elsewhere = elsewhere
        .bench
        .would_rename_a_clip("figure.clips/wave.toml", "hail")
        .err();

    assert_eq!(
        named_elsewhere,
        Some(Refused::NamedBy("elsewhere.toml".to_owned()))
    );
}

#[test]
fn a_model_moved_is_followed_by_the_clips_of_others_taken_from_it() {
    let mut taken = MadeClip::from_a_clip("walk");

    if let Began::Clip(from) = &mut taken.origin {
        from.file = "figure.glb".to_owned();
    }

    let written = [("other.clips/borrowed.toml", taken.written())];
    let mut followed = Followed::set_up(&written);
    let taken_from = |followed: &Followed| {
        let path = followed
            .scratch
            .path("game")
            .join("other.clips/borrowed.toml");
        let read = MadeClip::read(&fs::read_to_string(path).expect("a clip")).expect("a clip");
        let held = followed.bench.document.as_ref().expect("a scene");
        let held = held.clip("other.clips/borrowed.toml").map(|clip| &**clip);

        held.unwrap_or(&read).taken().expect("taken").file.clone()
    };

    let moving = followed
        .bench
        .would_move("figure.glb", Some("moved"))
        .expect("it may move");

    followed.bench.moves(&moving);

    assert!(
        followed.holds("moved/figure.glb"),
        "{:?}",
        followed.warned()
    );
    assert_eq!(taken_from(&followed), "moved/figure.glb");

    followed.undoes();

    assert_eq!(taken_from(&followed), "figure.glb");
}
