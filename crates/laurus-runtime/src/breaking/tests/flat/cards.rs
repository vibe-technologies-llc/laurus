use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use bevy_ecs::{entity::Entity, query::With};
use glam::{DVec3, Vec2};
use laurus_core::Further;
use laurus_physics::{Blow, Body, Breaks, Shard, Solid};
use laurus_scene::{Clock, Cut, DISC, FlatShape, LINE, POLYGON, Part, Place, Scene, Sprite};
use toml::Table;

use super::{
    A_SIXTIETH, FAST, GRAVITY, MOST_SUNK_AS_IT_BREAKS, MOST_SUNK_AT_REST, RATES,
    STEPS_TILL_ALL_LIES, all_lies_still, breaks_after, deepest_sunk, joules_of_all, loose_of,
    scene, seen, stands_now,
};
use crate::{
    breaking::{
        flat::{FlatCuttings, FlatPieces, Parting, ShapeCut},
        is_struck,
        tests::{
            asleep::STEPS_TILL_A_HEAP_SLEEPS, back_from, begun, begun_lifted_by, entity, is_broken,
            lie, plays_until, section, shards_of,
        },
    },
    game::{Game, Taped},
    sprites::PictureCut,
};

pub const SEEN_FROM_THE_SIDE: &str = r#"
laurus = "scene"
version = 1

[flat]
high = 9.0

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 1.0]

[entities.plate]
place = { at = [-4.0, 4.0, 0.0], roll = 12.0 }
shape = { wide = 1.6, high = 1.0, round = 0.2 }
solid = { shape = "hull", size = [1.0, 1.0, 0.1], density = 700.0 }
body = {}
breaks = { struck_over = 200.0, pieces = 24, seed = 4, goes_after = 0.0 }

[entities.ring]
place = { at = [4.0, 4.0, 0.0], roll = 5.0 }
sprite = { picture = "ring.png", high = 1.2 }
solid = { size = [1.2, 1.2, 0.2], density = 300.0 }
body = {}
breaks = { struck_over = 100.0, pieces = 20, seed = 2, goes_after = 0.0 }
"#;

pub const PLATE_WEIGHS: f64 = 700.0 * 0.1 * (1.6 - (4.0 - std::f64::consts::PI) * 0.04);
pub const RING_WEIGHS: f64 = 300.0 * 1.2 * 1.2 * 0.2;

pub fn is_in_the_ring(shares: Vec2) -> bool {
    (0.3..0.5).contains(&(shares - 0.5).length())
}

pub fn knows_its_pictures(game: &mut Game, scene: &Scene, shows: impl Fn(Vec2) -> bool) {
    let cut = scene
        .entities
        .values()
        .filter_map(|entity| {
            let breaks = entity.part::<Breaks>()?;
            let cut = PictureCut::of(&entity.part::<Sprite>()?, breaks.cuts(None).into());

            let pieces = cut.in_pieces(1.0, &shows);

            Some((cut, vec![pieces]))
        })
        .collect();

    game.world.resource_mut::<FlatCuttings>().pictures = Arc::new(cut);
}

fn fallen(scene: &Scene) -> Game {
    let mut game = begun(scene);

    knows_its_pictures(&mut game, scene, is_in_the_ring);
    game
}

fn wears<P: Part>(game: &Game, entity: Entity) -> bool {
    game.world.get::<P>(entity).is_some()
}

#[test]
fn a_flat_shape_and_a_sprite_that_fall_break_into_pieces_that_come_to_rest_beside_one_another() {
    let mut game = fallen(&scene(SEEN_FROM_THE_SIDE));

    for (name, pieces, weighs) in [("plate", 24, PLATE_WEIGHS), ("ring", 20, RING_WEIGHS)] {
        let fell_from = stands_now(&game.world, entity(&game, name)).at.y.max(4.0);

        breaks_after(&mut game, name);

        let whole = entity(&game, name);
        let loose = loose_of(&mut game, name);
        let together: f64 = loose.iter().map(|(_, kilograms)| kilograms).sum();
        let sunk = deepest_sunk(&mut game, name);

        assert_eq!(loose.len(), pieces, "{name}");
        assert!(sunk < MOST_SUNK_AS_IT_BREAKS, "{name}: {sunk}");
        assert!((together / weighs - 1.0).abs() < 0.01, "{name}: {together}");
        assert!(joules_of_all(&game, &loose) < weighs * GRAVITY * fell_from);
        assert!(!wears::<FlatShape>(&game, whole) && !wears::<Sprite>(&game, whole));
    }

    let settled = game.world.resource::<Clock>().steps + STEPS_TILL_ALL_LIES;

    while !all_lies_still(&mut game) {
        assert!(game.world.resource::<Clock>().steps < settled, "all lies");

        game.advance(A_SIXTIETH);
    }

    for name in ["plate", "ring"] {
        let sunk = deepest_sunk(&mut game, name);

        assert!(sunk < MOST_SUNK_AT_REST, "{name}: {sunk}");

        for (piece, _) in loose_of(&mut game, name) {
            assert!(
                seen(&game, piece)
                    .iter()
                    .all(|corner| corner.y > -MOST_SUNK_AT_REST)
            );
        }
    }
}

#[test]
fn what_is_flat_breaks_the_same_to_the_bit_at_every_frame_rate_and_on_a_tape() {
    const WHILE_PIECES_TUMBLE: u64 = 130;

    let scene = scene(SEEN_FROM_THE_SIDE);
    let [slowest, sixtieth, fast] = RATES.map(|frame| {
        let mut game = fallen(&scene);

        plays_until(&mut game, frame, WHILE_PIECES_TUMBLE);
        lie(&mut game)
    });

    let mut game = fallen(&scene);
    let mut again = fallen(&scene);

    game.record();
    plays_until(&mut game, FAST, WHILE_PIECES_TUMBLE);

    let tape: Vec<Taped> = game.recorded();

    for taped in &tape {
        again.replay(taped);
    }

    assert_eq!(slowest.len(), 44);
    assert!(slowest == sixtieth && sixtieth == fast);
    assert_eq!(lie(&mut game), lie(&mut again));
}

#[test]
fn what_was_flat_and_broke_comes_back_from_a_save_in_the_same_pieces() {
    const MIDWAY: u64 = 80;

    let scene = scene(SEEN_FROM_THE_SIDE);
    let mut game = fallen(&scene);

    plays_until(&mut game, A_SIXTIETH, MIDWAY);

    let read: Table = section(&mut game, &scene)
        .to_string()
        .parse()
        .expect("toml");
    let mut back = back_from(&read, &scene, MIDWAY);

    knows_its_pictures(&mut back, &scene, is_in_the_ring);

    assert_eq!(lie(&mut back).len(), 44);
    assert_eq!(lie(&mut back), lie(&mut game));

    for game in [&mut game, &mut back] {
        plays_until(game, A_SIXTIETH, MIDWAY + STEPS_TILL_ALL_LIES);

        assert!(all_lies_still(game));

        for name in ["plate", "ring"] {
            assert!(deepest_sunk(game, name) < MOST_SUNK_AT_REST);
        }
    }
}

#[test]
fn a_sprite_struck_before_its_picture_is_here_breaks_once_it_is_and_its_pieces_wait_for_theirs() {
    let scene = scene(SEEN_FROM_THE_SIDE);
    let mut game = begun(&scene);

    plays_until(&mut game, A_SIXTIETH, 120);

    assert!(is_broken(&game, "plate") && !is_broken(&game, "ring"));

    knows_its_pictures(&mut game, &scene, is_in_the_ring);
    game.advance(A_SIXTIETH);

    assert!(is_broken(&game, "ring"));
    assert_eq!(shards_of(&mut game, "ring").len(), 20);

    let read: Table = section(&mut game, &scene)
        .to_string()
        .parse()
        .expect("toml");
    let mut back = back_from(&read, &scene, 121);

    let hung = lie(&mut back);

    plays_until(&mut back, A_SIXTIETH, 150);

    let of_the_ring = |lies: Vec<(u32, u32, Place, Shard)>| -> Vec<Place> {
        lies.into_iter()
            .filter(|(seed, ..)| *seed == 2)
            .map(|(.., place, _)| place)
            .collect()
    };

    assert_eq!(of_the_ring(lie(&mut back)), of_the_ring(hung.clone()));

    knows_its_pictures(&mut back, &scene, is_in_the_ring);
    plays_until(&mut back, A_SIXTIETH, 180);

    assert_ne!(of_the_ring(lie(&mut back)), of_the_ring(hung));
}

#[test]
fn what_is_flat_and_cannot_be_cut_never_breaks_and_stays_solid() {
    let scene = scene(&SEEN_FROM_THE_SIDE.replace(
        "shape = { wide = 1.6, high = 1.0, round = 0.2 }\nsolid = { shape = \"hull\",",
        "shape = { form = \"polygon\", points = \"0 0, 1 0\" }\nsolid = { shape = \"box\",",
    ));

    let mut game = begun(&scene);

    knows_its_pictures(&mut game, &scene, |_| false);
    plays_until(&mut game, A_SIXTIETH, 200);

    for name in ["plate", "ring"] {
        let whole = entity(&game, name);

        assert!(!is_broken(&game, name));
        assert!(shards_of(&mut game, name).is_empty());
        assert!(stands_now(&game.world, whole).at.y > 0.3);
    }
}

#[test]
fn a_shape_of_every_form_is_cut_into_pieces_as_large_together_as_it_is() {
    let polygon = |points: &str| FlatShape {
        form: POLYGON.to_owned(),
        points: points.to_owned(),
        ..FlatShape::default()
    };
    let line = |points: &str, round: f32| FlatShape {
        form: LINE.to_owned(),
        points: points.to_owned(),
        width: 0.3,
        round,
        ..FlatShape::default()
    };

    let shapes = [
        FlatShape::default(),
        FlatShape {
            wide: 3.0,
            round: 0.4,
            ..FlatShape::default()
        },
        FlatShape {
            form: DISC.to_owned(),
            wide: 2.0,
            ..FlatShape::default()
        },
        polygon("-1 -1, 1 -1, 1 1, 0 0.2, -1 1"),
        polygon("-1 1, 0 0.2, 1 1, 1 -1, -1 -1"),
        line("0 0, 2 0, 2 1, 0 2", 0.2),
        line("0 0, 2 0, 1 2, 0 0", 0.0),
    ];

    for shape in shapes {
        let Cut {
            points, triangles, ..
        } = shape.cut().expect("a cut");

        let whole: f32 = triangles
            .iter()
            .map(|triangle| {
                let [a, b, c] = triangle.map(|corner| points[corner as usize]);

                (b - a).perp_dot(c - a).abs() / 2.0
            })
            .sum();

        let parting = Parting {
            pieces: 16,
            seed: 1,
            further: None,
        };
        let pieces = FlatCuttings::default()
            .of_a_shape(&ShapeCut::of(&shape, parting))
            .expect("pieces");
        let together: f32 = pieces.chips(1.0).iter().map(|chip| chip.cubic_metres).sum();

        assert!(
            (together / whole - 1.0).abs() < 1e-3,
            "{shape:?}: {together} of {whole}"
        );
    }
}

#[test]
fn what_stands_flat_opens_where_it_is_struck_and_what_a_blow_does_not_reach_stays() {
    let text = r#"
laurus = "scene"
version = 1

[flat]
high = 9.0

[entities.pane]
place.at = [0.0, 1.5, 0.0]
shape = { form = "polygon", points = "-1.5 -1.5, 1.5 -1.5, 1.5 1.5, 0 0.5, -1.5 1.5" }
solid = { shape = "mesh", size = [1.0, 1.0, 0.05] }
breaks = { struck_over = 20.0, pieces = 48, seed = 6, reaches = 0.3, holds_below = 0.5, goes_after = 0.0 }
"#;

    let mut game = begun(&scene(text));

    let pane = entity(&game, "pane");
    let blow = |at: [f64; 2], hard: f64| Blow {
        at: DVec3::new(at[0], at[1], 0.0),
        impulse: DVec3::X * hard,
    };

    assert!(is_struck(&mut game.world, pane, blow([-0.9, 1.6], 30.0)));

    plays_until(&mut game, A_SIXTIETH, 30);

    let loose = loose_of(&mut game, "pane").len();
    let standing: Vec<Entity> = shards_of(&mut game, "pane")
        .into_iter()
        .filter(|(_, shard)| shard.loose_since.is_none())
        .map(|(shard, _)| shard)
        .collect();

    assert!(loose > 1 && loose < 24, "{loose}");
    assert!(
        standing
            .iter()
            .all(|shard| { wears::<Solid>(&game, *shard) && !wears::<Body>(&game, *shard) })
    );

    is_struck(&mut game.world, standing[0], blow([0.9, 1.6], 30.0));
    plays_until(&mut game, A_SIXTIETH, 60);

    assert!(loose_of(&mut game, "pane").len() > loose);
}

#[test]
fn flat_things_of_a_scene_that_is_not_flat_break_as_cards_as_deep_as_their_solid_is() {
    let text = SEEN_FROM_THE_SIDE.replace("[flat]\nhigh = 9.0\n", "");
    let mut game = fallen(&scene(&text));

    breaks_after(&mut game, "plate");

    let shards = shards_of(&mut game, "plate");
    let together: f64 = shards
        .iter()
        .filter_map(|(shard, _)| game.world.get::<Body>(*shard)?.kilograms)
        .map(f64::from)
        .sum();

    assert!(shards.iter().all(|(_, shard)| shard.through.is_none()));
    assert!((together / PLATE_WEIGHS - 1.0).abs() < 0.01, "{together}");

    plays_until(&mut game, A_SIXTIETH, 400);

    let low = shards_of(&mut game, "plate")
        .into_iter()
        .map(|(shard, _)| stands_now(&game.world, shard).at.y)
        .fold(f64::NEG_INFINITY, f64::max);

    assert!(low < 0.6, "{low}");
}

#[test]
fn a_shape_beside_a_model_breaks_with_the_model_and_not_after_it() {
    let text = r#"
laurus = "scene"
version = 1

[flat]
high = 9.0

[entities.dressed]
model.file = "models/crate.glb"
shape = { wide = 1.0, high = 1.0 }
solid = {}
breaks = { struck_over = 10.0, pieces = 8, goes_after = 0.0 }
"#;

    let mut game = begun(&scene(text));

    let whole = entity(&game, "dressed");
    let blow = Blow {
        at: DVec3::ZERO,
        impulse: DVec3::X * 100.0,
    };

    is_struck(&mut game.world, whole, blow);
    plays_until(&mut game, A_SIXTIETH, 20);

    let shards = shards_of(&mut game, "dressed");

    assert_eq!(shards.len(), 8);
    assert!(!wears::<FlatShape>(&game, whole));
    assert!(
        shards
            .iter()
            .all(|(shard, _)| !wears::<FlatShape>(&game, *shard))
    );
}

fn heaps_dropped(heaps: usize, is_flat: bool) -> Scene {
    let flat = if is_flat { "[flat]\nhigh = 9.0\n" } else { "" };
    let plates: String = (0..heaps)
        .map(|nth| {
            let (right, up) = (nth % 4 * 3, 3 + nth / 4 * 2);

            format!(
                r#"
[entities.plate-{nth}]
place = {{ at = [{right}.0, {up}.0, 0.0], roll = {} }}
shape = {{ wide = 1.6, high = 1.0 }}
solid = {{ shape = "hull", size = [1.0, 1.0, 0.4] }}
body = {{}}
breaks = {{ struck_over = 100.0, pieces = 32, seed = {nth}, goes_after = 0.0 }}
"#,
                nth * 7
            )
        })
        .collect();

    scene(&format!(
        "laurus = \"scene\"\nversion = 1\n{flat}\n[entities.floor]\nplace.at = [0.0, -0.5, 0.0]\nsolid.size = [80.0, 1.0, 20.0]\n{plates}"
    ))
}

#[test]
fn what_is_flat_falls_asleep_in_a_heap_where_there_is_depth_from_wherever_it_falls() {
    const LIFTED_BY_MILLIMETRES: [u32; 4] = [0, 1, 5, 11];
    const STEPS_TILL_IT_BREAKS: u64 = 60;

    let scene = heaps_dropped(16, false);

    for lifted_by in LIFTED_BY_MILLIMETRES {
        let mut game = begun_lifted_by(lifted_by, &scene);

        plays_until(&mut game, A_SIXTIETH, STEPS_TILL_IT_BREAKS);

        assert!(!all_lies_still(&mut game));

        while !all_lies_still(&mut game) {
            let steps = game.world.resource::<Clock>().steps;

            assert!(
                steps < STEPS_TILL_A_HEAP_SLEEPS,
                "lifted by {lifted_by} mm: awake after {steps}"
            );

            game.advance(A_SIXTIETH);
        }
    }
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_step_costs_while_pieces_tumble_in_a_flat_scene() {
    const STEPS: usize = 420;
    const RUNS: usize = 5;

    for heaps in [2, 8, 16] {
        for is_flat in [true, false] {
            let scene = heaps_dropped(heaps, is_flat);
            let mut runs: Vec<Vec<f64>> = Vec::new();
            let mut loose = 0;

            for _ in 0..RUNS {
                let mut game = begun(&scene);

                runs.push(
                    (0..STEPS)
                        .map(|_| {
                            let began = Instant::now();

                            game.advance(A_SIXTIETH);
                            began.elapsed().as_secs_f64() * 1e3
                        })
                        .collect(),
                );
                loose = game
                    .world
                    .query_filtered::<(), (With<Shard>, With<Body>)>()
                    .iter(&game.world)
                    .count();
            }

            let least: Vec<f64> = (0..STEPS)
                .map(|step| {
                    runs.iter()
                        .map(|run| run[step])
                        .fold(f64::INFINITY, f64::min)
                })
                .collect();
            let slowest = least.iter().copied().fold(0.0, f64::max);
            let worst_second = least
                .windows(60)
                .map(|second| second.iter().sum::<f64>() / 60.0)
                .fold(0.0, f64::max);
            let at_the_end = least[STEPS - 60..].iter().sum::<f64>() / 60.0;

            println!(
                "{loose} loose, flat {is_flat}: {worst_second:.2} ms a step in the worst second, {slowest:.2} in the slowest step, {at_the_end:.3} as they lie"
            );
        }
    }
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_cutting_what_is_flat_costs() {
    const RUNS: usize = 20;

    let parting = |pieces, further| Parting {
        pieces,
        seed: 3,
        further,
    };
    let sprite = Sprite::default();
    let shape = FlatShape {
        wide: 1.6,
        high: 1.0,
        round: 0.2,
        ..FlatShape::default()
    };
    let Cut {
        points, triangles, ..
    } = shape.cut().expect("a cut");
    let corners: Vec<[f32; 2]> = points.iter().map(Vec2::to_array).collect();
    let least = |cuts: &dyn Fn()| -> Duration {
        (0..RUNS)
            .map(|_| {
                let began = Instant::now();

                cuts();
                began.elapsed()
            })
            .min()
            .unwrap_or_default()
    };

    for (pieces, further) in [
        (24, None),
        (128, None),
        (24, Further::of(1, 5)),
        (128, Further::of(1, 5)),
    ] {
        let of_a_shape = least(&|| {
            let cutout = laurus_asset::Cutout::outlined(&corners, &triangles);

            FlatPieces::of(&cutout, parting(pieces, further)).expect("pieces");
        });
        let of_a_picture = least(&|| {
            PictureCut::of(&sprite, parting(pieces, further))
                .in_pieces(1.0, is_in_the_ring)
                .expect("pieces");
        });

        println!(
            "{pieces} pieces, {further:?}: a shape {of_a_shape:?}, a picture {of_a_picture:?}"
        );
    }
}
