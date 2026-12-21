use std::time::Duration;

use glam::{DVec3, Vec3};
use laurus_platform::{Event, Key, PadButton, PadId, Press};
use laurus_render::View;
use laurus_scene::{Clock, Place};

use super::{
    seat_of,
    tests::{
        A_SIXTIETH, BESIDE_IT, IN_IT, MOST_STEPS_OF_A_FRAME, STEPS_TAPED, asked_of_a_step, begun,
        entity, place, played, tap,
    },
};
use crate::{
    behind::ViewsBehind,
    game::{Bound, Game, Taped},
    stage::watched,
};

const A_WALL_BEHIND: &str = r#"
[entities.wall]
place.at = [0.0, 2.0, 3.0]
solid.size = [10.0, 4.0, 0.5]
"#;
const THE_FACE_OF_THE_WALL: f64 = 2.75;

fn seen(game: &Game) -> View {
    watched(&game.world).expect("someone is watched")
}

fn from_behind(game: &mut Game) {
    game.world.resource_mut::<ViewsBehind>().0 = true;
}

fn car_at(game: &Game) -> DVec3 {
    DVec3::from(place(game, "car").at)
}

#[test]
fn a_view_behind_is_chosen_by_a_key_or_a_pad_button_and_kept_through_getting_out_and_in() {
    let mut game = begun(BESIDE_IT);

    let someone = entity(&game, "someone");

    game.advance(A_SIXTIETH);
    tap(&mut game, Key::KeyE);
    played(&mut game, 60);

    let from_the_seat = seen(&game).position.distance(car_at(&game));

    tap(&mut game, Key::KeyV);

    let behind = seen(&game).position - car_at(&game);

    assert!(from_the_seat < 1.5, "{from_the_seat}");
    assert!(behind.z > 5.0 && behind.y > 1.5, "{behind}");

    tap(&mut game, Key::KeyE);

    assert_eq!(seat_of(&game.world, someone), None);
    assert!(seen(&game).position.distance(car_at(&game)) < 3.0);

    tap(&mut game, Key::KeyE);

    assert!((seen(&game).position - car_at(&game)).z > 5.0);

    let pad = PadId(1);

    for press in [Press::Pressed, Press::Released] {
        game.world
            .resource_mut::<Bound>()
            .0
            .hear(&Event::PadButton {
                pad,
                button: PadButton::RightStick,
                press,
            });
        game.advance(A_SIXTIETH);
    }

    assert!(!game.world.resource::<ViewsBehind>().0);
    assert!(seen(&game).position.distance(car_at(&game)) < 1.5);
}

struct Followed {
    off: Vec<DVec3>,
    ahead: Vec<Vec3>,
    last: DVec3,
}

fn followed_at(frames_a_second: u64) -> Followed {
    let mut game = begun(IN_IT);
    let passed = Duration::from_nanos(1_000_000_000 / frames_a_second);
    let car = entity(&game, "car");

    from_behind(&mut game);

    let mut followed = Followed {
        off: Vec::new(),
        ahead: Vec::new(),
        last: DVec3::ZERO,
    };

    while game.world.resource::<Clock>().steps < STEPS_TAPED {
        let taken = game.world.resource::<Clock>().steps;

        game.replay(&Taped {
            passed,
            steps: (taken..taken + MOST_STEPS_OF_A_FRAME as u64)
                .map(asked_of_a_step)
                .collect(),
            ..Taped::default()
        });

        let shown = *game
            .world
            .get::<laurus_scene::Standing>(car)
            .expect("it stands");
        let view = seen(&game);

        followed.off.push(view.position - shown.at);
        followed.ahead.push(shown.toward(Vec3::NEG_Z));
        followed.last = view.position - shown.at;
    }

    followed
}

#[test]
fn the_view_stays_behind_a_car_through_turns_alike_at_thirty_and_at_a_hundred_and_forty_four_frames()
 {
    let slow = followed_at(30);
    let fast = followed_at(144);

    for (followed, most_a_frame) in [(&slow, 0.4), (&fast, 0.1)] {
        for (off, ahead) in followed.off.iter().zip(&followed.ahead) {
            let level = off.with_y(0.0);
            let behind = -ahead.as_dvec3().with_y(0.0).normalize();

            assert!((4.5..7.0).contains(&level.length()), "{off}");
            assert!(level.normalize().dot(behind) > 0.9, "{off} {ahead}");
            assert!((1.5..3.5).contains(&off.y), "{off}");
        }

        for two in followed.off.windows(2) {
            assert!(two[0].distance(two[1]) < most_a_frame, "{two:?}");
        }
    }

    assert!(
        slow.last.distance(fast.last) < 0.25,
        "{} {}",
        slow.last,
        fast.last
    );
}

#[test]
fn a_view_behind_a_car_backed_against_a_wall_stays_on_this_side_of_it() {
    let mut open = begun(IN_IT);
    let mut walled = begun(&format!("{IN_IT}{A_WALL_BEHIND}"));

    for game in [&mut open, &mut walled] {
        from_behind(game);
        played(game, 60);
    }

    assert!(seen(&open).position.z > 5.0, "{}", seen(&open).position);

    let kept = seen(&walled).position;

    assert!(kept.z <= THE_FACE_OF_THE_WALL - 0.24, "{kept}");
    assert!(kept.z > 1.0, "{kept}");
}

#[test]
fn looking_around_turns_the_view_behind_about_the_car_and_never_past_how_high_it_goes() {
    let mut game = begun(IN_IT);

    let eyes = entity(&game, "eyes");

    from_behind(&mut game);
    played(&mut game, 30);

    game.world.get_mut::<Place>(eyes).expect("placed").bearing = 90.0;
    played(&mut game, 1);

    let beside = seen(&game).position - car_at(&game);

    assert!(beside.x < -5.0 && beside.z.abs() < 1.0, "{beside}");

    game.world.get_mut::<Place>(eyes).expect("placed").pitch = 89.0;
    played(&mut game, 1);

    assert!(seen(&game).position.y > 0.5, "{}", seen(&game).position);
}
