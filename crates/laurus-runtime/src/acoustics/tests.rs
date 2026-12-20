use std::time::Duration;

use glam::DVec3;
use laurus_audio::Bands;
use laurus_physics::{Past, Physics, Solid};
use laurus_scene::{Id, Place, Scene, Written};

use super::{bent, passes, room};
use crate::game::Game;

const A_STEP: Duration = Duration::from_millis(50);
const INSIDE: [f64; 3] = [10.0, 4.0, 8.0];
const THICK: f64 = 0.5;

fn slab(at: [f64; 3], size: [f64; 3], sounds_like: &str) -> Written {
    Written::default()
        .with(&Place {
            at,
            ..Place::default()
        })
        .with(&Solid {
            size,
            sounds_like: sounds_like.to_owned(),
            ..Solid::default()
        })
}

fn played(slabs: Vec<(&str, Written)>) -> Game {
    let mut game = Game::default();

    game.begin(&Scene {
        entities: slabs
            .into_iter()
            .map(|(name, written)| (Id::new(name).expect("an id"), written))
            .collect(),
        ..Scene::default()
    })
    .expect("a scene");
    game.advance(A_STEP);
    game
}

fn a_room_of(sounds_like: &str) -> Game {
    let [wide, high, deep] = INSIDE;

    let sides = [
        ("floor", [0.0, -THICK / 2.0, 0.0], [wide, THICK, deep]),
        (
            "ceiling",
            [0.0, high + THICK / 2.0, 0.0],
            [wide, THICK, deep],
        ),
        (
            "west",
            [-(wide + THICK) / 2.0, high / 2.0, 0.0],
            [THICK, high, deep],
        ),
        (
            "east",
            [(wide + THICK) / 2.0, high / 2.0, 0.0],
            [THICK, high, deep],
        ),
        (
            "north",
            [0.0, high / 2.0, -(deep + THICK) / 2.0],
            [wide + 2.0 * THICK, high, THICK],
        ),
        (
            "south",
            [0.0, high / 2.0, (deep + THICK) / 2.0],
            [wide + 2.0 * THICK, high, THICK],
        ),
    ];

    played(
        sides
            .into_iter()
            .map(|(name, at, size)| (name, slab(at, size, sounds_like)))
            .collect(),
    )
}

fn eyring(absorbed: f64) -> f64 {
    let [wide, high, deep] = INSIDE;

    let volume = wide * high * deep;
    let surface = 2.0 * (wide * high + wide * deep + high * deep);

    0.161 * volume / (-surface * (1.0 - absorbed).ln())
}

#[test]
fn a_curtain_lets_more_through_than_a_wall_and_two_walls_less_than_one() {
    let curtain = played(vec![(
        "curtain",
        slab([0.0, 0.0, -5.0], [10.0, 10.0, 0.1], "cloth"),
    )]);
    let wall = played(vec![(
        "wall",
        slab([0.0, 0.0, -5.0], [10.0, 10.0, 0.5], "wood"),
    )]);
    let walls = played(vec![
        ("one", slab([0.0, 0.0, -4.0], [10.0, 10.0, 0.5], "wood")),
        ("two", slab([0.0, 0.0, -6.0], [10.0, 10.0, 0.5], "wood")),
    ]);
    let from = DVec3::new(0.0, 0.0, -10.0);
    let through = |game: &Game| {
        passes(
            game.world.resource::<Physics>(),
            from,
            DVec3::ZERO,
            Past::default(),
        )
    };

    let through_the_curtain = through(&curtain);
    let through_the_wall = through(&wall);
    let through_both = through(&walls);

    assert!(through_the_curtain.loudness() > 3.0 * through_the_wall.loudness());
    assert!(through_both.loudness() < 0.2 * through_the_wall.loudness());
    assert!(through_the_curtain.high < through_the_curtain.low);
    assert_eq!(through(&played(Vec::new())), Bands::OPEN);
}

#[test]
fn a_sound_round_a_corner_is_heard_from_its_edge_farther_away_and_duller() {
    let game = played(vec![(
        "wall",
        slab([3.0, 0.0, -5.0], [10.0, 10.0, 0.5], "stone"),
    )]);
    let physics = game.world.resource::<Physics>();
    let from = DVec3::new(0.0, 0.0, -10.0);

    let round = bent(physics, from, DVec3::ZERO, Past::default()).expect("a way round");

    assert!(round.round.x < -1.9, "{round:?}");
    assert!(round.farther_by > 0.0, "{round:?}");
    assert!(round.kept.high < round.kept.mid && round.kept.mid < round.kept.low);
    assert!(round.kept.low < 1.0);
    assert!(
        bent(
            physics,
            DVec3::new(20.0, 0.0, -10.0),
            DVec3::new(20.0, 0.0, 0.0),
            Past::default()
        )
        .is_none()
    );
}

#[test]
fn a_closed_room_rings_as_long_as_eyring_says_and_by_what_its_walls_absorb() {
    let ears = DVec3::new(1.3, 1.7, 0.9);

    let wood = room(a_room_of("wood").world.resource::<Physics>(), ears, 0);
    let cloth = room(a_room_of("cloth").world.resource::<Physics>(), ears, 0);

    let said_of_wood = eyring(0.10);
    let said_of_cloth = eyring(0.50);

    assert!(
        (f64::from(wood.space.rings_for.mid) / said_of_wood - 1.0).abs() < 0.2,
        "{} against {said_of_wood}",
        wood.space.rings_for.mid
    );
    assert!(
        (f64::from(cloth.space.rings_for.mid) / said_of_cloth - 1.0).abs() < 0.2,
        "{} against {said_of_cloth}",
        cloth.space.rings_for.mid
    );
    assert!(cloth.space.rings_for.high < cloth.space.rings_for.low);
    assert!(wood.sent > cloth.sent && cloth.sent > 0.0);
    assert!(wood.space.walls.iter().all(Option::is_some));
}

#[test]
fn out_in_the_open_nothing_rings_and_nothing_is_sent_to_a_room() {
    let open = room(played(Vec::new()).world.resource::<Physics>(), DVec3::Y, 3);

    assert_eq!(open.space.rings_for, Bands::SHUT);
    assert_eq!(open.sent, 0.0);
    assert!(open.space.walls.iter().all(Option::is_none));
}
