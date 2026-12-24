use std::{
    ffi::OsStr,
    fs,
    path::Path,
    thread,
    time::{Duration, Instant},
};

use laurus_platform::{Key, Size};
use tracing::Level;

use super::{Driven, SCENE, id};
use crate::{
    bench::Ask,
    dialog::{Answer, Dialog, FILMS, FILMS_INTO},
    filming::ToFilm,
    panels::timeline::{FILMS_IT, STOPS_FILMING},
};

const SEEN_AT: Size = Size {
    width: 64,
    height: 48,
};
const LONGEST_OF_A_FILM: Duration = Duration::from_secs(90);
const BETWEEN_FRAMES: Duration = Duration::from_millis(20);
const SHORT: &str = "
[entities.arrival]
name = \"An arrival\"
cutscene = { lasts = 0.06 }
";
const LONG: &str = "
[entities.arrival]
name = \"An arrival\"
cutscene = { lasts = 600.0 }
";

fn a_cutscene(named: &str, cutscene: &str) -> Option<Driven> {
    Driven::with_a_timeline(named, &format!("{SCENE}{cutscene}"), "arrival")
}

fn small(asked: &ToFilm, into: &Path) -> Answer {
    Answer::Film(ToFilm {
        into: into.to_str().expect("a path").to_owned(),
        size: SEEN_AT,
        ..asked.clone()
    })
}

impl Driven {
    fn asked_from_the_timeline(&mut self) -> ToFilm {
        self.click_on(FILMS_IT);
        self.goes_on(2);

        match &self.editor.dialog {
            Some(Dialog::Film(asked)) => asked.clone(),
            other => panic!("nothing asks what to film but {}", other.is_some()),
        }
    }

    fn waits_for_the_film(&mut self) {
        let since = Instant::now();

        while since.elapsed() < LONGEST_OF_A_FILM {
            self.frame(&[]);

            if self.editor.bench.filming.going_into().is_none() {
                return;
            }

            thread::sleep(BETWEEN_FRAMES);
        }

        panic!("the film went on for good");
    }

    fn said_last(&self) -> (Level, String) {
        let last = self.editor.bench.messages.last().expect("a message");

        (last.level, last.said.clone())
    }

    fn unfinished(&self) -> usize {
        fs::read_dir(&self.folder)
            .expect("the folder")
            .flatten()
            .filter(|entry| entry.path().extension() == Some(OsStr::new("part")))
            .count()
    }
}

#[test]
fn a_cutscene_is_filmed_from_the_timeline_beside_the_editor_and_the_outcome_is_said() {
    let Some(mut driven) = a_cutscene("films", SHORT) else {
        return;
    };

    let asked = driven.asked_from_the_timeline();

    assert_eq!(asked.cutscene, id("arrival"));
    assert_eq!(
        Path::new(&asked.into).file_name(),
        Some(OsStr::new("An arrival.webm"))
    );
    assert!(driven.said().contains(&FILMS_INTO));
    assert!(driven.said().contains(&FILMS));

    let into = driven.folder.join("out.webm");

    driven.press(Key::Escape);
    driven.editor.answered(small(&asked, &into));

    assert_eq!(
        driven.editor.bench.filming.going_into(),
        Some(into.as_path())
    );

    driven.waits_for_the_film();

    let (level, said) = driven.said_last();

    assert_eq!(
        (level, said),
        (
            Level::INFO,
            format!("Filmed 2 pictures, 0.07 s, into {}", into.display())
        )
    );
    assert!(into.is_file());
}

#[test]
fn a_film_stopped_from_the_timeline_leaves_nothing_of_itself() {
    let Some(mut driven) = a_cutscene("films-stopped", LONG) else {
        return;
    };

    let asked = driven.asked_from_the_timeline();
    let into = driven.folder.join("out.webm");

    driven.press(Key::Escape);
    driven.editor.answered(small(&asked, &into));
    driven.goes_on_until(|driven| driven.editor.bench.filming.share().is_some());

    let meanwhile = driven.unfinished();

    driven.click_on(STOPS_FILMING);
    driven.waits_for_the_film();

    let (level, said) = driven.said_last();

    assert_eq!(meanwhile, 1);
    assert_eq!(level, Level::INFO);
    assert!(said.starts_with("Stopped filming"), "{said}");
    assert!(!into.exists());
    assert_eq!(driven.unfinished(), 0);
}

#[test]
fn a_film_asked_with_changes_unsaved_asks_to_save_them_first() {
    let Some(mut driven) = a_cutscene("films-unsaved", SHORT) else {
        return;
    };

    driven.editor.choose("lamp").expect("a lamp");
    driven.press(Key::Delete);
    driven.editor.bench.asks.push(Ask::Film(id("arrival")));
    driven.frame(&[]);

    assert!(matches!(
        &driven.editor.dialog,
        Some(Dialog::Unsaved { then: Ask::Film(cutscene) }) if *cutscene == id("arrival")
    ));
    assert_eq!(driven.editor.bench.filming.going_into(), None);
}
