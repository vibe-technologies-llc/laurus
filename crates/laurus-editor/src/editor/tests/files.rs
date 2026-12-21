use std::fs;

use egui::{Pos2, vec2};
use laurus_platform::{Event, Modifiers};

use super::{CONTROL, Driven, looks::WINDOWS};
use crate::{
    look,
    panels::files::{SHOWS_ROWS, SHOWS_TILES},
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
