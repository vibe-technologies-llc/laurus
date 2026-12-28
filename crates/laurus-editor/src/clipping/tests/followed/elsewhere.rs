use std::{fs, os::unix::fs::PermissionsExt as _};

use laurus_asset::Plain;
use laurus_runtime::{Game, PrefabFiles};
use laurus_scene::MadeClip;

use super::{Followed, waving};
use crate::{
    document::{Drafted, Kept, Stands},
    dragging::Refused,
};

const OTHER_SCENE: &str = "laurus = \"scene\"
version = 1

# who waves, and who only looks like it
[entities.walker]
model.file   =   \"figure.glb\"
repertoire = { clips = \"stand, wave ,  wave\", feet = \"wave\" }
motion.clip = 'wave'   # by the door

[entities.other]
model.file = \"other.glb\"
motion.clip = \"wave\"

[entities.cutscene]
act.of = \"walker\"
act.clip = \"wave\"

[entities.first.lane]
of = \"walker\"
sets = \"motion.clip\"
keys = \"\"\"
0 \"wave\"
2 \"stand\" hold
3 \"wave\"
\"\"\"

[entities.second]
lane = { of = \"walker\", sets = \"motion.clip\", keys = \"0 \\\"wave\\\"\\n1 \\\"wavering\\\"\" }

[entities.third.lane]
of = \"walker\"
sets = \"repertoire.clips\"
keys = '1 \"stand, wave\"'

[entities.fourth.lane]
of = \"other\"
sets = \"motion.clip\"
keys = '1 \"wave\"'
";
const OTHER_SCENE_ANEW: &str = "laurus = \"scene\"
version = 1

# who waves, and who only looks like it
[entities.walker]
model.file   =   \"figure.glb\"
repertoire = { clips = \"stand, hail ,  hail\", feet = \"wave\" }
motion.clip = 'hail'   # by the door

[entities.other]
model.file = \"other.glb\"
motion.clip = \"wave\"

[entities.cutscene]
act.of = \"walker\"
act.clip = \"hail\"

[entities.first.lane]
of = \"walker\"
sets = \"motion.clip\"
keys = \"\"\"
0 \"hail\"
2 \"stand\" hold
3 \"hail\"
\"\"\"

[entities.second]
lane = { of = \"walker\", sets = \"motion.clip\", keys = \"0 \\\"hail\\\"\\n1 \\\"wavering\\\"\" }

[entities.third.lane]
of = \"walker\"
sets = \"repertoire.clips\"
keys = '1 \"stand, hail\"'

[entities.fourth.lane]
of = \"other\"
sets = \"motion.clip\"
keys = '1 \"wave\"'
";
const DANCER: &str = "laurus = \"scene\"
version = 1

[entities.figure]
model.file = \"figure.glb\"
motion.clip = \"wave\" # its own
";
const DANCER_ANEW: &str = "laurus = \"scene\"
version = 1

[entities.figure]
model.file = \"figure.glb\"
motion.clip = \"hail\" # its own
";
const STOOD_TWICE: &str = "laurus = \"scene\"
version = 1

[entities.stand]
from = \"dancer.toml\"

[entities.\"stand/figure\"]
repertoire.clips = \"stand, wave\"
";
const STOOD: &str = "laurus = \"scene\"
version = 1

[entities.stand]
from = \"dancer.toml\"
";
const CLIP: &str = "figure.clips/wave.toml";
const RENAMED: &str = "figure.clips/hail.toml";

fn set_up(written: &[(&str, &str)]) -> Followed {
    let written: Vec<(&str, String)> = waving()
        .into_iter()
        .chain([(
            "other.clips/wave.toml",
            MadeClip::from_nothing(1.0).written(),
        )])
        .chain(
            written
                .iter()
                .map(|(file, text)| (*file, (*text).to_owned())),
        )
        .collect();
    let followed = Followed::set_up(&[]);
    let game = followed.scratch.path("game");

    fs::write(game.join("other.glb"), Plain::Figure.as_glb()).expect("a model");
    fs::create_dir_all(game.join("parts")).expect("a folder");

    for (file, text) in written {
        fs::write(game.join(file), text).expect("a file");
    }

    let mut followed = followed;

    followed.opens_anew();
    followed
}

impl Followed {
    fn opens_anew(&mut self) {
        let scene = self.scratch.path("game").join("scene.toml");
        let registry = Game::default().registry().clone();
        let mut prefabs = PrefabFiles::beside(&scene, &self.bench.folders);

        let read = prefabs.opened(&scene, &registry).expect("a scene");

        self.bench.document = Some(crate::document::Document::of(
            &scene, read, prefabs, registry,
        ));
    }

    fn text(&self, file: &str) -> String {
        fs::read_to_string(self.scratch.path("game").join(file)).expect("a file")
    }

    fn renames(&mut self) {
        self.bench.renames_a_clip_file(CLIP, "hail");
    }

    fn refusal(&self) -> Option<Refused> {
        self.bench.would_rename_a_clip(CLIP, "hail").err()
    }

    fn loads(&self, file: &str) {
        let path = self.scratch.path("game").join(file);
        let registry = Game::default().registry().clone();
        let mut prefabs = PrefabFiles::beside(&path, &self.bench.folders);

        prefabs.opened(&path, &registry).expect("it loads");
    }

    fn who_says(&self, clip: &str) -> Vec<String> {
        let path = self
            .scratch
            .path("game")
            .join(format!("figure.clips/{clip}.toml"));

        let mut files: Vec<String> = self
            .bench
            .who_names_this_clip(&path, clip)
            .expect("looked")
            .said
            .into_iter()
            .map(|said| format!("{} {}.{}", said.file, said.part, said.field))
            .collect();

        files.sort();
        files
    }

    fn holds_the_prefab_as(&mut self, says: &str) {
        let path = self.scratch.path("game").join("dancer.toml");
        let document = self.bench.document.as_mut().expect("a scene");
        let text = document.put_into_text()().expect("put into text");

        document
            .takes_up(&Kept {
                text,
                prefabs: vec![Drafted {
                    stands: Stands {
                        file: "dancer.toml".to_owned(),
                        path,
                    },
                    says: says.to_owned(),
                }],
                ..Kept::default()
            })
            .expect("taken up");
    }

    fn holds_nothing_anew(&self) -> bool {
        self.holds(CLIP) && !self.holds(RENAMED)
    }
}

#[test]
fn every_saying_in_another_scene_is_respelt_and_nothing_else_of_its_text_changes() {
    let mut followed = set_up(&[("other.toml", OTHER_SCENE)]);

    let said_before = followed.who_says("wave");

    followed.renames();

    assert_eq!(followed.text("other.toml"), OTHER_SCENE_ANEW);
    assert!(followed.holds(RENAMED), "{:?}", followed.warned());
    assert_eq!(followed.named(), ["hail", "stand, hail", "hail", "hail"]);

    followed.loads("other.toml");

    let said_after = followed.who_says("hail");

    assert_eq!(said_after, said_before);
    assert_eq!(said_after.len(), 6 + 4);

    fs::write(
        followed.scratch.path("game").join(CLIP),
        MadeClip::from_nothing(1.0).written(),
    )
    .expect("a clip");

    assert_eq!(followed.who_says("wave"), Vec::<String>::new());
}

#[test]
fn one_undo_and_one_redo_bring_every_text_back_and_forth() {
    let mut followed = set_up(&[("other.toml", OTHER_SCENE)]);

    followed.renames();
    followed.undoes();

    assert_eq!(followed.text("other.toml"), OTHER_SCENE);
    assert!(followed.holds_nothing_anew());
    assert_eq!(followed.named(), ["wave", "stand, wave", "wave", "wave"]);

    followed.redoes();

    assert_eq!(followed.text("other.toml"), OTHER_SCENE_ANEW);
    assert!(followed.holds(RENAMED));
    assert_eq!(followed.named(), ["hail", "stand, hail", "hail", "hail"]);
}

#[test]
fn a_lane_of_the_open_scene_is_followed_with_it() {
    let scene = format!(
        "{}\n[entities.lane]\nlane = {{ of = \"figure\", sets = \"motion.clip\", keys = '0 \"wave\"' }}\n",
        super::SCENE
    );
    let mut followed = set_up(&[("scene.toml", &scene)]);

    followed.renames();

    assert_eq!(followed.says("lane", "lane", "keys"), "0 \"hail\"");
}

#[test]
fn a_prefab_two_scenes_stand_is_changed_in_its_own_text_and_so_is_what_an_instance_changes() {
    let mut followed = set_up(&[
        ("dancer.toml", DANCER),
        ("one.toml", STOOD),
        ("two.toml", STOOD_TWICE),
    ]);

    followed.renames();

    assert_eq!(followed.text("dancer.toml"), DANCER_ANEW);
    assert_eq!(followed.text("one.toml"), STOOD);
    assert_eq!(
        followed.text("two.toml"),
        STOOD_TWICE.replace("stand, wave", "stand, hail")
    );

    for file in ["dancer.toml", "one.toml", "two.toml"] {
        followed.loads(file);
    }
}

#[test]
fn a_prefab_the_open_scene_stands_is_followed_by_what_the_document_shows_and_saves_no_override() {
    let scene = format!(
        "{}\n[entities.stand]\nfrom = \"dancer.toml\"\n",
        super::SCENE
    );
    let mut followed = set_up(&[("scene.toml", &scene), ("dancer.toml", DANCER)]);

    followed.holds_the_prefab_as(DANCER);
    followed.renames();

    assert_eq!(followed.says("stand/figure", "motion", "clip"), "hail");
    assert_eq!(followed.text("dancer.toml"), DANCER_ANEW);

    let document = followed.bench.document.as_mut().expect("a scene");

    document.save().expect("saved");

    assert!(!followed.text("scene.toml").contains("stand/figure"));
    assert_eq!(followed.text("dancer.toml"), DANCER_ANEW);

    followed.undoes();

    assert_eq!(followed.says("stand/figure", "motion", "clip"), "wave");
    assert_eq!(followed.text("dancer.toml"), DANCER);

    let document = followed.bench.document.as_mut().expect("a scene");

    document.save().expect("saved");

    assert!(!followed.text("scene.toml").contains("stand/figure"));

    followed.redoes();

    assert_eq!(followed.says("stand/figure", "motion", "clip"), "hail");
    assert_eq!(followed.text("dancer.toml"), DANCER_ANEW);

    let document = followed.bench.document.as_mut().expect("a scene");

    document.save().expect("saved");

    assert!(!followed.text("scene.toml").contains("stand/figure"));
}

#[test]
fn a_text_changed_since_the_rename_is_left_alone_and_said() {
    let mut followed = set_up(&[("other.toml", OTHER_SCENE)]);

    followed.renames();

    let changed = format!("{OTHER_SCENE_ANEW}\n# since\n");

    fs::write(followed.scratch.path("game").join("other.toml"), &changed).expect("a scene");

    followed.undoes();

    assert_eq!(followed.text("other.toml"), changed);
    assert!(followed.holds_nothing_anew());
    assert!(
        followed
            .warned()
            .contains(&"other.toml was changed since and is left as it is".to_owned())
    );
}

#[test]
fn a_write_that_fails_leaves_every_file_as_it_was() {
    let mut followed = set_up(&[("another.toml", OTHER_SCENE), ("parts/z.toml", OTHER_SCENE)]);

    let parts = followed.scratch.path("game").join("parts");

    fs::set_permissions(&parts, fs::Permissions::from_mode(0o555)).expect("read only");

    followed.renames();

    fs::set_permissions(&parts, fs::Permissions::from_mode(0o755)).expect("writable");

    assert_eq!(followed.text("another.toml"), OTHER_SCENE);
    assert_eq!(followed.text("parts/z.toml"), OTHER_SCENE);
    assert!(followed.holds_nothing_anew());
    assert_eq!(followed.named(), ["wave", "stand, wave", "wave", "wave"]);
}

#[test]
fn a_rename_is_refused_where_a_file_it_would_write_is_open_and_not_saved() {
    let followed_over = set_up(&[("other.toml", OTHER_SCENE)]);
    let mut followed = followed_over;

    let path = followed.scratch.path("game").join("other.toml");

    followed.bench.scripts.opens(&path).expect("a tab");

    let tab = followed.bench.scripts.front_mut().expect("the opened tab");
    let was = tab.text.clone();

    tab.text.push_str("\n# more\n");
    tab.changed_from(was, 0, 0.0, false);

    assert_eq!(
        followed.refusal(),
        Some(Refused::HasChangesNotSaved("other.toml".to_owned()))
    );

    followed.renames();

    assert_eq!(followed.text("other.toml"), OTHER_SCENE);
    assert!(followed.holds_nothing_anew());
}

#[test]
fn a_rename_is_refused_where_a_prefab_has_changes_not_saved() {
    let scene = format!(
        "{}\n[entities.stand]\nfrom = \"dancer.toml\"\n",
        super::SCENE
    );
    let mut followed = set_up(&[("scene.toml", &scene), ("dancer.toml", DANCER)]);

    followed.holds_the_prefab_as(
        &DANCER.replace("its own\n", "its own\nrepertoire.clips = \"wave\"\n"),
    );

    assert_eq!(
        followed.refusal(),
        Some(Refused::HasChangesNotSaved("dancer.toml".to_owned()))
    );

    followed.renames();

    assert_eq!(followed.text("dancer.toml"), DANCER);
    assert!(followed.holds_nothing_anew());
}

#[test]
fn a_saying_that_also_means_another_models_clip_keeps_the_rename_from_being_made() {
    let elsewhere = format!("{STOOD}\n[entities.\"stand/figure\"]\nmodel.file = \"other.glb\"\n");
    let mut followed = set_up(&[
        ("dancer.toml", DANCER),
        ("one.toml", STOOD),
        ("two.toml", &elsewhere),
    ]);

    assert_eq!(
        followed.refusal(),
        Some(Refused::NamedBy("dancer.toml".to_owned()))
    );

    followed.renames();

    assert_eq!(followed.text("dancer.toml"), DANCER);
    assert!(followed.holds_nothing_anew());
}

#[test]
fn a_saying_that_cannot_be_placed_in_its_text_for_certain_refuses_the_rename() {
    let escaped = OTHER_SCENE.replace("act.clip = \"wave\"", "act.clip = \"wa\\u0076e\"");
    let mut followed = set_up(&[("other.toml", &escaped)]);

    assert_eq!(
        followed.refusal(),
        Some(Refused::NamedBy("other.toml".to_owned()))
    );

    followed.renames();

    assert_eq!(followed.text("other.toml"), escaped);
    assert!(followed.holds_nothing_anew());
}
