use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_physics::{Moving, Walker, Walking};
use laurus_scene::{Place, Scene};

use super::{A_SIXTIETH, after_steps, at, entity, has_arrived, saved, until};
use crate::{
    game::Game,
    navigation::Navigates,
    saves::{changes_in, comes_back_in},
};

const RATES: [u64; 3] = [30, 60, 240];
const WIDTH: f64 = 0.5;
const HEIGHT: f64 = 1.2;
const STANDS_BELOW: f64 = 0.5;

const A_LEDGE_A_STAIR_AND_A_LADDER: &str = r#"
laurus = "scene"
version = 1
flat = {}

[entities.ground]
place.at = [0.0, 8.0, 0.0]
tilemap = {
    feels = """
platform 8
ladder 9
slope 0 1 10
""",
    tiles = """
. . . . . . . . . . . . . . . . . . . . . . . . . . . . . . . .
. . . . . . . . . . . . . . . . . . . . . . . . . . . . . . . .
. . . . . . . . . . . . . . . . . . . . . . . . . . . . . . . .
. . . . . . . . . . . . . . . . . . . . . . . . 9 8 8 8 8 . . .
. . . 1 1 1 1 1 1 1 1 1 . . . . . . . . . . . . 9 . . . . . . .
. . . . . . . . . . . . . . . . . . . . . . . . 9 . . . . . . .
. . . . . . . . . . . . . . . 10 1 1 1 1 1 . . . 9 . . . . . . .
. . . . . . . . . . . . . . 10 1 1 1 1 1 1 . . . 9 . . . . . . .
1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1
"""
}
solid.shape = "mesh"
"#;

const A_LONG_FLOOR: &str = r#"
laurus = "scene"
version = 1
flat = {}

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [400.0, 1.0, 1.0]
"#;

const A_CORRIDOR_FROM_ABOVE: &str = r#"
laurus = "scene"
version = 1
flat.falls = false

[entities.over]
place.at = [0.0, 2.0, 0.0]
solid.size = [30.0, 1.0, 1.0]

[entities.under]
place.at = [0.0, -2.0, 0.0]
solid.size = [30.0, 1.0, 1.0]
"#;

fn someone(id: &str, at: [f64; 2], more: &str) -> String {
    let [x, y] = at;

    format!(
        "\n[entities.{id}]\nplace.at = [{x:?}, {y:?}, 0.0]\n\
         walker = {{ height = {HEIGHT}, width = {WIDTH}, step = 0.2 }}\n{more}\n"
    )
}

fn sent(id: &str, at: [f64; 2], to: [f64; 2], more: &str) -> String {
    let [x, y] = to;

    someone(
        id,
        at,
        &format!("navigates = {{ to = [{x:?}, {y:?}, 0.0], speed = 2.0{more} }}"),
    )
}

fn begun(scene: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn everyone(game: &mut Game) -> BTreeMap<Entity, (DVec3, f64)> {
    let mut all = game.world.query::<(Entity, &Place, &Moving, &Walker)>();

    all.iter(&game.world)
        .map(|(entity, place, moving, _)| {
            (
                entity,
                (DVec3::from(place.at), f64::from(moving.velocity.x)),
            )
        })
        .collect()
}

fn most_seconds_two_walk_through_each_other(
    game: &mut Game,
    seconds: usize,
    arrive: &[&str],
) -> f64 {
    let mut through: BTreeMap<[Entity; 2], usize> = BTreeMap::new();

    for step in 0..seconds * 60 {
        game.advance(A_SIXTIETH);

        let all = everyone(game);

        for (one, (at, goes)) in &all {
            for (other, (there, comes)) in all.range(*one..).skip(1) {
                let is_in_one_place =
                    (at.x - there.x).abs() < WIDTH / 2.0 && (at.y - there.y).abs() < HEIGHT / 2.0;
                let both_walk = goes.abs() > STANDS_BELOW && comes.abs() > STANDS_BELOW;

                if is_in_one_place && both_walk && goes * comes < 0.0 {
                    *through.entry([*one, *other]).or_default() += 1;
                }
            }
        }

        if arrive.iter().all(|id| has_arrived(game, id)) {
            break;
        }

        assert!(
            step + 1 < seconds * 60,
            "{:?}",
            arrive
                .iter()
                .map(|id| (*id, at(game, id), has_arrived(game, id)))
                .collect::<Vec<_>>()
        );
    }

    through.values().max().copied().unwrap_or_default() as f64 / 60.0
}

#[test]
fn two_who_meet_on_a_ledge_or_a_stair_let_one_another_by_and_neither_falls_off() {
    for [one, other] in [[[3.7, 4.0], [11.3, 4.0]], [[13.0, 0.0], [19.0, 2.0]]] {
        let mut game = begun(&format!(
            "{A_LEDGE_A_STAIR_AND_A_LADDER}{}{}",
            sent("one", one, other, ""),
            sent("other", other, one, "")
        ));

        let through = most_seconds_two_walk_through_each_other(&mut game, 20, &["one", "other"]);

        assert!(through < 0.1, "{one:?}: {through}");

        for (id, to) in [("one", other), ("other", one)] {
            let ends = at(&game, id);

            assert!(ends.distance(DVec3::new(to[0], to[1], 0.0)) < 0.4, "{ends}");
        }
    }
}

#[test]
fn two_whose_layers_go_through_one_another_make_room_all_the_same() {
    let sent = |id: &str, from: f64, to: f64| {
        sent(id, [from, 0.0], [to, 0.0], "").replace(
            "step = 0.2",
            "step = 0.2, layer = \"people\", passes = \"people\"",
        )
    };
    let mut game = begun(&format!(
        "{A_LONG_FLOOR}{}{}",
        sent("one", -4.0, 4.0),
        sent("other", 4.0, -4.0)
    ));

    let through = most_seconds_two_walk_through_each_other(&mut game, 12, &["one", "other"]);

    assert!(through < 0.1, "{through}");
}

#[test]
fn a_ladder_come_down_at_any_pace_is_got_off_at_its_foot() {
    for speed in [0.7, 1.0, 1.6, 2.0, 2.4, 3.0, 4.2] {
        let mut game = begun(&format!(
            "{A_LEDGE_A_STAIR_AND_A_LADDER}{}",
            someone(
                "one",
                [27.0, 5.0],
                &format!("navigates = {{ to = [28.0, 0.0, 0.0], speed = {speed:?} }}")
            )
        ));

        assert!(
            until(&mut game, 40, |game| has_arrived(game, "one")),
            "{speed}: {}",
            at(&game, "one")
        );
    }
}

#[test]
fn a_crowd_going_up_and_down_a_ladder_seen_from_the_side_shares_it_and_all_arrive() {
    let up: Vec<String> = (0..5).map(|nth| format!("up-{nth}")).collect();
    let down: Vec<String> = (0..5).map(|nth| format!("down-{nth}")).collect();
    let mut scene = A_LEDGE_A_STAIR_AND_A_LADDER.to_owned();

    for (nth, id) in up.iter().enumerate() {
        let from = [21.3 + 0.5 * nth as f64, 0.0];

        scene += &sent(id, from, [28.0 - 0.6 * nth as f64, 5.0], "");
    }

    for (nth, id) in down.iter().enumerate() {
        let from = [25.8 + 0.6 * nth as f64, 5.0];

        scene += &sent(id, from, [30.8 - 0.6 * nth as f64, 0.0], "");
    }

    let mut game = begun(&scene);
    let all: Vec<&str> = up.iter().chain(&down).map(String::as_str).collect();

    most_seconds_two_walk_through_each_other(&mut game, 90, &all);
}

#[test]
fn who_waits_for_a_ladder_on_a_walkway_too_short_for_the_queue_never_backs_off_its_edge() {
    let ids = ["one", "another", "third", "last"];
    let short = A_LEDGE_A_STAIR_AND_A_LADDER.replace("9 8 8 8 8 .", "9 8 8 . . .");
    let mut scene = short.clone();

    for (nth, id) in ids.iter().enumerate() {
        scene += &sent(
            id,
            [25.2 + 0.5 * nth as f64, 5.0],
            [30.0 - 0.6 * nth as f64, 0.0],
            "",
        );
    }

    let mut game = begun(&scene);

    let fell = until(&mut game, 60, |game| {
        ids.iter().any(|id| {
            let at = at(game, id);

            (0.3..4.7).contains(&at.y) && (at.x - 24.5).abs() > 0.6
        })
    });

    assert_ne!(short, A_LEDGE_A_STAIR_AND_A_LADDER);
    assert!(!fell);
    assert!(ids.iter().all(|id| has_arrived(&game, id)));
}

#[test]
fn two_crowds_heading_opposite_ways_pass_by_one_another_and_nobody_walks_through_anybody() {
    let mut scene = A_LONG_FLOOR.to_owned();
    let mut all = Vec::new();

    for nth in 0..8 {
        let far = 3.0 + f64::from(nth) * 0.9;

        for (side, toward) in [("left", -1.0), ("right", 1.0)] {
            let id = format!("{side}-{nth}");

            scene += &sent(&id, [far * toward, 0.0], [-(far + 1.0) * toward, 0.0], "");
            all.push(id);
        }
    }

    let mut game = begun(&scene);
    let all: Vec<&str> = all.iter().map(String::as_str).collect();

    let through = most_seconds_two_walk_through_each_other(&mut game, 40, &all);

    assert!(through < 0.1, "{through}");
}

#[test]
fn who_walks_faster_keeps_behind_who_walks_slower_a_while_and_then_goes_by() {
    let mut game = begun(&format!(
        "{A_LONG_FLOOR}{}{}",
        someone(
            "slow",
            [2.0, 0.0],
            "navigates = { to = [20.0, 0.0, 0.0], speed = 0.8 }"
        ),
        someone(
            "fast",
            [0.0, 0.0],
            "navigates = { to = [20.0, 0.0, 0.0], speed = 3.0 }"
        )
    ));

    let ahead = |game: &Game| at(game, "slow").x - at(game, "fast").x;

    let comes_up = until(&mut game, 5, |game| ahead(game) < WIDTH + 0.3);
    let is_through_at_once = until(&mut game, 1, |game| ahead(game) < WIDTH);
    let goes_by = until(&mut game, 6, |game| ahead(game) < -WIDTH);

    assert!(comes_up && !is_through_at_once && goes_by);
}

#[test]
fn who_stands_where_another_is_sent_makes_room_along_the_ledge_and_comes_back() {
    let mut game = begun(&format!(
        "{A_LEDGE_A_STAIR_AND_A_LADDER}{}{}",
        sent("stands", [10.9, 4.0], [11.1, 4.0], ""),
        sent("comes", [4.0, 4.0], [11.1, 4.0], "")
    ));

    let are_there = until(&mut game, 20, |game| {
        has_arrived(game, "comes") && has_arrived(game, "stands")
    });
    let apart = (at(&game, "stands").x - at(&game, "comes").x).abs();

    assert!(are_there);
    assert!(apart > WIDTH, "{apart}");
    assert!((at(&game, "stands").y - 4.0).abs() < 0.1);

    let comes = entity(&game, "comes");

    game.world
        .get_mut::<Navigates>(comes)
        .expect("it navigates")
        .to = Some([4.0, 4.0, 0.0]);

    assert!(until(&mut game, 10, |game| (at(game, "stands").x - 11.0)
        .abs()
        < 0.3
        && has_arrived(game, "comes")));
}

fn walks_by_itself(game: &mut Game, id: &str, across: f32) {
    let one = entity(game, id);

    game.world.get_mut::<Walking>(one).expect("it walks").wanted = Vec3::X * across;
}

#[test]
fn whoever_nobody_leads_is_let_by_as_they_come_and_gone_by_as_they_stand() {
    let mut game = begun(&format!(
        "{A_LONG_FLOOR}{}{}{}",
        someone("person", [4.0, 0.0], ""),
        sent("comes", [0.0, 0.0], [12.0, 0.0], ""),
        sent("chases", [-8.0, 0.0], [4.0, 0.0], "")
    ));

    assert!(until(&mut game, 12, |game| has_arrived(game, "comes")));
    assert!(!until(&mut game, 4, |game| has_arrived(game, "chases")));

    let [person, chases] = ["person", "chases"].map(|id| at(&game, id).x);

    assert!((person - 4.0).abs() < 0.05, "{person}");
    assert!(chases < person - WIDTH + 0.02, "{chases}");

    game.world
        .get_mut::<Navigates>(entity(&game, "comes"))
        .expect("it navigates")
        .to = Some([-12.0, 0.0, 0.0]);

    for _ in 0..4 * 60 {
        walks_by_itself(&mut game, "person", 2.0);
        game.advance(A_SIXTIETH);
    }

    assert!(at(&game, "person").x > 11.0, "{}", at(&game, "person"));
    assert!(until(&mut game, 12, |game| has_arrived(game, "comes")));
}

#[test]
fn who_makes_room_does_so_alike_at_every_rate_of_frames() {
    let scene = format!(
        "{A_LEDGE_A_STAIR_AND_A_LADDER}{}{}{}{}",
        sent("one", [3.7, 4.0], [11.3, 4.0], ""),
        sent("other", [11.3, 4.0], [3.7, 4.0], ""),
        sent("up", [22.0, 0.0], [28.0, 5.0], ""),
        sent("down", [28.0, 5.0], [22.0, 0.0], "")
    );
    let looks_at = [100, 130, 160, 190, 220, 250, 280, 310, 400, 700];

    let [slow, sixtieth, fast] = RATES.map(|rate| {
        let mut game = begun(&scene);

        looks_at.map(|steps| {
            after_steps(&mut game, steps, |_| {
                Duration::from_nanos(1_000_000_000 / rate + 1)
            });

            ["one", "other", "up", "down"].map(|id| {
                let lets_by = game
                    .world
                    .get::<Walker>(entity(&game, id))
                    .is_some_and(|walker| walker.lets_by);

                (at(&game, id), lets_by)
            })
        })
    });

    let have_made_room = slow.iter().flatten().any(|(_, lets_by)| *lets_by);

    assert_eq!(slow, sixtieth);
    assert_eq!(sixtieth, fast);
    assert!(have_made_room);
}

#[test]
fn a_save_made_as_one_lets_another_by_goes_on_and_both_arrive() {
    let whole = format!(
        "{A_LEDGE_A_STAIR_AND_A_LADDER}{}{}",
        sent("one", [3.7, 4.0], [11.3, 4.0], ""),
        sent("other", [11.3, 4.0], [3.7, 4.0], "")
    );
    let mut game = begun(&whole);

    let scene = Scene::read(&whole, game.registry()).expect("a scene");
    let are_in_one_place = until(&mut game, 12, |game| {
        (at(game, "one").x - at(game, "other").x).abs() < 0.1
    });
    let section = saved(&mut game, &scene);

    let mut back = Game::default();

    let changed = changes_in(&section, back.registry())
        .and_then(|changes| changes.made_to(scene))
        .expect("a scene");

    back.fill(&changed).expect("it is filled");
    comes_back_in(&mut back.world, &section);
    back.comes_to_life();

    assert!(are_in_one_place);
    assert!(until(&mut back, 20, |game| has_arrived(game, "one")
        && has_arrived(game, "other")));

    for id in ["one", "other"] {
        assert!((at(&back, id).y - 4.0).abs() < 0.1, "{}", at(&back, id));
        assert!(
            !back
                .world
                .get::<Walker>(entity(&back, id))
                .expect("a walker")
                .lets_by
        );
    }
}

#[test]
fn two_crowds_in_a_corridor_seen_from_above_step_round_one_another() {
    let mut scene = A_CORRIDOR_FROM_ABOVE.to_owned();
    let mut all = Vec::new();

    for nth in 0..6 {
        let far = 3.0 + f64::from(nth) * 0.8;
        let row = f64::from(nth % 3) * 0.8 - 0.8;

        for (side, toward) in [("left", -1.0), ("right", 1.0)] {
            let id = format!("{side}-{nth}");

            scene += &sent(&id, [far * toward, row], [-(far + 1.0) * toward, row], "");
            all.push(id);
        }
    }

    let mut game = begun(&scene);
    let mut nearest = f64::INFINITY;

    let is_over = (0..40 * 60).any(|_| {
        game.advance(A_SIXTIETH);

        let places: Vec<DVec3> = all.iter().map(|id| at(&game, id)).collect();

        for (index, one) in places.iter().enumerate() {
            for other in &places[index + 1..] {
                nearest = nearest.min(one.distance(*other));
            }
        }

        all.iter().all(|id| has_arrived(&game, id))
    });

    assert!(is_over);
    assert!(nearest > 0.9 * WIDTH, "{nearest}");
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_hundred_who_make_room_cost() {
    const THROUGH_ONE_ANOTHER: &str = "step = 0.2, layer = \"people\", passes = \"people\"";

    for (kind, floor, layers) in [
        ("from the side", A_LONG_FLOOR, "step = 0.2"),
        (
            "from the side through one another",
            A_LONG_FLOOR,
            THROUGH_ONE_ANOTHER,
        ),
        (
            "from above",
            "laurus = \"scene\"\nversion = 1\nflat.falls = false\n",
            "step = 0.2",
        ),
    ] {
        let mut scene = floor.to_owned();

        for nth in 0..50 {
            let far = 2.0 + f64::from(nth) * 0.7;

            for (side, toward) in [("left", -1.0), ("right", 1.0)] {
                scene += &sent(
                    &format!("{side}-{nth}"),
                    [far * toward, 0.0],
                    [-(far + 40.0) * toward, 0.0],
                    "",
                )
                .replace("step = 0.2", layers);
            }
        }

        let mut game = begun(&scene);

        after_steps(&mut game, 120, |_| A_SIXTIETH);

        let begun = Instant::now();

        after_steps(&mut game, 720, |_| A_SIXTIETH);

        println!(
            "a hundred {kind}: {:.0} us a step",
            begun.elapsed().as_secs_f64() * 1e6 / 600.0
        );
    }
}
