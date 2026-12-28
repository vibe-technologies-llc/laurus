use laurus_input::{Player, Source};
use laurus_scene::Id;

use super::{Heard, Tape, Unplayable};
use crate::{
    game::{Bound, Game},
    interface::Gesture,
    talkover::SPEAKS,
};

const LEAPS: &str = r#"laurus = "tape"
version = 1

steps = 90
moments = [
    { at = 0, holds = { walk = [0.0, 1.0] } },
    { at = 12, holds = { leap = [1.0, 0.0] }, pushes = { look = [12.5, -0.1] } },
    { at = 14, lets_go = ["leap"] },
]
"#;

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn read(text: &str) -> Result<Tape, Unplayable> {
    Tape::in_text(&format!("laurus = \"tape\"\nversion = 1\n{text}")).expect("a tape")
}

#[test]
fn a_tape_is_read_as_it_was_written_a_moment_a_line() {
    let tape = Tape::in_text(LEAPS)
        .expect("a tape")
        .expect("one that makes sense");

    assert_eq!(tape.steps, 90);
    assert_eq!(tape.moments[&12].pushes["look"], [12.5, -0.1]);
    assert!(tape.moments[&14].lets_go.contains("leap"));
    assert_eq!(tape.written().lines().count(), LEAPS.lines().count());
    assert_eq!(
        Tape::in_text(&tape.written()).expect("a tape").as_ref(),
        Ok(&tape)
    );
}

#[test]
fn a_tape_holds_nothing_of_when_one_spoke_to_the_others() {
    let game = Game::default();
    let heard = Heard::over(&game.world.resource::<Bound>().0);

    assert!(heard.passed_over.contains(SPEAKS));
}

#[test]
fn a_tape_that_makes_no_sense_is_refused_and_says_what_of_it_does_not() {
    for (text, why) in [
        ("", Unplayable::Lasts),
        ("steps = -1", Unplayable::Lasts),
        ("steps = 36001", Unplayable::Lasts),
        ("steps = 1\nmoments = 3", Unplayable::NoMoments),
        ("steps = 1\nmoments = [{ at = 1 }]", Unplayable::Moment(1)),
        (
            "steps = 3\nmoments = [{ at = 1 }, { at = 1 }]",
            Unplayable::Moment(2),
        ),
        (
            "steps = 3\nmoments = [{ at = 1, holds = { leap = [nan, 0] } }]",
            Unplayable::Moment(1),
        ),
        (
            "steps = 3\nmoments = [{ at = 1, holds = { \"Le ap\" = [1, 0] } }]",
            Unplayable::Moment(1),
        ),
        (
            "steps = 3\nmoments = [{ at = 1, jumps = true }]",
            Unplayable::Moment(1),
        ),
        ("steps = 3\npace = 2", Unplayable::More),
    ] {
        assert_eq!(read(text), Err(why), "{text}");
    }

    assert!(Tape::in_text("laurus = \"tape\"\nversion = 2\nsteps = 1").is_err());
    assert!(Tape::in_text("laurus = \"scene\"\nversion = 1\nsteps = 1").is_err());
}

#[test]
fn what_was_picked_of_a_story_is_written_by_hand_and_read_as_it_was_written() {
    let tape = read(
        "steps = 3\nmoments = [{ at = 1, does = [{ goes_on = \"talk\" }, { answers = [\"talk\", \"pays\"] }, { answers = [\"talk\", \"helps\", 2] }] }]",
    )
    .expect("one that makes sense");

    assert_eq!(
        tape.moments[&1].does,
        [
            Gesture::GoesOn(id("talk")),
            Gesture::Answers {
                story: id("talk"),
                answer: id("pays"),
                by: None,
            },
            Gesture::Answers {
                story: id("talk"),
                answer: id("helps"),
                by: Player::numbered(2),
            },
        ]
    );
    assert_eq!(
        Tape::in_text(&tape.written()).expect("a tape").as_ref(),
        Ok(&tape)
    );

    for does in [
        "{ goes_on = 3 }",
        "{ goes_on = \"Not An Id\" }",
        "{ answers = \"talk\" }",
        "{ answers = [\"talk\"] }",
        "{ answers = [\"talk\", \"pays\", 0] }",
        "{ answers = [\"talk\", \"pays\", 900] }",
        "{ answers = [\"talk\", \"pays\", 2, 3] }",
        "{ answers = [\"talk\", \"\"] }",
    ] {
        assert_eq!(
            read(&format!(
                "steps = 1\nmoments = [{{ at = 0, does = [{does}] }}]"
            )),
            Err(Unplayable::Moment(1)),
            "{does}"
        );
    }
}

#[test]
fn a_double_press_and_one_by_the_second_button_are_written_by_hand_and_read_as_written() {
    let tape = read(
        "steps = 3\nmoments = [{ at = 1, does = [{ presses = \"go\" }, { presses_twice = \"go\" }, { presses_second = \"row\" }] }]",
    )
    .expect("one that makes sense");

    assert_eq!(
        tape.moments[&1].does,
        [
            Gesture::Presses(id("go")),
            Gesture::PressesTwice(id("go")),
            Gesture::PressesSecond(id("row")),
        ]
    );
    assert_eq!(
        Tape::in_text(&tape.written()).expect("a tape").as_ref(),
        Ok(&tape)
    );
}

#[test]
fn a_press_bound_is_written_by_hand_and_read_and_written_as_bindings_write_it() {
    let tape = read(
        "steps = 90\nmoments = [{ at = 40, does = [{ binds = \"KeyG\" }, { binds = \"ControlLeft+WheelUp\" }, { gives_up_binding = true }] }]\n",
    )
    .expect("a tape");
    let bound = |name| Gesture::Binds(Source::named(name).expect("a source"));

    assert_eq!(
        tape.moments[&40].does,
        [
            bound("KeyG"),
            bound("ControlLeft+WheelUp"),
            Gesture::GivesUpBinding,
        ]
    );
    assert!(tape.written().contains("binds = \"ControlLeft+WheelUp\""));
    assert!(tape.written().contains("gives_up_binding = true"));
    assert_eq!(Tape::in_text(&tape.written()).expect("a tape"), Ok(tape));
}
