use std::{fs, path::PathBuf, thread, time::Duration};

use egui::accesskit::Action;
use laurus_platform::{Event, Key};
use laurus_runtime::{Opened, SAMPLES, Sample, Template};

use super::{
    Driven,
    aloud::{labels, one_that_starts},
    looks::WINDOWS,
};
use crate::hub::{
    OPENED_BEFORE, WELCOMES,
    shelf::{NAMED, SHOWS_FEWER, needs, shows_all},
};

const FRAMES_UNTIL_THE_SHELF_SAYS: usize = 2000;
const BETWEEN_FRAMES: Duration = Duration::from_millis(5);
const FRAMES_PLAYED: usize = 90;

fn sample(name: &str) -> &'static Sample {
    SAMPLES
        .iter()
        .find(|sample| sample.name == name)
        .expect("a sample")
}

impl Driven {
    fn on_the_hub_beside_a_project(named: &str) -> Option<Self> {
        let mut driven = Self::new(named)?;

        driven.begins("Alder", Template::Empty);
        driven.closes();

        Some(driven)
    }

    fn opens_a_copy_of(&mut self, sample: &Sample) -> PathBuf {
        self.asks_of(
            &format!("{}, {}", sample.called, sample.shows),
            Action::Click,
        );

        let scene = self.editor.take_what_to_open().expect("a scene to open");

        self.opens(&scene);

        scene
    }

    fn waits_until_a_reader_hears(&mut self, starts: &str) {
        for _ in 0..FRAMES_UNTIL_THE_SHELF_SAYS {
            let told = self.reads();

            if labels(&told).iter().any(|said| said.starts_with(starts)) {
                return;
            }

            thread::sleep(BETWEEN_FRAMES);
        }

        panic!("{starts} is never said");
    }
}

#[test]
fn the_hub_lists_samples_by_default_and_beside_what_was_opened_before() {
    let Some(mut driven) = Driven::new("shelf-lists") else {
        return;
    };

    for welcomes in [WELCOMES, OPENED_BEFORE] {
        if welcomes == OPENED_BEFORE {
            driven.begins("Alder", Template::Empty);
            driven.closes();
        } else {
            driven.starts_with_nothing();
        }

        assert!(driven.finds(welcomes).is_some(), "{:?}", driven.said());
        assert!(driven.finds(NAMED).is_some());

        let told = driven.reads();

        one_that_starts(&told, SAMPLES[0].called);

        assert!(!labels(&told).contains(&SHOWS_FEWER));

        driven.asks_of(&shows_all(), Action::Click);

        let told = driven.reads();

        for sample in SAMPLES {
            one_that_starts(&told, &format!("{}, ", sample.called));
        }

        one_that_starts(&told, SHOWS_FEWER);
    }
}

#[test]
fn a_sample_is_opened_and_played_as_a_copy_and_opened_again_is_as_it_came() {
    let Some(mut driven) = Driven::on_the_hub_beside_a_project("shelf-copies") else {
        return;
    };

    let breaking = sample("breaking");

    driven.asks_of(&shows_all(), Action::Click);

    let scene = driven.opens_a_copy_of(breaking);
    let as_it_came = fs::read_to_string(&scene).expect("a scene");

    assert_eq!(scene, driven.folder.join("breaking/breaking.toml"));
    assert_eq!(
        Opened::at(&driven.folder.join("breaking"))
            .expect("a project")
            .project
            .name,
        breaking.called
    );
    assert!(driven.stage.missing().is_empty());

    driven.press(Key::F5);

    for _ in 0..FRAMES_PLAYED {
        driven.frame(&[]);
    }

    assert!(driven.editor.bench.plays);

    driven.press(Key::F5);

    assert!(!driven.editor.bench.plays);
    assert_eq!(fs::read_to_string(&scene).ok().as_ref(), Some(&as_it_came));

    fs::write(&scene, format!("{as_it_came}\n[entities.mine]\n")).expect("a change");
    driven.closes();
    driven.asks_of(&shows_all(), Action::Click);

    let again = driven.opens_a_copy_of(breaking);

    assert_eq!(again, driven.folder.join("breaking-2/breaking.toml"));
    assert_eq!(fs::read_to_string(&again).ok(), Some(as_it_came));
    assert!(
        fs::read_to_string(&scene)
            .expect("the first copy")
            .contains("mine")
    );
}

#[test]
fn a_sample_without_its_models_says_which_does_not_open_and_does_once_they_are_there() {
    let Some(mut driven) = Driven::on_the_hub_beside_a_project("shelf-missing") else {
        return;
    };

    let sponza = sample("sponza");
    let model = "Sponza/Sponza.gltf".to_owned();

    let lacks = format!(
        "{}, {}",
        sponza.called,
        needs(std::slice::from_ref(&model)).expect("what it needs")
    );
    let before = driven.editor.bench.messages.count();

    driven.asks_of(&shows_all(), Action::Click);
    driven.waits_until_a_reader_hears(&lacks);
    driven.asks_of(&lacks, Action::Click);

    let said = driven.editor.bench.messages.last().expect("a message").said;

    assert_eq!(driven.editor.take_what_to_open(), None);
    assert!(!driven.folder.join("sponza").exists());
    assert!(driven.editor.bench.messages.count() > before);
    assert!(said.contains(&model), "{said}");

    let there = driven.folder.join("sources").join(&model);

    fs::create_dir_all(there.parent().expect("a folder")).expect("a folder");
    fs::write(&there, "{}").expect("a model");
    driven.frame(&[Event::Focused(true)]);
    driven.waits_until_a_reader_hears(&format!("{}, {}", sponza.called, sponza.shows));
    driven.asks_of(&format!("{}, ", sponza.called), Action::Click);

    assert_eq!(
        driven.editor.take_what_to_open(),
        Some(driven.folder.join("sponza/sponza.toml"))
    );
}

#[test]
fn every_sample_is_reached_by_keys_and_opened_by_enter() {
    let Some(mut driven) = Driven::on_the_hub_beside_a_project("shelf-keys") else {
        return;
    };

    driven.asks_of(&shows_all(), Action::Click);
    driven.asks_of(SHOWS_FEWER, Action::Focus);

    for sample in SAMPLES {
        driven.press(Key::Tab);

        let stood = driven.stands_on();

        assert!(
            stood.starts_with(&format!("{}, ", sample.called)),
            "{stood} and not {}",
            sample.called
        );
    }

    driven.asks_of(&format!("{}, ", sample("figure").called), Action::Focus);
    driven.press(Key::Enter);
    driven.frame(&[]);

    assert_eq!(
        driven.editor.take_what_to_open(),
        Some(driven.folder.join("figure/figure.toml"))
    );
}

#[test]
fn nothing_of_the_samples_is_cut_short_sideways_in_any_window_at_any_scale() {
    let Some(mut driven) = Driven::on_the_hub_beside_a_project("shelf-cut-short") else {
        return;
    };

    driven.asks_of(&shows_all(), Action::Click);
    driven.waits_until_a_reader_hears(&format!("{}, Needs", sample("valley").called));

    for (size, scale) in WINDOWS {
        driven.frame_at(&[], size, scale);
        driven.frame_at(&[], size, scale);

        let cut_short = &driven.editor.face.cut_short;

        assert!(
            cut_short.is_empty(),
            "{cut_short:?} at {size:?} times {scale}"
        );
    }
}
