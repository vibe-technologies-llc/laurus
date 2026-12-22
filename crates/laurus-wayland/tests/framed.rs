use std::time::Instant;

use laurus_platform::{Decorations, Event, Position, Size, Wait, Window as _};
use laurus_wayland::Window;

use crate::{
    decorations::{DECORATIONS, until},
    hosted::Compositor,
    narrowed::without,
    window::{EACH_WAIT, SETTLES_WITHIN, request, seen_within},
    witness::Hand,
};

const IN_THE_MIDDLE: &str = "[Windows]\nPlacement=Centered\n";
const ABOVE: f64 = 40.0;
const JUST_OUTSIDE: f64 = 4.0;
const MIDDLE_OF_THE_BAR: f64 = 20.0;
const FROM_THE_RIGHT_TO_CLOSE: f64 = 22.0;
const ASKED: [u32; 2] = [640, 480];

struct Framed {
    window: Window,
    hand: Hand,
    at: [f64; 2],
    seen: Vec<Event>,
}

const fn sized([width, height]: [u32; 2]) -> Size {
    Size { width, height }
}

fn plus(at: [f64; 2], by: [f64; 2]) -> [f64; 2] {
    [at[0] + by[0], at[1] + by[1]]
}

impl Framed {
    fn in_the_middle_of(compositor: &Compositor) -> Self {
        let mut window = Window::open_over(
            without(compositor.connection(), &[DECORATIONS]),
            &request(ASKED[0], ASKED[1]),
        )
        .expect("a window");

        window.blank().expect("a blank window");
        seen_within(&mut window, |event| *event == Event::Focused(true));

        assert_eq!(window.framing().decorations, Decorations::ByTheBackend);
        assert_eq!(window.size(), sized(ASKED));

        let mut framed = Self {
            window,
            hand: Hand::of(compositor.connection()),
            at: [0.0; 2],
            seen: Vec::new(),
        };

        framed.looks_where_it_is();

        framed
    }

    fn size(&self) -> [f64; 2] {
        let Size { width, height } = self.window.size();

        [f64::from(width), f64::from(height)]
    }

    fn goes_on(&mut self) {
        self.window
            .pump(Wait::UpTo(EACH_WAIT), &mut self.seen)
            .expect("a living connection");
    }

    fn until(&mut self, what: &str, is_so: impl Fn(&Self) -> bool) {
        let began = Instant::now();

        while !is_so(self) {
            assert!(
                began.elapsed() < SETTLES_WITHIN,
                "{what} never was, only {:?} at {:?}",
                self.window.size(),
                self.at
            );

            self.goes_on();
        }
    }

    fn seems_to_be_at(&mut self) -> [f64; 2] {
        const IN_ANY_CASE_WITHIN: [f64; 2] = [800.0, 600.0];

        let told = |event: &Event| match event {
            Event::PointerEntered { at } | Event::PointerMoved { to: at } => Some(*at),
            _ => None,
        };

        self.hand.points_at(plus(IN_ANY_CASE_WITHIN, [9.0, 9.0]));
        self.goes_on();
        self.goes_on();
        self.seen
            .retain(|event| told(event).is_none() && *event != Event::PointerLeft);
        self.hand.points_at(IN_ANY_CASE_WITHIN);
        self.until("the pointer over it", |framed| {
            framed.seen.iter().any(|event| told(event).is_some())
        });

        let Position { x, y } = self.seen.iter().rev().find_map(told).expect("a place");

        [IN_ANY_CASE_WITHIN[0] - x, IN_ANY_CASE_WITHIN[1] - y]
    }

    fn looks_where_it_is(&mut self) {
        let mut before = self.seems_to_be_at();

        loop {
            self.goes_on();
            self.at = self.seems_to_be_at();

            if self.at == before {
                return;
            }

            before = self.at;
        }
    }

    fn points_at(&mut self, within: [f64; 2]) {
        self.hand.points_at(plus(self.at, within));
        self.goes_on();
    }

    fn drags(&mut self, from: [f64; 2], by: [f64; 2]) {
        const STEPS: u32 = 4;

        self.points_at(from);
        self.hand.presses();
        self.goes_on();
        self.goes_on();

        for step in 1..=STEPS {
            let share = f64::from(step) / f64::from(STEPS);

            self.points_at(plus(from, by.map(|along| along * share)));
            self.goes_on();
        }

        self.hand.lets_go();
        self.goes_on();
        self.is_told_that_the_button_was_let_go();
    }

    fn is_told_that_the_button_was_let_go(&mut self) {
        self.hand.presses();
        self.hand.lets_go();
        self.goes_on();
    }

    fn clicks(&mut self, within: [f64; 2]) {
        self.points_at(within);
        self.hand.presses();
        self.goes_on();
        self.hand.lets_go();
        self.goes_on();
    }

    fn on_the_bar(&self) -> [f64; 2] {
        [self.size()[0] / 3.0, MIDDLE_OF_THE_BAR - ABOVE]
    }
}

#[test]
fn a_window_the_compositor_does_not_decorate_is_moved_by_its_title_bar() {
    const CARRIED: [f64; 2] = [120.0, 60.0];
    const PAST_THE_FIRST_STEP: [f64; 2] = [90.0, 45.0];

    let Some(compositor) = Compositor::hosted_under("1", IN_THE_MIDDLE) else {
        return;
    };
    let mut framed = Framed::in_the_middle_of(&compositor);

    assert_eq!(framed.at, [480.0, 340.0 + ABOVE]);

    framed.seen.clear();
    framed.drags(framed.on_the_bar(), CARRIED);

    let of_the_buttons = framed
        .seen
        .iter()
        .any(|event| matches!(event, Event::PointerButton { .. }));

    assert!(!of_the_buttons, "{:?}", framed.seen);

    framed.looks_where_it_is();

    assert_eq!(framed.at, plus([480.0, 340.0 + ABOVE], PAST_THE_FIRST_STEP));
    assert_eq!(framed.window.size(), sized(ASKED));
}

#[test]
fn a_window_the_compositor_does_not_decorate_is_sized_from_each_edge_and_corner() {
    const BY: f64 = 30.0;

    let Some(compositor) = Compositor::hosted_under("1", IN_THE_MIDDLE) else {
        return;
    };
    let mut framed = Framed::in_the_middle_of(&compositor);

    for across in [-1.0, 0.0, 1.0] {
        for down in [-1.0, 0.0, 1.0] {
            if across == 0.0 && down == 0.0 {
                continue;
            }

            let [wide, high] = framed.size();
            let at = framed.at;

            let along = |side: f64, from: f64, to: f64| {
                if side < 0.0 {
                    from - JUST_OUTSIDE
                } else if side > 0.0 {
                    to + JUST_OUTSIDE
                } else {
                    f64::midpoint(from, to)
                }
            };
            let held = [along(across, 0.0, wide), along(down, -ABOVE, high)];
            let grown = [wide + BY * across.abs(), high + BY * down.abs()];

            framed.drags(held, [across * BY, down * BY]);
            framed.until(&format!("{grown:?} from {across} {down}"), |framed| {
                framed.size() == grown
            });
            framed.looks_where_it_is();

            assert_eq!(
                framed.at,
                [at[0] + BY * across.min(0.0), at[1] + BY * down.min(0.0)],
                "from {across} {down}"
            );
        }
    }
}

#[test]
fn a_double_click_on_the_title_bar_maximizes_and_restores_and_the_last_button_closes() {
    let Some(compositor) = Compositor::hosted_under("1", IN_THE_MIDDLE) else {
        return;
    };
    let mut framed = Framed::in_the_middle_of(&compositor);

    let bar = framed.on_the_bar();

    framed.clicks(bar);
    framed.clicks(bar);
    framed.until("a maximized window", |framed| {
        framed.window.framing().is_maximized && framed.window.size() == sized([1600, 1160])
    });

    framed.at = [0.0, ABOVE];

    let bar = framed.on_the_bar();

    framed.clicks(bar);
    framed.clicks(bar);
    framed.until("a restored window", |framed| {
        !framed.window.framing().is_maximized && framed.window.size() == sized(ASKED)
    });
    framed.looks_where_it_is();

    assert!(!framed.seen.contains(&Event::CloseRequested));

    let closes = [
        framed.size()[0] - FROM_THE_RIGHT_TO_CLOSE,
        MIDDLE_OF_THE_BAR - ABOVE,
    ];

    framed.clicks(closes);
    framed.until("a wish to close", |framed| {
        framed.seen.contains(&Event::CloseRequested)
    });
}

#[test]
fn nothing_of_the_frame_is_there_while_the_window_fills_the_screen_and_all_of_it_is_after() {
    let Some(compositor) = Compositor::hosted_under("1", IN_THE_MIDDLE) else {
        return;
    };
    let mut framed = Framed::in_the_middle_of(&compositor);

    let at = framed.at;

    framed.window.fill_the_screen(true);
    framed.until("a window over the whole screen", |framed| {
        framed.window.fills_the_screen() && framed.window.size() == sized([1600, 1200])
    });
    framed.looks_where_it_is();

    assert_eq!(framed.at, [0.0; 2]);

    framed.hand.points_at([700.0, 3.0]);
    framed.until("the pointer at its top", |framed| {
        framed.seen.contains(&Event::PointerMoved {
            to: Position { x: 700.0, y: 3.0 },
        })
    });

    framed.window.fill_the_screen(false);
    until(&mut framed.window, "a window of its own size", |window| {
        !window.fills_the_screen() && window.size() == sized(ASKED)
    });
    framed.looks_where_it_is();

    assert_eq!(framed.at, at);
}

#[test]
fn a_window_the_compositor_decorates_has_no_frame_of_ours() {
    let Some(compositor) = Compositor::hosted_under("1", IN_THE_MIDDLE) else {
        return;
    };
    let mut window =
        Window::open_over(compositor.connection(), &request(ASKED[0], ASKED[1])).expect("a window");

    window.blank().expect("a blank window");
    seen_within(&mut window, |event| *event == Event::Focused(true));

    assert_eq!(window.framing().decorations, Decorations::ByTheCompositor);
    assert_eq!(window.size(), sized(ASKED));
}
