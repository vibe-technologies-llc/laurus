use std::time::Instant;

use laurus_platform::{
    Button, Event, Lean, Pen, PenButton, PenEnd, Position, Press, Steer, Wait, Window as _,
};
use laurus_wayland::Window;
use wayland_protocols::wp::tablet::zv2::server::{
    zwp_tablet_pad_v2::{ButtonState as PadState, ZwpTabletPadV2},
    zwp_tablet_tool_v2::{ButtonState, Type, ZwpTabletToolV2},
};

use crate::{
    standin::{OnTheTablet, StandIn},
    window::{SETTLES_WITHIN, request, seen_within},
};

const HALF_AS_HARD_AS_CAN_BE: u32 = 32768;
const LOWER: u32 = 0x14b;

fn with_a_tablet() -> (StandIn, Window) {
    let (stands_in, client) = StandIn::with_seats(1);
    let window = Window::open_over(client, &request(640, 480)).expect("a window");

    (stands_in, window)
}

fn near(stands_in: &StandIn, is: Type) -> ZwpTabletToolV2 {
    stands_in.does(move |desk| {
        let surface = desk.surface();
        let OnTheTablet { tablet, tool } = desk.lays_a_pen_down(1, is);

        tool.proximity_in(desk.next(), &tablet, &surface);
        tool.motion(40.0, 60.0);
        tool.tilt(45.0, -9.0);
        tool.frame(1);

        tool
    })
}

fn is_a_press_of(event: &Event, wanted: Button) -> bool {
    matches!(event, Event::PointerButton { button, press: Press::Pressed } if *button == wanted)
}

#[test]
fn a_pen_says_how_hard_and_how_tilted_and_points_as_a_mouse_does() {
    let (stands_in, mut window) = with_a_tablet();
    let tool = near(&stands_in, Type::Pen);

    let comes = seen_within(&mut window, |event| {
        matches!(event, Event::PointerEntered { .. })
    });

    stands_in.does(move |desk| {
        tool.down(desk.next());
        tool.pressure(HALF_AS_HARD_AS_CAN_BE);
        tool.motion(41.0, 60.0);
        tool.frame(2);
        tool.up();
        tool.frame(3);
        tool.proximity_out();
        tool.frame(4);
    });

    let draws = seen_within(&mut window, |event| matches!(event, Event::PointerLeft));
    let hovers = Pen {
        end: PenEnd::Tip,
        at: Position { x: 40.0, y: 60.0 },
        touches: false,
        pressure: 0.0,
        tilt: Lean {
            right: 0.5,
            up: 0.1,
        },
    };
    let to = Position { x: 41.0, y: 60.0 };
    let button = Button::Left;

    assert!(
        comes.ends_with(&[
            Event::PenMoved { to: hovers },
            Event::PointerEntered { at: hovers.at },
        ]),
        "{comes:?}"
    );
    assert_eq!(
        draws,
        [
            Event::PenMoved {
                to: Pen {
                    at: to,
                    touches: true,
                    pressure: 32768.0 / 65535.0,
                    ..hovers
                }
            },
            Event::PointerMoved { to },
            Event::PointerButton {
                button,
                press: Press::Pressed
            },
            Event::PenMoved {
                to: Pen { at: to, ..hovers }
            },
            Event::PointerButton {
                button,
                press: Press::Released
            },
            Event::PenMoved {
                to: Pen { at: to, ..hovers }
            },
            Event::PenLeft,
            Event::PointerLeft,
        ]
    );
}

#[test]
fn an_eraser_and_a_button_of_the_pen_are_told_and_let_go_as_it_is_taken_away() {
    let (stands_in, mut window) = with_a_tablet();
    let tool = near(&stands_in, Type::Eraser);

    stands_in.does(move |desk| {
        tool.button(desk.next(), LOWER, ButtonState::Pressed);
        tool.frame(2);
        tool.down(desk.next());
        tool.frame(3);
        tool.removed();
    });

    let seen = seen_within(&mut window, |event| matches!(event, Event::PointerLeft));
    let lower = |press| Event::PenButton {
        button: PenButton::Lower,
        press,
    };
    let let_go = |button| Event::PointerButton {
        button,
        press: Press::Released,
    };

    assert!(seen.contains(&lower(Press::Pressed)) && seen.contains(&lower(Press::Released)));
    assert!(seen.iter().any(|event| is_a_press_of(event, Button::Right)));
    assert!(seen.iter().any(|event| is_a_press_of(event, Button::Left)));
    assert!(seen.contains(&let_go(Button::Right)) && seen.contains(&let_go(Button::Left)));
    assert!(seen.iter().any(|event| matches!(
        event,
        Event::PenMoved { to } if to.end == PenEnd::Eraser && to.touches
    )));
}

#[test]
fn a_puck_is_a_mouse_and_no_pen() {
    let (stands_in, mut window) = with_a_tablet();
    let tool = near(&stands_in, Type::Mouse);

    stands_in.does(move |desk| {
        tool.button(desk.next(), 0x111, ButtonState::Pressed);
        tool.frame(2);
    });

    let seen = seen_within(&mut window, |event| is_a_press_of(event, Button::Right));

    assert!(
        seen.iter()
            .all(|event| !matches!(event, Event::PenMoved { .. })),
        "{seen:?}"
    );
}

#[test]
fn the_buttons_of_a_tablet_are_counted_from_one_and_let_go_as_it_is_unplugged() {
    let (stands_in, mut window) = with_a_tablet();

    stands_in.does(|desk| {
        let pad: ZwpTabletPadV2 = desk.plugs_a_pad_in(1);

        pad.button(1, 2, PadState::Pressed);
        pad.button(2, 9_999, PadState::Pressed);
        pad.removed();
    });

    let button = |press| Event::TabletButton { number: 3, press };
    let seen = seen_within(&mut window, |event| *event == button(Press::Released));
    let of_the_tablet: Vec<&Event> = seen
        .iter()
        .filter(|event| matches!(event, Event::TabletButton { .. }))
        .collect();

    assert_eq!(
        of_the_tablet,
        [&button(Press::Pressed), &button(Press::Released)]
    );
}

#[test]
fn a_window_is_carried_by_the_press_of_a_pen() {
    let (stands_in, mut window) = with_a_tablet();
    let tool = near(&stands_in, Type::Pen);

    let pressed_by = stands_in.does(move |desk| {
        let serial = desk.next();

        tool.down(serial);
        tool.frame(2);
        serial
    });

    seen_within(&mut window, |event| is_a_press_of(event, Button::Left));
    window.steer(Steer::Move);
    window
        .pump(Wait::Not, &mut Vec::new())
        .expect("a living connection");

    let began = Instant::now();

    let moved_by = loop {
        if let Some((_, serial)) = stands_in.does(|desk| desk.moved_by) {
            break serial;
        }

        assert!(began.elapsed() < SETTLES_WITHIN, "it was never carried");
    };

    assert_eq!(moved_by, pressed_by);
}
