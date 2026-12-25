use std::time::Duration;

use glam::DVec3;
use laurus_audio::{Bands, MOST_REFLECTIONS, Mirrored};
use laurus_physics::{Hearing, Physics, Solid};
use laurus_scene::{Id, Known, Place, Scene, Written};

use super::{Medium, Reached, SHORT_OF_THE_EARS, faces_around, mirrored, reached, room};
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

fn by_the_solids(game: &Game) -> Hearing<'_> {
    Hearing::by_the_solids(game.world.resource::<Physics>(), None)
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
    let through =
        |game: &Game| reached(Medium::Air, &by_the_solids(game), from, DVec3::ZERO).passes;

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
    let hearing = by_the_solids(&game);

    let from = DVec3::new(0.0, 0.0, -10.0);
    let far_aside = DVec3::X * 20.0;

    let round = reached(Medium::Air, &hearing, from, DVec3::ZERO)
        .bent
        .expect("a way round");

    assert!(round.round.x < -1.9, "{round:?}");
    assert!(round.farther_by > 0.0, "{round:?}");
    assert!(round.kept.high < round.kept.mid && round.kept.mid < round.kept.low);
    assert!(round.kept.low < 1.0);
    assert_eq!(
        reached(Medium::Air, &hearing, from + far_aside, far_aside),
        Reached::OPEN
    );
}

#[test]
fn a_closed_room_rings_as_long_as_eyring_says_and_by_what_its_walls_absorb() {
    let ears = DVec3::new(1.3, 1.7, 0.9);

    let wood = room(Medium::Air, &by_the_solids(&a_room_of("wood")), ears, 0);
    let cloth = room(Medium::Air, &by_the_solids(&a_room_of("cloth")), ears, 0);

    let said_of_wood = eyring(0.10);
    let said_of_cloth = eyring(0.50);

    assert!(
        (f64::from(wood.rings_for.mid) / said_of_wood - 1.0).abs() < 0.2,
        "{} against {said_of_wood}",
        wood.rings_for.mid
    );
    assert!(
        (f64::from(cloth.rings_for.mid) / said_of_cloth - 1.0).abs() < 0.2,
        "{} against {said_of_cloth}",
        cloth.rings_for.mid
    );
    assert!(cloth.rings_for.high < cloth.rings_for.low);
    assert!(wood.sent > cloth.sent && cloth.sent > 0.0);
}

#[test]
fn out_in_the_open_nothing_rings_and_nothing_is_sent_to_a_room() {
    let open = room(
        Medium::Air,
        &by_the_solids(&played(Vec::new())),
        DVec3::Y,
        3,
    );

    assert_eq!(open.rings_for, Bands::SHUT);
    assert_eq!(open.sent, 0.0);
}

fn door_place(hinge: DVec3, wide: f64, degrees: f64) -> Place {
    let along = DVec3::new(degrees.to_radians().cos(), 0.0, degrees.to_radians().sin());
    let middle = hinge + along * wide / 2.0;

    Place {
        at: middle.to_array(),
        bearing: degrees as f32,
        ..Place::default()
    }
}

fn turned_slab(hinge: DVec3, wide: f64, high: f64, degrees: f64) -> Written {
    Written::default()
        .with(&door_place(hinge, wide, degrees))
        .with(&Solid {
            size: [wide, high, 0.05],
            sounds_like: "wood".to_owned(),
            ..Solid::default()
        })
}

fn a_door_opened_by(degrees: f64) -> Game {
    played(vec![
        ("floor", slab([0.0, -0.25, 0.0], [30.0, 0.5, 30.0], "wood")),
        ("left", slab([-5.5, 2.0, 0.0], [10.0, 4.0, 0.3], "stone")),
        ("right", slab([5.5, 2.0, 0.0], [10.0, 4.0, 0.3], "stone")),
        ("lintel", slab([0.0, 13.0, 0.0], [30.0, 22.0, 0.3], "stone")),
        (
            "door",
            turned_slab(DVec3::new(-0.5, 1.0, 0.0), 1.0, 2.0, degrees),
        ),
    ])
}

fn decibels_of(reached: &Reached) -> f32 {
    let round = reached.bent.map_or(0.0, |bent| bent.kept.loudness());

    20.0 * reached.passes.loudness().hypot(round).log10()
}

#[test]
fn a_sound_is_let_in_little_by_little_as_a_door_is_opened() {
    let from = DVec3::new(0.3, 1.2, -4.0);
    let hinge = DVec3::new(-0.5, 1.0, 0.0);
    let listeners = [DVec3::new(0.1, 1.6, 4.0), DVec3::new(2.5, 1.6, 3.0)];
    let mut game = a_door_opened_by(0.0);

    let door = game
        .world
        .resource::<Known>()
        .entity(&Id::new("door").expect("an id"))
        .expect("the door");
    let mut all_heard = [Vec::with_capacity(101), Vec::with_capacity(101)];

    for degrees in 0..=100 {
        if degrees > 0 {
            *game.world.get_mut::<Place>(door).expect("a place") =
                door_place(hinge, 1.0, f64::from(degrees));
            game.advance(A_STEP);
        }

        let hearing = by_the_solids(&game);

        for (heard, ears) in all_heard.iter_mut().zip(listeners) {
            heard.push(decibels_of(&reached(Medium::Air, &hearing, from, ears)));
        }
    }

    for heard in all_heard {
        let steps = heard.windows(2).map(|step| step[1] - step[0]);

        let (most_lost, most_won) = steps.fold((0.0_f32, 0.0_f32), |(least, most), step| {
            (least.min(step), most.max(step))
        });
        let (shut, ajar, wide_open) = (heard[0], heard[30], heard[90]);

        assert!(most_lost > -0.5, "{heard:?}");
        assert!(most_won < 7.0, "{heard:?}");
        assert!(ajar > shut + 4.0, "{heard:?}");
        assert!(wide_open > ajar + 4.0, "{heard:?}");
    }
}

#[test]
fn a_narrow_opening_lets_less_in_than_a_wide_one_and_least_of_its_lows() {
    let through_a_gap_of = |wide: f64| {
        let aside = 5.0 + wide / 2.0;
        let game = played(vec![
            ("left", slab([-aside, 0.0, 0.0], [10.0, 20.0, 0.3], "stone")),
            ("right", slab([aside, 0.0, 0.0], [10.0, 20.0, 0.3], "stone")),
        ]);

        reached(
            Medium::Air,
            &by_the_solids(&game),
            DVec3::NEG_Z * 5.0,
            DVec3::Z * 5.0,
        )
        .passes
    };

    let [narrow, middling, wide] = [0.2, 0.8, 4.0].map(through_a_gap_of);

    assert!(narrow.loudness() < 0.7 * middling.loudness());
    assert!(narrow.low < 0.5 * narrow.high);
    assert!(middling.high > 0.95);
    assert_eq!(wide, Bands::OPEN);
}

fn echoes_of(game: &Game, from: DVec3, ears: DVec3) -> Vec<Mirrored> {
    let hearing = by_the_solids(game);
    let around: [_; MOST_REFLECTIONS] = faces_around(&hearing, ears, SHORT_OF_THE_EARS);

    mirrored(Medium::Air, &hearing, from, ears, &around)
        .into_iter()
        .flatten()
        .collect()
}

#[test]
fn an_echo_comes_from_the_wall_beside_a_sound_that_the_listener_does_not_stand_by() {
    let wall = slab([10.25, 0.0, -15.0], [0.5, 10.0, 10.0], "stone");
    let screen = slab([8.0, 0.0, -10.0], [0.2, 10.0, 6.0], "stone");

    let beside_the_wall = DVec3::new(4.0, 0.0, -20.0);
    let far_from_the_wall = DVec3::new(-4.0, 0.0, 20.0);

    let game = played(vec![("wall", wall.clone())]);
    let screened = played(vec![("wall", wall), ("screen", screen)]);

    let echoes = echoes_of(&game, beside_the_wall, DVec3::ZERO);

    assert_eq!(echoes.len(), 1, "{echoes:?}");
    assert!(echoes[0].at.distance(DVec3::new(16.0, 0.0, -20.0)) < 1e-3);
    assert!(echoes[0].kept.mid > 0.4 && echoes[0].kept.mid < 0.7);
    assert!(echoes_of(&game, far_from_the_wall, DVec3::ZERO).is_empty());
    assert!(echoes_of(&screened, beside_the_wall, DVec3::ZERO).is_empty());
}

#[test]
fn an_echo_too_close_behind_the_sound_to_be_told_apart_is_left_out() {
    let game = played(vec![(
        "ground",
        slab([0.0, -0.5, 0.0], [100.0, 1.0, 100.0], "stone"),
    )]);
    let ears = DVec3::Y * 1.7;

    assert!(echoes_of(&game, DVec3::new(0.0, 1.0, -20.0), ears).is_empty());
    assert_eq!(echoes_of(&game, DVec3::new(0.0, 12.0, -5.0), ears).len(), 1);
}

#[test]
fn a_room_under_water_rings_a_fraction_as_long_and_its_walls_give_an_echo_later_told_apart() {
    let ears = DVec3::new(1.3, 1.7, 0.9);
    let stone = a_room_of("stone");
    let cloth = a_room_of("cloth");
    let ring = |medium: Medium, of: &Game| {
        f64::from(room(medium, &by_the_solids(of), ears, 0).rings_for.mid)
    };

    let times_as_fast = 1480.0 / 343.0;
    let sunk = ring(Medium::Water, &stone);

    assert!(
        (sunk * times_as_fast / eyring(0.5) - 1.0).abs() < 0.2,
        "{sunk}"
    );
    assert!(sunk < 0.05 * ring(Medium::Air, &stone));
    assert!(ring(Medium::Water, &cloth) <= sunk);

    let game = played(vec![(
        "ground",
        slab([0.0, -0.5, 0.0], [100.0, 1.0, 100.0], "stone"),
    )]);
    let hearing = by_the_solids(&game);
    let above_the_ground = DVec3::Y * 1.7;

    let around: [_; MOST_REFLECTIONS] = faces_around(&hearing, above_the_ground, SHORT_OF_THE_EARS);
    let echoes = |medium: Medium| {
        mirrored(
            medium,
            &hearing,
            DVec3::new(0.0, 1.7, -1.0),
            above_the_ground,
            &around,
        )
        .into_iter()
        .flatten()
        .map(|mirrored| mirrored.kept.mid)
        .collect::<Vec<f32>>()
    };

    assert_eq!(echoes(Medium::Air).len(), 1);
    assert!(
        echoes(Medium::Water).is_empty(),
        "{:?}",
        echoes(Medium::Water)
    );
}

#[test]
fn an_edge_shades_less_of_a_sound_in_water_whose_waves_are_longer() {
    let game = played(vec![(
        "wall",
        slab([0.0, 0.0, -5.0], [6.0, 20.0, 0.3], "stone"),
    )]);
    let hearing = by_the_solids(&game);
    let let_by = |medium: Medium| {
        let reached = reached(
            medium,
            &hearing,
            DVec3::new(2.0, 0.0, -10.0),
            DVec3::X * 2.0,
        );

        reached.bent.expect("a way round").kept
    };

    let [dry, wet] = [Medium::Air, Medium::Water].map(let_by);

    assert!(
        wet.high > dry.high * 1.4 && wet.low > dry.low,
        "{dry:?} {wet:?}"
    );
}
