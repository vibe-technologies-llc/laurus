use std::{num::NonZeroU32, path::Path};

use laurus_input::{Context, Reads};
use laurus_platform::{Extent, Key, Request};

use crate::{preferences::Preferences, project::Opened, stage::Folders};

pub const WINDOW: &str = "window";
pub const FILLS_THE_SCREEN: &str = "fill-the-screen";

const UNNAMED: &str = "Laurus";
const APPLICATION: &str = "laurus";
const SIZE: Extent = Extent::new(
    NonZeroU32::new(1280).unwrap(),
    NonZeroU32::new(720).unwrap(),
);

pub fn of_the_window() -> Context {
    Context::default().with(FILLS_THE_SCREEN, Reads::button([Key::F11]))
}

pub fn window_for(scene: Option<&Path>, folders: &Folders) -> Request {
    let project = scene
        .and_then(Opened::around)
        .map(|opened| opened.project)
        .unwrap_or_default();

    let extent = project.window.size.and_then(|[width, height]| {
        Some(Extent::new(
            NonZeroU32::new(width)?,
            NonZeroU32::new(height)?,
        ))
    });
    let fills_the_screen = Preferences::of_this_person(&folders.settings)
        .fills_the_screen()
        .unwrap_or(project.window.fills_the_screen);

    Request {
        title: if project.name.is_empty() {
            UNNAMED.to_owned()
        } else {
            project.name
        },
        application: APPLICATION.to_owned(),
        extent: extent.unwrap_or(SIZE),
        fills_the_screen,
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs, path::PathBuf, process, time::Duration};

    use super::{SIZE, window_for};
    use crate::{preferences::Preferences, stage::Folders};

    #[test]
    fn a_window_opens_as_the_project_says_unless_this_person_said_otherwise() {
        let scratch = env::temp_dir().join(format!("laurus-screen-{}", process::id()));
        let folders = Folders {
            sources: PathBuf::new(),
            library: PathBuf::new(),
            settings: scratch.join("settings"),
            saves: PathBuf::new(),
            upscaler: PathBuf::new(),
        };
        let scene = scratch.join("start.toml");

        fs::create_dir_all(&scratch).expect("a folder");

        let plain = window_for(Some(&scene), &folders);

        fs::write(
            scratch.join("project.toml"),
            "laurus = \"project\"\nversion = 1\nname = \"Walk\"\nwindow = { size = [1600, 900], fills_the_screen = true }\n",
        )
        .expect("a project");

        let said = window_for(Some(&scene), &folders);

        let mut preferences = Preferences::within(&folders.settings).expect("preferences");

        preferences.prefers_the_screen_filled(false);
        preferences.follow(preferences.volumes(), Duration::from_secs(2));

        let preferred = window_for(Some(&scene), &folders);

        fs::remove_dir_all(&scratch).ok();

        assert_eq!((plain.title.as_str(), plain.extent), ("Laurus", SIZE));
        assert!(!plain.fills_the_screen);
        assert_eq!(said.title, "Walk");
        assert_eq!(said.extent.width.get(), 1600);
        assert!(said.fills_the_screen);
        assert!(!preferred.fills_the_screen);
        assert_eq!(preferred.extent, said.extent);
    }
}
