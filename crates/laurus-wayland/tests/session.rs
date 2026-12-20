use std::{
    ffi::OsStr,
    time::{Duration, Instant},
};

use laurus_platform::{Event, Extent, Icon, Request, Wait, Window as _};
use laurus_wayland::Window;

use crate::{
    hosted::Compositor,
    narrowed::{what_is_missed, without},
    window::{request, seen_within},
    witness::{Launcher, Witness},
};

const A_NEW_WINDOW_TAKES_NO_FOCUS: &str = "[Windows]\nFocusStealingPreventionLevel=4\n";
const DONE_WITHOUT: [&str; 6] = [
    "wp_content_type_manager_v1",
    "wp_cursor_shape_manager_v1",
    "xdg_activation_v1",
    "xdg_toplevel_icon_manager_v1",
    "zwp_idle_inhibit_manager_v1",
    "zwp_pointer_constraints_v1",
];
const A_WHILE: Duration = Duration::from_millis(100);
const LONG_ENOUGH: Duration = Duration::from_secs(1);
const EACH_WAIT: Duration = Duration::from_millis(10);

fn is_given_the_focus(window: &mut Window) -> bool {
    let began = Instant::now();
    let mut events = Vec::new();

    while began.elapsed() < LONG_ENOUGH {
        window
            .pump(Wait::UpTo(EACH_WAIT), &mut events)
            .expect("a living connection");
    }

    events.contains(&Event::Focused(true))
}

#[test]
fn the_session_goes_idle_unless_the_screen_is_kept_lit() {
    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let mut window =
        Window::open_over(compositor.connection(), &request(640, 480)).expect("a window");
    let mut witness = Witness::of(compositor.connection());

    window.blank().expect("a blank window");
    seen_within(&mut window, |event| *event == Event::Focused(true));

    for (lit, goes_idle) in [(false, true), (true, false), (true, false), (false, true)] {
        window.keep_the_screen_lit(lit);
        window
            .pump(Wait::Not, &mut Vec::new())
            .expect("a living connection");

        assert_eq!(
            witness.sees_the_session_idle(A_WHILE, LONG_ENOUGH),
            goes_idle,
            "kept lit: {lit}"
        );
    }
}

#[test]
fn a_window_handed_a_token_takes_the_focus_where_another_is_not_given_it() {
    let Some(compositor) = Compositor::hosted_under("1", A_NEW_WINDOW_TAKES_NO_FOCUS) else {
        return;
    };

    let mut launcher = Launcher::of(compositor.connection());

    assert!(launcher.has_the_focus(LONG_ENOUGH));

    let token = launcher.hands_over_a_token();

    for (handed, is_focused) in [("", false), ("no-such-token", false), (&token, true)] {
        let mut window = Window::open_over_as_launched(
            compositor.connection(),
            &request(640, 480),
            OsStr::new(handed),
        )
        .expect("a window");

        window.blank().expect("a blank window");

        assert_eq!(is_given_the_focus(&mut window), is_focused, "{handed}");
    }
}

fn that_says_all_of_itself() -> Request {
    let asked = request(640, 480);
    let side = asked.extent.height;
    let icon = [16, 32].into_iter().filter_map(|side: u32| {
        let pixels = side.pow(2) as usize;

        Icon::of(side, vec![[20, 60, 40, 255]; pixels])
    });

    Request {
        least: Some(Extent::new(side, side)),
        is_a_game: true,
        icon: icon.collect(),
        ..asked
    }
}

#[test]
fn a_window_with_all_it_can_say_of_itself_is_taken_by_the_compositor() {
    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let mut window =
        Window::open_over(compositor.connection(), &that_says_all_of_itself()).expect("a window");

    window.blank().expect("a blank window");
    seen_within(&mut window, |event| *event == Event::Focused(true));
}

#[test]
fn a_compositor_that_offers_less_costs_what_it_carried_and_not_the_window() {
    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let narrowed = without(compositor.connection(), &DONE_WITHOUT);

    let (mut window, mut missed) = what_is_missed(|| {
        Window::open_over_as_launched(narrowed, &that_says_all_of_itself(), OsStr::new("a-token"))
            .expect("a window")
    });

    missed.sort();

    assert_eq!(missed, DONE_WITHOUT);

    window.blank().expect("a blank window");
    seen_within(&mut window, |event| *event == Event::Focused(true));

    for lit in [true, true, false] {
        window.keep_the_screen_lit(lit);
        window
            .pump(Wait::UpTo(EACH_WAIT), &mut Vec::new())
            .expect("a living connection");
    }
}
