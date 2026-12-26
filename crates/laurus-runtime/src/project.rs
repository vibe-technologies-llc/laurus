use std::{
    io,
    path::{self, Path, PathBuf},
};

use laurus_asset::{
    Plain,
    files::{self, Laying},
    write_whole,
};
use laurus_input::{Controls, Making};
use laurus_scene::Project;
use laurus_script::Scripting;

use crate::{
    error::{Error, Result},
    game::{Bound, Game, asks_for_what_the_engine_hears},
    mods::is_made_over_a_game,
    person::nobody_flies,
    scripts::{definitions_kept, definitions_written},
    sound::groups::heeds_the_groups,
    talkover::{SPEAKS, TALKING},
    verbs::SCRIPTED,
};

pub(crate) const FILE: &str = "project.toml";
const SCENES: &str = "scenes";
const MODELS: &str = "models";
const FIRST_SCENE: &str = "scenes/start.toml";
pub const DEFINED_IN: &str = "definitions";
pub const TESTED_IN: &str = "tests";
pub const TOOLS_IN: &str = "tools";
const MOST_BYTES_OF_A_PROJECT: u64 = 1 << 20;
const HIGHEST: usize = 16;

const PLAIN: [(&str, Plain); 6] = [
    ("ground.glb", Plain::Ground),
    ("box.glb", Plain::Box),
    ("ball.glb", Plain::Ball),
    ("cylinder.glb", Plain::Cylinder),
    ("reed.glb", Plain::Reed),
    ("figure.glb", Plain::Figure),
];

const START: &str = r#"laurus = "scene"
version = 1

[sky]
sun_height = 38.0
sun_bearing = 140.0

[entities.ground]
place.at = [0.0, -0.25, 0.0]
model.file = "models/ground.glb"
solid.size = [40.0, 0.5, 40.0]

[entities.box]
place = { at = [-0.8, 0.5, -3.0], bearing = 20.0 }
model.file = "models/box.glb"
solid = {}
body = {}

[entities.ball]
place = { at = [1.1, 0.5, -2.4] }
model.file = "models/ball.glb"
solid = { shape = "ball", bounce = 0.6 }
body = {}

[entities.reed]
place.at = [2.4, 0.0, -4.0]
model.file = "models/reed.glb"
motion.clip = "sway"

[entities.view]
place = { at = [3.6, 2.4, 3.2], bearing = -35.0, pitch = -16.0 }
view = { rank = 1 }

[entities.person]
place.at = [0.0, 0.05, 3.0]
walker = {}
person.is_played = true

[entities.eyes]
parent = "person"
place.at = [0.0, 1.65, 0.0]
view = { rank = 10, field = 60.0 }
"#;

const EMPTY: &str = r#"laurus = "scene"
version = 1

[sky]

[entities.view]
place.at = [0.0, 1.7, 4.0]
view = {}
"#;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Template {
    Empty,
    #[default]
    Walk,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Opened {
    pub folder: PathBuf,
    pub project: Project,
}

impl Template {
    pub const ALL: [Self; 2] = [Self::Empty, Self::Walk];

    const fn first_scene(self) -> &'static str {
        match self {
            Self::Empty => EMPTY,
            Self::Walk => START,
        }
    }
}

pub fn making_of(project: &Project) -> Making {
    let mut controls = Controls::default();

    asks_for_what_the_engine_hears(&mut controls);

    if !project.flight {
        nobody_flies(&mut controls);
    }

    Making::of(&controls, SCRIPTED)
}

impl Opened {
    pub fn is_at(path: &Path) -> bool {
        files::is_file(&path.join(FILE)) || path.file_name().is_some_and(|name| name == FILE)
    }

    pub fn at(path: &Path) -> Result<Self> {
        let file = if path.file_name().is_some_and(|name| name == FILE) {
            path.to_owned()
        } else {
            path.join(FILE)
        };
        let reading = |source| Error::ReadingAProject {
            path: file.clone(),
            source,
        };

        let bytes = files::bytes_of(&file).map_err(reading)?;

        if bytes > MOST_BYTES_OF_A_PROJECT {
            return Err(reading(io::ErrorKind::FileTooLarge.into()));
        }

        let text = files::read_to_string(&file).map_err(reading)?;
        let project = Project::read(&text).map_err(|source| Error::Project {
            path: file.clone(),
            source,
        })?;

        let opened = Self {
            folder: file.parent().unwrap_or(Path::new("")).to_owned(),
            project,
        };

        opened.lays_its_packs();

        Ok(opened)
    }

    pub(crate) fn lays_its_packs(&self) {
        if files::pack_around(&self.folder).is_some() || is_made_over_a_game(&self.folder) {
            return;
        }

        let layings: Vec<Laying> = self
            .project
            .packs
            .iter()
            .map(|name| Laying {
                under: Self::under_a_pack(name),
                pack: self.pack_file(name),
            })
            .collect();

        for error in files::lay(&self.folder, &layings) {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                project = %self.folder.display(),
                "a pack the project uses could not be read, and what is in it is not found"
            );
        }
    }

    pub fn memory_for_regions(&self) -> Option<u64> {
        self.project
            .memory_for_regions
            .map(|megabytes| u64::from(megabytes) << 20)
    }

    pub fn around(scene: &Path) -> Option<Self> {
        let scene = path::absolute(scene).ok()?;
        let folder = scene
            .ancestors()
            .skip(1)
            .take(HIGHEST)
            .find(|folder| files::is_file(&folder.join(FILE)))?;

        Self::at(folder)
            .inspect_err(|error| {
                tracing::warn!(
                    error = error as &dyn std::error::Error,
                    "the project a scene is in is passed over"
                );
            })
            .ok()
    }

    pub fn begun(folder: &Path, name: &str, template: Template) -> Result<Self> {
        if folder.join(FILE).exists() {
            return Err(Error::AlreadyThere {
                path: folder.join(FILE),
            });
        }

        let opened = Self {
            folder: folder.to_owned(),
            project: Project::named(name, FIRST_SCENE),
        };

        for (file, plain) in PLAIN {
            let path = folder.join(MODELS).join(file);

            if !path.exists() {
                written(&path, &plain.as_glb())?;
            }
        }

        if !folder.join(FIRST_SCENE).exists() {
            written(&folder.join(FIRST_SCENE), template.first_scene().as_bytes())?;
        }

        definitions_written(&Game::default().scripting(), &opened.definitions())?;
        opened.save()?;

        Ok(opened)
    }

    pub(crate) fn path(&self) -> PathBuf {
        self.folder.join(FILE)
    }

    pub(crate) fn bindings(&self, controls: &Controls) -> Result<Controls> {
        controls.remade(|made| {
            if !self.project.flight {
                nobody_flies(made);
            }

            let speaks = made
                .context(TALKING)
                .and_then(|talking| talking.reads(SPEAKS))
                .cloned();

            made.bind_as_the_game_is_made(&self.project.bindings, SCRIPTED)
                .map_err(|source| Error::Bindings {
                    path: self.path(),
                    source,
                })?;

            if let Some(speaks) = speaks {
                made.also_asks(TALKING, SPEAKS, speaks);
            }

            Ok(())
        })
    }

    pub fn makes_its_own(&self, game: &mut Game) -> Result<()> {
        heeds_the_groups(&mut game.world, &self.project.sound.groups);

        let controls = &mut game.world.resource_mut::<Bound>().0;
        let mut made = self.bindings(controls)?;

        made.wishes_are(controls.wishes().clone())
            .map_err(|source| Error::Bindings {
                path: self.path(),
                source,
            })?;
        controls.take_bindings_from(made);

        Ok(())
    }

    pub fn save(&self) -> Result<()> {
        if is_made_over_a_game(&self.folder) {
            return Err(Error::ProjectOfTheGame { path: self.path() });
        }

        written(&self.folder.join(FILE), self.project.written().as_bytes())
    }

    pub fn definitions(&self) -> PathBuf {
        self.folder.join(DEFINED_IN)
    }

    pub fn keeps_the_definitions_of(&self, scripting: &Scripting) -> Result<bool> {
        let folder = self.definitions();

        if !folder.is_dir() {
            return Ok(false);
        }

        definitions_kept(scripting, &folder)
    }

    pub fn tests(&self) -> PathBuf {
        self.folder
            .join(self.project.tests.as_deref().unwrap_or(TESTED_IN))
    }

    pub fn tools(&self) -> PathBuf {
        self.folder.join(TOOLS_IN)
    }

    pub(crate) fn is_of_its_program(&self, path: &Path) -> bool {
        [&self.project.program, &self.project.program_package]
            .into_iter()
            .flatten()
            .any(|said| path.starts_with(self.folder.join(said)))
    }

    pub fn scenes(&self) -> PathBuf {
        self.folder.join(SCENES)
    }

    pub(crate) fn icon(&self) -> Option<PathBuf> {
        Some(self.folder.join(self.project.icon.as_ref()?))
    }

    pub(crate) fn waiting(&self) -> Option<PathBuf> {
        Some(self.folder.join(self.project.waiting.as_ref()?))
    }

    pub fn first_scene(&self) -> Result<PathBuf> {
        self.project
            .opens
            .as_ref()
            .map(|opens| self.folder.join(opens))
            .ok_or_else(|| Error::OpensNoScene {
                path: self.folder.clone(),
            })
    }
}

pub fn file_is_there(path: &Path) -> Result<()> {
    if files::is_file(path) {
        Ok(())
    } else {
        Err(Error::NoSuchFile {
            path: path.to_owned(),
        })
    }
}

pub fn begin_a_scene(path: &Path) -> Result<()> {
    if path.exists() || files::is_file(path) {
        return Err(Error::AlreadyThere {
            path: path.to_owned(),
        });
    }

    written(path, EMPTY.as_bytes())
}

pub(crate) fn has_making_aids(project: Option<&Opened>) -> bool {
    project.is_some_and(|opened| opened.project.making_aids)
}

pub(crate) fn is_being_made(scene: &Path, project: Option<&Opened>) -> bool {
    files::pack_around(scene).is_none() || is_made_over_a_game(scene) || has_making_aids(project)
}

pub fn scene_asked_for(word: &Path) -> Result<PathBuf> {
    if Opened::is_at(word) {
        return Opened::at(word)?.first_scene();
    }

    if word.extension().is_some() || files::is_file(word) {
        return Ok(word.to_owned());
    }

    Ok(Path::new(SCENES).join(word).with_extension("toml"))
}

fn written(path: &Path, bytes: &[u8]) -> Result<()> {
    write_whole(path, &[bytes]).map_err(|source| Error::Asset { source })
}

#[cfg(test)]
mod tests {
    use std::{env, fs, path::PathBuf, process};

    use laurus_scene::Project;
    use laurus_script::{DEFINITIONS, Gives, Said, Verb};

    use super::{EMPTY, Opened, START, Template, begin_a_scene, scene_asked_for};
    use crate::{
        error::Error,
        game::{Bound, Game},
        talkover::{SPEAKS, TALKING},
    };

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(named: &str) -> Self {
            let folder = env::temp_dir().join(format!("laurus-project-{named}-{}", process::id()));

            fs::create_dir_all(&folder).expect("a scratch folder");

            Self(folder)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    #[test]
    fn no_project_binds_what_one_speaks_to_the_others_with() {
        let project = Project::read(
            "laurus = \"project\"\nversion = 1\n[bindings.talking]\nspeak = [\"KeyW\"]\n",
        );
        let speaks_with = |game: &Game| {
            game.world
                .resource::<Bound>()
                .0
                .context(TALKING)
                .and_then(|talking| talking.reads(SPEAKS))
                .cloned()
        };
        let mut game = Game::default();

        let before = speaks_with(&game);

        if let Ok(project) = project {
            Opened {
                folder: PathBuf::new(),
                project,
            }
            .makes_its_own(&mut game)
            .ok();
        }

        assert!(before.is_some());
        assert_eq!(speaks_with(&game), before);
    }

    #[test]
    fn a_project_binds_what_its_game_asks_for_and_takes_the_flying_out_of_it() {
        let bound = |says: &str| {
            let project = Project::read(&format!("laurus = \"project\"\nversion = 1\n{says}"))
                .expect("a project");
            let opened = Opened {
                folder: PathBuf::new(),
                project,
            };
            let mut game = Game::default();

            opened.makes_its_own(&mut game).map(|()| game)
        };

        let game = bound(
            r#"
            flight = false

            [bindings.on-foot]
            leap = ["KeyJ"]

            [bindings.scripted]
            open = ["KeyE", "PadWest"]
            steer = { less = ["KeyA"], more = ["KeyD"] }
            "#,
        )
        .expect("a game");

        let controls = &game.world.resource::<Bound>().0;
        let written = controls.written();

        assert!(controls.context("flying").is_none());

        for line in [
            "\nleap = [\"KeyJ\"]",
            "\nopen = [\"KeyE\", \"PadWest\"]",
            "\nsteer = { less = [\"KeyA\"], more = [\"KeyD\"] }",
        ] {
            assert!(written.contains(line), "{written}");
        }

        assert!(!written.contains("\nfly ="), "{written}");

        for wrong in [
            "[bindings.on-foot]\nhop = [\"KeyJ\"]",
            "[bindings.riding]\nleap = [\"KeyJ\"]",
            "[bindings.on-foot]\nleap = { pointer = 1.0 }",
            "[bindings.scripted]\n\"Open it\" = [\"KeyE\"]",
            "[bindings.scripted]\nopen = [\"Enter it\"]",
            "[bindings.scripted]\nopen = 4",
        ] {
            assert!(
                matches!(bound(wrong), Err(Error::Bindings { .. })),
                "{wrong}"
            );
        }
    }

    #[test]
    fn a_project_begun_is_found_from_its_scenes_and_opens_the_first() {
        let scratch = Scratch::new("begun");
        let folder = scratch.0.join("walk");

        let begun = Opened::begun(&folder, "A walk", Template::Walk).expect("a project");
        let start = begun.first_scene().expect("a scene");

        assert!(start.is_file());
        assert_eq!(Opened::around(&start), Some(begun.clone()));
        assert_eq!(Opened::at(&folder.join("project.toml")).ok(), Some(begun));
        assert_eq!(scene_asked_for(&folder).ok(), Some(start));
        assert!(matches!(
            Opened::begun(&folder, "Another", Template::Empty),
            Err(Error::AlreadyThere { .. })
        ));
        assert_eq!(Opened::around(&scratch.0.join("scene.toml")), None);
    }

    #[test]
    fn a_project_is_begun_from_each_template_with_its_own_first_scene() {
        let scratch = Scratch::new("templates");

        for template in Template::ALL {
            let folder = scratch.0.join(format!("{template:?}"));

            let begun = Opened::begun(&folder, "Begun", template).expect("a project");
            let first = fs::read_to_string(begun.first_scene().expect("a scene")).expect("a file");

            assert_eq!(first, template.first_scene());
            assert!(folder.join("models/ground.glb").is_file());
        }
    }

    #[test]
    fn a_project_begun_holds_the_definitions_and_they_are_written_again_when_the_verbs_change() {
        const KNOCKS: Verb = Verb {
            name: "knocks",
            takes: &[],
            gives: Gives::Nothing,
            refuses: &[],
            says: "Knocks.",
            example: "knocks();",
            does: |_, _| Ok(Said::Nothing),
        };

        let scratch = Scratch::new("defined");
        let folder = scratch.0.join("defined");

        let begun = Opened::begun(&folder, "Defined", Template::Walk).expect("a project");
        let scripting = Game::default().scripting();
        let file = begun.definitions().join(DEFINITIONS);

        assert_eq!(
            fs::read_to_string(&file).ok(),
            Some(scripting.definitions())
        );
        assert_eq!(begun.keeps_the_definitions_of(&scripting).ok(), Some(false));

        let mut more = Game::default();

        more.verbs(&[KNOCKS]);

        assert_eq!(
            begun.keeps_the_definitions_of(&more.scripting()).ok(),
            Some(true)
        );
        assert!(
            fs::read_to_string(&file)
                .expect("the definitions")
                .contains("\nfn knocks() -> ();\n")
        );

        fs::remove_dir_all(begun.definitions()).expect("no definitions");

        assert_eq!(begun.keeps_the_definitions_of(&scripting).ok(), Some(false));
        assert!(!begun.definitions().exists());
    }

    #[test]
    fn what_is_begun_with_is_written_as_the_engine_writes_it() {
        let game = Game::default();

        for text in [START, EMPTY] {
            laurus_scene::Scene::read(text, game.registry()).expect("a scene");
        }

        let scratch = Scratch::new("scene");
        let path = scratch.0.join("scenes/other.toml");

        begin_a_scene(&path).expect("a scene");

        assert!(matches!(
            begin_a_scene(&path),
            Err(Error::AlreadyThere { .. })
        ));
    }
}
