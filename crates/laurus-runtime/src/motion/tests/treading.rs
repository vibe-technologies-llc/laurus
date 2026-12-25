use std::{env, fs, process, sync::Arc, time::Duration};

use bevy_ecs::{
    entity::Entity,
    query::Changed,
    system::{Query, SystemState},
};
use glam::{Affine3A, DVec3, Quat, Vec3};
use laurus_asset::{Library, Plain, Rig, imported};
use laurus_scene::{Id, Known, Place, Scene, Standing};

use super::super::{Motion, Posture, Rigs};
use crate::{
    game::Game,
    regions::LooksFrom,
    saves::{changes_in, comes_back_in, section_of},
};

const A_FRAME: Duration = Duration::from_nanos(1_000_000_000 / 144);
const FRAMES_A_SECOND: usize = 144;
const A_TENTH_OF_A_SECOND: usize = FRAMES_A_SECOND / 10;
const ANKLES_ARE_AT: f64 = 0.08;
const A_CENTIMETRE: f64 = 0.01;
const FEET: [&str; 2] = ["left foot", "right foot"];

pub(super) const HEADER: &str = "laurus = \"scene\"\nversion = 1\n";

pub(super) const GROUND: &str = r#"
[entities.ground]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]
"#;

pub(super) fn figure() -> Arc<Rig> {
    rig_of(Plain::Figure)
}

pub(super) fn rig_of(plain: Plain) -> Arc<Rig> {
    let name = plain.name();
    let folder = env::temp_dir().join(format!("laurus-treading-{name}-{}", process::id()));
    let path = folder.join("figure.glb");

    fs::create_dir_all(&folder).expect("a folder");
    fs::write(&path, plain.as_glb()).expect("a model");

    let model = imported(&path, &Library::in_folder(folder.join("library")))
        .expect("a model")
        .it;

    fs::remove_dir_all(&folder).ok();

    model.rig
}

fn someone(name: &str, parts: &str) -> String {
    format!("\n[entities.{name}]\nmodel.file = \"figure.glb\"\n{parts}\n")
}

pub(super) fn feet_of(name: &str, how: &str) -> String {
    ["left", "right"]
        .map(|side| {
            format!(
                "\n[entities.{name}-{side}]\nparent = \"{name}\"\n\
                 foot = {{ joint = \"{side} foot\"{how} }}\n"
            )
        })
        .concat()
}

fn with_a_figure() -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Rigs>()
        .keep("figure.glb", &mut figure());
    game
}

fn begun(parts: &str) -> Game {
    let mut game = with_a_figure();

    let scene = Scene::read(&format!("{HEADER}{parts}"), game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn plays(game: &mut Game, frames: usize) {
    for _ in 0..frames {
        game.advance(A_FRAME);
    }
}

pub(super) fn entity(game: &Game, name: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&Id::new(name).expect("an id"))
        .expect("it is known")
}

pub(super) fn joints(game: &Game, name: &str) -> Vec<Affine3A> {
    let posture = game
        .world
        .get::<Posture>(entity(game, name))
        .expect("a posture");

    (0..)
        .map_while(|joint| posture.joint(joint).copied())
        .collect()
}

pub(super) fn stands(game: &Game, name: &str, joint: &str) -> (DVec3, Quat) {
    let entity = entity(game, name);
    let posture = game.world.get::<Posture>(entity).expect("a posture");
    let standing = game.world.get::<Standing>(entity).expect("it stands");

    let (_, turned, at) = posture
        .joint_named(joint)
        .expect("a joint")
        .to_scale_rotation_translation();

    (
        standing.point(at),
        Quat::from_mat3(&standing.turned) * turned,
    )
}

#[test]
fn on_flat_ground_a_clip_is_played_to_the_bit_as_it_was_made() {
    for (legs, high) in [("", 0.0), ("walker = {}", 0.02)] {
        let parts = format!("motion = {{ clip = \"walk\", pace = 0.7 }}\n{legs}");
        let mut game = begun(
            &[
                GROUND,
                &someone("plain", &format!("place.at = [5.0, {high}, 0.0]\n{parts}")),
                &someone("treads", &format!("place.at = [0.0, {high}, 0.0]\n{parts}")),
                &feet_of("treads", ""),
            ]
            .concat(),
        );

        plays(&mut game, FRAMES_A_SECOND / 2);

        for _ in 0..40 {
            plays(&mut game, 5);

            assert_eq!(joints(&game, "treads"), joints(&game, "plain"), "{legs}");
        }
    }
}

#[test]
fn soles_lie_on_a_slope_whichever_way_it_falls() {
    for legs in ["", "walker = {}"] {
        for bearing in [0.0, 90.0, 180.0, 215.0] {
            let slope = format!(
                "\n[entities.slope]\nplace = {{ at = [0.0, 0.0, 0.0], bearing = {bearing}, \
                 pitch = 20.0 }}\nsolid.size = [20.0, 0.002, 20.0]\n"
            );
            let mut game = begun(
                &[
                    slope.as_str(),
                    &someone(
                        "someone",
                        &format!("place.at = [0.0, 0.1, 0.0]\nmotion.clip = \"stand\"\n{legs}"),
                    ),
                    &feet_of("someone", ""),
                ]
                .concat(),
            );

            plays(&mut game, 2 * FRAMES_A_SECOND);

            let upright = game
                .world
                .get::<Place>(entity(&game, "slope"))
                .expect("a place")
                .turned()
                * Vec3::Y;

            for foot in FEET {
                let (at, turned) = stands(&game, "someone", foot);
                let over = at.dot(upright.as_dvec3()) - 0.001;

                assert!(
                    (over - ANKLES_ARE_AT).abs() < A_CENTIMETRE / 4.0,
                    "{legs} {bearing} {foot}: {over}"
                );
                assert!(
                    (turned * Vec3::Y).angle_between(upright).to_degrees() < 0.5,
                    "{legs} {bearing} {foot}"
                );
            }
        }
    }
}

#[test]
fn one_foot_stands_on_a_stair_and_the_hips_are_let_down_by_what_the_other_lacks() {
    let mut game = begun(
        &[
            GROUND,
            "\n[entities.stair]\nplace.at = [0.5, 0.08, 0.0]\nsolid.size = [1.0, 0.16, 1.0]\n",
            &someone(
                "over",
                "place.at = [0.0, 0.16, 0.0]\nmotion.clip = \"stand\"",
            ),
            &feet_of("over", ""),
            &someone("under", "motion.clip = \"stand\""),
            &feet_of("under", ""),
            &someone("plain", "motion.clip = \"stand\""),
        ]
        .concat(),
    );

    plays(&mut game, FRAMES_A_SECOND);

    let plain = stands(&game, "plain", "hips").0.y;

    for (who, hips) in [("over", plain), ("under", plain)] {
        let [left, right] = FEET.map(|foot| stands(&game, who, foot).0.y);
        let found = stands(&game, who, "hips").0.y;

        assert!((left - 0.16 - ANKLES_ARE_AT).abs() < 2e-3, "{who} {left}");
        assert!((right - ANKLES_ARE_AT).abs() < 2e-3, "{who} {right}");
        assert!((found - hips).abs() < 2e-3, "{who} {found}");
    }
}

#[test]
fn a_foot_the_clip_has_lifted_stays_lifted_over_a_slope() {
    let mut game = begun(
        &[
            "\n[entities.slope]\nplace.pitch = -15.0\nsolid.size = [20.0, 0.002, 20.0]\n",
            &someone(
                "someone",
                "motion = { clip = \"walk\", pace = 0.0, seconds = 0.8 }",
            ),
            &feet_of("someone", ""),
            &someone(
                "plain",
                "motion = { clip = \"walk\", pace = 0.0, seconds = 0.8 }",
            ),
        ]
        .concat(),
    );

    plays(&mut game, FRAMES_A_SECOND);

    let lifted = |who: &str| {
        let from = stands(&game, who, "hips").0;

        stands(&game, who, "left foot").0 - from
    };
    let (down, _) = stands(&game, "someone", "right foot");

    assert!(lifted("someone").distance(lifted("plain")) < 0.02);
    assert!((down.y - down.z * 15_f64.to_radians().tan() - 0.083).abs() < A_CENTIMETRE);
}

fn stairs(rise: f64, tread: f64, count: u8) -> String {
    (0..count)
        .map(|step| {
            let high = rise * f64::from(step + 1);
            let at = [0.0, high / 2.0, 1.45 + tread * f64::from(step) + 5.0];

            format!(
                "\n[entities.stair-{step}]\nplace.at = {at:?}\nsolid.size = {:?}\n",
                [4.0, high, 10.0]
            )
        })
        .collect()
}

struct Climbed {
    to: f64,
    fastest: [f64; 3],
    stood_on: [usize; 2],
    farthest_off: f64,
}

fn climbed(from: [f64; 3], bearing: f64, eases_over: f64) -> Climbed {
    let mut game = begun(
        &[
            GROUND,
            &stairs(0.17, 0.3, 8),
            &someone(
                "someone",
                &format!(
                    "place = {{ at = {from:?}, bearing = {bearing:?} }}\n\
                     motion = {{ clip = \"walk\", carries = \"hips\" }}\nwalker = {{}}"
                ),
            ),
            &feet_of("someone", &format!(", eases_over = {eases_over:?}")),
        ]
        .concat(),
    );
    let seen =
        |game: &Game| ["hips", FEET[0], FEET[1]].map(|joint| stands(game, "someone", joint).0);

    plays(&mut game, FRAMES_A_SECOND / 2);

    let mut before = seen(&game);
    let mut stood_for = [0; 2];
    let mut climbed = Climbed {
        to: 0.0,
        fastest: [0.0; 3],
        stood_on: [0; 2],
        farthest_off: 0.0,
    };

    for _ in 0..5 * FRAMES_A_SECOND {
        plays(&mut game, 1);

        let now = seen(&game);

        for (fastest, (before, now)) in climbed.fastest.iter_mut().zip(before.into_iter().zip(now))
        {
            *fastest = fastest.max((now.y - before.y).abs());
        }

        for foot in 0..2 {
            let along = (now[foot + 1] - before[foot + 1]).with_y(0.0).length();

            stood_for[foot] = if along < 2e-4 { stood_for[foot] + 1 } else { 0 };

            if stood_for[foot] == A_TENTH_OF_A_SECOND {
                let high = (now[foot + 1].y - ANKLES_ARE_AT) / 0.17;
                let off = (high - high.round()) * 0.17;

                climbed.farthest_off = climbed.farthest_off.max(off.abs());
                climbed.stood_on[foot] += 1;
            }
        }

        before = now;
    }

    climbed.to = before[0].y;
    climbed
}

#[test]
fn who_goes_up_and_down_stairs_does_so_smoothly_and_puts_soles_on_them() {
    for (from, bearing, ends) in [
        ([0.0, 0.02, 0.0], 0.0, 2.25),
        ([0.0, 1.38, 5.0], 180.0, 0.89),
    ] {
        let smooth = climbed(from, bearing, 0.25);
        let sudden = climbed(from, bearing, 0.0);

        assert!((smooth.to - ends).abs() < 0.03, "{}", smooth.to);
        assert!(smooth.stood_on.iter().all(|count| *count >= 4));
        assert!(smooth.farthest_off < 1.01 * A_CENTIMETRE, "{bearing}");
        assert!(smooth.fastest[0] < 0.016, "{:?}", smooth.fastest);
        assert!(smooth.fastest[1].max(smooth.fastest[2]) < 0.03);
        assert!(sudden.fastest[1].max(sudden.fastest[2]) > 0.06);
    }
}

#[test]
fn legs_hang_as_the_clip_has_them_in_the_air_and_come_back_to_the_ground_without_a_jump() {
    let mut game = begun(
        &[
            "\n[entities.slope]\nplace.pitch = 20.0\nsolid.size = [20.0, 0.002, 20.0]\n",
            &someone(
                "someone",
                "place.at = [0.0, 0.1, 0.0]\nmotion.clip = \"stand\"\nwalker = {}",
            ),
            &feet_of("someone", ""),
            &someone(
                "plain",
                "place.at = [9.0, 9.0, 9.0]\nmotion.clip = \"stand\"",
            ),
        ]
        .concat(),
    );

    plays(&mut game, FRAMES_A_SECOND);

    let on_the_ground = joints(&game, "someone");

    game.world
        .get_mut::<laurus_physics::Walking>(entity(&game, "someone"))
        .expect("it walks")
        .leaps = 5.0;

    let mut before = on_the_ground.clone();
    let mut fastest = 0.0_f32;
    let mut was_as_the_clip_has_it = false;

    for _ in 0..3 * FRAMES_A_SECOND {
        plays(&mut game, 1);

        let now = joints(&game, "someone");

        for (before, now) in before.iter().zip(&now) {
            fastest = fastest.max(before.translation.distance(now.translation));
        }

        was_as_the_clip_has_it |= now == joints(&game, "plain");
        before = now;
    }

    let far = before
        .iter()
        .zip(&on_the_ground)
        .map(|(one, other)| one.translation.distance(other.translation))
        .fold(0.0, f32::max);

    assert!(was_as_the_clip_has_it);
    assert!(fastest < 0.02, "{fastest}");
    assert!(far < 0.01, "{far}");
}

#[test]
fn feet_go_by_the_ground_alone_and_only_where_someone_is_near_to_see_it() {
    let scene = [
        GROUND,
        "\n[entities.stair]\nplace.at = [0.5, 0.08, 0.0]\nsolid.size = [1.0, 0.16, 1.0]\n",
        &someone("someone", "motion.clip = \"stand\""),
        &feet_of("someone", ""),
        "\n[entities.carried]\nparent = \"someone\"\nplace.at = [-0.09, 0.1, 0.0]\n\
         solid.size = [0.1, 0.1, 0.3]\n",
        &someone("plain", "motion.clip = \"stand\""),
    ]
    .concat();
    let seen_from = |away: f64| {
        let mut game = begun(&scene);

        game.world.insert_resource(LooksFrom::Here(DVec3::X * away));
        plays(&mut game, FRAMES_A_SECOND / 2);

        let [left, right] = FEET.map(|foot| stands(&game, "someone", foot).0.y);
        let is_plain = joints(&game, "someone") == joints(&game, "plain");

        (left, right, is_plain)
    };

    let (left, right, is_plain) = seen_from(5.0);

    assert!((left - 0.24).abs() < 2e-3, "{left}");
    assert!((right - ANKLES_ARE_AT).abs() < 2e-3, "{right}");
    assert!(!is_plain);
    assert!(seen_from(60.0).2);
}

#[test]
fn a_figure_is_said_to_have_moved_by_its_feet_alone_and_only_while_they_do() {
    let mut game = begun(
        &[
            GROUND,
            "\n[entities.stair]\nplace.at = [10.5, 0.08, 0.0]\nsolid.size = [1.0, 0.16, 1.0]\n",
            &someone("someone", "motion = { clip = \"stand\", pace = 0.0 }"),
            &feet_of("someone", ""),
        ]
        .concat(),
    );

    let mut asked = SystemState::<Query<'_, '_, Entity, Changed<Posture>>>::new(&mut game.world);

    let mut moves_in = |game: &mut Game, frames: usize| {
        (0..frames)
            .filter(|_| {
                plays(game, 1);

                !asked.get(&game.world).expect("a query").is_empty()
            })
            .count()
    };

    moves_in(&mut game, FRAMES_A_SECOND);

    let on_flat_ground = moves_in(&mut game, FRAMES_A_SECOND);
    let stair = entity(&game, "stair");

    game.world.get_mut::<Place>(stair).expect("a place").at[0] = 0.5;

    let as_the_stair_comes = moves_in(&mut game, FRAMES_A_SECOND);
    let on_the_stair = moves_in(&mut game, FRAMES_A_SECOND);

    assert_eq!(on_flat_ground, 0);
    assert!(as_the_stair_comes > 1, "{as_the_stair_comes}");
    assert_eq!(on_the_stair, 0);
}

#[test]
fn feet_on_what_moves_go_with_it_and_stand_still_while_a_game_is_paused() {
    let mut game = begun(
        &[
            "\n[entities.lift]\nplace = { at = [0.0, 0.0, 0.0], pitch = 12.0 }\n\
             solid.size = [4.0, 0.002, 4.0]\nbody.moves = \"led\"\n",
            &someone(
                "someone",
                "place.at = [0.0, 0.05, 0.0]\nmotion.clip = \"stand\"\nwalker = {}",
            ),
            &feet_of("someone", ""),
        ]
        .concat(),
    );

    plays(&mut game, FRAMES_A_SECOND);

    let lift = entity(&game, "lift");
    let over = |game: &Game, foot: &str| {
        let lift = game.world.get::<Standing>(lift).expect("it stands");
        let (at, _) = stands(game, "someone", foot);

        (at - lift.at).dot((lift.turned * Vec3::Y).as_dvec3()) - 0.001
    };
    let mut farthest_off = 0.0_f64;

    for frame in 0..2 * FRAMES_A_SECOND {
        if frame % 3 == 0 {
            game.world.get_mut::<Place>(lift).expect("a place").at[1] += 0.015;
        }

        plays(&mut game, 1);

        if frame > FRAMES_A_SECOND {
            for foot in FEET {
                farthest_off = farthest_off.max((over(&game, foot) - ANKLES_ARE_AT).abs());
            }
        }
    }

    game.world.resource_mut::<laurus_scene::Clock>().is_paused = true;
    plays(&mut game, 1);

    let paused = joints(&game, "someone");

    plays(&mut game, 5);

    assert!(farthest_off < 2.0 * A_CENTIMETRE, "{farthest_off}");
    assert_eq!(joints(&game, "someone"), paused);
    assert!(game.world.get::<Motion>(entity(&game, "someone")).is_some());
}

#[test]
fn a_figure_that_is_saved_turning_on_a_slope_comes_back_standing_as_it_did() {
    let written = [
        "\n[entities.slope]\nplace.pitch = 15.0\nsolid.size = [20.0, 0.002, 20.0]\n",
        &someone(
            "someone",
            "place.at = [0.0, 0.1, 0.0]\nwalker = {}\n\
             motion = { clip = \"turn\", carries = \"hips\", loops = false }",
        ),
        &feet_of("someone", ""),
    ]
    .concat();
    let mut game = begun(&written);

    let scene = Scene::read(&format!("{HEADER}{written}"), game.registry()).expect("a scene");

    plays(&mut game, 2 * FRAMES_A_SECOND);

    let everyone =
        ["slope", "someone", "someone-left", "someone-right"].map(|name| entity(&game, name));
    let section = section_of(&mut game.world, &scene, &everyone);
    let changed = changes_in(&section, game.registry())
        .and_then(|changes| changes.made_to(scene.clone()))
        .expect("a scene");
    let mut back = with_a_figure();

    back.begin(&changed).expect("it begins");
    comes_back_in(&mut back.world, &section);
    plays(&mut back, FRAMES_A_SECOND);

    let bearing = |game: &Game| {
        let place = game.world.get::<Place>(entity(game, "someone"));

        place.expect("a place").bearing
    };

    assert!((bearing(&back) + 90.0).abs() < 0.1, "{}", bearing(&back));

    for foot in FEET {
        let [was, is] = [&game, &back].map(|game| stands(game, "someone", foot).0);

        assert!(was.distance(is) < 1e-3, "{foot} {was} {is}");
    }
}

#[test]
fn feet_in_a_scene_that_is_only_looked_at_stand_where_they_come_to_stand_in_a_game() {
    let around = [
        "\n[entities.slope]\nplace = { at = [0.0, 0.0, 0.0], bearing = 215.0, pitch = 15.0 }\n\
         solid.size = [8.0, 0.002, 8.0]\n",
        "\n[entities.flat]\nplace.at = [10.0, -0.5, 0.0]\nsolid.size = [4.0, 1.0, 4.0]\n",
        "\n[entities.stair]\nplace.at = [10.5, 0.08, 0.0]\nsolid.size = [1.0, 0.16, 1.0]\n",
        "\n[entities.level]\nplace.at = [20.0, -0.5, 0.0]\nsolid.size = [4.0, 1.0, 4.0]\n",
    ]
    .concat();
    let stood = |name: &str, x: f64| {
        [
            someone(
                name,
                &format!(
                    "place.at = [{x:?}, 0.0, 0.0]\nmotion = {{ clip = \"stand\", pace = 0.0 }}"
                ),
            ),
            feet_of(name, ""),
        ]
        .concat()
    };

    let parts = [
        around,
        stood("sloping", 0.0),
        stood("stepping", 10.0),
        stood("level", 20.0).replace("[entities.level]", "[entities.upright]"),
        someone(
            "plain",
            "place.at = [20.0, 0.0, 0.0]\nmotion = { clip = \"stand\", pace = 0.0 }",
        ),
        "\n[entities.legs]\nplace.at = [21.0, 0.0, 0.0]\nwalker = {}\n".to_owned(),
        someone(
            "walking",
            "parent = \"legs\"\nmotion = { clip = \"stand\", pace = 0.0 }",
        ),
        feet_of("walking", ""),
    ]
    .concat()
    .replace("parent = \"level\"", "parent = \"upright\"");

    let mut played = begun(&parts);
    let mut looked_at = begun(&parts);

    plays(&mut played, 2 * FRAMES_A_SECOND);
    looked_at.stand();
    looked_at.stand();

    for who in ["sloping", "stepping"] {
        for joint in ["hips", FEET[0], FEET[1]] {
            let (at, turned) = stands(&played, who, joint);
            let (shown, faces) = stands(&looked_at, who, joint);

            assert!(at.distance(shown) < 2e-3, "{who} {joint} {at} {shown}");
            assert!(turned.angle_between(faces).to_degrees() < 0.5, "{who}");
        }
    }

    let plain = joints(&looked_at, "plain");

    assert_eq!(joints(&looked_at, "upright"), plain);
    assert_eq!(joints(&looked_at, "walking"), plain);

    let slope = entity(&looked_at, "slope");

    looked_at.world.despawn(slope);
    looked_at.stand();

    assert_eq!(joints(&looked_at, "sloping"), plain);
}

#[test]
fn a_knee_points_where_its_foot_is_told_to_and_the_ankle_stays() {
    let parts = "motion = { clip = \"walk\", pace = 0.0 }";
    let mut game = begun(
        &[
            GROUND,
            &someone("plain", &format!("place.at = [5.0, 0.0, 0.0]\n{parts}")),
            &someone("told", &format!("place.at = [0.0, 0.0, 0.0]\n{parts}")),
            "\n[entities.aside]\nparent = \"told\"\nplace.at = [3.0, 0.5, 0.3]\n",
            &feet_of("told", ", toward = \"aside\""),
        ]
        .concat(),
    );

    plays(&mut game, 5);

    for side in ["left", "right"] {
        let at = |name: &str, joint: &str| stands(&game, name, &format!("{side} {joint}")).0;
        let shift = DVec3::X * 5.0;

        let knee = at("told", "shin") - (at("plain", "shin") - shift);
        let ankle = at("told", "foot") - (at("plain", "foot") - shift);

        assert!(knee.x > 0.01, "{side}: {knee}");
        assert!(ankle.length() < 2e-3, "{side}: {ankle}");
    }
}
