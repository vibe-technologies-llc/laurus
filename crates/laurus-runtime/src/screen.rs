use std::{num::NonZeroU32, path::Path};

use laurus_input::{Context, Reads};
use laurus_interface::{Inked, Interface, Speech};
use laurus_platform::{Decorations, Extent, Key, Lettering, Letters, Request};

use crate::{icon::icon_of, preferences::Preferences, project::Opened, stage::Folders};

pub const WINDOW: &str = "window";
pub const FILLS_THE_SCREEN: &str = "fill-the-screen";

const UNNAMED: &str = "Laurus";
pub const APPLICATION: &str = "laurus";
const SIZE: Extent = Extent::new(
    NonZeroU32::new(1280).unwrap(),
    NonZeroU32::new(720).unwrap(),
);

const LEAST: Extent = Extent::new(NonZeroU32::new(480).unwrap(), NonZeroU32::new(270).unwrap());

fn no_larger_than(most: Extent, wanted: Extent) -> Extent {
    Extent::new(wanted.width.min(most.width), wanted.height.min(most.height))
}

pub fn of_the_window() -> Context {
    Context::default().with(FILLS_THE_SCREEN, Reads::button([Key::F11]))
}

fn lettered(says: &str, size: f32) -> Lettering {
    let Inked { size, pixels, .. } = Interface::default().inks(says, size, &Speech::default());

    Lettering {
        size,
        covered: pixels,
    }
}

pub fn window_for(scene: Option<&Path>, folders: &Folders) -> Request {
    let opened = scene.and_then(Opened::around);
    let icon = icon_of(opened.as_ref());
    let project = opened.map(|opened| opened.project).unwrap_or_default();

    let size = project.window.size.and_then(|[width, height]| {
        Some(Extent::new(
            NonZeroU32::new(width)?,
            NonZeroU32::new(height)?,
        ))
    });
    let extent = size.unwrap_or(SIZE);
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
        extent,
        least: Some(no_larger_than(extent, LEAST)),
        fills_the_screen,
        is_a_game: true,
        icon,
        decorations: Decorations::ByTheCompositor,
        letters: Some(Letters(lettered)),
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs, path::PathBuf, process, time::Duration};

    use laurus_platform::Icon;

    use super::{LEAST, SIZE, lettered, window_for};
    use crate::{icon::mark, preferences::Preferences, stage::Folders};

    fn a_png_of([width, height]: [u32; 2]) -> Vec<u8> {
        let mut file = Vec::new();

        let mut encoder = png::Encoder::new(&mut file, width, height);

        encoder.set_color(png::ColorType::Rgba);

        encoder
            .write_header()
            .and_then(|mut writer| {
                writer.write_image_data(&vec![255; (width * height * 4) as usize])
            })
            .expect("a picture");

        file
    }

    #[test]
    fn a_title_is_written_in_the_letters_of_the_interface() {
        let written = lettered("Walk", 26.0);
        let [wide, high] = written.size;

        assert!(wide > 40 && high >= 26, "{:?}", written.size);
        assert_eq!(written.covered.len(), (wide * high) as usize);
        assert!(written.covered.iter().any(|pixel| pixel[3] > 200));
    }

    #[test]
    fn a_window_opens_as_the_project_says_unless_this_person_said_otherwise() {
        let scratch = env::temp_dir().join(format!("laurus-screen-{}", process::id()));
        let folders = Folders {
            sources: PathBuf::new(),
            library: PathBuf::new(),
            settings: scratch.join("settings"),
            saves: PathBuf::new(),
            upscalers: PathBuf::new(),
            packs: PathBuf::new(),
        };
        let scene = scratch.join("start.toml");

        fs::create_dir_all(&scratch).expect("a folder");

        let plain = window_for(Some(&scene), &folders);

        fs::write(
            scratch.join("project.toml"),
            "laurus = \"project\"\nversion = 1\nname = \"Walk\"\nicon = \"walk.png\"\nwindow = { size = [1600, 200], fills_the_screen = true }\n",
        )
        .expect("a project");

        let without_its_icon = window_for(Some(&scene), &folders);

        fs::write(scratch.join("walk.png"), a_png_of([8, 4])).expect("an icon");

        let said = window_for(Some(&scene), &folders);

        let mut preferences = Preferences::within(&folders.settings).expect("preferences");

        preferences.prefers_the_screen_filled(false);
        preferences.follow(preferences.volumes(), Duration::from_secs(2));

        let preferred = window_for(Some(&scene), &folders);

        fs::remove_dir_all(&scratch).ok();

        assert_eq!((plain.title.as_str(), plain.extent), ("Laurus", SIZE));
        assert_eq!(plain.least, Some(LEAST));
        assert!(!plain.fills_the_screen && plain.is_a_game);
        assert!(plain.icon == mark() && without_its_icon.icon == mark());
        assert_eq!(said.title, "Walk");
        assert_eq!(said.extent.width.get(), 1600);
        assert_eq!(
            said.least
                .map(|least| [least.width.get(), least.height.get()]),
            Some([480, 200])
        );
        assert!(said.fills_the_screen);
        assert_eq!(said.icon.iter().map(Icon::side).collect::<Vec<_>>(), [8]);
        assert!(!preferred.fills_the_screen);
        assert_eq!(preferred.extent, said.extent);
    }
}
