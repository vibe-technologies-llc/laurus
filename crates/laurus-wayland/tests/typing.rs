use laurus_platform::{Event, Position, Surrounding, Window as _, Writing};
use laurus_wayland::Window;
use wayland_protocols::wp::text_input::zv3::server::zwp_text_input_v3::ChangeCause;

use crate::{
    seats::{once, with_seats},
    standin::{Said, StandIn},
    window::seen_within,
};

fn typing(says: &str, caret: usize, from: usize) -> Writing {
    Writing {
        caret: Position { x: 10.0, y: 20.0 },
        high: 30.0,
        is_secret: false,
        around: Some(Surrounding::of(says, caret, from)),
    }
}

fn with_an_input_method() -> (StandIn, Window) {
    let (stands_in, mut window) = with_seats(1);

    stands_in.does(|desk| {
        desk.gives_the_keyboard(1);
        desk.hears_what_is_typed(1);
    });
    seen_within(&mut window, |event| *event == Event::Focused(true));

    (stands_in, window)
}

fn said_once_told(stands_in: &StandIn, window: &mut Window, writing: Writing) -> Vec<Said> {
    window.takes_text(Some(writing));
    once(
        stands_in,
        window,
        |desk, number| !desk.seated(number).said.is_empty(),
        1,
    );

    stands_in.does(|desk| std::mem::take(&mut desk.seated(1).said))
}

#[test]
fn an_input_method_is_told_the_text_around_the_caret_and_takes_letters_back_there() {
    let (stands_in, mut window) = with_an_input_method();

    let begins = said_once_told(&stands_in, &mut window, typing("にほnow", 6, 6));

    assert_eq!(
        begins,
        [
            Said::ItBegins,
            Said::Around {
                says: "にほnow".to_owned(),
                caret: 6,
                from: 6,
            },
        ]
    );

    stands_in.does(|desk| {
        let input = desk.seated(1).inputs[0].clone();

        input.delete_surrounding_text(6, 1);
        input.commit_string(Some("日本".to_owned()));
        input.preedit_string(Some("go".to_owned()), 2, 2);
        input.done(1);
    });

    let heard = seen_within(&mut window, |event| {
        matches!(event, Event::Composing { .. })
    });

    assert_eq!(
        heard,
        [
            Event::TakenBack {
                before: 2,
                after: 1,
            },
            Event::Written {
                says: "日本".to_owned(),
            },
            Event::Composing {
                says: "go".to_owned(),
                caret: Some([2, 2]),
            },
        ]
    );

    stands_in.does(|desk| desk.seated(1).inputs[0].done(1));
    seen_within(&mut window, |event| {
        matches!(event, Event::Composing { .. })
    });

    let answered = said_once_told(&stands_in, &mut window, typing("日本ow", 6, 6));
    let typed = said_once_told(&stands_in, &mut window, typing("日本now", 7, 6));

    assert_eq!(
        answered,
        [
            Said::Around {
                says: "日本ow".to_owned(),
                caret: 6,
                from: 6,
            },
            Said::ChangedBy(ChangeCause::InputMethod),
        ]
    );
    assert_eq!(
        typed,
        [
            Said::Around {
                says: "日本now".to_owned(),
                caret: 7,
                from: 6,
            },
            Said::ChangedBy(ChangeCause::Other),
        ]
    );
}

#[test]
fn a_secret_is_told_to_no_input_method_and_none_takes_letters_of_it_back() {
    let (stands_in, mut window) = with_an_input_method();
    let secret = Writing {
        is_secret: true,
        ..typing("a word", 6, 6)
    };

    assert_eq!(
        said_once_told(&stands_in, &mut window, secret),
        [Said::ItBegins]
    );

    stands_in.does(|desk| {
        let input = desk.seated(1).inputs[0].clone();

        input.delete_surrounding_text(6, 0);
        input.commit_string(Some("x".to_owned()));
        input.done(1);
    });

    let heard = seen_within(&mut window, |event| matches!(event, Event::Written { .. }));

    assert_eq!(
        heard,
        [Event::Written {
            says: "x".to_owned(),
        }]
    );
}
