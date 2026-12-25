use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::Mut};
use glam::DVec3;
use laurus_physics::{Solid, Walker};
use laurus_scene::{Id, Known, Place, Resting, Written};

use super::{A_TWENTIETH, EARS, FRAMES_OF_A_TWENTIETH, Room, at, ringing};
use crate::{
    cutscenes::Rollings,
    person::Person,
    sound::{
        Sound,
        ears::{HasEars, ears_of},
        ring::Ring,
    },
};

fn entity(room: &Room, name: &str) -> Entity {
    room.game
        .world
        .resource::<Known>()
        .entity(&Id::new(name).expect("an id"))
        .expect("an entity")
}

fn going_on(sound: Sound) -> Sound {
    Sound {
        loops: true,
        ..sound
    }
}

fn mixed(room: &mut Room) -> Vec<f32> {
    let mut samples = vec![0.0; FRAMES_OF_A_TWENTIETH * 2];

    room.game.advance(A_TWENTIETH);

    let ears = ears_of(&mut room.game.world, EARS);

    room.sounds.hear(
        &mut room.game.world,
        Some(&mut room.desk),
        (&ears, 1.0),
        &[],
        A_TWENTIETH,
    );
    room.mixer.fill(&mut samples);
    samples
}

fn settled_samples(room: &mut Room) -> Vec<f32> {
    mixed(room);
    mixed(room);
    mixed(room)
}

fn strength(samples: &[f32]) -> f32 {
    (samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32).sqrt()
}

fn each_ear(samples: &[f32]) -> [f32; 2] {
    [0, 1].map(|ear| {
        let of_one: Vec<f32> = samples.iter().skip(ear).step_by(2).copied().collect();

        strength(&of_one)
    })
}

fn facing(at: [f64; 3], bearing: f32, turned: &str) -> Written {
    Written::default()
        .with(&Place {
            at,
            bearing,
            ..Place::default()
        })
        .with(&HasEars {
            turned: turned.to_owned(),
        })
}

fn heard_from(sound: Sound, metres: f64) -> f32 {
    let mut room = Room::with([("bell", at([0.0, 0.0, -metres]).with(&going_on(sound)))]);

    strength(&settled_samples(&mut room))
}

#[test]
fn ears_turned_by_themselves_hear_at_the_left_what_is_at_their_left() {
    let heard = |turned: &str| {
        let mut room = Room::with([
            ("bell", at([-3.0, 0.0, 0.0]).with(&going_on(ringing()))),
            ("ears", facing([0.0; 3], 180.0, turned)),
        ]);

        each_ear(&settled_samples(&mut room))
    };

    let [left, right] = heard("view");
    let [turned_left, turned_right] = heard("itself");

    assert!(left > 1.5 * right, "{left} {right}");
    assert!(
        turned_right > 1.5 * turned_left,
        "{turned_left} {turned_right}"
    );
}

#[test]
fn what_is_heard_is_heard_from_the_place_of_the_ears() {
    let heard = |ears: Option<Written>| {
        let bell = at([0.0, 0.0, -20.0]).with(&going_on(ringing()));
        let entities = [("bell", bell)]
            .into_iter()
            .chain(ears.map(|ears| ("ears", ears)));
        let mut room = Room::with(entities);

        strength(&settled_samples(&mut room))
    };

    let from_the_view = heard(None);
    let from_beside_it = heard(Some(facing([0.0, 0.0, -19.0], 0.0, "view")));

    assert!(
        from_beside_it > 10.0 * from_the_view,
        "{from_beside_it} {from_the_view}"
    );
}

#[test]
fn ears_that_are_hidden_or_at_rest_leave_the_view_to_the_sample() {
    let samples = |ears: Option<Written>| {
        let bell = at([0.0, 0.0, -4.0]).with(&going_on(ringing()));
        let entities = [("bell", bell)]
            .into_iter()
            .chain(ears.map(|ears| ("ears", ears)));
        let mut room = Room::with(entities);

        settled_samples(&mut room)
    };
    let away = || facing([0.0, 0.0, -3.0], 0.0, "view");

    let plain = samples(None);

    assert_eq!(samples(Some(away().with(&Resting { rests: true }))), plain);
    assert_ne!(samples(Some(away())), plain);
}

#[test]
fn the_ears_of_whom_this_screen_plays_come_first_and_a_led_camera_before_all() {
    let person = |player: u32| {
        Written::default().with(&Walker::default()).with(&Person {
            player,
            ..Person::default()
        })
    };
    let mut room = Room::with([
        ("aside", facing([1.0, 0.0, 0.0], 0.0, "view")),
        ("other", person(2)),
        ("own", person(1)),
        ("zz-own-ears", facing([7.0, 0.0, 0.0], 0.0, "view")),
    ]);

    mixed(&mut room);

    let heard_at = |room: &mut Room| ears_of(&mut room.game.world, EARS).at;

    assert_eq!(heard_at(&mut room), DVec3::X);

    let (own, ears) = (entity(&room, "own"), entity(&room, "zz-own-ears"));

    room.game.world.entity_mut(ears).insert(ChildOf(own));
    mixed(&mut room);

    let under_own = heard_at(&mut room);

    assert!(under_own.distance(DVec3::X) > 1.0, "{under_own}");

    room.game.world.resource_mut::<Rollings>().films_from = Some(DVec3::Y);

    assert_eq!(heard_at(&mut room), EARS.at);
}

#[test]
fn a_sound_falls_naturally_until_the_last_fifth_of_how_far_it_carries() {
    let carrying = Sound {
        carries: Some(100.0),
        ..ringing()
    };

    let share = |metres: f64| heard_from(carrying.clone(), metres) / heard_from(ringing(), metres);

    assert!((share(50.0) - 1.0).abs() < 1e-3, "{}", share(50.0));
    assert!((share(80.0) - 1.0).abs() < 1e-3, "{}", share(80.0));
    assert!((share(90.0) - 0.5).abs() < 0.02, "{}", share(90.0));
    assert!(share(99.0) < 0.02, "{}", share(99.0));
    assert!(heard_from(carrying.clone(), 99.99) < 1e-4);
    assert!(heard_from(carrying.clone(), 100.0) == 0.0);
    assert!(heard_from(carrying, 150.0) == 0.0);
}

#[test]
fn a_sound_that_falls_evenly_is_whole_as_far_as_across_and_straight_to_nothing() {
    let evenly = Sound {
        carries: Some(21.0),
        falls: "evenly".to_owned(),
        across: 1.0,
        ..ringing()
    };

    let whole = heard_from(evenly.clone(), 1.0);
    let at_a_quarter = heard_from(evenly.clone(), 6.0);
    let at_a_half = heard_from(evenly.clone(), 11.0);

    assert!((whole / heard_from(ringing(), 1.0) - 1.0).abs() < 0.05);
    assert!((at_a_quarter / whole - 0.75).abs() < 0.05);
    assert!((at_a_half / whole - 0.5).abs() < 0.05);
    assert!(heard_from(evenly, 21.0) == 0.0);
}

#[test]
fn what_is_said_of_no_carrying_changes_no_sample() {
    let samples = |sound: Sound| {
        let mut room = Room::with([("bell", at([0.0, 0.0, -4.0]).with(&going_on(sound)))]);

        settled_samples(&mut room)
    };
    let unsaid = samples(ringing());

    assert!(strength(&unsaid) > 0.01);
    assert_eq!(
        samples(Sound {
            falls: "evenly".to_owned(),
            ..ringing()
        }),
        unsaid
    );
    assert_eq!(
        samples(Sound {
            carries: Some(1000.0),
            ..ringing()
        }),
        unsaid
    );
}

#[test]
fn a_sound_past_how_far_it_carries_takes_no_voice_and_goes_on_in_time() {
    let far = Sound {
        carries: Some(5.0),
        ..ringing()
    };
    let mut room = Room::with([("bell", at([0.0, 0.0, -30.0]).with(&far))]);

    mixed(&mut room);

    let bell = entity(&room, "bell");

    assert!(room.sounds.playing[&bell].voice.is_none());

    for _ in 0..12 {
        mixed(&mut room);
    }

    assert!(!room.sound("bell").plays);
}

#[test]
fn a_sound_that_passes_by_without_its_pitch_keeps_it_as_it_nears() {
    let goes_as = |passes_by: bool| {
        let sound = going_on(Sound {
            passes_by,
            ..ringing()
        });
        let mut room = Room::with([("bell", at([0.0, 0.0, -60.0]).with(&sound))]);

        mixed(&mut room);

        let bell = entity(&room, "bell");

        for step in 1..8 {
            let mut place: Mut<'_, Place> = room.game.world.get_mut(bell).expect("a place");

            place.at = [0.0, 0.0, -60.0 + 3.0 * f64::from(step)];
            mixed(&mut room);
        }

        room.sounds.playing[&bell].goes
    };

    assert!(goes_as(true) > 1.05, "{}", goes_as(true));
    assert!((goes_as(false) - 1.0).abs() < 1e-9, "{}", goes_as(false));
}

fn walls() -> impl Iterator<Item = (&'static str, Written)> {
    [
        ("floor", [0.0, -2.25, 0.0], [10.0, 0.5, 8.0]),
        ("ceiling", [0.0, 2.25, 0.0], [10.0, 0.5, 8.0]),
        ("west", [-5.25, 0.0, 0.0], [0.5, 4.0, 8.0]),
        ("east", [5.25, 0.0, 0.0], [0.5, 4.0, 8.0]),
        ("north", [0.0, 0.0, -4.25], [10.0, 4.0, 0.5]),
        ("south", [0.0, 0.0, 4.25], [10.0, 4.0, 0.5]),
    ]
    .into_iter()
    .map(|(name, middle, size)| {
        let wall = at(middle).with(&Solid {
            size,
            sounds_like: "wood".to_owned(),
            ..Solid::default()
        });

        (name, wall)
    })
}

fn a_ring(rings: f32) -> Ring {
    Ring {
        rings,
        size: [8.0, 3.0, 6.0],
        ..Ring::default()
    }
}

fn tail_of(ring: Option<Ring>) -> (f32, f32) {
    let bell = at([2.0, 0.0, -1.0]).with(&ringing());
    let ring = ring.map(|ring| ("ring", at([0.0; 3]).with(&ring)));

    let mut room = Room::with(walls().chain([("bell", bell)]).chain(ring));

    let blocks: Vec<f32> = (0..36).map(|_| strength(&mixed(&mut room))).collect();
    let window = |from: usize| strength(&blocks[from..from + 4]);

    (window(16), window(26))
}

fn decibels_dropped((early, late): (f32, f32)) -> f32 {
    20.0 * (early / late).log10()
}

#[test]
fn a_ring_makes_the_place_ring_longer_shorter_or_not_at_all() {
    let as_the_solids_say = decibels_dropped(tail_of(None));
    let half = decibels_dropped(tail_of(Some(a_ring(0.5))));
    let double = decibels_dropped(tail_of(Some(a_ring(2.0))));
    let (none, _) = tail_of(Some(a_ring(0.0)));

    assert!(
        (half / as_the_solids_say - 2.0).abs() < 0.4,
        "{half} {as_the_solids_say}"
    );
    assert!(
        (double / as_the_solids_say - 0.5).abs() < 0.1,
        "{double} {as_the_solids_say}"
    );
    assert!(none < 1e-5, "{none}");
}

#[test]
fn a_ring_that_does_not_hold_the_ears_changes_no_sample() {
    let samples = |ring: Option<Written>| {
        let bell = at([2.0, 0.0, -1.0]).with(&going_on(ringing()));
        let ring = ring.map(|ring| ("ring", ring));

        let mut room = Room::with(walls().chain([("bell", bell)]).chain(ring));

        (0..6).flat_map(|_| mixed(&mut room)).collect::<Vec<f32>>()
    };

    assert_eq!(
        samples(Some(at([50.0, 0.0, 0.0]).with(&a_ring(3.0)))),
        samples(None)
    );
    assert_ne!(
        samples(Some(at([0.0; 3]).with(&a_ring(3.0)))),
        samples(None)
    );
}
