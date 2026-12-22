use std::{path::PathBuf, time::Instant};

use laurus_platform::{Event, Position, Request, Wait, Window as _};
use laurus_wayland::Window;

use crate::{
    hosted::Compositor,
    window::{EACH_WAIT, SETTLES_WITHIN, request, seen_within},
    witness::{Carrier, CarryEnds},
};

const A_LIST: &str = "text/uri-list";
const IN_THE_CORNER: &str = "[Windows]\nPlacement=ZeroCornered\n";
const MIDDLE: [f64; 2] = [533.0, 400.0];
const CORNER: [f64; 2] = [100.0, 60.0];
const NEXT_TO_IT: [f64; 2] = [110.0, 61.0];
const ON_BOTH: [f64; 2] = [100.0, 100.0];
const ON_THE_WINDOW: [f64; 2] = [500.0, 300.0];
const ON_NEITHER: [f64; 2] = [900.0, 700.0];

fn in_pixels([x, y]: [f64; 2]) -> Position {
    Position {
        x: x * 1.5,
        y: y * 1.5,
    }
}

struct Carried {
    window: Window,
    carrier: Carrier,
    seen: Vec<Event>,
}

impl Carried {
    fn over(compositor: &Compositor, fills_the_screen: bool) -> Self {
        let mut window = Window::open_over(
            compositor.connection(),
            &Request {
                fills_the_screen,
                ..request(640, 480)
            },
        )
        .expect("a window");

        window.blank().expect("a blank window");
        seen_within(&mut window, |event| *event == Event::Focused(true));

        Self {
            window,
            carrier: Carrier::of(compositor.connection()),
            seen: Vec::new(),
        }
    }

    fn until(&mut self, what: &str, is_so: impl Fn(&Self) -> bool) {
        let began = Instant::now();

        while !is_so(self) {
            assert!(
                began.elapsed() < SETTLES_WITHIN,
                "{what} never was: {:?}",
                self.seen
            );

            self.window
                .pump(Wait::UpTo(EACH_WAIT), &mut self.seen)
                .expect("a living connection");
            self.carrier.goes_on();
        }
    }

    fn sees(&mut self, wanted: &Event) {
        self.until(&format!("{wanted:?}"), |carried| {
            carried.seen.contains(wanted)
        });
    }

    fn of_files(&self) -> Vec<&Event> {
        self.seen
            .iter()
            .filter(|event| {
                matches!(
                    event,
                    Event::FilesOver { .. }
                        | Event::FilesNamed { .. }
                        | Event::FilesGone
                        | Event::FilesDropped { .. }
                )
            })
            .collect()
    }
}

#[test]
fn files_carried_over_the_window_are_followed_named_and_told_once_they_are_dropped() {
    let Some(compositor) = Compositor::hosted("1.5") else {
        return;
    };

    let mut carried = Carried::over(&compositor, true);
    let files = ["/a/one chair.glb", "/b.ogg"].map(PathBuf::from).to_vec();
    let named = Event::FilesNamed {
        files: files.clone(),
    };

    carried.carrier.picks_up(
        MIDDLE,
        &["text/plain", A_LIST],
        b"#two\r\nfile:///a/one%20chair.glb\r\nfile:///b.ogg\r\n",
    );
    carried.carrier.carries_to(CORNER);
    carried.sees(&Event::FilesOver {
        at: in_pixels(CORNER),
    });
    carried.carrier.carries_to(NEXT_TO_IT);
    carried.sees(&Event::FilesOver {
        at: in_pixels(NEXT_TO_IT),
    });
    carried.sees(&named);

    carried.carrier.lets_go();
    carried.until("the end", |carried| {
        carried.carrier.ends().is_some()
            && matches!(carried.of_files().last(), Some(Event::FilesDropped { .. }))
    });

    assert_eq!(
        carried.of_files().last(),
        Some(&&Event::FilesDropped {
            at: in_pixels(NEXT_TO_IT),
            files,
        })
    );
    assert_eq!(
        carried.seen.iter().filter(|event| **event == named).count(),
        1
    );
    assert_eq!(carried.carrier.ends(), Some(CarryEnds::Copied));
    assert!(!carried.seen.contains(&Event::FilesGone));
}

#[test]
fn files_that_are_told_only_once_they_are_let_go_are_dropped_all_the_same() {
    let Some(compositor) = Compositor::hosted("1.5") else {
        return;
    };

    let mut carried = Carried::over(&compositor, true);

    carried.carrier.tells_once_let_go();
    carried
        .carrier
        .picks_up(MIDDLE, &[A_LIST], b"file:///a.glb");
    carried.carrier.carries_to(CORNER);
    carried.sees(&Event::FilesOver {
        at: in_pixels(CORNER),
    });

    assert!(
        carried
            .of_files()
            .iter()
            .all(|event| matches!(event, Event::FilesOver { .. }))
    );

    carried.carrier.lets_go();
    carried.until("the end", |carried| carried.carrier.ends().is_some());
    carried.sees(&Event::FilesDropped {
        at: in_pixels(CORNER),
        files: vec![PathBuf::from("/a.glb")],
    });

    assert_eq!(carried.carrier.ends(), Some(CarryEnds::Copied));
}

#[test]
fn files_carried_away_again_are_gone() {
    let Some(compositor) = Compositor::hosted_under("1", IN_THE_CORNER) else {
        return;
    };

    let mut carried = Carried::over(&compositor, false);

    carried
        .carrier
        .picks_up(ON_BOTH, &[A_LIST], b"file:///a.glb");
    carried.carrier.carries_to(ON_THE_WINDOW);
    carried.until("a file over it", |carried| !carried.of_files().is_empty());
    carried.carrier.carries_to(ON_NEITHER);
    carried.sees(&Event::FilesGone);
    carried.carrier.lets_go();
    carried.until("the end", |carried| carried.carrier.ends().is_some());

    assert_eq!(carried.carrier.ends(), Some(CarryEnds::Refused));
    assert_eq!(carried.of_files().last(), Some(&&Event::FilesGone));
}

#[test]
fn what_is_no_file_is_refused_and_not_spoken_of() {
    let Some(compositor) = Compositor::hosted("1.5") else {
        return;
    };

    let mut carried = Carried::over(&compositor, true);

    carried.carrier.picks_up(MIDDLE, &["text/plain"], b"words");
    carried.carrier.carries_to(CORNER);
    carried.carrier.lets_go();
    carried.until("the end", |carried| carried.carrier.ends().is_some());

    assert_eq!(carried.carrier.ends(), Some(CarryEnds::Refused));
    assert_eq!(carried.of_files(), Vec::<&Event>::new());
}

#[test]
fn a_list_that_names_no_file_here_is_gone_and_refused_once_it_is_read() {
    let Some(compositor) = Compositor::hosted("1.5") else {
        return;
    };

    let mut carried = Carried::over(&compositor, true);

    carried.carrier.picks_up(MIDDLE, &[A_LIST], b"nonsense\0");
    carried.carrier.carries_to(CORNER);
    carried.sees(&Event::FilesGone);
    carried.carrier.carries_to(NEXT_TO_IT);
    carried.carrier.lets_go();
    carried.until("the end", |carried| carried.carrier.ends().is_some());

    assert_eq!(carried.carrier.ends(), Some(CarryEnds::Refused));
    assert!(matches!(
        carried.of_files()[..],
        [Event::FilesOver { .. }, .., Event::FilesGone]
    ));
}
