use std::collections::BTreeMap;

use laurus_platform::{Event, PadButton, PadId, Press};

use super::{FromAfar, asked_between};
use crate::{Context, Controls, Input, Player, Reads, Word};

const A: PadId = PadId(1);
const B: PadId = PadId(2);
const FIRST: Player = Player::FIRST;

fn player(number: u8) -> Player {
    Player::numbered(number).expect("a player")
}

fn for_players(most: u8) -> Controls {
    let mut controls = Controls::default();

    controls
        .declare(
            "driving",
            Context::default()
                .with("hop", Reads::button([PadButton::South]))
                .with("go", Reads::between([PadButton::Left], [PadButton::Right])),
        )
        .declare(
            "menu",
            Context::default().with("choose", Reads::button([PadButton::East])),
        );
    controls.enter("driving");
    controls.ask_for_players(player(most));

    controls
}

fn presses(controls: &mut Controls, pad: PadId) {
    controls.hear(&Event::PadButton {
        pad,
        button: PadButton::South,
        press: Press::Pressed,
    });
}

fn told(actions: &[(&'static str, FromAfar)]) -> BTreeMap<Word, FromAfar> {
    actions
        .iter()
        .map(|(action, from)| (Word::from(*action), *from))
        .collect()
}

const fn hop(held: bool, presses: u8) -> FromAfar {
    FromAfar {
        held,
        presses,
        by: [0.0; 2],
    }
}

#[test]
fn one_from_afar_takes_the_lowest_free_number_and_is_heard_under_it_alone() {
    let mut controls = for_players(3);
    let two = player(2);

    let seated = controls.seat_one_from_afar();

    controls.hear_from_afar(two, told(&[]));
    controls.hear_from_afar(
        two,
        told(&[
            ("hop", hop(true, 1)),
            (
                "go",
                FromAfar {
                    held: true,
                    presses: 1,
                    by: [-0.5, 0.0],
                },
            ),
            ("fly", hop(true, 1)),
            ("choose", hop(true, 1)),
        ]),
    );

    let pressed = controls.since_the_last_frame();
    let held = controls.since_the_last_frame();

    controls.hear_from_afar(two, told(&[("hop", hop(false, 1))]));

    let let_go = controls.since_the_last_frame();

    assert_eq!(seated, Some(two));
    assert_eq!(pressed.players(), [FIRST, two]);
    assert!(pressed.of(two).pressed("hop"));
    assert_eq!(pressed.of(two).along("go"), -0.5);
    assert!(!pressed.of(two).held("fly") && !pressed.of(two).held("choose"));
    assert!(!pressed.held("hop") && !pressed.of(FIRST).held("hop"));
    assert!(held.of(two).held("hop") && !held.of(two).pressed("hop"));
    assert!(let_go.of(two).released("hop") && let_go.of(two).released("go"));
}

#[test]
fn a_pad_never_takes_the_place_of_one_from_afar_nor_one_from_afar_a_pads() {
    let mut controls = for_players(2);
    let two = player(2);

    let seated = controls.seat_one_from_afar();

    presses(&mut controls, A);
    presses(&mut controls, B);

    let full = controls.seat_one_from_afar();

    assert_eq!(seated, Some(two));
    assert_eq!(full, None);
    assert_eq!(controls.whose(A), Some(FIRST));
    assert_eq!(controls.whose(B), None);
    assert!(controls.plays_from_afar(two));
    assert_eq!(controls.who_plays_from_afar(), [two]);

    controls.send_away(two);
    presses(&mut controls, B);

    assert!(!controls.plays_from_afar(two));
    assert_eq!(controls.whose(B), Some(two));
}

#[test]
fn a_game_for_one_seats_nobody_from_afar() {
    let mut controls = for_players(1);

    assert_eq!(controls.seat_one_from_afar(), None);
    assert_eq!(controls.since_the_last_frame().players(), [FIRST]);
}

#[test]
fn what_is_held_from_afar_as_one_is_first_heard_is_not_heard_until_it_is_let_go() {
    let mut controls = for_players(2);
    let two = player(2);

    controls.seat_one_from_afar();
    controls.hear_from_afar(two, told(&[("hop", hop(true, 3))]));

    let first = controls.since_the_last_frame();

    controls.hear_from_afar(two, told(&[("hop", hop(false, 3))]));

    let let_go = controls.since_the_last_frame();

    controls.hear_from_afar(two, told(&[("hop", hop(false, 4))]));

    let tapped = controls.since_the_last_frame();

    assert_eq!(first.of(two).now("hop"), Input::default().now("hop"));
    assert!(!let_go.of(two).released("hop"));
    assert!(tapped.of(two).pressed("hop") && tapped.of(two).released("hop"));
}

#[test]
fn a_press_from_afar_is_heard_once_by_the_frame_and_once_by_a_step() {
    let mut controls = for_players(2);
    let two = player(2);

    controls.seat_one_from_afar();
    controls.hear_from_afar(two, told(&[]));
    controls.hear_from_afar(two, told(&[("hop", hop(false, 1))]));

    let steps = [
        controls.since_the_last_step(),
        controls.since_the_last_step(),
    ];
    let frame = controls.since_the_last_frame();

    assert!(steps[0].of(two).pressed("hop"));
    assert!(!steps[1].of(two).pressed("hop"));
    assert!(frame.of(two).pressed("hop"));
}

#[test]
fn what_is_asked_between_two_steps_is_a_press_however_short_and_a_release_of_what_was_held() {
    let between = |before: FromAfar, now: FromAfar| {
        let now = asked_between(&told(&[("hop", before)]), &told(&[("hop", now)])).now("hop");

        (now.held, now.pressed, now.released)
    };

    assert_eq!(between(hop(false, 0), hop(true, 1)), (true, true, false));
    assert_eq!(between(hop(true, 1), hop(true, 1)), (true, false, false));
    assert_eq!(between(hop(true, 1), hop(false, 1)), (false, false, true));
    assert_eq!(between(hop(false, 1), hop(false, 2)), (false, true, true));
    assert_eq!(between(hop(true, 1), hop(true, 2)), (true, true, false));
}

#[test]
fn what_one_asks_alone_is_heard_as_theirs_and_as_nobodys_else() {
    let two = player(2);
    let asks = asked_between(&BTreeMap::new(), &told(&[("hop", hop(true, 1))]));

    let input = Input::of_one_alone(two, asks);

    assert!(input.held("hop"));
    assert!(input.of(two).pressed("hop"));
    assert!(!input.of(FIRST).held("hop"));
    assert_eq!(input.players(), [two]);
}
