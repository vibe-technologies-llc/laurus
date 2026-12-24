use std::time::Duration;

use glam::DVec3;
use laurus_net::Conditions;
use laurus_scene::Tide;
use laurus_script::{Said, Telling, Told};

use super::{
    middle::FAR_OFF,
    played::{Played, begun, entity, floor, someone},
};
use crate::{
    game::Game,
    jolts::{Jolts, as_it_is_shaken, tests::seen_from},
};

const FRAMES_A_SECOND: [u32; 3] = [30, 60, 144];
const JOLTS: &str = r#"
fn told(what, with_it) {
    if what == "blast" { jolt(0.8, vec(3, 1.6, 0), 30.0); }
    if what == "shot" { jolt(0.2); }
}
"#;
const NEAR_IT: DVec3 = DVec3::new(3.0, 1.6, 1.0);
const FAR_FROM_IT: DVec3 = DVec3::new(90.0, 1.6, 0.0);

fn two_who_may_be_jolted(frames: u32, network: Conditions) -> Played {
    let game = || {
        let entities = [floor()]
            .into_iter()
            .chain(someone(1, [0.0; 3]))
            .chain(someone(2, [3.0, 0.0, 0.0]));

        begun(entities, JOLTS)
    };

    let mut played = Played::by(game(), game(), network).at_frames_a_second(frames);

    played.is_seated();
    played
}

fn is_told(game: &mut Game, what: &str) {
    let to = entity(game, "game").expect("known");

    game.world.resource_mut::<Told>().0.push(Telling {
        to,
        what: what.to_owned(),
        with_it: Said::Nothing,
    });
}

fn when_those_felt_began(game: &Game) -> Vec<f64> {
    let tide = game.world.resource::<Tide>();

    game.world.resource::<Jolts>().when_those_felt_began(tide)
}

fn felt(game: &Game) -> usize {
    when_those_felt_began(game).len()
}

fn is_shaken(game: &Game, at: DVec3) -> bool {
    let steady = seen_from(at);

    as_it_is_shaken(&game.world, steady) != steady
}

fn most_felt_there(played: &mut Played, milliseconds: u64) -> usize {
    let ends = played.middle.now() + Duration::from_millis(milliseconds);
    let mut most = 0;

    while played.middle.now() < ends {
        played.frame();
        most = most.max(felt(&played.guest));
    }

    most
}

fn all_felt_there(played: &mut Played, milliseconds: u64) -> usize {
    let ends = played.middle.now() + Duration::from_millis(milliseconds);
    let mut felt: Vec<(f64, usize)> = Vec::new();

    while played.middle.now() < ends {
        played.frame();

        let began = when_those_felt_began(&played.guest);

        for at in &began {
            let together = began.iter().filter(|other| *other == at).count();

            match felt.iter_mut().find(|(known, _)| known == at) {
                Some((_, most)) => *most = together.max(*most),
                None => felt.push((*at, together)),
            }
        }
    }

    felt.iter().map(|(_, most)| most).sum()
}

#[test]
fn a_jolt_a_script_makes_on_the_host_alone_is_felt_by_who_joined_as_near_as_they_stand() {
    for frames in FRAMES_A_SECOND {
        let mut played = two_who_may_be_jolted(frames, FAR_OFF);

        is_told(&mut played.host, "blast");

        assert!(played.until(|played| is_shaken(&played.guest, NEAR_IT)));
        assert!(!is_shaken(&played.guest, FAR_FROM_IT));
        assert_eq!(felt(&played.guest), 1);

        played.milliseconds(1500);

        assert_eq!(felt(&played.guest), 0);
        assert!(!is_shaken(&played.guest, NEAR_IT));
    }
}

#[test]
fn a_jolt_the_scripts_of_both_make_is_felt_once_by_who_joined_whichever_made_it_first() {
    for frames in FRAMES_A_SECOND {
        for guest_leads in [true, false] {
            let mut played = two_who_may_be_jolted(frames, FAR_OFF);

            let (first, then) = if guest_leads {
                (&mut played.guest, &mut played.host)
            } else {
                (&mut played.host, &mut played.guest)
            };

            is_told(first, "blast");

            if guest_leads {
                is_told(then, "blast");
            }

            let mut most = most_felt_there(&mut played, 500);

            if !guest_leads {
                is_told(&mut played.guest, "blast");
            }

            most = most.max(most_felt_there(&mut played, 1200));

            assert_eq!(most, 1, "{frames} {guest_leads}");
        }
    }
}

#[test]
fn as_many_jolts_as_the_host_makes_are_felt_where_some_are_made_by_both() {
    let mut played = two_who_may_be_jolted(60, FAR_OFF);

    for _ in 0..3 {
        is_told(&mut played.host, "shot");
    }

    is_told(&mut played.guest, "shot");

    assert_eq!(all_felt_there(&mut played, 2000), 3);
}

#[test]
fn a_jolt_a_script_of_who_joined_makes_alone_stays_theirs() {
    let mut played = two_who_may_be_jolted(60, FAR_OFF);

    is_told(&mut played.guest, "blast");
    played.milliseconds(100);

    assert_eq!(felt(&played.guest), 1);

    played.milliseconds(300);

    assert_eq!(felt(&played.host), 0);
}
