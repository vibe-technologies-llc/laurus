use std::env;

use super::{
    BYTES_READ_AT_ONCE, OURS, PROFILE_BEGINS, STAMP, STAMP_BEGINS, Stamps, Unrunnable, stamps_in,
    unrunnable_by_its_header,
};
use crate::game::Game;

fn header(kind: u16, machine: u16) -> Vec<u8> {
    let mut header = b"\x7fELF\x02\x01\x01\x00".to_vec();

    header.resize(16, 0);
    header.extend(kind.to_le_bytes());
    header.extend(machine.to_le_bytes());

    header
}

#[test]
fn only_the_header_of_a_program_for_this_processor_is_taken() {
    let here = super::processor_here().expect("a processor known");
    let other = here + 1;
    let mut narrow = header(2, here);

    narrow[4] = 1;

    assert_eq!(unrunnable_by_its_header(&header(2, here)), None);
    assert_eq!(unrunnable_by_its_header(&header(3, here)), None);
    assert_eq!(
        unrunnable_by_its_header(b"a program of some kind, but text"),
        Some(Unrunnable::NoHeader)
    );
    assert_eq!(
        unrunnable_by_its_header(&header(2, here)[..10]),
        Some(Unrunnable::NoHeader)
    );
    assert_eq!(
        unrunnable_by_its_header(&narrow),
        Some(Unrunnable::OfAnotherShape)
    );
    assert_eq!(
        unrunnable_by_its_header(&header(1, here)),
        Some(Unrunnable::NotToBeRun)
    );
    assert_eq!(
        unrunnable_by_its_header(&header(2, other)),
        Some(Unrunnable::ForAnotherProcessor { machine: other })
    );
}

#[test]
fn the_version_of_the_engine_is_found_wherever_it_lies_even_across_two_reads() {
    for before in [
        0,
        BYTES_READ_AT_ONCE - 4,
        BYTES_READ_AT_ONCE,
        3 * BYTES_READ_AT_ONCE - 30,
    ] {
        let mut program = vec![7; before];

        program.extend(STAMP_BEGINS);
        program.extend(b" no version here\x02");
        program.extend(STAMP_BEGINS);
        program.extend(b"9.8.7\x02 and more");

        assert_eq!(
            stamps_in(program.as_slice()).expect("read").engines,
            ["9.8.7"],
            "{before}"
        );
    }

    assert!(
        stamps_in([STAMP_BEGINS, b"1.0"].concat().as_slice())
            .expect("read")
            .engines
            .is_empty()
    );
}

#[test]
fn a_program_that_holds_the_engine_says_which_version_it_is_of() {
    let game = Game::default();
    let this = std::fs::File::open(env::current_exe().expect("this program")).expect("read");

    let Stamps { engines, profiles } = stamps_in(this).expect("read");

    drop(game);

    assert!(engines.iter().any(|engine| engine == OURS), "{engines:?}");
    assert!(["debug", "quick", "release", "profiling"].contains(&env!("PROFILE_IT_IS_BUILT_WITH")));
    assert!(
        profiles
            .iter()
            .any(|profile| profile == env!("PROFILE_IT_IS_BUILT_WITH")),
        "{profiles:?}"
    );
    assert!(STAMP.contains(OURS));
}

#[test]
fn only_a_program_built_by_dev_or_quick_is_said_to_lack_releases_optimisation() {
    let built = |profiles: &[&str]| {
        let program: Vec<u8> = profiles
            .iter()
            .flat_map(|profile| [PROFILE_BEGINS, profile.as_bytes(), b"\x02 "].concat())
            .collect();

        stamps_in(program.as_slice())
            .expect("read")
            .built_without_releases_optimisation()
            .map(str::to_owned)
    };

    assert_eq!(built(&["debug"]).as_deref(), Some("debug"));
    assert_eq!(built(&["quick"]).as_deref(), Some("quick"));
    assert_eq!(built(&["release"]), None);
    assert_eq!(built(&["profiling"]), None);
    assert_eq!(built(&["debug", "release"]), None);
    assert_eq!(built(&[]), None);
}
