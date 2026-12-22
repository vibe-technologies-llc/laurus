use std::time::Duration;

use bevy_ecs::{entity::Entity, hierarchy::ChildOf};
use laurus_scene::{Id, Place, Scene};
use laurus_script::{Faults, Script, Scripts};

use super::{A_TENTH, advanced, is_near, playing, weights, with_an_arm};
use crate::{
    game::Game,
    motion::{Morph, Motion, Over, Posture},
};

const CLOSE: f32 = 1e-4;

fn are_near(found: [f32; 2], wanted: [f32; 2]) -> bool {
    found
        .iter()
        .zip(wanted)
        .all(|(found, wanted)| (found - wanted).abs() < CLOSE)
}

fn set(game: &mut Game, of: Entity, name: &str, weight: f32, share: f32) -> Entity {
    game.world
        .spawn((
            Morph {
                name: name.to_owned(),
                weight,
                share,
            },
            ChildOf(of),
        ))
        .id()
}

fn scripted(game: &mut Game, of: Entity, text: &str) {
    game.world
        .resource_mut::<Scripts>()
        .read("shapes.rhai", text)
        .expect("a script");
    game.world.entity_mut(of).insert(Script {
        file: "shapes.rhai".to_owned(),
        ..Script::default()
    });
}

#[test]
fn a_clip_weighs_the_shapes_of_its_model_and_the_others_rest() {
    let (mut game, arm, _) = with_an_arm(playing("out"));

    advanced(&mut game, 10);

    let quarter = weights(&game, arm);

    advanced(&mut game, 10);

    let half = weights(&game, arm);
    let posture = game.world.get::<Posture>(arm).expect("a posture");

    assert!(are_near(quarter, [0.25, 0.25]), "{quarter:?}");
    assert!(are_near(half, [0.5, 0.25]), "{half:?}");
    assert!(posture.has_ever_weighed(0..1));
}

#[test]
fn a_clip_that_takes_over_fades_its_weights_in_with_its_joints() {
    let (mut game, arm, _) = with_an_arm(Motion {
        blends_over: 0.4,
        ..playing("out")
    });

    advanced(&mut game, 20);

    "up".clone_into(&mut game.world.get_mut::<Motion>(arm).expect("a motion").clip);

    advanced(&mut game, 2);

    let halfway = weights(&game, arm);

    assert!(
        are_near(halfway, [f32::midpoint(0.55, 0.8), 0.25]),
        "{halfway:?}"
    );
}

#[test]
fn a_clip_laid_over_weighs_the_shapes_it_moves_by_its_share() {
    let (mut game, arm, _) = with_an_arm(playing("out"));

    game.world.spawn((
        Over {
            share: 0.5,
            ..Over::default()
        },
        Motion {
            pace: 0.0,
            blends_over: 0.0,
            ..playing("up")
        },
        ChildOf(arm),
    ));

    advanced(&mut game, 20);

    let laid = weights(&game, arm);

    assert!(are_near(laid, [0.75, 0.25]), "{laid:?}");
}

#[test]
fn a_shape_set_by_its_name_takes_the_place_of_what_the_clips_say_until_it_is_let_go() {
    let (mut game, arm, _) = with_an_arm(playing("out"));

    let smiles = set(&mut game, arm, "smile", 1.0, 0.5);

    set(&mut game, arm, "frown", -0.5, 1.0);
    set(&mut game, arm, "sneer", 1.0, 1.0);
    advanced(&mut game, 20);

    let held = weights(&game, arm);

    game.world.despawn(smiles);
    game.advance(Duration::ZERO);

    let let_go = weights(&game, arm);

    assert!(are_near(held, [0.75, -0.5]), "{held:?}");
    assert!(are_near(let_go, [0.5, -0.5]), "{let_go:?}");
}

#[test]
fn a_shape_is_set_on_a_model_that_plays_nothing_and_in_a_game_only_looked_at() {
    let (mut game, arm, _) = with_an_arm(Motion::default());

    game.world.entity_mut(arm).remove::<Motion>();
    game.stand();

    let rests = weights(&game, arm);

    set(&mut game, arm, "smile", 0.75, 1.0);
    game.stand();

    let is_set = weights(&game, arm);

    assert!(are_near(rests, [0.0, 0.25]), "{rests:?}");
    assert!(are_near(is_set, [0.75, 0.25]), "{is_set:?}");
}

#[test]
fn a_script_reads_and_sets_a_shape_by_its_name() {
    let (mut game, arm, _) = with_an_arm(playing("out"));

    scripted(
        &mut game,
        arm,
        r#"
fn begins() {
    if morphs(me) != ["smile", "frown"] { throw "other shapes"; }
    if morph(me, "sneer") != () { throw "a shape there is not"; }

    let holds = set_morph(me, "smile", 0.9);

    if set_morph(me, "smile", 0.8) != holds { throw "a second child"; }

    try {
        set_morph(me, "sneer", 1.0);
        me.place.at.z = -1.0;
    } catch (refused) {
        me.place.at.z = 1.0;
    }
}

fn each_frame(seconds) {
    me.place.at.y = morph(me, "smile");
}
"#,
    );
    advanced(&mut game, 3);

    let weighs = weights(&game, arm);
    let faults = &game.world.resource::<Faults>().0;
    let at = game.world.get::<Place>(arm).expect("a place").at;

    assert!(faults.is_empty(), "{faults:?}");
    assert!(are_near(weighs, [0.8, 0.25]), "{weighs:?}");
    assert!((at[1] - 0.8).abs() < 1e-4, "{at:?}");
    assert!((at[2] - 1.0).abs() < 1e-9, "{at:?}");
}

#[test]
fn a_figure_that_lies_limp_goes_on_taking_the_shapes_it_is_given() {
    let (mut game, arm, _) = with_an_arm(playing("out"));

    advanced(&mut game, 10);

    let stood = {
        let mut posture = game.world.get_mut::<Posture>(arm).expect("a posture");

        let stood = posture.stood().to_vec();

        posture.lies_as(stood.clone());
        stood
    };

    advanced(&mut game, 1);
    set(&mut game, arm, "smile", 1.0, 1.0);
    advanced(&mut game, 1);

    let weighs = weights(&game, arm);
    let lies = game.world.get::<Posture>(arm).expect("a posture").stood();

    assert!(are_near(weighs, [1.0, 0.25]), "{weighs:?}");
    assert!(is_near(
        lies[0].translation.into(),
        stood[0].translation.into()
    ));
}

#[test]
fn a_shape_written_in_a_scene_is_read_by_its_name() {
    let text = r#"
laurus = "scene"
version = 1

[entities.face]
model = { file = "arm.glb", keeps_volume = 0.5 }

[entities.smile]
parent = "face"
morph = { name = "smile", weight = 0.5 }
"#;
    let game = Game::default();

    let scene = Scene::read(text, game.registry()).expect("a scene");

    let smile = &scene.entities[&Id::new("smile").expect("an id")];
    let morph = smile.part::<Morph>().expect("a morph");

    assert_eq!(
        morph,
        Morph {
            name: "smile".to_owned(),
            weight: 0.5,
            share: 1.0,
        }
    );
}

#[test]
fn a_model_whose_weights_do_not_change_is_not_shown_anew() {
    let (mut game, arm, _) = with_an_arm(Motion::default());

    game.world.entity_mut(arm).remove::<Motion>();
    set(&mut game, arm, "smile", 0.5, 1.0);
    game.advance(A_TENTH);

    let changed = |game: &Game| {
        game.world
            .entity(arm)
            .get_change_ticks::<Posture>()
            .expect("a posture")
            .changed
    };
    let shown = changed(&game);

    game.advance(A_TENTH);

    assert_eq!(changed(&game), shown);

    set(&mut game, arm, "frown", 0.5, 1.0);
    game.advance(A_TENTH);

    assert_ne!(changed(&game), shown);
}
