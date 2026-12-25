use bevy_ecs::entity::Entity;
use laurus_physics::{Embodied, Moving};
use laurus_scene::{Hidden, Id, Known, Place, Resting, is_out_of_play};
use laurus_script::Said;

use super::waiting::Playing;
use crate::{game::Game, hidden::is_in_sight};

const A_SHED: &str = r#"laurus = "scene"
version = 1

[entities.shed]
place = {}

[entities.box]
parent = "shed"
place = {}
script = { file = "a.rhai" }

[entities.crate]
parent = "shed"
place = { at = [0, 100, 0] }
solid = {}
body = {}

[entities.lamp]
place = {}
lamp = {}
"#;
const COUNTS: &str = r#"let steps = 0;
let told_at = ();

fn begins() { after(2.0, "due"); }
fn each_step(seconds) { steps += 1; }
fn told(what, with_it) { told_at = steps; }
"#;

fn entity(game: &Game, id: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))
        .expect("it is known")
}

fn fall_of(game: &Game) -> (f64, f64) {
    let crate_ = entity(game, "crate");

    (
        game.world.get::<Place>(crate_).expect("a place").at[1],
        game.world
            .get::<Moving>(crate_)
            .expect("it moves")
            .velocity
            .y
            .into(),
    )
}

#[test]
fn what_is_saved_at_rest_comes_back_at_rest_and_wakes_with_all_it_held() {
    let mut before = Playing::begun_in(A_SHED, None, COUNTS).plays(10);

    let shed = entity(&before.game, "shed");
    let lamp = entity(&before.game, "lamp");

    before
        .game
        .world
        .entity_mut(shed)
        .insert(Resting::default());
    before.game.world.entity_mut(lamp).insert(Hidden::default());

    let mut before = before.plays(10);

    let steps = before.keeps("steps");
    let fell = fall_of(&before.game);
    let save = before.saves();
    let save = Playing::begun_in(A_SHED, Some(&save), COUNTS)
        .plays(5)
        .saves();
    let mut back = Playing::begun_in(A_SHED, Some(&save), COUNTS).plays(20);

    let [shed, crate_, lamp] = ["shed", "crate", "lamp"].map(|id| entity(&back.game, id));

    assert!(fell.1 < -5.0, "{fell:?}");
    assert!(is_out_of_play(&back.game.world, crate_));
    assert!(back.game.world.get::<Embodied>(crate_).is_none());
    assert!(!is_in_sight(&back.game.world, lamp));
    assert!(!is_out_of_play(&back.game.world, lamp));
    assert_eq!(fall_of(&back.game), fell);

    back.game.world.entity_mut(shed).remove::<Resting>();
    back = back.plays(1);

    let falls_on = fall_of(&back.game);

    back = back.plays(12);

    let Said::Count(steps) = steps else {
        panic!("it counts its steps");
    };
    let Said::Count(told_at) = back.keeps("told_at") else {
        panic!("it was told once it had waited");
    };

    assert!(
        falls_on.1 < fell.1 && falls_on.1 > fell.1 - 3.0,
        "{falls_on:?}"
    );
    assert!(
        falls_on.0 < fell.0 && falls_on.0 > fell.0 - 3.0,
        "{falls_on:?}"
    );
    assert!((50..=62).contains(&steps), "{steps}");
    assert!((110..=128).contains(&told_at), "{told_at}");
}
