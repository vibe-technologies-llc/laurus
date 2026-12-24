pub mod cards;
mod further;
mod wholes;

use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

use bevy_ecs::{entity::Entity, query::With};
use glam::{DVec2, DVec3, Vec3};
use laurus_core::Through;
use laurus_physics::{Blow, Body, Breaks, Contour, Moving, Shard, bulk_of};
use laurus_scene::{Clock, Flat, Id, Model as Wears, Part, Place, Scene, Standing, Whole};
use toml::Table;

use super::{
    A_SIXTIETH, FAST, RATES, back_from, begun, entity, is_broken, knows_its_pieces, lie,
    plays_until, section, shards_of,
};
use crate::{
    breaking::is_struck,
    game::{Game, Taped},
    models::broken::{LookedThrough, looked_through_as_written, wholes_are_looked_through},
    motion::stands_now,
};

const SEEN_FROM_THE_SIDE: &str = r#"
laurus = "scene"
version = 1

[flat]
high = 9.0

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 1.0]

[entities.dropped]
place = { at = [-4.0, 4.0, 0.7], roll = 20.0 }
model.file = "models/crate.glb"
solid.density = 180.0
body = {}
breaks = { struck_over = 250.0, pieces = 28, seed = 8, goes_after = 0.0 }

[entities.wall]
place = { at = [2.0, 1.2, -3.0], bearing = 90.0 }
model.file = "models/wall.glb"
solid.size = [4.0, 2.4, 0.24]
breaks = {
    struck_over = 150.0,
    pieces = 40,
    seed = 3,
    reaches = 0.4,
    holds_below = 0.4,
    goes_after = 0.0
}

[entities.ball]
place = { at = [0.6, 1.5, 0.0], scale = 0.36 }
solid.shape = "ball"
body.kilograms = 150.0
"#;

const SEEN_FROM_ABOVE: &str = r#"
laurus = "scene"
version = 1

[flat]
high = 9.0
falls = false

[entities.block]
place.at = [-4.0, -1.0, 0.0]
solid.size = [3.0, 1.0, 1.0]

[entities.dropped]
place = { at = [-4.0, 4.0, 0.7], roll = 20.0 }
model.file = "models/crate.glb"
solid.density = 180.0
body = {}
breaks = { struck_over = 250.0, pieces = 28, seed = 8, goes_after = 0.0 }

[entities.wall]
place = { at = [2.0, 1.2, -3.0], bearing = 90.0 }
model.file = "models/wall.glb"
solid.size = [4.0, 2.4, 0.24]
breaks = {
    struck_over = 150.0,
    pieces = 40,
    seed = 3,
    reaches = 0.4,
    holds_below = 0.4,
    goes_after = 0.0
}

[entities.ball]
place = { at = [0.6, 1.5, 0.0], scale = 0.36 }
solid.shape = "ball"
body.kilograms = 150.0
"#;

const MOST_SUNK_AS_IT_BREAKS: f64 = 1e-3;
const MOST_SUNK_AT_REST: f64 = 5e-3;
const STEPS_TILL_ALL_LIES: u64 = 300;
const STEPS_TILL_ALL_HAS_SLID_TO_REST: u64 = 120;
const SHARE_PRESSING_APART_GIVES: f64 = 0.001;
const MOST_PRESSING_APART_EVER_GIVES: f64 = 0.005;
const MOST_IT_GOES_THROUGH_THE_PICTURE: f64 = 1e-3;
const GRAVITY: f64 = 9.81;
const BALL_WEIGHS: f64 = 150.0;
const BALL_COMES_AT: f32 = 15.0;
const CRATE_WEIGHS: f64 = 180.0;
const CRATE_COMES_AT: f32 = 12.0;

fn scene(text: &str) -> Scene {
    Scene::read(text, Game::default().registry()).expect("a scene")
}

fn goes_at(game: &mut Game, name: &str, velocity: Vec3) {
    let what = entity(game, name);

    game.world.entity_mut(what).insert(Moving {
        velocity,
        ..Moving::default()
    });
}

fn thrown(scene: &Scene) -> Game {
    let is_seen_from_above = scene.part::<Flat>().is_some_and(|flat| !flat.falls);
    let mut game = begun(scene);

    goes_at(&mut game, "ball", Vec3::X * BALL_COMES_AT);

    if is_seen_from_above {
        goes_at(&mut game, "dropped", Vec3::NEG_Y * CRATE_COMES_AT);
    }

    game
}

fn turned_out_of_the_picture(text: &str) -> Scene {
    scene(&text.replace("roll = 20.0", "roll = 20.0, bearing = 35.0, pitch = 25.0"))
}

fn breaks_after(game: &mut Game, name: &str) -> u64 {
    while !is_broken(game, name) {
        assert!(game.world.resource::<Clock>().steps < 200, "{name} breaks");

        game.advance(A_SIXTIETH);
    }

    game.world.resource::<Clock>().steps
}

fn loose_of(game: &mut Game, name: &str) -> Vec<(Entity, f64)> {
    shards_of(game, name)
        .into_iter()
        .filter_map(|(shard, _)| {
            let kilograms = game.world.get::<Body>(shard)?.kilograms?;

            Some((shard, f64::from(kilograms)))
        })
        .collect()
}

fn goes(game: &Game, entity: Entity) -> Moving {
    game.world
        .get::<Moving>(entity)
        .copied()
        .unwrap_or_default()
}

fn joules_of(game: &Game, entity: Entity, kilograms: f64) -> f64 {
    0.5 * kilograms * goes(game, entity).velocity.as_dvec3().length_squared()
}

fn middle_and_spread_of(corners: &[DVec2]) -> (DVec2, f64) {
    let within = corners.iter().sum::<DVec2>() / corners.len() as f64;

    let mut around: Vec<DVec2> = corners.iter().map(|corner| corner - within).collect();

    around.sort_unstable_by(|one, other| one.to_angle().total_cmp(&other.to_angle()));

    let after = around.iter().cycle().skip(1);

    let (area, weighed, spread) = around.iter().zip(after).fold(
        (0.0, DVec2::ZERO, 0.0),
        |(area, weighed, spread), (from, to)| {
            let own = from.perp_dot(*to) / 2.0;
            let squares = from.length_squared() + from.dot(*to) + to.length_squared();

            (
                area + own,
                weighed + (from + to) / 3.0 * own,
                spread + squares / 6.0 * own,
            )
        },
    );

    let off = weighed / area;

    (within + off, spread / area - off.length_squared())
}

fn joules_of_a_piece(game: &Game, (piece, kilograms): (Entity, f64)) -> f64 {
    let (_, spread) = middle_and_spread_of(&seen(game, piece));
    let spin = f64::from(goes(game, piece).spin.z);

    joules_of(game, piece, kilograms) + 0.5 * kilograms * spread * spin.powi(2)
}

fn joules_of_all(game: &Game, pieces: &[(Entity, f64)]) -> f64 {
    pieces
        .iter()
        .map(|piece| joules_of_a_piece(game, *piece))
        .sum()
}

fn joules_with_their_heights(game: &Game, pieces: &[(Entity, f64)]) -> f64 {
    let of_their_heights: f64 = pieces
        .iter()
        .map(|(piece, kilograms)| {
            let (middle, _) = middle_and_spread_of(&seen(game, *piece));

            kilograms * GRAVITY * middle.y
        })
        .sum();

    joules_of_all(game, pieces) + of_their_heights
}

fn joules_gravity_gives_in_a_step(game: &Game, pieces: &[(Entity, f64)]) -> f64 {
    let faster = GRAVITY * A_SIXTIETH.as_secs_f64();

    pieces
        .iter()
        .map(|(piece, kilograms)| {
            let falls = f64::from(-goes(game, *piece).velocity.y).max(0.0);

            kilograms * faster * (falls + faster / 2.0)
        })
        .sum()
}

fn depths_of(game: &mut Game, name: &str) -> Vec<f64> {
    shards_of(game, name)
        .into_iter()
        .map(|(shard, _)| stands_now(&game.world, shard).at.z)
        .collect()
}

fn all_lies_still(game: &mut Game) -> bool {
    let mut bodies = game.world.query_filtered::<&Moving, With<Body>>();

    bodies
        .iter(&game.world)
        .all(|moving| *moving == Moving::default())
}

fn seen(game: &Game, shard: Entity) -> Vec<DVec2> {
    let bulk = bulk_of(&game.world, shard).expect("it is solid");
    let stands = stands_now(&game.world, shard);
    let turned = stands.turned.as_dmat3();

    let Contour::Edges(edges) = bulk.contour else {
        panic!("a piece is told by its edges");
    };

    edges
        .into_iter()
        .flatten()
        .map(|corner| (stands.at + turned * corner).truncate())
        .collect()
}

fn sunk_into(one: &[DVec2], other: &[DVec2]) -> f64 {
    let across = |of: &[DVec2]| -> Vec<DVec2> {
        of.as_chunks::<2>()
            .0
            .iter()
            .filter_map(|[from, to]| (to - from).perp().try_normalize())
            .collect()
    };
    let reach = |of: &[DVec2], way: DVec2| {
        of.iter().fold(
            (f64::INFINITY, f64::NEG_INFINITY),
            |(least, most), corner| (least.min(corner.dot(way)), most.max(corner.dot(way))),
        )
    };

    [across(one), across(other)]
        .into_iter()
        .flatten()
        .map(|way| {
            let ((least, most), (from, to)) = (reach(one, way), reach(other, way));

            (most - from).min(to - least)
        })
        .fold(f64::INFINITY, f64::min)
        .max(0.0)
}

fn deepest_sunk(game: &mut Game, name: &str) -> f64 {
    let seen: Vec<Vec<DVec2>> = shards_of(game, name)
        .into_iter()
        .map(|(shard, _)| seen(game, shard))
        .collect();

    seen.iter()
        .enumerate()
        .flat_map(|(number, one)| {
            seen[number + 1..]
                .iter()
                .map(move |other| sunk_into(one, other))
        })
        .fold(0.0, f64::max)
}

#[test]
fn the_middle_and_spread_of_a_square_are_what_they_are_known_to_be() {
    let least = DVec2::new(3.0, -1.0);
    let corners = [DVec2::ZERO, DVec2::ONE, DVec2::Y, DVec2::X, DVec2::ONE].map(|off| least + off);
    let (middle, spread) = middle_and_spread_of(&corners);

    assert!(middle.distance(DVec2::new(3.5, -0.5)) < 1e-12);
    assert!((spread - 1.0 / 6.0).abs() < 1e-12);
}

#[test]
fn no_piece_of_what_breaks_in_a_plane_begins_within_another_however_it_is_turned() {
    for text in [SEEN_FROM_THE_SIDE, SEEN_FROM_ABOVE] {
        for scene in [scene(text), turned_out_of_the_picture(text)] {
            let mut game = thrown(&scene);

            for (name, pieces) in [("wall", 40), ("dropped", 28)] {
                breaks_after(&mut game, name);

                let sunk = deepest_sunk(&mut game, name);
                let shards = shards_of(&mut game, name);

                assert_eq!(shards.len(), pieces);
                assert!(sunk < MOST_SUNK_AS_IT_BREAKS, "{name}: {sunk}");
                assert!(shards.iter().all(|(_, is)| is.through.is_some()));
            }
        }
    }
}

#[test]
fn what_is_dropped_in_a_plane_falls_to_pieces_that_lie_still_on_the_floor_and_beside_one_another() {
    for scene in [
        scene(SEEN_FROM_THE_SIDE),
        turned_out_of_the_picture(SEEN_FROM_THE_SIDE),
    ] {
        let mut game = thrown(&scene);

        let fell_from = stands_now(&game.world, entity(&game, "dropped")).at.y;
        let broke_at = breaks_after(&mut game, "dropped");
        let of_the_fall = CRATE_WEIGHS * GRAVITY * fell_from;

        let pieces = loose_of(&mut game, "dropped");
        let together: f64 = pieces.iter().map(|(_, kilograms)| kilograms).sum();
        let depths = depths_of(&mut game, "dropped");
        let had = joules_with_their_heights(&game, &pieces);

        assert!((together - CRATE_WEIGHS).abs() < 1.0, "{together}");
        assert!(had < of_the_fall, "{had}");

        while !all_lies_still(&mut game) {
            let steps = game.world.resource::<Clock>().steps - broke_at;
            let before = joules_of_all(&game, &pieces);
            let pulled = joules_gravity_gives_in_a_step(&game, &pieces);

            assert!(steps < STEPS_TILL_ALL_LIES, "all lies still by then");

            game.advance(A_SIXTIETH);

            let gained = joules_of_all(&game, &pieces) - before;

            assert!(
                gained < pulled + of_the_fall * SHARE_PRESSING_APART_GIVES,
                "{gained} where {pulled} is of gravity"
            );
            assert!(joules_with_their_heights(&game, &pieces) < had);
        }

        assert!(
            depths_of(&mut game, "dropped")
                .iter()
                .zip(&depths)
                .all(|(now, before)| (now - before).abs() < MOST_IT_GOES_THROUGH_THE_PICTURE)
        );

        for name in ["dropped", "wall"] {
            let sunk = deepest_sunk(&mut game, name);

            assert!(sunk < MOST_SUNK_AT_REST, "{name}: {sunk}");
        }

        for (piece, _) in &pieces {
            let lowest = seen(&game, *piece)
                .into_iter()
                .map(|corner| corner.y)
                .fold(f64::INFINITY, f64::min);

            assert!(lowest > -MOST_SUNK_AT_REST, "{lowest}");
        }
    }
}

#[test]
fn a_crate_turned_out_of_the_picture_any_way_breaks_into_pieces_no_floor_presses_out_of_itself() {
    const TURNED: [[f32; 2]; 9] = [
        [0.0, 0.0],
        [180.0, 0.0],
        [-60.0, 10.0],
        [10.0, 10.0],
        [90.0, 0.0],
        [0.0, 40.0],
        [120.0, -50.0],
        [35.0, 25.0],
        [200.0, 70.0],
    ];
    const DEEPEST_IT_FALLS_IN_THE_STEP_IT_BREAKS_IN: f64 = 0.1;

    for [bearing, pitch] in TURNED {
        let mut scene = scene(&SEEN_FROM_THE_SIDE.replace(
            "roll = 20.0",
            &format!("roll = 20.0, bearing = {bearing:?}, pitch = {pitch:?}"),
        ));

        scene
            .entities
            .retain(|id, _| ["floor", "dropped"].contains(&id.as_str()));

        let mut game = begun(&scene);

        let fell_from = stands_now(&game.world, entity(&game, "dropped")).at.y;
        let of_the_fall = CRATE_WEIGHS * GRAVITY * fell_from;

        breaks_after(&mut game, "dropped");

        let pieces = loose_of(&mut game, "dropped");
        let begins_in_the_floor = pieces
            .iter()
            .flat_map(|(piece, _)| seen(&game, *piece))
            .map(|corner| -corner.y)
            .fold(0.0, f64::max);
        let mut most = f64::NEG_INFINITY;

        for _ in 0..STEPS_TILL_ALL_LIES {
            let before = joules_of_all(&game, &pieces);
            let pulled = joules_gravity_gives_in_a_step(&game, &pieces);

            game.advance(A_SIXTIETH);
            most = most.max(joules_of_all(&game, &pieces) - before - pulled);
        }

        assert!(
            begins_in_the_floor < DEEPEST_IT_FALLS_IN_THE_STEP_IT_BREAKS_IN,
            "{bearing} {pitch}: {begins_in_the_floor}"
        );
        assert!(
            most < of_the_fall * MOST_PRESSING_APART_EVER_GIVES,
            "{bearing} {pitch}: {most} of {of_the_fall}"
        );
        assert!(all_lies_still(&mut game), "{bearing} {pitch}");
    }
}

#[test]
fn a_heap_about_a_ball_comes_to_rest_however_its_things_are_numbered() {
    const NUMBERED_AFTER: [usize; 5] = [0, 3, 12, 25, 34];

    let scene = scene(SEEN_FROM_THE_SIDE);

    for before in NUMBERED_AFTER {
        let mut game = Game::default();

        knows_its_pieces(&mut game, &scene);

        for _ in 0..before {
            game.world.spawn_empty();
        }

        game.begin(&scene).expect("it begins");
        goes_at(&mut game, "ball", Vec3::X * BALL_COMES_AT);

        let broke_at = breaks_after(&mut game, "dropped");

        plays_until(&mut game, A_SIXTIETH, broke_at + STEPS_TILL_ALL_LIES);

        assert!(all_lies_still(&mut game), "numbered after {before}");
    }
}

#[test]
fn what_strikes_a_wall_seen_from_the_side_goes_through_and_throws_no_piece_faster_than_it_came() {
    let mut game = thrown(&scene(SEEN_FROM_THE_SIDE));

    let brought = 0.5 * BALL_WEIGHS * f64::from(BALL_COMES_AT).powi(2);
    let ball = entity(&game, "ball");

    breaks_after(&mut game, "wall");

    let pieces = loose_of(&mut game, "wall");
    let of_the_pieces = joules_of_all(&game, &pieces);

    let of_the_ball = joules_of(&game, ball, BALL_WEIGHS);

    assert!(pieces.len() > 5 && pieces.len() < 40, "{}", pieces.len());
    assert!(of_the_ball + of_the_pieces < brought, "{of_the_pieces}");
    assert!(goes(&game, ball).velocity.x > 0.0);

    for _ in 0..STEPS_TILL_ALL_LIES {
        for (piece, _) in &pieces {
            assert!(goes(&game, *piece).velocity.length() < BALL_COMES_AT);
        }

        game.advance(A_SIXTIETH);
    }

    let wall = stands_now(&game.world, entity(&game, "wall")).at;

    assert!(stands_now(&game.world, ball).at.x > wall.x + 0.12);
}

#[test]
fn seen_from_above_pieces_slide_to_rest_and_what_no_blow_reached_stays() {
    for scene in [
        scene(SEEN_FROM_ABOVE),
        turned_out_of_the_picture(SEEN_FROM_ABOVE),
    ] {
        let mut game = thrown(&scene);

        breaks_after(&mut game, "wall");

        let loose = loose_of(&mut game, "wall").len();
        let broke_at = breaks_after(&mut game, "dropped");

        while !all_lies_still(&mut game) {
            let steps = game.world.resource::<Clock>().steps - broke_at;

            assert!(steps < STEPS_TILL_ALL_HAS_SLID_TO_REST, "all is at rest");

            game.advance(A_SIXTIETH);
        }

        let reached: BTreeSet<bool> = shards_of(&mut game, "wall")
            .into_iter()
            .map(|(shard, is)| {
                let away = stands_now(&game.world, shard).at.y - 1.5;

                assert!(is.loose_since.is_some() || away.abs() > 0.3, "{away}");

                is.loose_since.is_some() && away > 0.9
            })
            .collect();

        assert!(loose > 5 && loose < 40, "{loose}");
        assert_eq!(reached, BTreeSet::from([false]));
        assert!(deepest_sunk(&mut game, "dropped") < MOST_SUNK_AT_REST);
    }
}

#[test]
fn what_breaks_in_a_plane_lies_the_same_to_the_bit_at_every_frame_rate_and_on_a_tape() {
    const WHILE_PIECES_TUMBLE: u64 = 150;

    for text in [SEEN_FROM_THE_SIDE, SEEN_FROM_ABOVE] {
        let scene = scene(text);
        let [slowest, sixtieth, fast] = RATES.map(|frame| {
            let mut game = thrown(&scene);

            plays_until(&mut game, frame, WHILE_PIECES_TUMBLE);
            lie(&mut game)
        });

        let mut game = thrown(&scene);
        let mut again = thrown(&scene);

        game.record();
        plays_until(&mut game, FAST, WHILE_PIECES_TUMBLE);

        let tape: Vec<Taped> = game.recorded();

        for taped in &tape {
            again.replay(taped);
        }

        assert_eq!(slowest.len(), 68);
        assert!(slowest == sixtieth && sixtieth == fast);
        assert_eq!(lie(&mut game), lie(&mut again));
    }
}

#[test]
fn what_broke_in_a_plane_comes_back_from_a_save_midway_in_the_same_pieces() {
    const MIDWAY: u64 = 70;

    let scene = turned_out_of_the_picture(SEEN_FROM_THE_SIDE);
    let mut game = thrown(&scene);

    plays_until(&mut game, A_SIXTIETH, MIDWAY);

    let section = section(&mut game, &scene);
    let read: Table = section.to_string().parse().expect("toml");
    let mut back = back_from(&read, &scene, MIDWAY);

    let there = lie(&mut back);

    assert_eq!(there.len(), 68);
    assert_eq!(there, lie(&mut game));

    for game in [&mut game, &mut back] {
        plays_until(game, A_SIXTIETH, MIDWAY + STEPS_TILL_ALL_LIES);

        assert!(all_lies_still(game));
        assert!(deepest_sunk(game, "dropped") < MOST_SUNK_AT_REST);
    }

    let which = |game: &mut Game| -> Vec<(u32, Shard)> {
        lie(game)
            .into_iter()
            .map(|(_, number, _, shard)| (number, shard))
            .collect()
    };

    assert_eq!(which(&mut back), which(&mut game));
}

#[test]
fn a_blow_told_at_another_depth_reaches_the_pieces_it_is_seen_at() {
    let mut scene = scene(SEEN_FROM_THE_SIDE);

    scene
        .entities
        .retain(|id, _| ["floor", "wall"].contains(&id.as_str()));

    let struck_at = |depth: f64, out: f64| {
        let mut game = begun(&scene);

        let wall = entity(&game, "wall");
        let blow = Blow {
            at: DVec3::new(1.9, 1.9, depth),
            impulse: DVec3::new(300.0, 0.0, out),
        };

        assert!(is_struck(&mut game.world, wall, blow));

        plays_until(&mut game, A_SIXTIETH, 30);
        lie(&mut game)
    };

    let near = struck_at(-3.0, 0.0);

    assert!(near.iter().any(|(.., shard)| shard.loose_since.is_some()));
    assert_eq!(near, struck_at(40.0, 0.0));
    assert_eq!(near, struck_at(-3.0, 90.0));
}

#[test]
fn a_whole_is_looked_through_as_it_is_turned_and_in_a_flat_scene_alone() {
    let scene = turned_out_of_the_picture(SEEN_FROM_THE_SIDE);
    let mut game = thrown(&scene);
    let through = |game: &mut Game| {
        wholes_are_looked_through(&mut game.world);

        let dropped = entity(game, "dropped");

        game.world
            .get::<LookedThrough>(dropped)
            .map(|LookedThrough(through)| *through)
    };

    let at_first = through(&mut game);

    plays_until(&mut game, A_SIXTIETH, 40);

    let as_it_falls = through(&mut game);
    let dropped = entity(&game, "dropped");
    let written = Id::new("dropped").expect("an id");

    game.world.entity_mut(dropped).insert(Place {
        at: [-4.0, 6.0, 0.0],
        ..Place::default()
    });
    game.advance(A_SIXTIETH);
    game.advance(A_SIXTIETH);

    let straight = through(&mut game);
    let mut whole = game.world.query_filtered::<Entity, With<Whole>>();

    let whole = whole.single(&game.world).expect("one scene");

    game.world.entity_mut(whole).remove::<Flat>();

    assert!(at_first.is_some());
    assert_eq!(at_first, looked_through_as_written(&scene, &written));
    assert_eq!(as_it_falls, at_first);
    assert_eq!(straight, Through::along(Vec3::Z));
    assert_eq!(through(&mut game), None);
}

#[test]
fn a_piece_kept_before_a_way_through_was_is_one_of_those_cut_in_depth() {
    let kept: Table = "number = 3\npieces = 40\nseed = 3".parse().expect("toml");
    let text = format!(
        "laurus = \"scene\"\nversion = 1\n[flat]\n[entities.piece]\nshard = {{ {} }}",
        kept.to_string().trim().replace('\n', ", ")
    );

    let scene = scene(&text);
    let piece = scene
        .entities
        .values()
        .find_map(|entity| entity.part::<Shard>())
        .expect("a piece");

    assert_eq!(piece.cuts().through, None);
    assert_eq!((piece.number, piece.pieces, piece.seed), (3, 40, 3));
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_it_costs_to_look_through_thousands_of_wholes_that_stand_still() {
    const COUNT: usize = 5000;
    const RUNS: u32 = 500;

    let mut flat = Scene::default();

    flat.whole
        .insert(Flat::NAME.to_owned(), Flat::default().written());

    for (name, scene) in [("in depth", Scene::default()), ("flat", flat)] {
        let mut game = begun(&scene);

        let wholes = (0..COUNT).map(|number| {
            (
                Place {
                    at: [number as f64, 0.0, 0.0],
                    ..Place::default()
                },
                Standing::default(),
                Wears::default(),
                Breaks::default(),
            )
        });

        game.world.spawn_batch(wholes).count();
        game.advance(A_SIXTIETH);
        wholes_are_looked_through(&mut game.world);

        let mut took: Vec<Duration> = (0..RUNS)
            .map(|_| {
                let began = Instant::now();

                wholes_are_looked_through(&mut game.world);
                began.elapsed()
            })
            .collect();

        took.sort_unstable();
        println!("{name}: {:?}", took[took.len() / 2]);
    }
}
