use std::time::Instant;

use laurus_platform::{Decorations, Event, Request, Size, Steer, Wait, Window as _};
use laurus_wayland::Window;

use crate::{
    hosted::Compositor,
    narrowed::{what_is_missed, without},
    window::{EACH_WAIT, SETTLES_WITHIN, request, seen_within},
};

const DECORATIONS: &str = "zxdg_decoration_manager_v1";

fn asking_for(decorations: Decorations) -> Request {
    Request {
        decorations,
        ..request(640, 480)
    }
}

fn until(window: &mut Window, what: &str, is_so: impl Fn(&Window) -> bool) -> Vec<Event> {
    let began = Instant::now();
    let mut seen = Vec::new();

    while !is_so(window) {
        assert!(
            began.elapsed() < SETTLES_WITHIN,
            "{what} never came, only {seen:?}"
        );

        window
            .pump(Wait::UpTo(EACH_WAIT), &mut seen)
            .expect("a living connection");
    }

    seen
}

#[test]
fn a_window_is_answered_with_the_decorations_it_asks_for() {
    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    for asked in [Decorations::ByTheCompositor, Decorations::ByTheWindow] {
        let mut window =
            Window::open_over(compositor.connection(), &asking_for(asked)).expect("a window");

        window.blank().expect("a blank window");
        seen_within(&mut window, |event| *event == Event::Focused(true));

        let framing = window.framing();

        assert_eq!(framing.decorations, asked);
        assert!(!framing.is_maximized && !framing.is_tiled && !framing.fills_the_screen);
        assert!(framing.can_be_minimized && framing.can_be_maximized);
    }
}

#[test]
fn without_the_protocol_a_window_draws_its_own_and_only_one_that_asked_otherwise_misses_it() {
    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    for (asked, lost) in [
        (Decorations::ByTheCompositor, vec![DECORATIONS.to_owned()]),
        (Decorations::ByTheWindow, Vec::new()),
    ] {
        let narrowed = without(compositor.connection(), &[DECORATIONS]);

        let (window, missed) =
            what_is_missed(|| Window::open_over(narrowed, &asking_for(asked)).expect("a window"));

        assert_eq!(window.framing().decorations, Decorations::ByTheWindow);
        assert_eq!(missed, lost, "{asked:?}");
    }
}

#[test]
fn a_window_maximized_and_restored_is_told_so_and_sized_by_the_compositor() {
    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let asked_for = Size {
        width: 640,
        height: 480,
    };

    let mut window = Window::open_over(
        compositor.connection(),
        &asking_for(Decorations::ByTheWindow),
    )
    .expect("a window");

    window.blank().expect("a blank window");
    seen_within(&mut window, |event| *event == Event::Focused(true));
    window.steer(Steer::Maximize);
    until(&mut window, "a maximized window", |window| {
        window.framing().is_maximized
    });

    let maximized = window.size();

    assert!(
        maximized.width > asked_for.width && maximized.height > asked_for.height,
        "{maximized:?}"
    );
    assert!(!window.framing().is_resized_by_its_edges());

    window.steer(Steer::Restore);
    until(&mut window, "a restored window", |window| {
        !window.framing().is_maximized
    });

    assert_eq!(window.size(), asked_for);
    assert!(window.framing().is_resized_by_its_edges());
}
