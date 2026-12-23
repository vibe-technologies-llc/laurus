use laurus_physics::{Breaks, Shard};
use laurus_scene::{Clock, Scene};
use toml::Table;

use super::{
    A_SIXTIETH, CRATE_WEIGHS, FAST, GRAVITY, MOST_SUNK_AT_REST, RATES, SEEN_FROM_ABOVE,
    SEEN_FROM_THE_SIDE, SHARE_PRESSING_APART_GIVES, STEPS_TILL_ALL_LIES, all_lies_still,
    breaks_after, cards, deepest_sunk, joules_of_all, loose_of, scene, thrown,
};
use crate::{
    breaking::tests::{
        back_from, begun, entity, knows_its_pieces, lie, plays_until, section, shards_of,
    },
    game::{Game, Taped},
    motion::stands_now,
};

const WHILE_PIECES_TUMBLE: u64 = 150;
const NUMBERED_AFTER: [usize; 4] = [0, 1, 5, 11];
const MOST_THE_SMALLER_SINK_AT_REST: f64 = 0.015;

fn breaking_on(mut scene: Scene, further_over: f32) -> Scene {
    for entity in scene.entities.values_mut() {
        if let Some(breaks) = entity.part::<Breaks>() {
            *entity = entity.clone().with(&Breaks {
                further: 1,
                further_into: 4,
                further_over,
                ..breaks
            });
        }
    }

    scene
}

fn begun_numbered_after(before: usize, scene: &Scene) -> Game {
    let mut game = Game::default();

    knows_its_pieces(&mut game, scene);

    for _ in 0..before {
        game.world.spawn_empty();
    }

    game.begin(scene).expect("it begins");
    game
}

fn of_cards(scene: &Scene) -> Game {
    let mut game = begun(scene);

    cards::knows_its_pictures(&mut game, scene, cards::is_in_the_ring);
    game
}

fn smaller_pieces(game: &mut Game, name: &str, first: u32) -> Vec<Shard> {
    shards_of(game, name)
        .into_iter()
        .map(|(_, shard)| shard)
        .filter(|shard| shard.number >= first)
        .collect()
}

#[test]
fn pieces_seen_from_the_side_and_from_above_break_again_the_same_to_the_bit_and_on_a_tape() {
    for text in [SEEN_FROM_THE_SIDE, SEEN_FROM_ABOVE] {
        let scene = breaking_on(scene(text), 15.0);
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

        assert!(smaller_pieces(&mut game, "dropped", 28).len() > 3);
        assert!(slowest == sixtieth && sixtieth == fast);
        assert_eq!(lie(&mut game), lie(&mut again));
    }
}

#[test]
fn pieces_of_pieces_in_a_plane_come_to_rest_beside_one_another_with_no_more_energy_than_the_fall() {
    let mut scene = breaking_on(scene(SEEN_FROM_THE_SIDE), 15.0);

    scene
        .entities
        .retain(|id, _| ["floor", "dropped"].contains(&id.as_str()));

    for before in NUMBERED_AFTER {
        let mut game = begun_numbered_after(before, &scene);

        let fell_from = stands_now(&game.world, entity(&game, "dropped")).at.y;
        let of_the_fall = CRATE_WEIGHS * GRAVITY * fell_from;
        let broke_at = breaks_after(&mut game, "dropped");

        let joules = |game: &mut Game| {
            let pieces = loose_of(game, "dropped");
            let lifted: f64 = pieces
                .iter()
                .map(|(piece, kilograms)| {
                    kilograms * GRAVITY * stands_now(&game.world, *piece).at.y
                })
                .sum();
            let together: f64 = pieces.iter().map(|(_, kilograms)| kilograms).sum();

            assert!((together - CRATE_WEIGHS).abs() < 1.0, "{together}");

            joules_of_all(game, &pieces) + lifted
        };
        let mut left = joules(&mut game);

        while !all_lies_still(&mut game) {
            let steps = game.world.resource::<Clock>().steps - broke_at;

            assert!(steps < STEPS_TILL_ALL_LIES, "all lies still by then");

            game.advance(A_SIXTIETH);

            let now = joules(&mut game);

            assert!(
                now < left + of_the_fall * SHARE_PRESSING_APART_GIVES,
                "{now} after {left}"
            );

            left = left.min(now);
        }

        let sunk = deepest_sunk(&mut game, "dropped");

        assert!(smaller_pieces(&mut game, "dropped", 28).len() > 3);
        assert!(
            sunk < MOST_THE_SMALLER_SINK_AT_REST,
            "{sunk} numbered after {before}"
        );
    }
}

#[test]
fn pieces_of_a_flat_shape_and_of_a_sprite_break_again_the_same_and_come_back_from_a_save() {
    let scene = breaking_on(scene(cards::SEEN_FROM_THE_SIDE), 6.0);
    let [slowest, sixtieth, fast] = RATES.map(|frame| {
        let mut game = of_cards(&scene);

        plays_until(&mut game, frame, WHILE_PIECES_TUMBLE);
        lie(&mut game)
    });

    let mut game = of_cards(&scene);

    plays_until(&mut game, A_SIXTIETH, WHILE_PIECES_TUMBLE);

    let section = section(&mut game, &scene);
    let read: Table = section.to_string().parse().expect("toml");
    let mut back = back_from(&read, &scene, WHILE_PIECES_TUMBLE);

    cards::knows_its_pictures(&mut back, &scene, cards::is_in_the_ring);

    for (name, first, kilograms) in [
        ("plate", 24, cards::PLATE_WEIGHS),
        ("ring", 20, cards::RING_WEIGHS),
    ] {
        let together: f64 = loose_of(&mut game, name)
            .iter()
            .map(|(_, kilograms)| kilograms)
            .sum();

        assert!(smaller_pieces(&mut game, name, first).len() > 3, "{name}");
        assert!(
            (together / kilograms - 1.0).abs() < 0.01,
            "{name}: {together}"
        );
    }

    assert!(slowest == sixtieth && sixtieth == fast);
    assert_eq!(lie(&mut back), lie(&mut game));

    for game in [&mut game, &mut back] {
        plays_until(game, A_SIXTIETH, WHILE_PIECES_TUMBLE + STEPS_TILL_ALL_LIES);

        assert!(all_lies_still(game));

        for name in ["plate", "ring"] {
            assert!(deepest_sunk(game, name) < MOST_SUNK_AT_REST);
        }
    }
}
