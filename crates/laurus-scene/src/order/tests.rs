use std::collections::BTreeSet;

use super::between;
use crate::{id::Id, registry::Registry, scene::Scene};

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn ids(all: &[&str]) -> Vec<Id> {
    all.iter().map(|text| id(text)).collect()
}

fn read(body: &str) -> Scene {
    Scene::read(
        &format!("laurus = \"scene\"\nversion = 1\n{body}"),
        &Registry::default(),
    )
    .expect("a scene")
}

fn stood(scene: &mut Scene, sequence: &[&str], moved: &[&str]) -> usize {
    let sequence = ids(sequence);
    let moved: BTreeSet<Id> = ids(moved).into_iter().collect();

    let orders = scene.orders_to_stand_in(&sequence, &moved);
    let written_anew = orders.len();

    scene.takes_orders(orders);

    assert!(scene.stand_in(&sequence), "{sequence:?} in {scene:?}");
    assert_eq!(scene.siblings(None), sequence);

    written_anew
}

fn order_of(scene: &Scene, of: &str) -> Option<String> {
    scene.entities[&id(of)].order.as_ref().map(Id::to_string)
}

#[test]
fn an_order_is_found_between_any_two_there_is_room_between() {
    let some = [
        "a", "a-", "a--1", "a-b", "a/b", "a/b-", "a0", "a00", "ab", "b", "hut/cup", "hut/door",
        "hut0", "z", "zz",
    ]
    .map(id);

    for (at, lower) in some.iter().enumerate() {
        for upper in &some[at + 1..] {
            let found = between(Some(lower), Some(upper));

            if upper.as_str() == format!("{lower}-") {
                assert_eq!(found, None);
            } else {
                assert!(
                    found
                        .as_ref()
                        .is_some_and(|found| lower < found && found < upper),
                    "{found:?} between {lower} and {upper}"
                );
            }

            assert_eq!(between(Some(upper), Some(lower)), None);
        }

        assert!(between(Some(lower), None).is_some_and(|after| after > *lower));
        assert!(between(None, Some(lower)).is_some_and(|before| before < *lower));
        assert_eq!(between(Some(lower), Some(lower)), None);
    }

    assert_eq!(between(None, Some(&id("-"))), None);
    assert_eq!(between(None, Some(&id("hut/cup"))), Some(id("hut/b")));
    assert_eq!(between(Some(&id("hut/cup")), None), Some(id("hut/d")));
}

#[test]
fn siblings_without_an_order_stand_by_their_ids_and_one_with_it_as_if_that_were_its_id() {
    let scene = read(
        "[entities.chair]\n[entities.barrel]\n[entities.apple]\norder = \"c\"\n[entities.zeb]\n\
         [entities.lid]\nparent = \"barrel\"\norder = \"z\"\n[entities.rim]\nparent = \"barrel\"",
    );

    let children = scene.children();

    assert_eq!(
        scene.siblings(None),
        ids(&["barrel", "apple", "chair", "zeb"])
    );
    assert_eq!(scene.siblings(Some(&id("barrel"))), ids(&["rim", "lid"]));
    assert_eq!(children[&Some(&id("barrel"))], [&id("rim"), &id("lid")]);
}

#[test]
fn moving_one_writes_its_order_alone_and_none_where_its_id_is_enough() {
    let mut scene = read("[entities.a]\n[entities.b]\n[entities.c]\n[entities.d]");

    assert_eq!(stood(&mut scene, &["a", "d", "b", "c"], &["d"]), 1);
    assert_eq!(order_of(&scene, "d").as_deref(), Some("ai"));

    assert_eq!(stood(&mut scene, &["b", "a", "d", "c"], &["b"]), 1);
    assert_eq!(stood(&mut scene, &["a", "b", "d", "c"], &["b"]), 1);
    assert_eq!(stood(&mut scene, &["a", "b", "c", "d"], &["d"]), 1);
    assert_eq!(stood(&mut scene, &["a", "b", "c", "d"], &["b"]), 1);
    assert_eq!(
        scene,
        read("[entities.a]\n[entities.b]\n[entities.c]\n[entities.d]")
    );
}

#[test]
fn doubled_orders_stand_by_their_ids_and_one_let_go_between_them_moves_as_few_as_it_must() {
    let mut scene = read(
        "[entities.a]\n[entities.p]\norder = \"m\"\n[entities.q]\norder = \"m\"\n\
         [entities.r]\norder = \"m\"\n[entities.z]",
    );

    assert_eq!(scene.siblings(None), ids(&["a", "p", "q", "r", "z"]));
    assert_eq!(
        stood(&mut scene, &["p", "z", "q", "r", "a"], &["z", "a"]),
        3
    );
    assert_eq!(order_of(&scene, "q").as_deref(), Some("m"));
    assert_eq!(order_of(&scene, "r").as_deref(), Some("m"));
}

#[test]
fn where_there_is_no_room_at_all_a_neighbour_moves_too() {
    let mut scene = read("[entities.a]\n[entities.a-]\n[entities.x]");

    assert_eq!(stood(&mut scene, &["a", "x", "a-"], &["x"]), 2);

    let mut crowded = read(
        "[entities.p]\norder = \"b\"\n[entities.q]\norder = \"b-\"\n[entities.r]\norder = \"b--\"\n\
         [entities.s]\norder = \"b---\"\n[entities.t]\norder = \"b----\"\n[entities.x]",
    );

    stood(&mut crowded, &["p", "q", "x", "r", "s", "t"], &["x"]);
}

#[test]
fn many_moved_together_stand_as_they_are_asked_to() {
    let named: Vec<String> = (0..300).map(|number| format!("box-{number}")).collect();
    let body: String = named
        .iter()
        .map(|name| format!("[entities.{name}]\n"))
        .collect();
    let mut scene = read(&format!("{body}[entities.a]\n[entities.z]"));

    let mut sequence = vec!["a"];

    sequence.extend(named.iter().map(String::as_str));
    sequence.push("z");

    let moved: Vec<&str> = sequence[1..=300].to_vec();
    let written = stood(&mut scene, &sequence, &moved);

    let longest = scene
        .entities
        .values()
        .filter_map(|written| Some(written.order.as_ref()?.as_str().len()))
        .max();

    assert!(written <= 300);
    assert!(longest.is_some_and(|longest| longest <= 12), "{longest:?}");
}

#[test]
fn thousands_of_moves_keep_to_what_was_asked_and_orders_stay_short() {
    const SIBLINGS: usize = 24;
    const MOVES: usize = 4000;

    let named: Vec<String> = (0..SIBLINGS)
        .map(|number| format!("box-{number}"))
        .collect();
    let body: String = named
        .iter()
        .map(|name| format!("[entities.{name}]\n"))
        .collect();
    let mut scene = read(&body);
    let mut dice = 7_usize;

    let mut rolled = |sides: usize| {
        dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);

        (dice >> 33) % sides
    };
    let mut longest = 0;

    for turn in 0..MOVES {
        let mut sequence = scene.siblings(None);

        let moved = sequence.remove(rolled(SIBLINGS));
        let to = if turn < MOVES / 2 {
            rolled(SIBLINGS)
        } else {
            turn % 2
        };

        sequence.insert(to, moved.clone());

        let orders = scene.orders_to_stand_in(&sequence, &[moved].into());

        assert!(orders.len() <= 1);

        scene.takes_orders(orders);

        assert_eq!(scene.siblings(None), sequence);

        longest = scene
            .entities
            .values()
            .filter_map(|written| Some(written.order.as_ref()?.as_str().len()))
            .fold(longest, usize::max);
    }

    assert!(longest < 64, "{longest}");
}
