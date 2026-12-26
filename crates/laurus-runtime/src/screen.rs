use std::{num::NonZeroU32, ops::Range, path::Path};

use laurus_input::{Context, Reads};
use laurus_interface::{Given, Inked, Interface, Speech};
use laurus_platform::{
    Decorations, Extent, Key, Lettering, Letters, Request, ScreenNamed, screen_meant,
    screens_called,
};

use crate::{
    icon::icon_of,
    preferences::Preferences,
    project::Opened,
    speech::engine::{EngineWords, said_by_the_name},
    stage::Folders,
};

pub const WINDOW: &str = "window";
pub const FILLS_THE_SCREEN: &str = "fill-the-screen";
pub const AS_THE_DESKTOP_CHOOSES: &str = "As the desktop chooses";

const SCREEN_NOT_THERE: EngineWords = EngineWords::by("engine.menu.screen-not-there");

const UNNAMED: &str = "Laurus";
pub const APPLICATION: &str = "laurus";
const SIZE: Extent = Extent::new(
    NonZeroU32::new(1280).unwrap(),
    NonZeroU32::new(720).unwrap(),
);

const LEAST: Extent = Extent::new(NonZeroU32::new(480).unwrap(), NonZeroU32::new(270).unwrap());

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ScreensToFill {
    written: Vec<String>,
    chosen: usize,
    is_gone: bool,
}

impl Default for ScreensToFill {
    fn default() -> Self {
        Self::among(&[], None)
    }
}

impl ScreensToFill {
    pub(crate) fn among(there: &[ScreenNamed], chosen: Option<&ScreenNamed>) -> Self {
        let meant = chosen.and_then(|wanted| screen_meant(wanted, there));
        let gone = chosen.filter(|_| meant.is_none());

        let mut written = vec![AS_THE_DESKTOP_CHOOSES.to_owned()];

        written.extend(screens_called(there));

        let chosen = match (meant, gone) {
            (Some(at), _) => at + 1,
            (None, Some(_)) => written.len(),
            (None, None) => 0,
        };

        written.extend(gone.map(ScreenNamed::called));

        Self {
            written,
            chosen,
            is_gone: gone.is_some(),
        }
    }

    pub(crate) fn written(&self) -> &[String] {
        &self.written
    }

    pub(crate) const fn chosen(&self) -> usize {
        self.chosen
    }

    pub(crate) fn offered(&self) -> Range<usize> {
        0..self.written.len() - usize::from(self.is_gone)
    }

    pub(crate) fn after_the_chosen(&self) -> usize {
        let next = self.chosen + 1;

        if self.offered().contains(&next) {
            next
        } else {
            0
        }
    }

    pub(crate) fn shown_by(&self, speech: &Speech, value: f32) -> String {
        let at = value as usize;
        let Some(written) = self.written.get(at) else {
            return String::new();
        };

        if at == 0 {
            return said_by_the_name(speech, "choice.screen", written)
                .unwrap_or_else(|| written.clone());
        }

        if self.offered().contains(&at) {
            return written.clone();
        }

        let gone = [("screen".to_owned(), Given::Text(written.clone()))];

        SCREEN_NOT_THERE.said_with(speech, &gone.into())
    }
}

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
    let preferences = Preferences::of_this_person(&folders.settings);
    let fills_the_screen = preferences
        .fills_the_screen()
        .unwrap_or(project.window.fills_the_screen);
    let screen = preferences.screen().cloned();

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
        screen,
        is_a_game: true,
        icon,
        decorations: Decorations::ByTheCompositor,
        letters: Some(Letters(lettered)),
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs, path::PathBuf, process, time::Duration};

    use laurus_platform::{Icon, ScreenNamed};

    use super::{LEAST, SIZE, ScreensToFill, lettered, window_for};
    use crate::{icon::mark, preferences::Preferences, speech::engine::in_english, stage::Folders};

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
        preferences.prefers_the_screen(Some(ScreenNamed::said("Dell", "U2720Q", "DP-1")));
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
        assert_eq!(said.screen, None);
        assert_eq!(
            preferred.screen,
            Some(ScreenNamed::said("Dell", "U2720Q", "DP-1"))
        );
    }

    #[test]
    fn a_screen_that_is_gone_is_said_to_be_and_is_the_chosen_one_again_once_it_is_back() {
        let dell = ScreenNamed::said("Dell", "U2720Q", "DP-1");
        let projector = ScreenNamed::said("", "", "HDMI-A-1");

        let both = [dell.clone(), projector.clone()];

        let here = ScreensToFill::among(&both, Some(&projector));
        let gone = ScreensToFill::among(&[dell], Some(&projector));
        let back = ScreensToFill::among(&both, Some(&projector));

        assert_eq!((here.chosen(), here.offered()), (2, 0..3));
        assert_eq!(here.shown_by(in_english(), 2.0), "HDMI-A-1");
        assert_eq!((gone.chosen(), gone.offered()), (2, 0..2));
        assert_eq!(
            gone.shown_by(in_english(), 2.0),
            "HDMI-A-1, which is not there"
        );
        assert_eq!(gone.after_the_chosen(), 0);
        assert_eq!(back, here);
    }
}
