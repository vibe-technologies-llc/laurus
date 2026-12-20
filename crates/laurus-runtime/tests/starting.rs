use std::{
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::{Duration, Instant},
};

use laurus_platform::{Event, Size};
use laurus_render::{Drawn, Overlay};
use laurus_runtime::{Around, Game, Nobody, Overseer, Oversight, Result, Session, Step};
use parking_lot::{RwLock, RwLockWriteGuard};

use crate::{
    gpu_is_skipped,
    hosted::Compositor,
    presenting::{SETTLES_WITHIN, session_in},
    staging::Scratch,
    taskbar::Taskbar,
};

const FRAMES_OF_A_SECOND: usize = 60;
const A_SECOND_ON_A_BUSY_MACHINE: Duration = Duration::from_secs(4);
const WHOLE_SCREEN: Size = Size {
    width: 1600,
    height: 1200,
};

#[derive(Default)]
struct Waits(Vec<Duration>);

impl Overseer for Waits {
    fn oversees(&mut self, around: Around<'_>) -> Result<Oversight> {
        self.0.extend(around.opens_for);

        Nobody.oversees(around)
    }

    fn overlay(&self) -> Option<Overlay<'_>> {
        None
    }
}

static COMPILES: RwLock<()> = RwLock::new(());

fn nothing_compiles_behind() -> RwLockWriteGuard<'static, ()> {
    static HELD_UP: AtomicUsize = AtomicUsize::new(0);

    let held = COMPILES.write();

    rayon::spawn_broadcast(|_| {
        HELD_UP.fetch_add(1, Ordering::Relaxed);
        drop(COMPILES.read());
    });

    while HELD_UP.load(Ordering::Relaxed) < rayon::current_num_threads() {
        thread::yield_now();
    }

    held
}

fn opened_while_nothing_compiles(
    compositor: &Compositor,
    scratch: &Scratch,
) -> (Session, RwLockWriteGuard<'static, ()>) {
    let compiles = nothing_compiles_behind();
    let mut session = session_in(compositor);

    session
        .play(&scratch.path("scene.toml"), None, scratch.folders(), || {
            Ok(Game::default())
        })
        .expect("a thread to open a scene on");

    (session, compiles)
}

fn heard_nothing(session: &Session) {
    let complaints = session.complaints();

    assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
}

#[test]
fn a_window_moves_and_answers_while_what_draws_its_world_is_still_compiled() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let scratch = Scratch::with_a_scene();
    let (mut session, compiles) = opened_while_nothing_compiles(&compositor, &scratch);

    let began = Instant::now();
    let mut waits = Waits::default();
    let mut presented = 0;
    let mut given_the_keyboard = false;

    while presented < FRAMES_OF_A_SECOND || !given_the_keyboard {
        assert!(
            began.elapsed() < A_SECOND_ON_A_BUSY_MACHINE,
            "{presented} frames, keyboard {given_the_keyboard}"
        );

        let step = session.frame_under(&mut waits).expect("a frame");

        presented += usize::from(step == Step::Drew(Drawn::Presented));
        given_the_keyboard |= session
            .events_of_the_last_frame()
            .contains(&Event::Focused(true));
    }

    assert!(waits.0.len() >= FRAMES_OF_A_SECOND);
    assert!(waits.0.is_sorted_by(|before, now| before < now));

    Taskbar::of(compositor.connection()).fills_the_screen_with_the_window();

    let asked_to_grow = Instant::now();

    while session.drawn_size() != WHOLE_SCREEN {
        assert!(
            asked_to_grow.elapsed() < SETTLES_WITHIN,
            "drawing at {:?}",
            session.drawn_size()
        );

        session.frame().expect("a frame");
    }

    assert!(!session.is_playing());

    drop(compiles);

    let let_go = Instant::now();

    while !session.is_playing() {
        assert!(let_go.elapsed() < SETTLES_WITHIN);

        session.frame().expect("a frame");
    }

    session.frame().expect("a frame of the world");
    heard_nothing(&session);
}

#[test]
fn a_window_closed_while_what_draws_its_world_is_compiled_ends_the_session() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let scratch = Scratch::with_a_scene();
    let (mut session, compiles) = opened_while_nothing_compiles(&compositor, &scratch);

    while session.frame().expect("a frame") != Step::Drew(Drawn::Presented) {}

    Taskbar::of(compositor.connection()).closes_the_window();

    let asked_to_close = Instant::now();

    while session.frame().expect("a frame") != Step::Closed {
        assert!(asked_to_close.elapsed() < SETTLES_WITHIN);
    }

    heard_nothing(&session);
    drop(compiles);

    let leaving = Instant::now();

    drop(session);

    assert!(leaving.elapsed() < SETTLES_WITHIN);
}
