use glam::DVec3;
use laurus_physics::{OnARope, Walking};
use laurus_platform::{Event, Key as Pressed, Position, Press};
use laurus_scene::{Id, Place, Written};

use super::{
    middle::{FAIR, FOUL},
    played::{Played, at, begun, entity, floor, id, place, presses, shown, someone},
};
use crate::{
    cables::Cable,
    game::{Bound, Game},
};

const FRAMES_A_SECOND: [u32; 3] = [30, 60, 144];
const PARTS_OF_A_FRAME: usize = 8;

fn a_rope(name: &str, from: [f64; 3]) -> (Id, Written) {
    (
        id(name),
        Written::default().with(&at(from)).with(&Cable {
            length: Some(5.0),
            is_climbed: true,
            ..Cable::default()
        }),
    )
}

fn a_world() -> Game {
    begun(
        [
            floor(),
            a_rope("line-1", [0.0, 6.0, -1.0]),
            a_rope("line-2", [6.0, 6.0, -1.0]),
        ]
        .into_iter()
        .chain(someone(1, [0.0; 3]))
        .chain(someone(2, [6.0, 0.0, 0.0])),
        "",
    )
}

fn on_a_rope(game: &Game, who: &str) -> Option<OnARope> {
    let who = entity(game, who)?;

    game.world.get::<Walking>(who)?.on_a_rope()
}

fn holds(game: &Game, who: &str, rope: &str) -> bool {
    on_a_rope(game, who).is_some_and(|on| Some(on.rope) == entity(game, rope))
}

fn off_but_for_the_delay(here: &[DVec3], there: &[DVec3], longest: usize) -> f64 {
    let between = |parts: usize| {
        let share = (parts % PARTS_OF_A_FRAME) as f64 / PARTS_OF_A_FRAME as f64;

        there[parts / PARTS_OF_A_FRAME..]
            .windows(2)
            .map(move |two| two[0].lerp(two[1], share))
    };

    (0..longest * PARTS_OF_A_FRAME)
        .map(|delay| {
            here.iter()
                .zip(between(delay))
                .map(|(here, there)| here.distance(there))
                .fold(0.0, f64::max)
        })
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn who_joined_climbs_the_frame_they_press_and_swings_where_the_host_has_them() {
    for frames in FRAMES_A_SECOND {
        let mut played = Played::by(a_world(), a_world(), FOUL).at_frames_a_second(frames);

        played.is_seated();
        played
            .guest
            .world
            .resource_mut::<Bound>()
            .0
            .hear(&Event::PointerPushed {
                by: Position { x: 0.0, y: -500.0 },
            });
        presses(&mut played.guest, Pressed::KeyW, Press::Pressed);

        while !holds(&played.guest, "someone-2", "line-2") {
            assert!(!holds(&played.host, "someone-2", "line-2"));

            played.frame();
        }

        played.milliseconds(1500);
        presses(&mut played.guest, Pressed::KeyW, Press::Released);
        played.milliseconds(500);

        let mut ways = [Vec::new(), Vec::new()];
        let mut furthest = 0.0_f64;
        let mut was = shown(&played.guest, "someone-2");

        for _ in 0..frames * 3 {
            played.frame();

            let is = shown(&played.guest, "someone-2");

            furthest = furthest.max(is.distance(was));
            was = is;

            for (way, game) in ways.iter_mut().zip([&played.guest, &played.host]) {
                assert!(holds(game, "someone-2", "line-2"), "{frames}");

                way.push(place(game, "someone-2"));
            }
        }

        let [here, there] = &ways;

        let off = off_but_for_the_delay(here, there, frames as usize / 2);
        let fastest = there
            .windows(2)
            .map(|two| two[0].distance(two[1]))
            .fold(0.0, f64::max);

        assert!(off < 0.03, "{frames}: {off}");

        assert!(
            furthest < fastest * 1.3 + 0.01,
            "{frames}: {furthest} {fastest}"
        );
        assert!(here.iter().all(|at| at.y > 0.3), "{}", here[0]);

        presses(&mut played.guest, Pressed::Space, Press::Pressed);
        played.milliseconds(100);
        presses(&mut played.guest, Pressed::Space, Press::Released);
        played.milliseconds(2500);

        let [here, there] = [&played.guest, &played.host].map(|game| place(game, "someone-2"));

        assert_eq!(on_a_rope(&played.guest, "someone-2"), None);
        assert_eq!(on_a_rope(&played.host, "someone-2"), None);
        assert!(here.distance(there) < 0.01, "{frames}: {here} {there}");
    }
}

#[test]
fn who_joined_sees_which_rope_another_climbs_and_where_their_hands_are() {
    let mut played = Played::by(a_world(), a_world(), FAIR);

    played.is_seated();
    presses(&mut played.host, Pressed::KeyW, Press::Pressed);

    assert!(played.until(|played| holds(&played.guest, "someone-1", "line-1")));

    played.milliseconds(1000);
    presses(&mut played.host, Pressed::KeyW, Press::Released);
    played.milliseconds(1000);

    let [here, there] =
        [&played.guest, &played.host].map(|game| on_a_rope(game, "someone-1").expect("a rope"));

    assert!(
        (here.metres - there.metres).abs() < 0.05,
        "{here:?} {there:?}"
    );
    assert!(here.into.distance(there.into) < 1e-3);
    assert_eq!(on_a_rope(&played.guest, "someone-2"), None);

    let someone = entity(&played.host, "someone-1").expect("known");

    played
        .host
        .world
        .get_mut::<Place>(someone)
        .expect("a place")
        .at = [-8.0, 0.0, 0.0];
    presses(&mut played.host, Pressed::Space, Press::Pressed);
    played.milliseconds(100);
    presses(&mut played.host, Pressed::Space, Press::Released);
    played.milliseconds(3000);

    assert_eq!(on_a_rope(&played.host, "someone-1"), None);
    assert_eq!(on_a_rope(&played.guest, "someone-1"), None);

    let [here, there] = [&played.guest, &played.host].map(|game| place(game, "someone-1"));

    assert!(here.distance(there) < 0.01, "{here} {there}");
    assert!(DVec3::Y.dot(here).abs() < 0.1, "{here}");
}
