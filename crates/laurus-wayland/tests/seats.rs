use std::time::Instant;

use laurus_platform::{Button, Event, Key, Modifiers, Position, Press, Steer, Wait, Window as _};
use laurus_wayland::Window;
use wayland_protocols::wp::tablet::zv2::server::zwp_tablet_pad_v2::ButtonState as PadState;
use wayland_server::protocol::{wl_keyboard::KeyState, wl_pointer::ButtonState};

use crate::{
    standin::{Desk, SeatNumber, StandIn},
    window::{EACH_WAIT, SETTLES_WITHIN, request, seen_within},
};

const W: u32 = 17;
const A: u32 = 30;
const LEFT: u32 = 0x110;
const SHIFT: u32 = 1;
const CONTROL: u32 = 4;

pub fn with_seats(count: u32) -> (StandIn, Window) {
    let (stands_in, client) = StandIn::with_seats(count);
    let mut window = Window::open_over(client, &request(640, 480)).expect("a window");

    for number in 1..=count {
        is_listened_to(&stands_in, &mut window, number);
    }

    (stands_in, window)
}

pub fn once(
    stands_in: &StandIn,
    window: &mut Window,
    is_so: fn(&mut Desk, u32) -> bool,
    number: u32,
) {
    let began = Instant::now();

    while !stands_in.does(move |desk| is_so(desk, number)) {
        assert!(began.elapsed() < SETTLES_WITHIN, "seat {number}");

        window
            .pump(Wait::UpTo(EACH_WAIT), &mut Vec::new())
            .expect("a living connection");
    }
}

pub fn is_listened_to(stands_in: &StandIn, window: &mut Window, number: u32) {
    once(
        stands_in,
        window,
        |desk, number| {
            let seated = desk.seated(number);

            !seated.keyboards.is_empty() && !seated.pointers.is_empty()
        },
        number,
    );
}

const fn key(key: Key, press: Press) -> Event {
    Event::Key { key, press }
}

#[test]
fn every_seat_is_heard_and_so_is_one_that_comes_while_the_window_is_open() {
    let (stands_in, mut window) = with_seats(2);

    stands_in.does(|desk| desk.seat_comes(SeatNumber(3)));
    is_listened_to(&stands_in, &mut window, 3);

    stands_in.does(|desk| {
        for (number, code) in [(1, W), (2, A), (3, W)] {
            let keyboard = desk.gives_the_keyboard(number);

            keyboard.key(desk.next(), 0, code, KeyState::Pressed);
            keyboard.key(desk.next(), 0, code, KeyState::Released);
        }

        desk.points_at(3, 5.0, 7.0);
    });

    let heard = seen_within(&mut window, |event| {
        matches!(event, Event::PointerEntered { .. })
    });

    assert!(
        heard.ends_with(&[
            Event::Focused(true),
            key(Key::KeyW, Press::Pressed),
            key(Key::KeyW, Press::Released),
            key(Key::KeyA, Press::Pressed),
            key(Key::KeyA, Press::Released),
            key(Key::KeyW, Press::Pressed),
            key(Key::KeyW, Press::Released),
            Event::PointerEntered {
                at: Position { x: 5.0, y: 7.0 },
            },
        ]),
        "{heard:?}"
    );
}

#[test]
fn a_seat_that_goes_takes_up_with_it_all_that_it_held_and_nothing_of_the_others() {
    let (stands_in, mut window) = with_seats(2);

    stands_in.does(|desk| {
        for (number, code, modifier) in [(1, A, CONTROL), (2, W, SHIFT)] {
            let keyboard = desk.gives_the_keyboard(number);

            keyboard.modifiers(desk.next(), modifier, 0, 0, 0);
            keyboard.key(desk.next(), 0, code, KeyState::Pressed);

            let pointer = desk.points_at(number, 5.0, 7.0);

            if number == 2 {
                pointer.button(desk.next(), 0, LEFT, ButtonState::Pressed);
                pointer.frame();
            }
        }

        let pad = desk.plugs_a_pad_in(2);

        pad.button(0, 1, PadState::Pressed);
    });

    seen_within(&mut window, |event| {
        matches!(event, Event::TabletButton { .. })
    });
    stands_in.does(|desk| desk.seat_goes(2));

    let gone = seen_within(&mut window, |event| {
        matches!(event, Event::TabletButton { .. })
    });

    assert_eq!(
        gone,
        [
            Event::PointerButton {
                button: Button::Left,
                press: Press::Released,
            },
            Event::Modified(Modifiers {
                control: true,
                ..Modifiers::default()
            }),
            key(Key::KeyW, Press::Released),
            Event::TabletButton {
                number: 2,
                press: Press::Released,
            },
        ]
    );

    once(
        &stands_in,
        &mut window,
        |desk, number| desk.seated(number).are_released,
        2,
    );
    stands_in.does(|desk| desk.seat_goes(1));

    let last = seen_within(&mut window, |event| matches!(event, Event::Focused(false)));

    assert_eq!(
        last,
        [
            Event::PointerLeft,
            Event::Modified(Modifiers::default()),
            Event::Focused(false),
        ]
    );

    stands_in.does(|desk| desk.seat_comes(SeatNumber(3)));
    is_listened_to(&stands_in, &mut window, 3);
    stands_in.does(|desk| {
        desk.gives_the_keyboard(3);
    });

    let back = seen_within(&mut window, |event| matches!(event, Event::Focused(true)));

    assert_eq!(back, [Event::Focused(true)]);
}

#[test]
fn what_two_seats_hold_is_let_go_once_both_let_it_go() {
    let (stands_in, mut window) = with_seats(2);

    stands_in.does(|desk| {
        let keyboards = [1, 2].map(|number| desk.gives_the_keyboard(number));
        let pointers = [1, 2].map(|number| desk.points_at(number, 5.0, 7.0));

        for state in [KeyState::Pressed, KeyState::Released] {
            for keyboard in &keyboards {
                keyboard.key(desk.next(), 0, W, state);
            }
        }

        for state in [ButtonState::Pressed, ButtonState::Released] {
            for pointer in &pointers {
                pointer.button(desk.next(), 0, LEFT, state);
                pointer.frame();
            }
        }

        for pointer in &pointers {
            pointer.leave(desk.next(), &desk.surface());
        }
    });

    let heard = seen_within(&mut window, |event| matches!(event, Event::PointerLeft));
    let button = Button::Left;

    assert!(
        heard.ends_with(&[
            key(Key::KeyW, Press::Pressed),
            key(Key::KeyW, Press::Released),
            Event::PointerButton {
                button,
                press: Press::Pressed,
            },
            Event::PointerButton {
                button,
                press: Press::Released,
            },
            Event::PointerLeft,
        ]),
        "{heard:?}"
    );
}

#[test]
fn a_window_is_carried_by_the_seat_that_pressed_last() {
    let (stands_in, mut window) = with_seats(2);

    let pressed = stands_in.does(|desk| {
        let [first, second] = [1, 2].map(|number| desk.points_at(number, 5.0, 7.0));

        second.button(desk.next(), 0, LEFT, ButtonState::Pressed);
        second.frame();

        let serial = desk.next();

        first.button(serial, 0, LEFT, ButtonState::Pressed);
        first.motion(1, 9.0, 9.0);
        first.frame();

        serial
    });

    seen_within(&mut window, |event| {
        matches!(event, Event::PointerMoved { .. })
    });
    window.steer(Steer::Move);

    once(
        &stands_in,
        &mut window,
        |desk, _| desk.moved_by.is_some(),
        1,
    );

    assert_eq!(
        stands_in.does(|desk| desk.moved_by),
        Some((SeatNumber(1), pressed))
    );
}

#[test]
fn a_window_opens_where_there_is_no_seat_and_hears_the_first_that_comes() {
    let (stands_in, mut window) = with_seats(0);

    stands_in.does(|desk| desk.seat_comes(SeatNumber(1)));
    is_listened_to(&stands_in, &mut window, 1);
    stands_in.does(|desk| {
        let keyboard = desk.gives_the_keyboard(1);

        keyboard.key(desk.next(), 0, W, KeyState::Pressed);
    });

    let heard = seen_within(&mut window, |event| matches!(event, Event::Key { .. }));

    assert!(heard.ends_with(&[Event::Focused(true), key(Key::KeyW, Press::Pressed)]));
}
