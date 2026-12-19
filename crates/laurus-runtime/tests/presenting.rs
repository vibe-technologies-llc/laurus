use std::{
    num::NonZeroU32,
    time::{Duration, Instant},
};

use laurus_color::ImageDescription;
use laurus_platform::{Event, Size};
use laurus_render::Drawn;
use laurus_runtime::{Error, Extent, Game, Request, Session, Step, Validation, Window};

use crate::{gpu_is_skipped, hosted::Compositor, staging::Scratch};

const SETTLES_WITHIN: Duration = Duration::from_secs(20);
const FRAMES_SHOWN: usize = 5;

fn request() -> Request {
    Request {
        title: "laurus presenting test".to_owned(),
        application: "laurus.test".to_owned(),
        extent: Extent::new(
            NonZeroU32::new(800).expect("a width"),
            NonZeroU32::new(600).expect("a height"),
        ),
    }
}

fn session_in(compositor: &Compositor) -> Session {
    let window = Window::open_over(compositor.connection(), &request()).expect("a window");

    Session::over(window, "laurus runtime tests", Validation::Required).expect("a session")
}

#[test]
fn frames_presented_through_vulkan_put_the_window_on_screen() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let mut session = session_in(&compositor);
    let began = Instant::now();
    let mut presented = 0;
    let mut given_the_keyboard = false;

    while presented < FRAMES_SHOWN || !given_the_keyboard {
        assert!(
            began.elapsed() < SETTLES_WITHIN,
            "{presented} frames, keyboard {given_the_keyboard}"
        );

        let step = session.frame().expect("a frame");

        assert_ne!(step, Step::Closed);

        presented += usize::from(step == Step::Drew(Drawn::Presented));
        given_the_keyboard |= session
            .events_of_the_last_frame()
            .contains(&Event::Focused(true));
    }

    assert_eq!(
        session.drawn_size(),
        Size {
            width: 800,
            height: 600
        }
    );
    assert_eq!(
        session.complaints().heard,
        0,
        "{:?}",
        session.complaints().kept
    );
}

#[test]
fn the_picture_follows_the_scale_of_the_output_it_is_on() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1.5") else {
        return;
    };

    let mut session = session_in(&compositor);
    let began = Instant::now();
    let scaled = Size {
        width: 1200,
        height: 900,
    };
    let mut presented_at_scale = 0;

    while presented_at_scale < FRAMES_SHOWN {
        assert!(
            began.elapsed() < SETTLES_WITHIN,
            "drawing at {:?}",
            session.drawn_size()
        );

        let step = session.frame().expect("a frame");

        presented_at_scale +=
            usize::from(step == Step::Drew(Drawn::Presented) && session.drawn_size() == scaled);
    }

    assert_eq!(
        session.complaints().heard,
        0,
        "{:?}",
        session.complaints().kept
    );
}

#[test]
fn the_pixels_are_described_as_the_compositor_prefers_and_by_nobody_else() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let mut session = session_in(&compositor);
    let began = Instant::now();
    let mut presented = 0;

    assert_eq!(session.pixels(), &ImageDescription::UNDESCRIBED);
    assert_ne!(session.preferred(), ImageDescription::UNDESCRIBED);

    while presented < FRAMES_SHOWN {
        assert!(began.elapsed() < SETTLES_WITHIN, "{presented} frames");

        let step = session
            .frame()
            .expect("a connection no second colour object has ended");

        presented += usize::from(step == Step::Drew(Drawn::Presented));
    }

    assert_eq!(session.pixels(), &session.preferred());
    assert_eq!(
        session.complaints().heard,
        0,
        "{:?}",
        session.complaints().kept
    );
}

#[test]
fn a_scene_is_played_in_a_window_and_closes_without_a_complaint() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let scratch = Scratch::with_a_scene();
    let mut session = session_in(&compositor);

    session
        .play(
            &scratch.path("scene.toml"),
            Some("its own"),
            scratch.folders(),
            Game::default(),
        )
        .expect("a thread to open a scene on");

    let began = Instant::now();
    let mut presented = 0;

    while presented < FRAMES_SHOWN {
        assert!(began.elapsed() < SETTLES_WITHIN, "{presented} frames");

        let step = session.frame().expect("a frame");

        presented += usize::from(session.is_playing() && step == Step::Drew(Drawn::Presented));
    }

    assert_eq!(
        session.complaints().heard,
        0,
        "{:?}",
        session.complaints().kept
    );
}

#[test]
fn what_is_wrong_with_a_scene_is_said_by_a_frame_after_it_was_asked_for() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let scratch = Scratch::with_a_scene();
    let mut session = session_in(&compositor);

    session
        .play(
            &scratch.path("scene.toml"),
            Some("nowhere"),
            scratch.folders(),
            Game::default(),
        )
        .expect("a thread to open a scene on");

    let began = Instant::now();
    let said = loop {
        assert!(began.elapsed() < SETTLES_WITHIN);

        if let Err(error) = session.frame() {
            break error;
        }
    };

    assert!(matches!(said, Error::NoSuchView { name } if name == "nowhere"));
    assert!(!session.is_playing());
}

#[test]
fn a_session_closed_while_its_scene_opens_gives_the_opening_up() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let scratch = Scratch::with_a_scene();
    let mut session = session_in(&compositor);

    for _ in 0..2 {
        session
            .play(
                &scratch.path("scene.toml"),
                None,
                scratch.folders(),
                Game::default(),
            )
            .expect("a thread to open a scene on");
    }

    session.frame().expect("a frame");

    let closing = Instant::now();

    drop(session);

    assert!(closing.elapsed() < SETTLES_WITHIN);
}
