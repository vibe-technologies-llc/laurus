use laurus_scene::{Id, Lamp, Place, Scene, Unfolded, Written};

use super::{
    middle::Weather,
    played::{Played, at, begun, entity, floor, id, place, someone},
};
use crate::{
    game::Game,
    stage::{Changed, Owed},
};

fn with_a_lamp() -> Vec<(Id, Written)> {
    let lamp = Written::default()
        .with(&at([1.0, 2.0, 0.0]))
        .with(&Lamp::default());

    [floor(), (id("lamp"), lamp.clone()), (id("other"), lamp)]
        .into_iter()
        .chain(someone(1, [-3.0, 1.0, 0.0]))
        .chain(someone(2, [3.0, 1.0, 0.0]))
        .collect()
}

fn lumens(game: &Game, of: &str) -> Option<f32> {
    Some(game.world.get::<Lamp>(entity(game, of)?)?.lumens)
}

#[test]
fn what_is_changed_in_a_game_others_joined_is_changed_for_them_too() {
    let entities = with_a_lamp();
    let before = Scene {
        entities: entities.iter().cloned().collect(),
        ..Scene::default()
    };
    let mut after = before.clone();
    let mut played = Played::by(
        begun(entities.clone(), ""),
        begun(entities, ""),
        Weather::FAR_OFF,
    );

    played.is_seated();

    let mut lamp = after.entities.remove(&id("lamp")).expect("a lamp");

    lamp.put(&Lamp {
        lumens: 70.0,
        ..Lamp::default()
    });
    after.entities.insert(id("lantern"), lamp);
    after.entities.remove(&id("other"));
    after.entities.insert(
        id("post"),
        Written::default().with(&Place {
            at: [0.0, 5.0, 0.0],
            ..Place::default()
        }),
    );

    let changed = Changed {
        entities: ["lamp", "lantern", "other", "post"]
            .map(id)
            .into_iter()
            .collect(),
        called_anew: vec![[id("lamp"), id("lantern")]],
        ..Changed::default()
    };
    let mut began = Unfolded {
        scene: before.clone(),
        regions: Default::default(),
        called_anew: Default::default(),
        amiss: Vec::new(),
    };
    let mut owed = Owed::default();
    let mut written = before;

    owed.notes(&mut written, (&after, &changed));
    owed.is_led_into(&mut played.host.world, &written, &mut began)
        .expect("it is led");

    assert!(played.until(|played| entity(&played.guest, "post").is_some()));
    assert_eq!(place(&played.guest, "post").y, 5.0);
    assert_eq!(lumens(&played.guest, "lantern"), Some(70.0));
    assert!(entity(&played.guest, "lamp").is_none());
    assert!(entity(&played.guest, "other").is_none());
}
