use std::collections::BTreeSet;

use laurus_fuzz::Dice;
use toml::Value;

use super::{GATE, LANTERN, MOST, TOWN, id, prefabs, read, town, unfolded};
use crate::{
    id::Id,
    prefab::{Differing, Piece, Prefabs, Said},
    registry::Registry,
    scene::{Scene, Written},
};

const SCENES: usize = 400;
const MOST_CHANGES: usize = 12;

fn made_other(scene: &mut Scene, turn: usize, dice: &mut Dice) {
    let ids: Vec<Id> = scene.entities.keys().cloned().collect();
    let of = dice.one_of(&ids).expect("an entity").clone();
    let other = dice.one_of(&ids).expect("an entity").clone();
    let written = scene.entities.get_mut(&of).expect("it is there");

    match dice.below(9) {
        0 => written.name = dice.one_in(3).then(|| format!("Name {turn}")),

        1 => {
            written.parts.remove("lamp");
        }

        2 | 3 => {
            let lumens = Value::Float(f64::from(u32::try_from(turn).expect("a turn")));

            written
                .parts
                .entry("lamp".to_owned())
                .or_default()
                .insert("lumens".to_owned(), lumens);
        }

        4 => {
            if let Some(lamp) = written.parts.get_mut("lamp") {
                lamp.remove("kelvin");
            }
        }

        5 => {
            for gone in scene.with_all_below(&of) {
                scene.entities.remove(&gone);
            }

            let is_left_hanging = |written: &Written, scene: &Scene| {
                written
                    .parent
                    .as_ref()
                    .is_some_and(|parent| !scene.entities.contains_key(parent))
            };

            while let Some(gone) = scene
                .entities
                .iter()
                .find(|(_, written)| is_left_hanging(written, scene))
                .map(|(id, _)| id.clone())
            {
                scene.entities.remove(&gone);
            }

            let bare =
                |id: &Id| id.is_inside() && id.around().any(|id| !scene.entities.contains_key(&id));
            let left: Vec<_> = scene
                .entities
                .keys()
                .filter(|id| bare(id))
                .cloned()
                .collect();

            for id in left {
                scene.entities.remove(&id);
            }
        }

        6 if of.is_inside() && !other.is_in(&of) && other != of => {
            let was = written.parent.replace(other);

            if scene.is_a_forest().is_err() {
                scene.entities.get_mut(&of).expect("it is there").parent = was;
            }
        }

        7 => written.order = Some(other),

        _ => {
            let added = Written {
                parent: Some(of),
                ..Written::default()
            };

            scene.entities.insert(id(&format!("added-{turn}")), added);
        }
    }
}

fn made(turn: u64) -> Scene {
    let mut dice = Dice::new(turn, "differing");
    let mut scene = unfolded(&town(), TOWN);

    for change in 0..=dice.below(MOST_CHANGES) {
        if scene.entities.is_empty() {
            break;
        }

        made_other(&mut scene, change, &mut dice);
    }

    scene
}

fn everything(prefabs: &Prefabs, scene: &Scene, placed: &Id) -> Differing {
    prefabs
        .differing(scene, placed, None, &Registry::default())
        .expect("it is told")
}

#[test]
fn what_differs_is_what_is_written_over_many_made_scenes() {
    let prefabs = town();
    let registry = Registry::default();
    let mut seen = 0;

    for turn in 0..SCENES as u64 {
        let scene = made(turn);

        let folded = prefabs.folded(&scene, &registry).expect("it folds");
        let again = prefabs.unfolded(&folded, MOST).expect("it unfolds");

        assert_eq!(
            again.scene.plainly(&registry),
            scene.clone().plainly(&registry),
            "{turn}"
        );

        for placed in scene.entities.keys().filter(|id| !id.is_inside()) {
            let differing = everything(&prefabs, &scene, placed);
            let written: Vec<_> = folded.inside(placed).collect();
            let told: Vec<_> = differing
                .iter()
                .map(|(id, differs)| (id, &differs.change))
                .collect();

            seen += told.len();

            assert_eq!(told, written, "{turn}");

            for id in scene.entities.keys().chain(differing.keys()) {
                let alone = prefabs
                    .differing(&scene, placed, Some(id), &registry)
                    .expect("it is told");
                let expected: Differing = differing
                    .get_key_value(id)
                    .map(|(id, differs)| (id.clone(), differs.clone()))
                    .into_iter()
                    .collect();

                assert_eq!(alone, expected, "{turn}, {id}");
            }
        }
    }

    assert!(seen > SCENES);
}

#[test]
fn what_is_told_to_differ_is_all_that_is_there_to_be_moved_out() {
    let prefabs = town();
    let registry = Registry::default();

    for turn in 0..SCENES as u64 {
        let scene = made(turn);
        let mut folded = prefabs.folded(&scene, &registry).expect("it folds");

        for placed in scene.entities.keys().filter(|id| !id.is_inside()) {
            let differing = everything(&prefabs, &scene, placed);
            let pieces: Vec<_> = differing
                .iter()
                .flat_map(|(id, differs)| {
                    differs
                        .says()
                        .into_iter()
                        .map(|said| Piece::Of(id.clone(), said))
                })
                .collect();

            let out = folded.moves_out(placed, &pieces);

            assert_eq!(folded.inside(placed).next(), None, "{turn}");
            assert_eq!(out.len(), differing.len(), "{turn}");
            assert!(
                differing
                    .iter()
                    .all(|(id, differs)| out[id] == differs.change),
                "{turn}"
            );
        }
    }
}

#[test]
fn what_differs_says_what_it_is_and_what_the_prefab_says() {
    let prefabs = town();
    let scene = unfolded(&prefabs, TOWN);

    let differing = everything(&prefabs, &scene, &id("south"));
    let of_a_flame = &differing[&id("south/right/flame")];
    let said = of_a_flame.said.as_ref().expect("the prefab has it");
    let keys: Vec<_> = of_a_flame.says().iter().map(Said::key).collect();

    assert_eq!(differing.len(), 2);
    assert_eq!(
        differing[&id("south/left/flame")].says(),
        BTreeSet::from([Said::Gone])
    );
    assert_eq!(keys, ["name", "lamp.kelvin", "lamp.lumens", "place.roll"]);
    assert_eq!(said.name.as_deref(), Some("A flame"));
    assert_eq!(said.parts["lamp"]["lumens"].as_integer(), Some(500));
    assert!(everything(&prefabs, &scene, &id("north")).is_empty());
    assert!(everything(&prefabs, &scene, &id("sign")).is_empty());
    assert_eq!(scene.added_to(&id("south")), BTreeSet::from([id("sign")]));
}

#[test]
fn a_change_to_what_the_prefab_no_longer_has_is_told_without_what_it_says() {
    let prefabs = prefabs(&[("lantern", LANTERN), ("gate", GATE)]);
    let written = "[entities.gate]\nfrom = \"gate\"\n[entities.\"gate/bell\"]\nlamp.lumens = 3";

    let unfolded = prefabs
        .unfolded(&read(written).expect("a scene"), MOST)
        .expect("it unfolds");

    let differing = everything(&prefabs, &unfolded.scene, &id("gate"));
    let of_the_bell = &differing[&id("gate/bell")];

    assert_eq!(differing.len(), 1);
    assert_eq!(of_the_bell.said, None);
    assert_eq!(
        of_the_bell.says(),
        BTreeSet::from([Said::Part {
            part: "lamp".to_owned()
        }])
    );
}
