use std::time::Duration;

use glam::DVec3;
use laurus_scene::Tide;
use laurus_script::{Said, Telling, Told};

use super::{
    middle::Weather,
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

fn two_who_may_be_jolted(frames: u32, weather: Weather) -> Played {
    let game = || {
        let entities = [floor()]
            .into_iter()
            .chain(someone(1, [0.0; 3]))
            .chain(someone(2, [3.0, 0.0, 0.0]));

        begun(entities, JOLTS)
    };

    let mut played = Played::by(game(), game(), weather).at_frames_a_second(frames);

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

fn felt(game: &Game) -> usize {
    let tide = game.world.resource::<Tide>();

    game.world.resource::<Jolts>().felt_at(tide)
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

#[test]
fn a_jolt_a_script_makes_on_the_host_alone_is_felt_by_who_joined_as_near_as_they_stand() {
    for frames in FRAMES_A_SECOND {
        let mut played = two_who_may_be_jolted(frames, Weather::FAR_OFF);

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
            let mut played = two_who_may_be_jolted(frames, Weather::FAR_OFF);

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
    let mut played = two_who_may_be_jolted(60, Weather::FAR_OFF);

    for _ in 0..3 {
        is_told(&mut played.host, "shot");
    }

    is_told(&mut played.guest, "shot");

    assert_eq!(most_felt_there(&mut played, 600), 3);
}

#[test]
fn a_jolt_a_script_of_who_joined_makes_alone_stays_theirs() {
    let mut played = two_who_may_be_jolted(60, Weather::FAR_OFF);

    is_told(&mut played.guest, "blast");
    played.milliseconds(100);

    assert_eq!(felt(&played.guest), 1);

    played.milliseconds(300);

    assert_eq!(felt(&played.host), 0);
}
