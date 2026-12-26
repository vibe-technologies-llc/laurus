use std::{num::NonZeroU32, time::Instant};

use laurus_platform::{Event, Request, Scale, ScreenNamed, Size, Wait, Window as _};
use laurus_wayland::Window;

use crate::{
    hosted::Compositor,
    standin::{Filled, ScreenSays, StandIn},
    window::{EACH_WAIT, SETTLES_WITHIN, request, seen_within},
};

const TWICE: Scale = Scale::of_parts(NonZeroU32::new(240).unwrap());

const PANEL: ScreenSays = ScreenSays {
    number: 1,
    make: "Dell",
    model: "U2720Q",
    connector: "DP-1",
};
const PROJECTOR: ScreenSays = ScreenSays {
    number: 2,
    make: "unknown",
    model: "unknown",
    connector: "HDMI-A-1",
};
const PROJECTOR_PLUGGED_IN_AGAIN: ScreenSays = ScreenSays {
    number: 3,
    ..PROJECTOR
};

fn named(says: ScreenSays) -> ScreenNamed {
    ScreenNamed::said(says.make, says.model, says.connector)
}

fn asks_for(stands_in: &StandIn, window: &mut Window, filled: &[Filled]) {
    let began = Instant::now();

    loop {
        window
            .pump(Wait::UpTo(EACH_WAIT), &mut Vec::new())
            .expect("a living connection");

        let asked = stands_in.does(|desk| desk.filled.clone());

        if asked.len() >= filled.len() {
            assert_eq!(asked, filled);

            return;
        }

        assert!(began.elapsed() < SETTLES_WITHIN, "{asked:?}");
    }
}

fn hears_of(window: &mut Window, screens: &[ScreenSays]) {
    let there: Vec<ScreenNamed> = screens.iter().copied().map(named).collect();
    let began = Instant::now();

    while window.screens() != there {
        assert!(began.elapsed() < SETTLES_WITHIN, "{:?}", window.screens());

        window
            .pump(Wait::UpTo(EACH_WAIT), &mut Vec::new())
            .expect("a living connection");
    }
}

#[test]
fn a_screen_chosen_is_filled_left_to_the_desktop_while_it_is_gone_and_filled_again_once_back() {
    let (stands_in, client) = StandIn::with_seats(1);

    stands_in.does(|desk| {
        desk.screen_comes(PANEL);
        desk.screen_comes(PROJECTOR);
    });

    let mut window = Window::open_over(
        client,
        &Request {
            fills_the_screen: true,
            screen: Some(named(PROJECTOR)),
            ..request(640, 480)
        },
    )
    .expect("a window");

    let mut asked = vec![Filled::On(Some(2))];

    assert_eq!(window.screens(), [named(PANEL), named(PROJECTOR)]);

    asks_for(&stands_in, &mut window, &asked);

    stands_in.does(|desk| desk.screen_goes(PROJECTOR.number));
    hears_of(&mut window, &[PANEL]);

    asked.push(Filled::On(None));
    asks_for(&stands_in, &mut window, &asked);

    stands_in.does(|desk| desk.screen_comes(PROJECTOR_PLUGGED_IN_AGAIN));
    hears_of(&mut window, &[PANEL, PROJECTOR]);

    asked.push(Filled::On(Some(3)));
    asks_for(&stands_in, &mut window, &asked);

    window.choose_the_screen(Some(&named(PANEL)));
    window.choose_the_screen(Some(&named(PANEL)));
    asked.push(Filled::On(Some(1)));
    asks_for(&stands_in, &mut window, &asked);

    window.choose_the_screen(None);
    asked.push(Filled::On(None));
    asks_for(&stands_in, &mut window, &asked);

    window.fill_the_screen(false);
    window.choose_the_screen(Some(&named(PROJECTOR)));
    asked.push(Filled::Nothing);
    asks_for(&stands_in, &mut window, &asked);

    window.fill_the_screen(true);
    asked.push(Filled::On(Some(3)));
    asks_for(&stands_in, &mut window, &asked);
}

#[test]
fn a_window_fills_the_screen_that_was_chosen_and_goes_over_to_another_at_once() {
    let Some(compositor) = Compositor::with_screens(&["1", "2"]) else {
        return;
    };
    let as_big_as_the_screen = Size {
        width: 1600,
        height: 1200,
    };
    let fills = |window: &mut Window, scale: Scale| {
        seen_within(window, |event: &Event| {
            matches!(
                event,
                Event::Resized { size, scale: now } if *size == as_big_as_the_screen && *now == scale
            )
        });
    };

    let mut window =
        Window::open_over(compositor.connection(), &request(640, 480)).expect("a window");

    let there = window.screens().to_vec();

    let of_connector = |connector: &str| {
        there
            .iter()
            .find(|screen| screen.connector == connector)
            .unwrap_or_else(|| panic!("{there:?}"))
    };
    let first = of_connector("Virtual-0");
    let second = of_connector("Virtual-1");

    window.blank().expect("a blank window");
    window.choose_the_screen(Some(second));
    window.fill_the_screen(true);
    fills(&mut window, TWICE);

    window.choose_the_screen(Some(first));
    fills(&mut window, Scale::ONE);

    window.choose_the_screen(Some(second));
    fills(&mut window, TWICE);

    assert!(window.fills_the_screen());

    window.fill_the_screen(false);
    seen_within(&mut window, |event: &Event| {
        matches!(
            event,
            Event::Resized { size, .. } if *size != as_big_as_the_screen
        )
    });

    assert!(!window.fills_the_screen());

    let opened_on_it = Window::open_over(
        compositor.connection(),
        &Request {
            fills_the_screen: true,
            screen: Some(second.clone()),
            ..request(640, 480)
        },
    )
    .expect("another window");

    assert!(opened_on_it.fills_the_screen());
    assert_eq!(opened_on_it.size(), as_big_as_the_screen);
    assert_eq!(opened_on_it.scale(), TWICE);
}
