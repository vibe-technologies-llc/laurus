use super::{Heard, Tape, Unplayable};
use crate::{
    game::{Bound, Game},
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
