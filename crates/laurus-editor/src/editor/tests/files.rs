use std::{
    fs,
    path::Path,
    thread,
    time::{Duration, Instant},
};

use egui::{Pos2, accesskit::Action, vec2};
use laurus_asset::{Made, Plain};
use laurus_platform::{Event, Key, Modifiers, Size};
use laurus_runtime::as_png;

use super::{CONTROL, Driven, looks::WINDOWS, moved};
use crate::{
    editor::Editor,
    files::Kind,
    log::Messages,
    look,
    panels::files::{KIND_SHOWN, SHOWS_ROWS, SHOWS_TILES},
    pictured::{Look, Unpictured},
};

const LONG: &str = "a model whose name is far longer than any tile is wide, and longer than any row of the files \
                    is wide in any window the editor is looked at in, so that it can only end in an ellipsis \
                    wherever it is shown.glb";
const SHIFT: Modifiers = Modifiers {
    shift: true,
    control: false,
    alt: false,
    logo: false,
};
const FRAMES_A_LISTING_TAKES: usize = 120;
const FRAMES_A_HINT_TAKES: usize = 60;
const LONGEST_A_PICTURE_TAKES: Duration = Duration::from_secs(180);
const A_WHILE: Duration = Duration::from_millis(10);
const FILM: &[u8] = include_bytes!("../../../../laurus-video/tests/opus.webm");
const BYTES_OF_ONE_SMALL_PICTURE: usize = 64 * 32 * 4;

fn picture(width: u32, height: u32) -> Vec<u8> {
    let pixels = vec![[0.8, 0.4, 0.2, 1.0]; (width * height) as usize];

    as_png(&pixels, Size { width, height }, false).expect("a picture")
}

impl Driven {
    fn among_files(named: &str) -> Option<Self> {
        let mut driven = Self::with(named, |folder| {
            fs::write(
                folder.join("scene.toml"),
                "laurus = \"scene\"\nversion = 1\n",
            )
            .expect("a scene");
            fs::create_dir_all(folder.join("models")).expect("a folder");

            for file in ["models/chair.glb", "hum.ogg", "zebra.ogg"] {
                fs::write(folder.join(file), []).expect("a file");
            }

            fs::write(folder.join("models").join(LONG), []).expect("a file");
        })?;

        for _ in 0..FRAMES_A_LISTING_TAKES {
            if driven.finds("zebra.ogg").is_some() {
                break;
            }

            driven.frame(&[]);
        }

        Some(driven)
    }

    fn among(named: &str, writes: impl FnOnce(&Path), first: &str) -> Option<Self> {
        let mut driven = Self::with(named, |folder| {
            fs::write(
                folder.join("scene.toml"),
                "laurus = \"scene\"\nversion = 1\n",
            )
            .expect("a scene");

            writes(folder);
        })?;

        for _ in 0..FRAMES_A_LISTING_TAKES {
            if driven.finds(first).is_some() {
                break;
            }

            driven.frame(&[]);
        }

        Some(driven)
    }

    fn drawn_as(&self, file: &str) -> Option<Look> {
        self.editor.panels.files.drawn_as.get(file).copied()
    }

    pub(super) fn until_drawn(&mut self, file: &str, holds: impl Fn(Look) -> bool) -> Look {
        let began = Instant::now();

        loop {
            self.frame(&[]);

            if let Some(look) = self.drawn_as(file)
                && holds(look)
            {
                return look;
            }

            assert!(
                began.elapsed() < LONGEST_A_PICTURE_TAKES,
                "{file} is drawn as {:?}",
                self.drawn_as(file)
            );

            thread::sleep(A_WHILE);
        }
    }

    fn until_pictured(&mut self, file: &str) -> egui::TextureId {
        match self.until_drawn(file, |look| !matches!(look, Look::Icon)) {
            Look::Picture { texture, .. } => texture,
            look => panic!("{file} is drawn as {look:?}"),
        }
    }

    fn starts_again(&mut self) {
        let folders = self.editor.bench.folders.clone();

        *self.editor = Editor::new(Messages::default(), folders);
        self.editor.opens(&self.folder.join("scene.toml"));

        for _ in 0..3 {
            self.frame(&[]);
        }
    }

    fn the_top(&self) -> String {
        self.folder
            .file_name()
            .and_then(|name| name.to_str())
            .expect("a name")
            .to_owned()
    }

    fn chosen_files(&self) -> Vec<&str> {
        self.editor.panels.files.chosen()
    }

    fn click_holding(&mut self, held: Modifiers, at: Pos2) {
        self.frame(&[Event::Modified(held)]);
        self.click(at);
        self.frame(&[Event::Modified(Modifiers::default())]);
    }

    fn tile_of(&self, word: &str) -> Pos2 {
        self.finds(word)
            .unwrap_or_else(|| panic!("{word} is not among {:?}", self.said()))
    }
}

#[test]
fn files_are_tiles_a_folder_opens_on_a_double_click_and_its_path_goes_back_up() {
    let Some(mut driven) = Driven::among_files("files-tiles") else {
        return;
    };

    let top = driven.the_top();

    assert!(driven.finds("models").is_some(), "{:?}", driven.said());
    assert!(driven.finds("hum.ogg").is_some());
    assert!(driven.finds("chair.glb").is_none());

    driven.opens_among_the_files("models");

    assert!(driven.finds("chair.glb").is_some(), "{:?}", driven.said());
    assert!(driven.finds("hum.ogg").is_none());

    driven.click_on(&top);

    assert!(driven.finds("chair.glb").is_none());
    assert!(driven.finds("hum.ogg").is_some());
}

#[test]
fn a_click_chooses_a_file_control_adds_one_and_shift_takes_all_between() {
    let Some(mut driven) = Driven::among_files("files-chosen") else {
        return;
    };

    let hum = driven.tile_of("hum.ogg");
    let zebra = driven.tile_of("zebra.ogg");
    let models = driven.tile_of("models");

    driven.click(hum);
    driven.frame(&[]);

    assert_eq!(driven.chosen_files(), ["hum.ogg"]);

    driven.click_holding(CONTROL, zebra);

    assert_eq!(driven.chosen_files(), ["hum.ogg", "zebra.ogg"]);

    driven.click_holding(SHIFT, models);

    assert_eq!(
        driven.chosen_files(),
        ["hum.ogg", "models/", "scene.toml", "settings/", "zebra.ogg"]
    );

    driven.click_holding(CONTROL, hum);

    assert_eq!(
        driven.chosen_files(),
        ["models/", "scene.toml", "settings/", "zebra.ogg"]
    );

    driven.click(zebra + vec2(0.0, 2.0 * look::ROW));
    driven.frame(&[]);

    assert!(driven.chosen_files().is_empty());
}

#[test]
fn the_files_are_listed_as_rows_or_tiles_and_nothing_said_is_cut_short_in_either() {
    let Some(mut driven) = Driven::among_files("files-cut-short") else {
        return;
    };

    driven.opens_among_the_files("models");

    for shows in [SHOWS_TILES, SHOWS_ROWS] {
        driven.click_on(shows);

        for (size, scale) in WINDOWS {
            driven.frame_at(&[], size, scale);
            driven.frame_at(&[], size, scale);

            let cut_short = &driven.editor.face.cut_short;

            assert!(
                cut_short.is_empty(),
                "{cut_short:?} as {shows} at {size:?} times {scale}"
            );
        }

        driven.frame(&[]);

        assert!(driven.finds("chair.glb").is_some(), "{:?}", driven.said());
        assert!(driven.finds(LONG).is_some(), "{shows}");
    }
}

#[test]
fn a_picture_shows_its_icon_until_it_is_ready_and_then_itself_and_a_broken_one_keeps_its_icon() {
    let Some(mut driven) = Driven::among(
        "files-pictures",
        |folder| {
            fs::create_dir_all(folder.join("pictures")).expect("a folder");
            fs::write(folder.join("pictures/broken.png"), b"no picture at all").expect("a file");
        },
        "pictures",
    ) else {
        return;
    };

    driven.opens_among_the_files("pictures");

    let broken = driven.until_drawn("pictures/broken.png", |look| look != Look::Icon);

    fs::write(driven.folder.join("pictures/moss.png"), picture(300, 120)).expect("a picture");

    let first = driven.until_drawn("pictures/moss.png", |_| true);
    let texture = driven.until_pictured("pictures/moss.png");

    assert_eq!(first, Look::Icon);
    assert_eq!(broken, Look::Unpictured(Unpictured::NoPicture));
    assert!(driven.editor.face.textures.contains(&texture));

    let at = driven
        .finds("broken.png")
        .expect("the broken picture's tile");

    driven.frame(&[moved(at)]);

    for _ in 0..FRAMES_A_HINT_TAKES {
        driven.frame(&[]);
    }

    assert!(
        driven.said().iter().any(
            |said| said.contains("Its picture is not shown: it is no picture that can be read")
        ),
        "{:?}",
        driven.said()
    );
}

#[test]
fn a_model_is_drawn_once_kept_beside_the_library_read_back_on_the_next_open_and_drawn_again_once_changed()
 {
    let Some(mut driven) = Driven::among(
        "files-portraits",
        |folder| {
            fs::create_dir_all(folder.join("models")).expect("a folder");
            fs::write(folder.join("models/ball.glb"), Plain::Ball.as_glb()).expect("a model");
            fs::write(folder.join("models/empty.glb"), []).expect("a file");
        },
        "models",
    ) else {
        return;
    };
    let portraits = driven.folder.join("library/portraits");

    driven.opens_among_the_files("models");

    let texture = driven.until_pictured("models/ball.glb");
    let empty = driven.until_drawn("models/empty.glb", |look| look != Look::Icon);

    assert_eq!(driven.editor.panels.files.pictured().made, [Made::JustNow]);
    assert_eq!(empty, Look::Unpictured(Unpictured::NoModel));
    assert!(driven.editor.face.textures.contains(&texture));
    assert_eq!(fs::read_dir(&portraits).expect("a shelf").count(), 1);

    driven.starts_again();
    driven.opens_among_the_files("models");

    let again = driven.until_pictured("models/ball.glb");

    assert_eq!(driven.editor.panels.files.pictured().made, [Made::Before]);
    assert!(driven.editor.face.textures.contains(&again));

    fs::write(driven.folder.join("models/ball.glb"), Plain::Box.as_glb()).expect("a model");

    let began = Instant::now();

    while driven.editor.panels.files.pictured().made.len() < 2 {
        assert!(began.elapsed() < LONGEST_A_PICTURE_TAKES);

        driven.frame(&[]);
        thread::sleep(A_WHILE);
    }

    assert_eq!(
        driven.editor.panels.files.pictured().made,
        [Made::Before, Made::JustNow]
    );
    assert_eq!(fs::read_dir(&portraits).expect("a shelf").count(), 2);
}

#[test]
fn pictures_least_lately_shown_go_first_once_their_bytes_pass_the_budget() {
    let Some(mut driven) = Driven::among(
        "files-budget",
        |folder| {
            for folder in [folder.join("first"), folder.join("second")] {
                fs::create_dir_all(&folder).expect("a folder");
                fs::write(folder.join("one.png"), picture(64, 32)).expect("a picture");
            }
        },
        "first",
    ) else {
        return;
    };
    let top = driven.the_top();
    let [first, second] = ["first/one.png", "second/one.png"].map(|file| driven.folder.join(file));

    driven
        .editor
        .panels
        .files
        .pictured()
        .holds_at_most(BYTES_OF_ONE_SMALL_PICTURE);

    driven.opens_among_the_files("first");
    driven.until_pictured("first/one.png");

    assert!(driven.editor.panels.files.pictured().holds(&first));

    driven.click_on(&top);
    driven.opens_among_the_files("second");
    driven.until_pictured("second/one.png");

    for _ in 0..3 {
        driven.frame(&[]);
    }

    let pictured = driven.editor.panels.files.pictured();

    assert!(pictured.holds(&second));
    assert!(!pictured.holds(&first));

    pictured.holds_at_most(2 * BYTES_OF_ONE_SMALL_PICTURE);
    driven.click_on(&top);
    driven.opens_among_the_files("first");
    driven.until_pictured("first/one.png");

    for _ in 0..3 {
        driven.frame(&[]);
    }

    let pictured = driven.editor.panels.files.pictured();

    assert!(pictured.holds(&first) && pictured.holds(&second));
}

#[test]
fn a_video_is_shown_by_a_still_of_it_and_a_broken_one_keeps_its_icon() {
    let Some(mut driven) = Driven::among(
        "files-videos",
        |folder| {
            fs::create_dir_all(folder.join("videos")).expect("a folder");
            fs::write(folder.join("videos/broken.webm"), b"no film at all").expect("a file");
            fs::write(folder.join("videos/film.webm"), FILM).expect("a film");
        },
        "videos",
    ) else {
        return;
    };

    driven.opens_among_the_files("videos");

    let broken = driven.until_drawn("videos/broken.webm", |look| look != Look::Icon);
    let film = driven.until_drawn("videos/film.webm", |look| look != Look::Icon);

    assert_eq!(broken, Look::Unpictured(Unpictured::NoVideo));
    assert!(
        matches!(film, Look::Picture { texture, size }
            if size == vec2(64.0, 32.0) && driven.editor.face.textures.contains(&texture)),
        "{film:?}"
    );
}

#[test]
fn files_are_said_gone_through_opened_and_moved_by_keys() {
    let Some(mut driven) = Driven::among_files("files-by-keys") else {
        return;
    };

    driven.asks_of("Files here", Action::Focus);
    driven.press(Key::Home);

    assert_eq!(driven.stands_on(), "models, folder");

    driven.press(Key::ArrowRight);
    driven.press(Key::ArrowRight);

    assert_eq!(driven.stands_on(), "hum.ogg, sound");

    driven.press_with(SHIFT, Key::ArrowRight);

    assert_eq!(
        driven.editor.panels.files.chosen(),
        ["hum.ogg", "scene.toml"]
    );

    driven.press(Key::Home);
    driven.press(Key::Enter);
    driven.frame(&[]);
    driven.press(Key::End);

    assert_eq!(driven.stands_on(), "chair.glb, model");

    driven.press(Key::Backspace);
    driven.frame(&[]);
    driven.press(Key::End);

    assert_eq!(driven.stands_on(), "zebra.ogg, sound");

    driven.stops_only_at_what_has_a_name("files");
}

#[test]
fn every_kind_of_file_is_seen_at_once_where_one_is_chosen() {
    let Some(mut driven) = Driven::among_files("files-kinds") else {
        return;
    };

    driven.click_on(KIND_SHOWN);

    for kind in Kind::ALL {
        assert!(
            driven.finds(kind.named()).is_some(),
            "{} is not among {:?}",
            kind.named(),
            driven.said()
        );
    }
}
