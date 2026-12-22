use laurus_platform::{Event, Key, Lean, MOST_PADS, PadButton, PadId, Press, Side};

use super::Player;
use crate::{Context, Controls, Input, Reads, Source};

const A: PadId = PadId(1);
const B: PadId = PadId(2);
const C: PadId = PadId(3);
const FIRST: Player = Player::FIRST;

fn player(number: u8) -> Player {
    Player::numbered(number).expect("a player")
}

fn bound() -> Controls {
    let [left, right, down, up] = Source::four_ways_of(Side::Left);
    let mut controls = Controls::default();

    controls
        .declare(
            "driving",
            Context::default()
                .with(
                    "hop",
                    Reads::button([Source::from(Key::Space), PadButton::South.into()]),
                )
                .with("go", Reads::way([left], [right], [down], [up])),
        )
        .declare(
            "menu",
            Context::default().with("choose", Reads::button([PadButton::South])),
        );
    controls.enter("driving");

    controls
}

fn for_players(most: u8) -> Controls {
    let mut controls = bound();

    controls.ask_for_players(player(most));

    controls
}

fn presses(controls: &mut Controls, pad: PadId) {
    controls.hear(&button(pad, Press::Pressed));
}

fn lets_go(controls: &mut Controls, pad: PadId) {
    controls.hear(&button(pad, Press::Released));
}

fn taps(controls: &mut Controls, pad: PadId) {
    presses(controls, pad);
    lets_go(controls, pad);
}

const fn button(pad: PadId, press: Press) -> Event {
    Event::PadButton {
        pad,
        button: PadButton::South,
        press,
    }
}

fn leans(controls: &mut Controls, pad: PadId, right: f32) {
    controls.hear(&Event::PadStick {
        pad,
        side: Side::Left,
        to: Lean { right, up: 0.0 },
    });
}

fn goes(input: &Input) -> f32 {
    input.toward("go")[0]
}

fn played_with(pads: &[PadId]) -> Controls {
    let mut controls = for_players(4);

    for pad in pads {
        taps(&mut controls, *pad);
    }

    controls.since_the_last_frame();
    controls.since_the_last_step();

    controls
}

#[test]
fn a_game_that_asks_for_nobody_else_hears_two_pads_as_one() {
    let mut controls = bound();

    presses(&mut controls, A);
    presses(&mut controls, B);
    leans(&mut controls, A, 0.6);
    leans(&mut controls, B, -1.0);

    let both = controls.since_the_last_frame();

    lets_go(&mut controls, A);
    leans(&mut controls, B, 0.0);

    let one = controls.since_the_last_frame();

    assert_eq!(both.players(), [FIRST]);
    assert!(both.pressed("hop"));
    assert_eq!(goes(&both), -1.0);
    assert!(one.held("hop") && !one.released("hop"));
    assert!(goes(&one) > 0.5);
    assert_eq!(one.of(FIRST), &one);
    assert_eq!(one.of(player(2)), &Input::default());
}

#[test]
fn two_pads_drive_two_players_apart_and_whoever_is_not_named_is_both() {
    let mut controls = played_with(&[A, B]);

    leans(&mut controls, A, 1.0);
    leans(&mut controls, B, -1.0);
    presses(&mut controls, B);

    for input in [
        controls.since_the_last_step(),
        controls.since_the_last_frame(),
    ] {
        assert_eq!(input.players(), [FIRST, player(2)]);
        assert_eq!(goes(input.of(FIRST)), 1.0);
        assert_eq!(goes(input.of(player(2))), -1.0);
        assert!(!input.of(FIRST).held("hop"));
        assert!(input.of(player(2)).pressed("hop"));
        assert!(input.pressed("hop"));
    }
}

#[test]
fn the_keyboard_is_the_first_players_and_so_is_the_first_pad_pressed() {
    let mut controls = for_players(2);

    leans(&mut controls, B, 1.0);

    let leaned = controls.since_the_last_frame();

    presses(&mut controls, B);
    controls.hear(&Event::Key {
        key: Key::Space,
        press: Press::Pressed,
    });

    let pressed = controls.since_the_last_frame();

    lets_go(&mut controls, B);

    let held = controls.since_the_last_frame();

    assert_eq!(goes(leaned.of(FIRST)), 0.0, "a stick takes no pad");
    assert_eq!(goes(pressed.of(FIRST)), 1.0);
    assert!(pressed.of(FIRST).pressed("hop"));
    assert!(held.of(FIRST).held("hop"));
    assert_eq!(held.players(), [FIRST]);
}

#[test]
fn the_press_that_joins_is_not_heard_until_it_is_let_go_and_made_again() {
    let mut controls = played_with(&[A]);
    let two = player(2);

    presses(&mut controls, B);

    let joined = controls.since_the_last_frame();

    lets_go(&mut controls, B);

    let let_go = controls.since_the_last_frame();

    presses(&mut controls, B);

    let again = controls.since_the_last_frame();

    assert_eq!(joined.players(), [FIRST, two]);
    assert_eq!(joined.of(two).now("hop"), let_go.of(two).now("hop"));
    assert!(!joined.of(two).held("hop"));
    assert!(again.of(two).pressed("hop"));
}

#[test]
fn a_pad_too_many_is_nobodys_until_there_is_room() {
    let mut controls = for_players(2);

    for pad in [A, B, C] {
        taps(&mut controls, pad);
    }

    presses(&mut controls, C);
    controls.since_the_last_step();

    let full = controls.since_the_last_frame();

    assert_eq!(full.players().len(), 2);
    assert!(full.held("hop"));
    assert!(full.players().iter().all(|one| !full.of(*one).held("hop")));
    assert_eq!(controls.whose(C), None);

    lets_go(&mut controls, C);
    controls.send_away(player(2));

    assert_eq!(controls.since_the_last_frame().players(), [FIRST]);

    taps(&mut controls, C);

    assert_eq!(controls.whose(C), Some(player(2)));
    assert_eq!(controls.whose(B), None);
}

#[test]
fn a_pad_unplugged_lets_go_and_its_player_stays_until_it_is_back() {
    let mut controls = played_with(&[A, B]);
    let two = player(2);

    presses(&mut controls, B);
    leans(&mut controls, B, 1.0);
    controls.since_the_last_frame();
    controls.hear(&Event::PadGone { pad: B });

    let gone = controls.since_the_last_frame();

    assert_eq!(gone.players(), [FIRST, two]);
    assert!(gone.has_lost_a_pad(two) && !gone.has_lost_a_pad(FIRST));
    assert!(gone.of(two).released("hop"));
    assert_eq!(goes(gone.of(two)), 0.0);

    controls.hear(&Event::PadCame { pad: B });

    let back = controls.since_the_last_frame();

    presses(&mut controls, B);

    let pressed = controls.since_the_last_frame();

    assert!(!back.has_lost_a_pad(two));
    assert!(pressed.of(two).pressed("hop"));
    assert_eq!(pressed.stays(), gone.stays());
}

#[test]
fn another_pad_takes_the_place_of_one_that_is_gone_before_anybody_joins() {
    let mut controls = played_with(&[A, B]);
    let two = player(2);

    controls.hear(&Event::PadGone { pad: B });
    controls.since_the_last_frame();
    presses(&mut controls, C);

    let taken_up = controls.since_the_last_frame();

    assert_eq!(taken_up.players(), [FIRST, two]);
    assert!(taken_up.of(two).pressed("hop"));
    assert!(!taken_up.has_lost_a_pad(two));

    controls.hear(&Event::PadCame { pad: B });

    assert_eq!(controls.whose(B), None);

    taps(&mut controls, B);

    assert_eq!(controls.whose(B), Some(player(3)));
}

#[test]
fn who_is_sent_away_and_comes_back_within_a_frame_stays_anew() {
    let mut controls = played_with(&[A, B]);

    let before = controls.since_the_last_frame();

    controls.send_away(player(2));
    taps(&mut controls, B);

    let after = controls.since_the_last_frame();

    assert_eq!(before.players(), after.players());
    assert_ne!(before.stays(), after.stays());
}

#[test]
fn the_first_player_is_never_sent_away_and_lets_their_pad_go() {
    let mut controls = played_with(&[A, B]);

    presses(&mut controls, A);
    controls.since_the_last_frame();
    controls.send_away(FIRST);

    let input = controls.since_the_last_frame();

    assert_eq!(input.players(), [FIRST, player(2)]);
    assert!(input.of(FIRST).released("hop"));
    assert_eq!(controls.whose(A), None);
}

#[test]
fn who_played_alone_keeps_their_pad_as_others_are_asked_for() {
    let mut controls = bound();

    taps(&mut controls, B);
    leans(&mut controls, B, 1.0);
    controls.ask_for_players(player(2));

    assert_eq!(goes(controls.since_the_last_frame().of(FIRST)), 1.0);

    taps(&mut controls, A);

    assert_eq!(controls.whose(B), Some(FIRST));
    assert_eq!(controls.whose(A), Some(player(2)));
}

#[test]
fn asked_for_again_nobody_moves_and_asked_for_fewer_those_above_leave() {
    let mut controls = played_with(&[A, B, C]);

    controls.ask_for_players(player(4));

    assert_eq!(controls.since_the_last_frame().players().len(), 3);

    controls.ask_for_players(player(2));

    assert_eq!(
        controls.since_the_last_frame().players(),
        [FIRST, player(2)]
    );

    controls.ask_for_players(FIRST);
    presses(&mut controls, C);

    let alone = controls.since_the_last_frame();

    assert_eq!(alone.players(), [FIRST]);
    assert!(alone.of(FIRST).pressed("hop"));

    controls.ask_for_players(player(4));

    assert_eq!(controls.since_the_last_frame().players(), [FIRST]);
}

#[test]
fn players_stay_seated_from_game_to_game_whenever_the_next_one_asks_for_them() {
    let before = played_with(&[A, B, C]);
    let mut menu = bound();
    let mut next = bound();

    menu.keep_the_players_of(&before);

    assert_eq!(menu.since_the_last_frame().players(), [FIRST]);

    menu.have_these_pads(&[A, C]);
    next.keep_the_players_of(&menu);
    next.ask_for_players(player(4));
    leans(&mut next, C, 1.0);

    let input = next.since_the_last_frame();

    assert_eq!(input.players(), [FIRST, player(2), player(3)]);
    assert_eq!(goes(input.of(player(3))), 1.0);
    assert!(input.has_lost_a_pad(player(2)));
    assert!(!input.has_lost_a_pad(FIRST));
}

#[test]
fn the_first_keeps_to_the_keyboard_while_the_only_pad_leads_the_second() {
    let mut controls = for_players(2);
    let two = player(2);

    controls.first_keeps_to_the_keyboard(true);
    presses(&mut controls, A);

    let joins = controls.since_the_last_frame();

    lets_go(&mut controls, A);
    controls.since_the_last_frame();
    presses(&mut controls, A);
    leans(&mut controls, A, 1.0);

    let led = controls.since_the_last_frame();

    controls.hear(&Event::Key {
        key: Key::Space,
        press: Press::Pressed,
    });

    let typed = controls.since_the_last_frame();

    assert_eq!(joins.players(), [FIRST, two]);
    assert!(!joins.of(FIRST).pressed("hop"));
    assert!(led.of(two).pressed("hop") && !led.of(FIRST).held("hop"));
    assert_eq!([goes(led.of(FIRST)), goes(led.of(two))], [0.0, 1.0]);
    assert!(typed.of(FIRST).pressed("hop") && !typed.of(two).pressed("hop"));
}

#[test]
fn a_pad_the_first_had_is_let_go_and_joins_once_they_keep_to_the_keyboard() {
    let mut controls = played_with(&[A]);
    let two = player(2);

    leans(&mut controls, A, 1.0);

    let had = controls.since_the_last_frame();

    controls.first_keeps_to_the_keyboard(true);

    let let_go = controls.since_the_last_frame();

    taps(&mut controls, A);

    let joined = controls.since_the_last_frame();

    controls.send_away(two);
    controls.first_keeps_to_the_keyboard(false);
    taps(&mut controls, A);

    let has_it_again = controls.since_the_last_frame();

    assert_eq!(goes(had.of(FIRST)), 1.0);
    assert_eq!(goes(let_go.of(FIRST)), 0.0);
    assert!(!let_go.has_lost_a_pad(FIRST));
    assert_eq!(joined.players(), [FIRST, two]);
    assert_eq!(has_it_again.players(), [FIRST]);
    assert_eq!(goes(has_it_again.of(FIRST)), 1.0);
}

#[test]
fn what_a_person_says_of_the_keyboard_stands_over_what_the_game_asks() {
    let joins = |asked: bool, said: Option<bool>| {
        let mut controls = bound();

        presses(&mut controls, A);
        lets_go(&mut controls, A);
        controls.first_keeps_to_the_keyboard(asked);
        controls.a_person_keeps_the_first_to_the_keyboard(said);
        controls.ask_for_players(player(2));
        taps(&mut controls, A);

        controls.since_the_last_frame().players().len() == 2
    };

    assert!(joins(true, None) && !joins(false, None));
    assert!(joins(false, Some(true)) && !joins(true, Some(false)));
}

#[test]
fn the_next_game_has_its_own_word_on_who_keeps_to_the_keyboard() {
    let before = played_with(&[A]);
    let mut next = bound();

    next.first_keeps_to_the_keyboard(true);
    next.keep_the_players_of(&before);
    next.ask_for_players(player(2));
    taps(&mut next, A);

    assert_eq!(next.since_the_last_frame().players(), [FIRST, player(2)]);
}

#[test]
fn a_context_heard_by_one_player_is_heard_by_no_other() {
    let mut controls = played_with(&[A, B]);
    let two = player(2);

    controls.leave("driving");
    controls.enter_for("driving", &[two].into());
    controls.enter_for("menu", &[FIRST].into());
    presses(&mut controls, A);
    presses(&mut controls, B);

    let apart = controls.since_the_last_frame();

    controls.enter_for("driving", &[FIRST, two].into());

    let widened = controls.since_the_last_frame();

    controls.enter_for("driving", &[FIRST].into());

    let narrowed = controls.since_the_last_frame();

    controls.enter_for("driving", &[].into());

    assert!(apart.of(two).pressed("hop") && !apart.of(two).held("choose"));
    assert!(apart.of(FIRST).pressed("choose") && !apart.of(FIRST).held("hop"));
    assert!(apart.pressed("choose") && !apart.held("hop"));
    assert!(widened.of(two).held("hop") && !widened.of(FIRST).held("hop"));
    assert!(narrowed.of(two).released("hop") && !narrowed.of(two).held("hop"));
    assert!(!controls.is_in("driving"));
}

#[test]
fn what_a_menu_takes_it_takes_from_everyone_and_nobody_hops_as_it_closes() {
    let mut controls = played_with(&[A, B]);
    let two = player(2);

    controls.enter("menu");
    presses(&mut controls, B);

    let open = controls.since_the_last_frame();

    controls.leave("menu");

    let closed = controls.since_the_last_frame();

    taps(&mut controls, B);
    presses(&mut controls, B);

    let again = controls.since_the_last_frame();

    assert!(open.pressed("choose") && open.of(two).pressed("choose"));
    assert!(!open.of(two).held("hop") && !closed.of(two).held("hop"));
    assert!(again.of(two).pressed("hop"));
}

#[test]
fn a_window_that_is_no_longer_heard_lets_everybody_go_and_nobody_leaves() {
    let mut controls = played_with(&[A, B]);

    leans(&mut controls, A, 1.0);
    leans(&mut controls, B, 1.0);
    controls.since_the_last_frame();
    controls.hear(&Event::Focused(false));

    let away = controls.since_the_last_frame();

    assert_eq!(away.players(), [FIRST, player(2)]);
    assert!(
        away.players()
            .iter()
            .all(|player| goes(away.of(*player)) == 0.0)
    );
}

#[test]
fn however_many_pads_come_and_go_nothing_is_kept_of_them() {
    let mut controls = for_players(8);

    for pad in (1..10_000).map(PadId) {
        presses(&mut controls, pad);

        if pad.0 % 3 == 0 {
            controls.hear(&Event::PadGone { pad });
            lets_go(&mut controls, pad);
        }
    }

    let input = controls.since_the_last_frame();

    assert!(controls.pads.len() <= MOST_PADS);
    assert!(input.players().len() <= 8);
    assert_eq!(Player::numbered(0), None);
    assert_eq!(Player::numbered(9), None);
}
