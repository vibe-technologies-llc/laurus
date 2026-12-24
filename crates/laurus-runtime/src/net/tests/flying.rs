use std::time::Duration;

use glam::{DVec3, Vec3};
use laurus_physics::{Body, Solid};
use laurus_platform::{Key as Pressed, Press};
use laurus_render::{Exposure, Grading, Lens, Shutter, View};
use laurus_scene::Written;

use super::{
    middle::FAR_OFF,
    played::{Played, at, begun, entity, floor, id, place, presses, someone},
};
use crate::{
    game::{Bound, Game, Seat},
    person::{nobody_flies, stands_where_one_flew},
    regions::LooksFrom,
};

fn two_who_may_fly() -> Played {
    let entities = || {
        [floor()]
            .into_iter()
            .chain(someone(1, [0.0; 3]))
            .chain(someone(2, [3.0, 0.0, 0.0]))
            .chain([(
                id("crate"),
                Written::default()
                    .with(&at([900.0, 0.5, 0.0]))
                    .with(&Solid::default())
                    .with(&Body::default()),
            )])
    };
    let mut played = Played::by(begun(entities(), ""), begun(entities(), ""), FAR_OFF);

    played.is_seated();
    played
}

fn taps_f(played: &mut Played) {
    presses(&mut played.guest, Pressed::KeyF, Press::Pressed);
    played.frame();
    presses(&mut played.guest, Pressed::KeyF, Press::Released);
}

fn takes_off(played: &mut Played, to: DVec3) {
    taps_f(played);

    assert_eq!(played.guest.world.resource::<Seat>().watches, None);

    played
        .guest
        .world
        .insert_resource(LooksFrom::WhoIsWatchedOr(to));
}

fn lands(played: &mut Played, at: DVec3) {
    taps_f(played);

    let eyes = played.guest.world.resource::<Seat>().watches;

    assert_eq!(eyes, entity(&played.guest, "eyes-2"));

    stands_where_one_flew(
        &mut played.guest.world,
        eyes.expect("eyes"),
        &View {
            position: at,
            toward: Vec3::X,
            up: Vec3::Y,
            vertical_field: 1.0,
            exposure: Exposure::Metered { brighter: 0.0 },
            white: None,
            flat: None,
            grade: Grading::NONE,
            lens: Lens::NONE,
            shutter: Shutter::NONE,
        },
    );
}

#[test]
fn who_joined_flies_sees_what_is_there_and_stands_where_they_land_at_once_and_on_the_host() {
    let mut played = two_who_may_fly();

    let from = place(&played.host, "someone-2");

    assert!(entity(&played.guest, "crate").is_none());

    takes_off(&mut played, DVec3::new(880.0, 20.0, 0.0));

    assert!(played.until(|played| entity(&played.guest, "crate").is_some()));
    assert!(place(&played.guest, "someone-2").distance(from) < 1e-3);
    assert!(place(&played.host, "someone-2").distance(from) < 1e-3);

    lands(&mut played, DVec3::new(880.0, 1.6, 4.0));
    played.frame();

    assert!(place(&played.guest, "someone-2").distance(DVec3::new(880.0, 0.0, 4.0)) < 0.05);
    assert!(place(&played.host, "someone-2").distance(from) < 1e-3);

    presses(&mut played.guest, Pressed::KeyW, Press::Pressed);

    for _ in 0..60 {
        played.frame();

        assert!(place(&played.guest, "someone-2").x > 879.9);
    }

    presses(&mut played.guest, Pressed::KeyW, Press::Released);
    played.frames(90);

    let [here, there] = [&played.guest, &played.host].map(|game| place(game, "someone-2"));

    assert!(there.x > 881.0, "{there}");
    assert!(here.distance(there) < 2e-3, "{here} {there}");
    assert!(entity(&played.guest, "crate").is_some());
}

#[test]
fn who_lands_while_all_is_lost_on_the_way_stands_there_on_the_host_once_it_is_not() {
    for takes_off_unheard in [false, true] {
        let mut played = two_who_may_fly();
        let ahead = DVec3::new(60.0, 1.6, 4.0);
        let is_there = |game: &Game| place(game, "someone-2").distance(ahead) < 2.0;

        if !takes_off_unheard {
            takes_off(&mut played, ahead);
            played.frames(60);
        }

        played.meets_an_outage(FAR_OFF, Duration::from_millis(400), |played| {
            if takes_off_unheard {
                takes_off(played, ahead);
                played.frames(8);
            }

            lands(played, ahead);
        });

        for _ in 0..90 {
            played.frame();

            assert!(is_there(&played.guest), "{takes_off_unheard}");
        }

        let [here, there] = [&played.guest, &played.host].map(|game| place(game, "someone-2"));

        assert!(is_there(&played.host), "{takes_off_unheard} {there}");
        assert!(here.distance(there) < 2e-3, "{here} {there}");
    }
}

#[test]
fn where_the_host_lets_nobody_fly_who_joined_lands_where_they_stood() {
    let mut played = two_who_may_fly();

    let from = place(&played.host, "someone-2");

    nobody_flies(&mut played.host.world.resource_mut::<Bound>().0);
    takes_off(&mut played, DVec3::new(880.0, 20.0, 0.0));
    played.frames(60);

    assert!(entity(&played.guest, "crate").is_none());

    lands(&mut played, DVec3::new(100.0, 1.6, 4.0));
    played.frames(90);

    for game in [&played.guest, &played.host] {
        assert!(place(game, "someone-2").distance(from) < 2e-3);
    }
}
