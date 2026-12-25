use std::{sync::Arc, time::Duration};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, query::With};
use glam::{Affine3A, DVec3, Vec3};
use laurus_asset::{Between, Clip, Joint, Keys, Rig, Track, rows_of};
use laurus_physics::{Body, Moving, Walker};
use laurus_render::FallsOn;
use laurus_scene::{Clock, Decal, Id, Known, Model, Place, Scene, Standing};
use laurus_script::{Faults, Scripts};
use toml::Table;

use super::{falls_on, marks::MOST_MARKS};
use crate::{
    breaking::tests::sample,
    game::{Game, Taped},
    motion::{Grip, Motion, Posture, Rigs, stands_now},
    regions::Regions,
    saves::{changes_in, comes_back_in, names_what_has_none, section_of},
};

const SLOWEST: Duration = Duration::from_nanos(1_000_000_000 / 30 + 1);
const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const FAST: Duration = Duration::from_nanos(1_000_000_000 / 144);
const HALF_A_SECOND: u64 = 30;
const FILE: &str = "marks.rhai";
const FIGURE: &str = "figure.glb";

const A_CRATE_ABOVE_A_FLOOR: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
model.file = "ground.glb"
solid.size = [40.0, 1.0, 40.0]

[entities.crate]
place = { at = [0.0, 3.0, -4.0], bearing = 30.0, scale = 0.5 }
model.file = "crate.glb"
solid = {}
body = {}

[entities.eyes]
place.at = [0.0, 3.0, 0.0]
view = {}
script.file = "marks.rhai"
"#;

const SHOOTS_THE_CRATE_AND_SENDS_IT_TUMBLING: &str = r#"
let steps = 0;

fn each_step(seconds) {
    steps += 1;

    if steps == 2 {
        let met = ray(stands_at(me), vec(0.0, 0.0, -1.0), 20.0);

        leave_mark(met, #{ size: vec(0.2, 0.1, 0.05), over: 2 });
        set_spin(met.entity, vec(3.0, 5.0, 1.0));
        set_velocity(met.entity, vec(0.5, 2.0, -1.0));
    }
}
"#;

const LEAVES_TWENTY_A_STEP: &str = r#"
let left = 0;

fn each_step(seconds) {
    if left < 540 {
        for nth in 0..20 {
            left += 1;
            leave_mark(find("floor"), vec(left, 0.0, 0.0), vec(0.0, 1.0, 0.0), #{ over: 1 });
        }
    }
}
"#;

fn scene(written: &str) -> Scene {
    Scene::read(written, Game::default().registry()).expect("a scene")
}

fn reads(game: &mut Game, script: &str) {
    game.world
        .resource_mut::<Scripts>()
        .read(FILE, script)
        .expect("a script");
}

fn begun(written: &str, script: &str) -> Game {
    let mut game = Game::default();

    reads(&mut game, script);
    game.begin(&scene(written)).expect("it begins");
    game
}

fn id(name: &str) -> Id {
    Id::new(name).expect("an id")
}

fn entity(game: &Game, name: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&id(name))
        .expect("it is known")
}

fn plays_until(game: &mut Game, frame: Duration, steps: u64) {
    while game.world.resource::<Clock>().steps < steps {
        game.advance(frame);
    }
}

fn no_script_failed(game: &Game) {
    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
}

pub fn marks(game: &mut Game) -> Vec<(Entity, Decal)> {
    let mut decals = game.world.query::<(Entity, &Decal)>();

    let mut marks: Vec<_> = decals
        .iter(&game.world)
        .filter(|(_, decal)| decal.laid > 0)
        .map(|(entity, decal)| (entity, decal.clone()))
        .collect();

    marks.sort_by_key(|(_, decal)| decal.laid);
    marks
}

fn lie(game: &mut Game) -> Vec<(Place, Decal)> {
    marks(game)
        .into_iter()
        .map(|(entity, decal)| {
            let stands = stands_now(&game.world, entity);

            (Standing::default().place_of(&stands), decal)
        })
        .collect()
}

fn above(game: &Game, entity: Entity) -> Entity {
    game.world
        .get::<ChildOf>(entity)
        .expect("it hangs from something")
        .parent()
}

#[test]
fn a_mark_lies_where_a_ray_met_and_goes_with_what_it_was_left_on_however_that_tumbles() {
    let mut game = begun(
        A_CRATE_ABOVE_A_FLOOR,
        SHOOTS_THE_CRATE_AND_SENDS_IT_TUMBLING,
    );

    let shot = entity(&game, "crate");

    plays_until(&mut game, A_SIXTIETH, 2);
    no_script_failed(&game);

    let (mark, decal) = marks(&mut game).pop().expect("a mark");
    let place = game.world.get::<Place>(mark).expect("a place").clone();
    let crate_at_first = stands_now(&game.world, shot);
    let first = stands_now(&game.world, mark);

    assert_eq!(above(&game, mark), shot);
    assert_eq!(decal.falls_on, "parent");
    assert!((first.scale() - 1.0).abs() < 1e-3, "{}", first.scale());
    assert!(
        first.at.distance(crate_at_first.at) < 0.45,
        "{} from {}",
        first.at,
        crate_at_first.at
    );

    let mut turned_most = 0.0_f32;

    for step in 3..120 {
        plays_until(&mut game, A_SIXTIETH, step);

        let crate_now = stands_now(&game.world, shot);
        let now = stands_now(&game.world, mark);

        assert_eq!(game.world.get::<Place>(mark), Some(&place));
        assert!(now.at.distance(crate_now.with(&place).at) < 1e-4);

        turned_most = turned_most.max(now.turned.z_axis.angle_between(first.turned.z_axis));
    }

    assert!(turned_most > 1.0, "{turned_most}");
}

#[test]
fn a_mark_faces_out_of_what_was_hit_and_stands_upright_on_a_wall() {
    let mut game = begun(A_CRATE_ABOVE_A_FLOOR, "");

    for (facing, up) in [
        (Vec3::X, Vec3::Y),
        (Vec3::NEG_Z, Vec3::Y),
        (Vec3::Y, Vec3::NEG_Z),
        (Vec3::NEG_Y, Vec3::NEG_Z),
    ] {
        reads(
            &mut game,
            &format!(
                "fn begins() {{ leave_mark(find(\"floor\"), vec(0, 0, 0), vec({:?}, {:?}, {:?}), #{{}}); }}",
                facing.x, facing.y, facing.z
            ),
        );
        game.begin(&scene(A_CRATE_ABOVE_A_FLOOR))
            .expect("it begins");
        plays_until(&mut game, A_SIXTIETH, 2);
        no_script_failed(&game);

        let (mark, _) = marks(&mut game).pop().expect("a mark");
        let turned = stands_now(&game.world, mark).turned;

        assert!(turned.z_axis.distance(facing) < 1e-5, "{turned} {facing}");
        assert!(turned.y_axis.distance(up) < 1e-5, "{turned} {facing}");
        assert!((turned.determinant() - 1.0).abs() < 1e-5);
    }
}

#[test]
fn past_the_most_marks_there_may_be_the_first_left_fade_and_are_gone() {
    let mut game = begun(A_CRATE_ABOVE_A_FLOOR, LEAVES_TWENTY_A_STEP);

    plays_until(&mut game, A_SIXTIETH, 27);

    let there = marks(&mut game);
    let fading = there.iter().filter(|(_, decal)| decal.goes);

    no_script_failed(&game);

    assert_eq!(there.len(), 540);
    assert_eq!(fading.count(), 540 - MOST_MARKS);

    plays_until(&mut game, A_SIXTIETH, 27 + HALF_A_SECOND + 1);

    let left: Vec<u32> = marks(&mut game)
        .into_iter()
        .map(|(_, decal)| {
            assert!(!decal.goes);

            decal.laid
        })
        .collect();

    assert_eq!(left, (29..=540).collect::<Vec<u32>>());
}

#[test]
fn what_is_placed_in_a_scene_is_no_mark_and_never_goes_to_make_room() {
    let mut game = begun(
        &format!("{A_CRATE_ABOVE_A_FLOOR}\n[entities.sign]\ndecal = {{}}\n"),
        LEAVES_TWENTY_A_STEP,
    );

    plays_until(&mut game, A_SIXTIETH, 90);

    let sign = entity(&game, "sign");

    assert_eq!(marks(&mut game).len(), MOST_MARKS);
    assert_eq!(
        game.world.get::<Decal>(sign).map(|decal| decal.goes),
        Some(false)
    );
}

#[test]
fn marks_lie_the_same_to_the_bit_at_every_frame_rate_and_when_a_tape_is_played_back() {
    let ends_at = 90;

    let [slowest, sixtieth, fast] = [SLOWEST, A_SIXTIETH, FAST]
        .map(|frame| {
            let mut game = begun(
                A_CRATE_ABOVE_A_FLOOR,
                SHOOTS_THE_CRATE_AND_SENDS_IT_TUMBLING,
            );

            game.record();
            plays_until(&mut game, frame, ends_at);
            game
        })
        .map(|mut game| {
            let tape: Vec<Taped> = game.recorded();

            (lie(&mut game), tape)
        });

    let mut again = begun(
        A_CRATE_ABOVE_A_FLOOR,
        SHOOTS_THE_CRATE_AND_SENDS_IT_TUMBLING,
    );

    for taped in &fast.1 {
        again.replay(taped);
    }

    assert_eq!(slowest.0.len(), 1);
    assert_eq!(slowest.0, sixtieth.0);
    assert_eq!(sixtieth.0, fast.0);
    assert_eq!(lie(&mut again), fast.0);
}

#[test]
fn a_save_brings_marks_back_where_they_lay_and_the_next_one_lies_over_them() {
    let written = scene(A_CRATE_ABOVE_A_FLOOR);
    let mut game = begun(
        A_CRATE_ABOVE_A_FLOOR,
        SHOOTS_THE_CRATE_AND_SENDS_IT_TUMBLING,
    );

    plays_until(&mut game, A_SIXTIETH, 60);
    names_what_has_none(&mut game.world, &Regions::default());

    let everyone: Vec<Entity> = game
        .world
        .query_filtered::<Entity, With<Id>>()
        .iter(&game.world)
        .collect();
    let section: Table = section_of(&mut game.world, &written, &everyone)
        .to_string()
        .parse()
        .expect("toml");

    let mut back = Game::default();

    let changed = changes_in(&section, back.registry())
        .and_then(|changes| changes.made_to(written))
        .expect("a scene");

    reads(
        &mut back,
        "fn each_step(seconds) { leave_mark(find(\"floor\"), vec(1, 0, 0), vec(0, 1, 0), #{}); }",
    );
    back.fill(&changed).expect("it is filled");
    comes_back_in(&mut back.world, &section);

    let there = lie(&mut back);
    let (mark, _) = marks(&mut back).pop().expect("a mark");

    assert_eq!(there, lie(&mut game));
    assert_eq!(above(&back, mark), entity(&back, "crate"));

    plays_until(&mut back, A_SIXTIETH, 3);
    no_script_failed(&back);

    let laid: Vec<u32> = marks(&mut back)
        .iter()
        .map(|(_, decal)| decal.laid)
        .collect();

    assert_eq!(laid[..2], [1, 2]);
}

pub fn two_joints_apart() -> Rig {
    let rows = |at: Vec3| rows_of(&Affine3A::from_translation(at));

    Rig {
        joints: vec![
            Joint {
                name: "foot".to_owned(),
                under: None,
                rows: rows(Vec3::ZERO),
            },
            Joint {
                name: "hand".to_owned(),
                under: None,
                rows: rows(Vec3::Y),
            },
        ],
        clips: vec![Clip {
            name: "waves".to_owned(),
            seconds: 4.0,
            tracks: vec![Track {
                joint: 1,
                between: Between::Straight,
                seconds: vec![0.0, 4.0],
                keys: Keys::Places(vec![[0.0, 1.0, 0.0], [4.0, 1.0, 0.0]]),
            }],
            weighings: Vec::new(),
            turnings: Vec::new(),
            swappings: Vec::new(),
        }],
        ..Rig::default()
    }
}

#[test]
fn a_mark_left_on_a_figure_goes_with_the_joint_that_was_nearest() {
    let mut game = Game::default();

    game.world
        .resource_mut::<Rigs>()
        .keep(FIGURE, &mut Arc::new(two_joints_apart()));
    reads(
        &mut game,
        r#"
let steps = 0;

fn each_step(seconds) {
    steps += 1;

    if steps == 10 {
        for nth in 0..2 {
            leave_mark(me, stands_at(me) + vec(0.2, 1.1, 0.0), vec(1.0, 0.0, 0.0), #{});
        }

        leave_mark(me, stands_at(me) + vec(0.0, 0.1, 0.0), vec(1.0, 0.0, 0.0), #{});
    }
}
"#,
    );
    game.begin(&scene(
        r#"
laurus = "scene"
version = 1

[entities.figure]
place.at = [7.0, 0.0, 0.0]
model.file = "figure.glb"
motion.clip = "waves"
script.file = "marks.rhai"
"#,
    ))
    .expect("it begins");

    plays_until(&mut game, A_SIXTIETH, 10);

    let figure = entity(&game, "figure");
    let left = marks(&mut game);
    let held: Vec<(Entity, DVec3)> = left
        .iter()
        .map(|(mark, _)| (*mark, stands_now(&game.world, *mark).at))
        .collect();
    let gripped = |nth: usize| {
        let grip = above(&game, held[nth].0);

        (
            grip,
            game.world.get::<Grip>(grip).expect("a grip").joint.clone(),
        )
    };

    no_script_failed(&game);

    assert_eq!(held.len(), 3);
    assert_eq!(gripped(0).1, "hand");
    assert_eq!(gripped(0), gripped(1));
    assert_eq!(gripped(2).1, "foot");
    assert_eq!(above(&game, gripped(0).0), figure);
    assert_eq!(
        falls_on(&game.world, held[0].0, &left[0].1),
        FallsOn::OneThing(figure.index_u32())
    );

    plays_until(&mut game, A_SIXTIETH, 70);

    let gone = |nth: usize| stands_now(&game.world, held[nth].0).at - held[nth].1;

    assert!(game.world.get::<Posture>(figure).is_some());
    assert!(game.world.get::<Motion>(figure).is_some());
    assert!((gone(0).x - 1.0).abs() < 0.05, "{}", gone(0));
    assert!(gone(2).length() < 1e-4, "{}", gone(2));
}

#[test]
fn it_falls_on_what_it_hangs_from_or_on_all_that_is_no_figure_unless_it_is_carried_by_one() {
    let mut game = Game::default();
    let model = || Model {
        file: FIGURE.to_owned(),
        ..Model::default()
    };
    let decal = |on: &str| Decal {
        falls_on: on.to_owned(),
        ..Decal::default()
    };

    let wall = game.world.spawn(model()).id();
    let walker = game.world.spawn(Walker::default()).id();
    let body = game.world.spawn((Body::default(), Moving::default())).id();
    let alone = game.world.spawn_empty().id();
    let on_the_wall = game.world.spawn(ChildOf(wall)).id();

    let [on_the_walker, on_the_body] = [walker, body].map(|above| {
        let between = game.world.spawn(ChildOf(above)).id();

        game.world.spawn(ChildOf(between)).id()
    });

    let falls = |entity, on: &str| falls_on(&game.world, entity, &decal(on));
    let the_wall = wall.index_u32();

    assert_eq!(falls(alone, "scenery"), FallsOn::Scenery { and: None });
    assert_eq!(
        falls(on_the_wall, "scenery"),
        FallsOn::Scenery {
            and: Some(the_wall)
        }
    );
    assert_eq!(falls(on_the_wall, "parent"), FallsOn::OneThing(the_wall));
    assert_eq!(falls(on_the_wall, "everything"), FallsOn::Everything);
    assert_eq!(falls(alone, "parent"), FallsOn::Everything);
    assert_eq!(falls(on_the_walker, "scenery"), FallsOn::Everything);
    assert_eq!(falls(on_the_body, "scenery"), FallsOn::Everything);
}

#[test]
fn a_script_hears_why_no_mark_was_left() {
    for (asked, said) in [
        ("leave_mark(#{}, #{})", "met"),
        (
            "leave_mark(find(\"floor\"), vec(0, 0, 0), vec(0, 0, 0), #{})",
            "facing",
        ),
        (
            "leave_mark(find(\"floor\"), vec(0, 0, 0), vec(0, 1, 0), #{ falls_on: \"nobody\" })",
            "falls_on",
        ),
        (
            "leave_mark(find(\"floor\"), vec(0, 0, 0), vec(0, 1, 0), #{ sizes: 1.0 })",
            "sizes",
        ),
    ] {
        let mut game = begun(
            A_CRATE_ABOVE_A_FLOOR,
            &format!("fn begins() {{ {asked}; }}"),
        );

        plays_until(&mut game, A_SIXTIETH, 2);

        let faults = format!("{:?}", game.world.resource::<Faults>().0);

        assert!(faults.contains(said), "{asked}: {faults}");
        assert!(marks(&mut game).is_empty(), "{asked}");
    }
}

#[test]
fn the_sample_leaves_marks_on_its_wall_and_on_a_crate_that_falls() {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("scripts/marks.rhai", &sample("scripts/marks.rhai"))
        .expect("a script");
    game.begin(&scene(&sample("marks.toml")))
        .expect("it begins");

    let atop = entity(&game, "crate-atop");
    let stood_at = stands_now(&game.world, atop).at;

    plays_until(&mut game, A_SIXTIETH, 300);
    no_script_failed(&game);

    let on = |game: &mut Game, name: &str| {
        let whole = entity(game, name);

        marks(game)
            .into_iter()
            .filter(|(mark, _)| above(game, *mark) == whole)
            .count()
    };

    assert!(marks(&mut game).len() >= 14);
    assert!(on(&mut game, "wall") >= 8);
    assert!(on(&mut game, "crate") >= 1);
    assert!(on(&mut game, "crate-atop") >= 1);
    assert!(stood_at.y - stands_now(&game.world, atop).at.y > 0.4);
}
