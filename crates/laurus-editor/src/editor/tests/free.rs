#[path = "../../../../laurus-fetch/tests/served.rs"]
mod served;

use std::{fs, path::PathBuf};

use laurus_asset::{Library, MOST_ACROSS_A_PANORAMA, Made, Pack, imported};
use laurus_fetch::{MOST_THOUSANDS_OF_A_SKY, Through};
use laurus_platform::{Button, Key, Press};
use laurus_runtime::{LICENCES, MANIFEST};
use laurus_scene::{Id, MaterialFile, Model};
use tracing::Level;

use self::served::{Answer, Served, a_port_nobody_listens_on, recorded};
use super::{A_PROJECT, Driven, SCENE, button, looks::WINDOWS, moved};
use crate::{
    dialog::Answer as Given,
    dock::Pane,
    exporting::Exporting,
    fetching::Fetching,
    panels::free::{ASKS, FETCHES, PLACES, SETS_THE_SKY, STOPS, TRIES_AGAIN},
};

const FRAMES_UNTIL_IT_STANDS: usize = 64;
const TYPED: &str = "gothic";
const CHAIR: &str = "Arm Chair 01";
const CHAIR_LANDS_AS: &str = "models/poly-haven/ArmChair_01-1k-jpg/ArmChair_01.gltf";
const MANGO: &str = "3D Mango 001";
const MANGO_LANDS_AS: &str = "models/ambientcg/3DMango001-1k-jpg/3DMango001_HQ-1K-JPG.obj";
const METAL: &str = "Metal 032";
const METAL_IS_WORN_AS: &str = "materials/ambientcg/Metal032-1k-jpg/Metal032.toml";
const METAL_LANDS_AS: &str = "materials/ambientcg/Metal032-1k-jpg/Metal032.glb";
const PURE_SKY: &str = "Kloofendal 48d Partly Cloudy (Pure Sky)";
const PURE_SKY_LANDS_AS: &str = "skies/poly-haven/kloofendal_48d_partly_cloudy_puresky-1k-hdr/kloofendal_48d_partly_cloudy_puresky.hdr";
const THE_FILES_OF_A_SKY: &str = "api.polyhaven.com/files/kloofendal_48d_partly_cloudy_puresky";
const A_SKY_OF_POLY_HAVEN: &str = "dl.polyhaven.org/file/ph-assets/HDRIs/hdr/1k/";
const NIGHT: &str = "Night Environment HDRI 012";
const NIGHT_LANDS_AS: &str =
    "skies/ambientcg/NightEnvironmentHDRI012-1k-exr/NightEnvironmentHDRI012.exr";
const NO_SKY: &[u8] = b"no sky at all";
const DIGEST_OF_NO_SKY: &str = "ece1021db5a495bc3dc859819bebd6f8";
const TOO_WIDE_A_SKY: &[u8] = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 16384 +X 32768\n";
const DIGEST_OF_TOO_WIDE_A_SKY: &str = "6668d2b30ffa10c0d497d213c81c812a";
const A_MODEL_OF_POLY_HAVEN: &str = "dl.polyhaven.org/file/";
const SIZES: &str = "Size of its pictures";

impl Driven {
    fn with_free_assets(named: &str, through: Through) -> Option<Self> {
        let mut driven = Self::with(named, |folder| {
            fs::write(folder.join("scene.toml"), SCENE).expect("a scene");
            fs::write(folder.join("project.toml"), A_PROJECT).expect("a project");
            fs::write(folder.join("laurus-game"), "a program").expect("a program");
        })?;

        driven.editor.bench.fetching = Fetching::through(through);
        driven.editor.brings_up(Some(Pane::Free));
        driven.frame(&[]);
        driven.frame(&[]);

        Some(driven)
    }

    fn with_free_assets_at(
        named: &str,
        through: Through,
        size: laurus_platform::Size,
    ) -> Option<Self> {
        let mut driven = Self::with(named, |folder| {
            fs::write(folder.join("scene.toml"), SCENE).expect("a scene");
            fs::write(folder.join("project.toml"), A_PROJECT).expect("a project");
            fs::write(folder.join("laurus-game"), "a program").expect("a program");
        })?;

        driven.editor.bench.fetching = Fetching::through(through);
        driven.editor.docks.puts_back();
        driven.editor.brings_up(Some(Pane::Free));
        driven.frame_at(&[], size, 1.0);
        driven.frame_at(&[], size, 1.0);

        Some(driven)
    }

    fn from_the_served(named: &str, served: &Served) -> Option<Self> {
        Self::with_free_assets(named, Through::Loopback(served.port()))
    }

    fn until_said(&mut self, text: &str) {
        self.until(text, |driven| driven.finds(text).is_some());
    }

    fn is_said(&self, part: &str) -> bool {
        self.said().iter().any(|said| said.contains(part))
    }

    fn searches_for(&mut self, words: &str) {
        self.click_on("Search");
        self.types(words);
        self.press(Key::Enter);
    }

    fn asks_with_the_button(&mut self) {
        self.click_on(ASKS);
    }

    fn is_fetched(&self) -> bool {
        [PLACES, SETS_THE_SKY]
            .into_iter()
            .any(|puts| self.finds(puts).is_some())
    }

    fn chooses_the_smallest_of(&mut self, offer: &str) {
        self.chooses_in(offer, "1K JPG");
    }

    fn chooses_in(&mut self, offer: &str, size: &str) {
        self.until_said(offer);
        self.click_on(offer);
        self.until("its sizes", |driven| {
            driven.finds(FETCHES).is_some() || driven.is_fetched()
        });
        self.click_on(SIZES);
        self.frame(&[]);

        let sized = self
            .said()
            .into_iter()
            .rfind(|said| said.starts_with(size))
            .expect("a size")
            .to_owned();

        self.click_on(&sized);
        self.frame(&[]);
    }

    fn fetches_the_smallest_of(&mut self, offer: &str) {
        self.fetches(offer, "1K JPG");
    }

    fn fetches(&mut self, offer: &str, size: &str) {
        self.chooses_in(offer, size);
        self.click_on(FETCHES);
        self.until("it is here", |driven| {
            driven.is_fetched() && driven.editor.bench.fetching.first().is_none()
        });
    }

    fn exports_into(&mut self, folder: &str) -> PathBuf {
        let into = self.folder.join(folder);

        self.editor.bench.exporting = Exporting::of(Some(self.folder.join("laurus-game")));
        self.editor.answered(Given::Export {
            folder: into.to_str().expect("a path").to_owned(),
            one_file: false,
        });
        self.until("the export is done", |driven| {
            driven.editor.bench.exporting.going_into().is_none()
        });

        into
    }

    fn until_a_model_stands(&mut self, file: &str) -> Id {
        for _ in 0..FRAMES_UNTIL_IT_STANDS {
            let standing = self
                .document()
                .scene()
                .entities
                .iter()
                .find(|(_, entity)| {
                    entity
                        .part::<Model>()
                        .is_some_and(|model| model.file == file)
                })
                .map(|(id, _)| id.clone());

            if let Some(standing) = standing {
                return standing;
            }

            self.found = Some(None);
            self.frame(&[]);
        }

        panic!("{file} never stood in the scene");
    }

    fn until_all_is_brought(&mut self) {
        self.until("its model is on the stage", |driven| {
            driven.stage.is_bringing().is_none() && driven.stage.missing().is_empty()
        });
    }
}

#[test]
fn a_model_and_a_material_are_asked_for_fetched_cooked_placed_and_credited_in_an_export() {
    let served = Served::as_recorded();
    let Some(mut driven) = Driven::from_the_served("free-assets", &served) else {
        return;
    };

    driven.searches_for(TYPED);
    driven.fetches_the_smallest_of(CHAIR);

    assert!(driven.folder.join(CHAIR_LANDS_AS).is_file());
    assert!(
        served
            .heard()
            .iter()
            .flatten()
            .all(|line| !line.contains(TYPED))
    );

    driven.click_on(PLACES);
    driven.until_a_model_stands(CHAIR_LANDS_AS);
    driven.until_all_is_brought();
    driven.click_on("ambientCG");
    driven.asks_with_the_button();
    driven.fetches_the_smallest_of(MANGO);
    driven.click_on(PLACES);
    driven.until_a_model_stands(MANGO_LANDS_AS);
    driven.until_all_is_brought();
    driven.click_on("Materials");
    driven.asks_with_the_button();
    driven.fetches_the_smallest_of(METAL);
    driven.click_on(PLACES);
    driven.until_a_model_stands(METAL_LANDS_AS);
    driven.until_all_is_brought();

    let beside_the_metal = driven.folder.join(METAL_LANDS_AS);

    assert!(
        beside_the_metal
            .with_file_name("rough_and_metal.png")
            .is_file()
    );
    assert!(!beside_the_metal.with_file_name("metal.jpg").exists());

    let material = fs::read_to_string(driven.folder.join(METAL_IS_WORN_AS)).expect("a material");
    let material = MaterialFile::read(&material).expect("one that makes sense");
    let pictures: Vec<String> = material.files().collect();

    assert!(material.has_said("metal"));
    assert_eq!(pictures.len(), 3, "{pictures:?}");

    for picture in &pictures {
        assert!(driven.folder.join(picture).is_file(), "{picture}");
    }

    let library = Library::in_folder(driven.folder.join("library"));

    for file in [CHAIR_LANDS_AS, MANGO_LANDS_AS, METAL_LANDS_AS] {
        let cooked = imported(&driven.folder.join(file), &library).expect("a cooked model");

        assert_eq!(cooked.made, Made::Before, "{file}");
        assert!(!cooked.it.textures.is_empty(), "{file}");
    }

    driven.press_with_control(Key::KeyS);
    driven.until("it is saved", |driven| !driven.document().is_unsaved());

    let into = driven.exports_into("out");
    let credits = fs::read_to_string(into.join(LICENCES)).expect("the credits");
    let game = Pack::opened(&into.join("game.laurus")).expect("the game");
    let packed: Vec<&str> = game.names().collect();

    for credit in [
        "Arm Chair 01, in models/poly-haven/ArmChair_01-1k-jpg: under CC0-1.0, by Kirill Sannikov, from https://polyhaven.com/a/ArmChair_01\n",
        "3D Mango 001, in models/ambientcg/3DMango001-1k-jpg: under CC0-1.0, by ambientCG, from https://ambientcg.com/a/3DMango001\n",
        "Metal 032, in materials/ambientcg/Metal032-1k-jpg: under CC0-1.0, by ambientCG, from https://ambientcg.com/a/Metal032\n",
    ] {
        assert!(credits.contains(credit), "{credits}");
    }

    for file in [CHAIR_LANDS_AS, MANGO_LANDS_AS, METAL_LANDS_AS] {
        assert!(packed.contains(&file), "{packed:?}");
    }
}

#[test]
fn a_sky_of_either_library_is_fetched_set_undone_and_credited_in_an_export() {
    let served = Served::as_recorded();
    let Some(mut driven) = Driven::from_the_served("free-skies", &served) else {
        return;
    };

    driven.click_on("Skies");
    driven.searches_for("");
    driven.until_said(PURE_SKY);
    driven.click_on(PURE_SKY);
    driven.until("its sizes", |driven| driven.finds(FETCHES).is_some());

    assert!(driven.is_said("2K HDR"), "{:?}", driven.said());

    driven.fetches(PURE_SKY, "1K HDR");

    assert_eq!(
        fs::read(driven.folder.join(PURE_SKY_LANDS_AS)).expect("a sky"),
        recorded("poly-haven/kloofendal_48d_partly_cloudy_puresky_1k.hdr")
    );
    assert_eq!(driven.sky(), None);

    driven.click_on(SETS_THE_SKY);

    assert_eq!(driven.sky().as_deref(), Some(PURE_SKY_LANDS_AS));

    driven.click_on("ambientCG");
    driven.asks_with_the_button();
    driven.fetches(NIGHT, "1K EXR");
    driven.until("all pictures came", |driven| !driven.editor.is_fetching());

    let night = driven
        .editor
        .face
        .said
        .iter()
        .find(|(said, _)| said == NIGHT)
        .map(|(_, within)| within.center())
        .expect("its tile");

    driven.double_click(night);

    assert_eq!(driven.sky().as_deref(), Some(NIGHT_LANDS_AS));

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.sky().as_deref(), Some(PURE_SKY_LANDS_AS));

    driven.press_with_control(Key::KeyY);

    assert_eq!(driven.sky().as_deref(), Some(NIGHT_LANDS_AS));

    driven.press_with_control(Key::KeyS);
    driven.until("it is saved", |driven| !driven.document().is_unsaved());

    let into = driven.exports_into("out");
    let credits = fs::read_to_string(into.join(LICENCES)).expect("the credits");
    let game = Pack::opened(&into.join("game.laurus")).expect("the game");

    assert!(game.names().any(|name| name == NIGHT_LANDS_AS));

    for credit in [
        "Night Environment HDRI 012, in skies/ambientcg/NightEnvironmentHDRI012-1k-exr: under CC0-1.0, by ambientCG, from https://ambientcg.com/a/NightEnvironmentHDRI012\n",
        "Kloofendal 48d Partly Cloudy (Pure Sky), in skies/poly-haven/kloofendal_48d_partly_cloudy_puresky-1k-hdr: under CC0-1.0, by Greg Zaal, Jarod Guest, from https://polyhaven.com/a/kloofendal_48d_partly_cloudy_puresky\n",
    ] {
        assert!(credits.contains(credit), "{credits}");
    }
}

#[test]
fn the_largest_sky_offered_is_the_widest_a_scene_takes() {
    assert_eq!(1024 * MOST_THOUSANDS_OF_A_SKY, MOST_ACROSS_A_PANORAMA);
}

#[test]
fn a_sky_that_comes_as_it_was_named_and_cannot_be_the_sky_of_a_scene_is_refused_and_said() {
    for (named, bytes, digest) in [
        ("free-no-sky", NO_SKY, DIGEST_OF_NO_SKY),
        ("free-wide-sky", TOO_WIDE_A_SKY, DIGEST_OF_TOO_WIDE_A_SKY),
    ] {
        let files = format!(
            r#"{{"hdri": {{"1k": {{"hdr": {{"size": {}, "url": "https://{A_SKY_OF_POLY_HAVEN}sky_1k.hdr", "md5": "{digest}"}}}}}}}}"#,
            bytes.len()
        );
        let served = Served::with(vec![
            (THE_FILES_OF_A_SKY, Answer::Whole(files.into_bytes())),
            (A_SKY_OF_POLY_HAVEN, Answer::Whole(bytes.to_vec())),
        ]);
        let Some(mut driven) = Driven::from_the_served(named, &served) else {
            return;
        };

        driven.click_on("Skies");
        driven.searches_for("");
        driven.chooses_in(PURE_SKY, "1K HDR");
        driven.click_on(FETCHES);
        driven.until("it is refused", |driven| {
            driven
                .editor
                .bench
                .messages
                .last()
                .is_some_and(|last| last.level == Level::ERROR)
        });

        assert!(driven.was_told("could not be fetched, because "), "{named}");
        assert!(!driven.folder.join("skies").exists(), "{named}");
        assert!(!driven.is_fetched(), "{named}");
    }
}

#[test]
fn nothing_is_asked_of_a_library_until_a_person_asks() {
    let served = Served::as_recorded();
    let Some(mut driven) = Driven::from_the_served("free-unasked", &served) else {
        return;
    };

    for _ in 0..8 {
        driven.frame(&[]);
    }

    driven.click_on("Materials");

    assert!(driven.is_said("Poly Haven gives its materials away"));

    driven.click_on("ambientCG");

    assert!(driven.is_said("ambientCG gives its materials away"));

    driven.click_on("Poly Haven");
    driven.click_on("Search");
    driven.types("a chair");

    assert!(driven.editor.bench.fetching.has_asked_nothing());
    assert!(driven.is_said("is not asked before that"));

    driven.press(Key::Enter);
    driven.until("nothing matches", |driven| {
        driven.is_said("None of Poly Haven's")
    });

    assert_eq!(served.heard().len(), 1);
}

#[test]
fn what_is_in_the_project_is_dragged_into_the_view_and_not_fetched_again() {
    let served = Served::as_recorded();
    let Some(mut driven) = Driven::from_the_served("free-again", &served) else {
        return;
    };

    driven.searches_for("");
    driven.fetches_the_smallest_of(CHAIR);

    let manifest = fs::read_to_string(driven.folder.join(CHAIR_LANDS_AS).with_file_name(MANIFEST))
        .expect("word of where it came from");
    let view = driven.editor.panels.viewport.shown_in.center();

    assert!(manifest.contains("CC0-1.0"), "{manifest}");
    assert!(driven.finds(FETCHES).is_none());

    driven.until("all pictures came", |driven| !driven.editor.is_fetching());
    served.heard();

    let tile = driven
        .editor
        .face
        .said
        .iter()
        .find(|(said, _)| said == CHAIR)
        .map(|(_, within)| within.center())
        .expect("its tile");

    driven.frame(&[moved(tile)]);
    driven.frame(&[button(Button::Left, Press::Pressed)]);

    for step in 0..=4 {
        driven.frame(&[moved(tile.lerp(view, step as f32 / 4.0))]);
    }

    driven.frame(&[button(Button::Left, Press::Released)]);
    driven.until_a_model_stands(CHAIR_LANDS_AS);

    assert!(served.heard().is_empty());
}

#[test]
fn what_one_project_fetched_is_taken_from_there_by_another_while_it_is_as_it_came() {
    let served = Served::as_recorded();
    let Some(mut driven) = Driven::from_the_served("free-lent", &served) else {
        return;
    };

    driven.searches_for("");
    driven.fetches_the_smallest_of(CHAIR);
    driven.until("all pictures came", |driven| !driven.editor.is_fetching());

    let first = driven.folder.join(CHAIR_LANDS_AS);
    let files_asked_for = |served: &Served| {
        served
            .heard()
            .iter()
            .flatten()
            .filter(|line| line.contains(A_MODEL_OF_POLY_HAVEN))
            .count()
    };

    assert_eq!(files_asked_for(&served), 5);

    for (name, asks_for) in [("second", 0), ("third", 5)] {
        let project = driven.folder.join(name);

        fs::create_dir_all(&project).expect("a folder");
        fs::write(project.join("scene.toml"), SCENE).expect("a scene");
        fs::write(project.join("project.toml"), A_PROJECT).expect("a project");

        driven.editor.opens(&project.join("scene.toml"));
        driven.found = Some(None);
        driven.frame(&[]);
        driven.frame(&[]);
        driven.fetches_the_smallest_of(CHAIR);

        let last = driven.editor.bench.messages.last().expect("a message");

        assert_eq!(
            last.said.ends_with(", taken from another project"),
            asks_for == 0,
            "{}",
            last.said
        );
        assert_eq!(files_asked_for(&served), asks_for, "{name}");
        assert_eq!(
            fs::read(project.join(CHAIR_LANDS_AS)).expect("the chair"),
            recorded("poly-haven/ArmChair_01_1k.gltf")
        );

        for changed in [&first, &project.join(CHAIR_LANDS_AS)] {
            fs::write(changed.with_file_name("ArmChair_01.bin"), "changed").expect("a change");
        }
    }
}

#[test]
fn a_fetch_that_is_stopped_leaves_nothing_behind() {
    let served = Served::with(vec![(
        A_MODEL_OF_POLY_HAVEN,
        Answer::HeldAfter(b"a few bytes".to_vec()),
    )]);
    let Some(mut driven) = Driven::from_the_served("free-stopped", &served) else {
        return;
    };

    driven.searches_for("");
    driven.chooses_the_smallest_of(CHAIR);
    driven.click_on(FETCHES);
    driven.until_said(STOPS);
    driven.click_on(STOPS);
    driven.until("it is given up", |driven| {
        driven.editor.bench.fetching.first().is_none()
    });

    let last = driven.editor.bench.messages.last().expect("a message");

    assert_eq!(last.level, Level::INFO);
    assert_eq!(last.said, "Arm Chair 01 is not fetched after all");
    assert!(!driven.folder.join("models").exists());

    driven.until_said(FETCHES);
}

#[test]
fn what_is_not_what_the_library_says_it_is_is_refused_and_said() {
    let served = Served::with(vec![(
        A_MODEL_OF_POLY_HAVEN,
        Answer::WithoutItsLength(b"something else".to_vec()),
    )]);
    let Some(mut driven) = Driven::from_the_served("free-damaged", &served) else {
        return;
    };

    driven.searches_for("");
    driven.chooses_the_smallest_of(CHAIR);
    driven.click_on(FETCHES);
    driven.until("it is refused", |driven| {
        driven
            .editor
            .bench
            .messages
            .last()
            .is_some_and(|last| last.level == Level::ERROR)
    });

    let last = driven.editor.bench.messages.last().expect("a message");

    assert!(
        last.said
            .starts_with("Arm Chair 01 could not be fetched, because "),
        "{}",
        last.said
    );
    assert!(!driven.folder.join("models").exists());
}

#[test]
fn a_library_out_of_reach_is_said_to_be_and_asked_again_when_a_person_asks() {
    let nobody = Through::Loopback(a_port_nobody_listens_on());
    let Some(mut driven) = Driven::with_free_assets("free-offline", nobody) else {
        return;
    };

    driven.searches_for(TYPED);
    driven.until_said("Poly Haven cannot be reached from here");

    let served = Served::with(vec![(
        "api.polyhaven.com/assets",
        Answer::Whole(recorded("poly-haven/models.json")),
    )]);

    driven.editor.bench.fetching = Fetching::through(Through::Loopback(served.port()));
    driven.click_on(TRIES_AGAIN);
    driven.until_said(CHAIR);
}

#[test]
fn nothing_the_pane_says_is_cut_short_in_any_window_at_any_scale() {
    let served = Served::as_recorded();
    let Some(mut driven) = Driven::from_the_served("free-windows", &served) else {
        return;
    };

    let fits_everywhere = |driven: &mut Driven| {
        for (size, scale) in WINDOWS {
            driven.frame_at(&[], size, scale);
            driven.frame_at(&[], size, scale);

            let cut_short = &driven.editor.face.cut_short;

            assert!(
                cut_short.is_empty(),
                "{cut_short:?} at {size:?} times {scale}"
            );
        }

        driven.frame(&[]);
        driven.frame(&[]);
    };

    fits_everywhere(&mut driven);
    driven.searches_for("");
    driven.until_said(CHAIR);
    driven.chooses_the_smallest_of(CHAIR);
    fits_everywhere(&mut driven);
}

#[test]
fn empty_free_assets_are_whole_in_a_narrow_window_for_both_libraries() {
    let served = Served::as_recorded();

    for library in ["Poly Haven", "ambientCG"] {
        let Some(mut driven) = Driven::with_free_assets_at(
            "free-narrow",
            Through::Loopback(served.port()),
            laurus_platform::Size {
                width: 640,
                height: 360,
            },
        ) else {
            return;
        };

        if library == "ambientCG" {
            driven.click_on(library);
            driven.frame(&[]);
        }

        assert!(driven.is_said(&format!("{library} gives its")));
        assert!(
            driven.editor.face.cut_short.is_empty(),
            "{:?}",
            driven.editor.face.cut_short
        );

        driven.scrolls_to(ASKS);

        assert!(
            driven.is_said("is not asked before that"),
            "{:?}",
            driven.said()
        );

        driven.click_on(ASKS);

        assert!(!driven.editor.bench.fetching.has_asked_nothing());
    }
}
