use std::{
    io,
    path::{self, Path, PathBuf},
    sync::mpsc::Receiver,
};

use laurus_input::Controls;

use crate::{
    error::{Error, Result},
    game::{Bound, Game},
    project::Opened,
    roots::Roots,
    saves::plain,
    settings,
    watch::{Eye, Watcher},
};

const FILE: &str = "bindings.toml";
const OF_EACH_GAME: &str = "games";

type Binds = fn(&mut Controls, &str) -> laurus_input::Result<()>;

fn bound_by(path: &Path, controls: &mut Controls, binds: Binds) -> Result<()> {
    let text = match settings::read(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),

        Err(source) => {
            return Err(Error::ReadingBindings {
                path: path.to_owned(),
                source,
            });
        }
    };

    binds(controls, &text).map_err(|source| Error::Bindings {
        path: path.to_owned(),
        source,
    })
}

fn is_bound_by(path: &Path, controls: &mut Controls, binds: Binds) -> bool {
    bound_by(path, controls, binds)
        .inspect_err(|error| {
            tracing::warn!(
                error = error as &dyn std::error::Error,
                "a person's bindings are left out"
            );
        })
        .is_ok()
}

fn file_of_the_game(settings: &Path, project: &Opened) -> PathBuf {
    let folder = project.folder.file_name().unwrap_or_default();
    let folder = folder.to_string_lossy();

    let name = match project.project.name.trim() {
        "" => folder.as_ref(),
        name => name,
    };

    settings.join(OF_EACH_GAME).join(plain(name)).join(FILE)
}

pub fn bound_as_this_person_likes(
    controls: &mut Controls,
    settings: &Path,
    project: Option<&Opened>,
) -> Option<PathBuf> {
    let for_every_game = settings.join(FILE);

    let kept_at = match project {
        None => for_every_game,

        Some(project) => {
            is_bound_by(&for_every_game, controls, Controls::bind_beneath_as_written);

            file_of_the_game(settings, project)
        }
    };

    is_bound_by(&kept_at, controls, Controls::bind_as_written).then_some(kept_at)
}

pub struct BindingFiles {
    settings: PathBuf,
    _eye: Eye,
    changed: Receiver<String>,
    of_the_game: Option<PathBuf>,
}

impl BindingFiles {
    pub fn new(watcher: &Watcher, settings: &Path, project: Option<&Opened>) -> Self {
        let packed = project
            .is_some_and(|project| laurus_asset::files::pack_around(&project.folder).is_some());
        let (eye, changed) = if packed {
            Watcher::within(Roots::of(&settings.join(FILE), None, settings)).eye()
        } else {
            watcher.eye()
        };
        let watch = |file: &Path| {
            if let Ok(absolute) = path::absolute(file) {
                eye.on(&absolute.to_string_lossy());
            }
        };
        let of_the_game = project.map(|project| file_of_the_game(settings, project));

        watch(&settings.join(FILE));

        if !packed && let Some(project) = project {
            watch(&project.path());
        }

        if let Some(file) = &of_the_game {
            watch(file);
        }

        Self {
            settings: settings.to_owned(),
            _eye: eye,
            changed,
            of_the_game,
        }
    }

    pub fn follows(&mut self, watcher: &Watcher, project: Option<&Opened>) {
        if self.of_the_game != project.map(|project| file_of_the_game(&self.settings, project)) {
            *self = Self::new(watcher, &self.settings, project);
        }
    }

    pub fn written_again(&self) -> bool {
        self.changed.try_iter().count() > 0
    }

    pub fn read(&self, game: &Game, project: Option<&Opened>) -> Result<(Controls, PathBuf)> {
        let controls = &game.world.resource::<Bound>().0;
        let global = self.settings.join(FILE);

        let (mut made, file) = if let Some(project) = project {
            let mut made = project.bindings(controls)?;

            bound_by(&global, &mut made, Controls::bind_beneath_as_written)?;

            (made, file_of_the_game(&self.settings, project))
        } else {
            (controls.remade(|_| Ok::<(), Error>(()))?, global)
        };

        bound_by(&file, &mut made, Controls::bind_as_written)?;

        Ok((made, file))
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs, path::PathBuf, process};

    use laurus_input::{Controls, Reads, Source};
    use laurus_platform::Key;
    use laurus_scene::Project;

    use super::bound_as_this_person_likes;
    use crate::{
        game::{Bound, Game},
        project::Opened,
        verbs::SCRIPTED,
    };

    struct Scratch(PathBuf);

    impl Drop for Scratch {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    fn opened(folder: &str, name: &str) -> Opened {
        let project = Project::read(&format!(
            "laurus = \"project\"\nversion = 1\nname = \"{name}\"\n[bindings.scripted]\nopen = [\"KeyE\"]"
        ))
        .expect("a project");

        Opened {
            folder: PathBuf::from(folder),
            project,
        }
    }

    fn opens_with(controls: &Controls) -> Vec<Source> {
        match controls
            .context(SCRIPTED)
            .and_then(|scripted| scripted.reads("open"))
        {
            Some(Reads::Button(sources)) => sources.clone(),
            _ => Vec::new(),
        }
    }

    #[test]
    fn two_projects_bind_one_action_apart_and_the_old_file_is_heard_beneath_both() {
        let scratch = Scratch(env::temp_dir().join(format!("laurus-bindings-{}", process::id())));
        let settings = &scratch.0;

        let begun = |project: &Opened| {
            let mut game = Game::default();

            project.makes_its_own(&mut game).expect("its bindings");

            let controls = &mut game.world.resource_mut::<Bound>().0;
            let kept_at = bound_as_this_person_likes(controls, settings, Some(project));

            (game, kept_at)
        };
        let keeps = |project: &Opened, key: Key| {
            let (mut game, kept_at) = begun(project);

            let path = kept_at.expect("a file of its own");
            let controls = &mut game.world.resource_mut::<Bound>().0;
            let open = controls
                .bindings()
                .into_iter()
                .find(|binding| binding.action == "open")
                .expect("it is asked for");

            assert!(controls.rebind(&open, Some(&[key.into()])));

            fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
            fs::write(&path, controls.changes()).expect("a file");

            path
        };
        let opens = |project: &Opened| opens_with(&begun(project).0.world.resource::<Bound>().0);

        let [walk, ride, nameless] = [
            opened("/a/walk", "The walk: part 2"),
            opened("/a/ride", "The ride"),
            opened("/a/third", ""),
        ];

        assert_eq!(opens(&walk), [Source::from(Key::KeyE)]);

        fs::create_dir_all(settings).expect("a folder");
        fs::write(
            settings.join("bindings.toml"),
            "laurus = \"bindings\"\nversion = 1\ndead_zone = 0.25\n[scripted]\nopen = [\"KeyO\"]",
        )
        .expect("the file there was");

        for project in [&walk, &ride, &nameless] {
            assert_eq!(opens(project), [Source::from(Key::KeyO)]);
        }

        let of_the_walk = keeps(&walk, Key::KeyK);
        let of_the_third = keeps(&nameless, Key::KeyT);

        assert_eq!(
            of_the_walk,
            settings.join("games/The walk- part 2/bindings.toml")
        );
        assert_eq!(of_the_third, settings.join("games/third/bindings.toml"));
        assert_eq!(opens(&walk), [Source::from(Key::KeyK)]);
        assert_eq!(opens(&ride), [Source::from(Key::KeyO)]);
        assert_eq!(opens(&nameless), [Source::from(Key::KeyT)]);

        fs::write(&of_the_walk, "[").expect("a broken file");

        let (game, kept_at) = begun(&walk);

        assert_eq!(kept_at, None);
        assert_eq!(
            opens_with(&game.world.resource::<Bound>().0),
            [Source::from(Key::KeyO)]
        );
    }

    #[test]
    fn a_scene_of_no_project_is_bound_for_every_game() {
        let settings = env::temp_dir().join(format!("laurus-bindings-none-{}", process::id()));
        let mut game = Game::default();

        let kept_at =
            bound_as_this_person_likes(&mut game.world.resource_mut::<Bound>().0, &settings, None);

        assert_eq!(kept_at, Some(settings.join("bindings.toml")));
    }
}
