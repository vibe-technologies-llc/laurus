use std::time::Instant;

use laurus_scene::{Hidden, Resting};

use super::*;
use crate::{
    motion::Motion,
    ragdolls::{Aimed, limbs_of, ray, ray_all, reaches_are_measured},
};

const HEAD: &str = r#"
[entities.someone-head]
parent = "someone"
bone = { joint = "head", width = 0.22, length = 0.2 }
"#;
const THIN_LEGS: &str = r#"
[entities.thin-left-thigh]
parent = "someone"
bone = { joint = "left thigh", width = 0.1 }

[entities.thin-right-thigh]
parent = "someone"
bone = { joint = "right thigh", width = 0.1 }

[entities.thin-left-shin]
parent = "someone"
bone = { joint = "left shin", width = 0.1 }

[entities.thin-right-shin]
parent = "someone"
bone = { joint = "right shin", width = 0.1 }
"#;
const FROM_AHEAD: f64 = 3.0;

fn standing(parts: &str) -> Game {
    let (mut game, _) = begun(&format!("{}{HEAD}", someone(parts)));

    plays(&mut game, 30);
    game
}

fn shoots(game: &mut Game, at: DVec3) -> Option<Aimed> {
    let from = at.with_z(at.z + FROM_AHEAD);

    ray(&mut game.world, from, Vec3::NEG_Z, 10.0, Past::default())
}

fn midway(game: &Game, name: &str, [one, other]: [&str; 2]) -> DVec3 {
    let rig = figure();
    let joints = joints_in_the_world(game, name);

    let at = |named: &str| {
        let joint = rig
            .joints
            .iter()
            .position(|joint| joint.name == named)
            .expect("a joint");

        joints[joint]
    };

    at(one).lerp(at(other), 0.5)
}

fn joint_of(aimed: Option<Aimed>) -> String {
    aimed.expect("something is met").joint.expect("a limb")
}

const ARM: [&str; 2] = ["left arm", "left forearm"];
const LEG: [&str; 2] = ["right shin", "right foot"];

fn over_the_head(game: &Game) -> DVec3 {
    midway(game, "someone", ["head", "head"]) + DVec3::Y * 0.1
}

#[test]
fn a_ray_says_which_limb_of_a_standing_figure_it_met_and_where_on_it() {
    let mut game = standing("motion.clip = \"stand\"\nragdoll = {}");

    let [above, forearm, shin] = [
        over_the_head(&game),
        midway(&game, "someone", ARM),
        midway(&game, "someone", LEG),
    ];

    let head = shoots(&mut game, above);
    let arm = shoots(&mut game, forearm);
    let leg = shoots(&mut game, shin);

    assert_eq!(joint_of(head.clone()), "head");
    assert_eq!(joint_of(arm), "left arm");
    assert_eq!(joint_of(leg.clone()), "right shin");

    let leg = leg.expect("met");

    assert_eq!(leg.met.entity, entity(&game, "someone"));
    assert_eq!(leg.met.made_of, Some(Sounds::Cloth));
    assert!(leg.met.facing.z > 0.5, "{}", leg.met.facing);
    assert!(leg.met.distance < FROM_AHEAD);
}

#[test]
fn a_ray_between_the_legs_meets_the_body_and_names_no_limb() {
    let mut game = standing(&format!(
        "motion.clip = \"stand\"\nragdoll = {{}}\n{THIN_LEGS}"
    ));

    let between = midway(&game, "someone", ["left shin", "right shin"]);

    let aimed = shoots(&mut game, between).expect("the body");

    let body = game
        .world
        .resource::<Physics>()
        .ray(
            between.with_z(between.z + FROM_AHEAD),
            Vec3::NEG_Z,
            10.0,
            Past::default(),
        )
        .expect("the body");

    assert_eq!(aimed.joint, None);
    assert_eq!(aimed.met, body);
    assert_eq!(aimed.met.made_of, None);
}

#[test]
fn a_figure_with_no_ragdoll_is_met_as_it_ever_was() {
    let mut game = standing("motion.clip = \"stand\"");

    let at = midway(&game, "someone", LEG);

    let aimed = shoots(&mut game, at).expect("the body");

    assert_eq!(aimed.joint, None);
    assert_eq!(aimed.met.entity, entity(&game, "someone"));
}

#[test]
fn a_limb_behind_something_within_the_round_shape_is_not_met() {
    let (mut game, _) = begun(&format!(
        "{}{}",
        someone("motion.clip = \"stand\"\nragdoll = {}"),
        "\n[entities.plate]\nplace.at = [0.0, 0.5, 0.2]\nsolid = { size = [1.0, 1.0, 0.01], sounds_like = \"metal\" }\n"
    ));

    plays(&mut game, 30);

    let at = midway(&game, "someone", LEG);
    let aimed = shoots(&mut game, at).expect("something");

    assert_eq!(aimed.met.entity, entity(&game, "plate"));
    assert_eq!(aimed.met.made_of, Some(Sounds::Metal));
}

#[test]
fn a_ray_at_a_walking_figure_meets_the_limb_where_it_is_drawn_at_any_frame_rate() {
    let found = [FAST, Duration::from_nanos(1_000_000_000 / 30)].map(|frame| {
        let (mut game, _) = begun(&someone("motion.clip = \"walk\"\nragdoll = {}"));

        for _ in 0..(0.5 / frame.as_secs_f64()).round() as usize {
            game.advance(frame);
        }

        let leg = midway(&game, "someone", LEG);
        let arm = midway(&game, "someone", ARM);

        assert_eq!(joint_of(shoots(&mut game, arm)), "left arm");

        let aimed = shoots(&mut game, leg).expect("met");

        (aimed.joint.clone(), aimed.met.at)
    });

    assert_eq!(found[0].0.as_deref(), Some("right shin"));
    assert_eq!(found[0].0, found[1].0);
    assert!(found[0].1.distance(found[1].1) < 0.1, "{found:?}");
}

#[test]
fn a_ray_at_a_limp_figure_meets_the_limb_as_it_lies() {
    let (mut game, _) = begun(&someone("motion.clip = \"stand\"\nragdoll = {}"));

    plays(&mut game, 30);
    struck(&mut game, "someone", [0.0, 1.35, 0.1], [0.0, 0.0, -150.0]);
    plays(&mut game, FRAMES_A_SECOND * 3);

    let lying = limbs(&game, "someone").expect("limp");
    let rig = figure();
    let someone = entity(&game, "someone");

    let lies: Vec<(String, DVec3)> = lying
        .limbs
        .iter()
        .zip(&lying.is)
        .zip(planned(&rig, &[], &vec![false; rig.joints.len()]))
        .map(|((limb, laid), planned)| {
            (
                rig.joints[planned.joint].name.clone(),
                laid.at + laid.turned * limb.reaches * 0.5,
            )
        })
        .filter(|(name, _)| ["left arm", "right shin"].contains(&name.as_str()))
        .collect();

    assert_eq!(lies.len(), 2);

    for (name, at) in lies {
        let aimed = ray(
            &mut game.world,
            at + DVec3::Y * FROM_AHEAD,
            Vec3::NEG_Y,
            10.0,
            Past::default(),
        )
        .expect("met");

        assert_eq!(aimed.joint.as_deref(), Some(name.as_str()));
        assert_eq!(aimed.met.entity, someone);
        assert_eq!(aimed.met.made_of, Some(Sounds::Cloth));
    }
}

#[test]
fn everything_a_ray_meets_is_given_with_its_limb_nearest_first() {
    let mut game = standing("motion.clip = \"stand\"\nragdoll = {}");

    let at = midway(&game, "someone", LEG);

    let met = ray_all(
        &mut game.world,
        at.with_z(at.z + FROM_AHEAD),
        Vec3::NEG_Z,
        10.0,
        Past::default(),
    );

    assert_eq!(met.len(), 1);
    assert_eq!(met[0].joint.as_deref(), Some("right shin"));
}

#[test]
fn a_ray_at_a_figure_in_a_flat_scene_meets_its_limb() {
    let (mut game, _) = begun(&format!(
        "{}\n[flat]\n",
        someone("motion.clip = \"stand\"\nragdoll = {}")
    ));

    plays(&mut game, 30);

    let at = midway(&game, "someone", LEG).with_z(5.0);
    let aimed = ray(
        &mut game.world,
        at,
        Vec3::new(0.0, 0.0, -1.0),
        10.0,
        Past::default(),
    );

    let from_above = at.with_y(at.y + 3.0).with_z(0.0);
    let down = ray(
        &mut game.world,
        from_above,
        Vec3::NEG_Y,
        10.0,
        Past::default(),
    );

    assert!(aimed.is_none(), "{aimed:?}");
    assert!(down.is_some_and(|down| down.joint.is_some()));
}

const SHOOTS: &str = r#"
let steps = 0;

fn each_step(seconds) {
    steps += 1;

    if steps == 30 {
        let met = ray(vec(__X__, __Y__, 3.0), vec(0.0, 0.0, -1.0), 10.0);

        if met.joint == () || met.made_of != "cloth" {
            throw `no limb was met: ${met}`;
        }

        if !strike(met.entity, met.at, met.facing * -150.0) {
            throw "a blow this hard fells it";
        }
    }
}
"#;

#[test]
fn a_script_strikes_what_its_ray_gave_it_whether_the_figure_is_the_walker_or_worn_by_one() {
    let aimed_at = {
        let game = standing("motion.clip = \"stand\"\nragdoll = {}");

        midway(&game, "someone", LEG)
    };
    let script = SHOOTS
        .replace("__X__", &format!("{:.6}", aimed_at.x))
        .replace("__Y__", &format!("{:.6}", aimed_at.y));
    let worn = format!(
        "\n[entities.someone]\nwalker = {{}}\n\n[entities.body]\nparent = \"someone\"\nmodel.file = \"{FIGURE}\"\nmotion.clip = \"stand\"\nragdoll = {{}}\n"
    );

    for (written, figure) in [
        (someone("motion.clip = \"stand\"\nragdoll = {}"), "someone"),
        (worn, "body"),
    ] {
        let mut game = made();

        game.world
            .resource_mut::<Scripts>()
            .read("shoots.rhai", &script)
            .expect("a script");

        let scene = Scene::read(
            &format!("{HEADER}{GROUND}script.file = \"shoots.rhai\"\n{written}"),
            game.registry(),
        )
        .expect("a scene");

        game.begin(&scene).expect("it begins");
        plays(&mut game, 90);

        let faults = &game.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{faults:?}");
        assert!(limbs(&game, figure).is_some(), "{figure} stands");
    }
}

const HELD_WIDE: &str = "ragdoll = {}";
const A_HANDS_BREADTH: f64 = 0.08;
const PAST_THE_WRIST: f64 = 0.06;

fn held_wide(parts: &str) -> Game {
    let mut game = standing(parts);

    plays(&mut game, 2);
    game
}

fn another(name: &str, at: [f64; 3], parts: &str) -> String {
    format!(
        "\n[entities.{name}]\nplace.at = {at:?}\nwalker = {{}}\nmodel.file = \"{FIGURE}\"\n{parts}\n"
    )
}

fn hand_of(game: &Game, name: &str) -> DVec3 {
    let rig = figure();
    let hand = rig
        .joints
        .iter()
        .position(|joint| joint.name == "left hand")
        .expect("a hand");

    let joints = joints_in_the_world(game, name);
    let along = (joints[hand] - joints[hand - 1]).normalize();

    joints[hand] + along * PAST_THE_WRIST
}

fn past_the_hand(game: &mut Game, name: &str) -> DVec3 {
    let hand = hand_of(game, name);
    let limb = limbs_of(&game.world, entity(game, name))
        .into_iter()
        .find(|limb| figure().joints[limb.joint].name == "left hand")
        .expect("a limb of the hand");

    hand + DVec3::X * (f64::from(limb.reaches.length() + limb.round) + A_HANDS_BREADTH)
}

fn across(game: &mut Game, at: DVec3, past: Past<'_>) -> Option<Aimed> {
    let from = at.with_z(at.z + FROM_AHEAD);

    ray(&mut game.world, from, Vec3::NEG_Z, 10.0, past)
}

#[test]
fn a_hand_held_wide_is_hit_and_named_and_the_entity_is_the_walker() {
    let worn = format!(
        "\n[entities.someone]\nwalker = {{}}\n\n[entities.body]\nparent = \"someone\"\nmodel.file = \"{FIGURE}\"\nragdoll = {{}}\n"
    );
    let (worn, _) = begun(&worn);
    let alone = held_wide(HELD_WIDE);

    for (mut game, figure_of) in [(alone, "someone"), (worn, "body")] {
        plays(&mut game, 30);

        let hand = hand_of(&game, figure_of);

        let aimed = shoots(&mut game, hand).expect("the hand");

        assert!(hand.x > 0.6, "{hand}");
        assert_eq!(aimed.joint.as_deref(), Some("left hand"));
        assert_eq!(aimed.met.entity, entity(&game, "someone"));
        assert_eq!(aimed.met.made_of, Some(Sounds::Cloth));
    }
}

#[test]
fn a_hand_held_wide_of_a_figure_worn_far_from_its_walker_is_hit() {
    let worn = format!(
        "\n[entities.someone]\nwalker = {{}}\n\n[entities.body]\nparent = \"someone\"\nplace.at = [5.0, 0.0, 0.0]\nmodel.file = \"{FIGURE}\"\nragdoll = {{}}\n"
    );
    let (mut game, _) = begun(&worn);

    plays(&mut game, 30);

    let hand = hand_of(&game, "body");

    let aimed = shoots(&mut game, hand).expect("the hand");

    assert!(hand.x > 5.5, "{hand}");
    assert_eq!(aimed.joint.as_deref(), Some("left hand"));
    assert_eq!(aimed.met.entity, entity(&game, "someone"));
}

#[test]
fn a_ray_a_hands_breadth_past_a_hand_held_wide_goes_by() {
    let mut game = held_wide(HELD_WIDE);

    let beside = past_the_hand(&mut game, "someone");

    let aimed = shoots(&mut game, beside);

    assert!(aimed.is_none(), "{aimed:?}");
}

#[test]
fn a_figure_whose_arms_come_down_is_not_hit_where_they_were() {
    let mut game = held_wide(HELD_WIDE);

    let held = hand_of(&game, "someone");

    assert_eq!(joint_of(shoots(&mut game, held)), "left hand");

    let someone = entity(&game, "someone");

    game.world.entity_mut(someone).insert(Motion {
        clip: "stand".to_owned(),
        blends_over: 0.0,
        ..Motion::default()
    });
    plays(&mut game, 30);

    let down = hand_of(&game, "someone");

    assert!(down.y < held.y - 0.3, "{down}");
    assert!(shoots(&mut game, held).is_none());
    assert_eq!(joint_of(shoots(&mut game, down)), "left hand");
}

#[test]
fn a_hand_at_the_side_outside_the_round_shape_is_hit() {
    let mut game = standing("motion.clip = \"stand\"\nragdoll = {}");

    let hand = hand_of(&game, "someone");

    let aimed = ray(
        &mut game.world,
        hand + DVec3::X * FROM_AHEAD,
        Vec3::NEG_X,
        10.0,
        Past::default(),
    )
    .expect("met");

    assert!(aimed.joint.is_some_and(|joint| joint.starts_with("left")));
    assert!(aimed.met.distance < FROM_AHEAD);
}

#[test]
fn a_hand_held_wide_is_passed_by_its_own_ray_and_by_layers_and_others_passed_over() {
    let mut game = held_wide(HELD_WIDE);

    let hand = hand_of(&game, "someone");
    let someone = entity(&game, "someone");
    let others = [someone];

    assert!(across(&mut game, hand, Past::one(someone)).is_none());
    assert!(
        across(
            &mut game,
            hand,
            Past {
                others: &others,
                ..Past::default()
            }
        )
        .is_none()
    );

    let (mut game, _) = begun(&someone_of("ragdoll = {}", "layer = \"ghosts\""));

    plays(&mut game, 30);

    let layered = |layers| Past {
        layers,
        ..Past::default()
    };

    assert!(across(&mut game, hand, layered("ghosts")).is_none());
    assert_eq!(
        joint_of(across(&mut game, hand, layered("cloth"))),
        "left hand"
    );
}

fn someone_of(parts: &str, walker: &str) -> String {
    format!(
        "\n[entities.someone]\nplace.at = [0.0, 0.0, 0.0]\nwalker = {{ {walker} }}\nmodel.file = \"{FIGURE}\"\n{parts}\n"
    )
}

#[test]
fn a_wall_before_a_hand_held_wide_stops_the_ray_and_one_behind_it_does_not() {
    let plate = |z: f64| {
        format!(
            "\n[entities.plate]\nplace.at = [1.0, 1.4, {z:?}]\nsolid = {{ size = [1.5, 1.0, 0.01], sounds_like = \"metal\" }}\n"
        )
    };

    for (z, is_the_wall_first) in [(1.0, true), (-1.0, false)] {
        let mut game = held_wide(&format!("{HELD_WIDE}{}", plate(z)));

        let hand = hand_of(&game, "someone");

        let aimed = shoots(&mut game, hand).expect("something");
        let all = ray_all(
            &mut game.world,
            hand.with_z(hand.z + FROM_AHEAD),
            Vec3::NEG_Z,
            10.0,
            Past::default(),
        );

        let [wall, someone] = [entity(&game, "plate"), entity(&game, "someone")];
        let order: Vec<Entity> = all.iter().map(|aimed| aimed.met.entity).collect();

        if is_the_wall_first {
            assert_eq!(aimed.met.entity, wall);
            assert_eq!(order, [wall, someone]);
        } else {
            assert_eq!(aimed.joint.as_deref(), Some("left hand"));
            assert_eq!(order, [someone, wall]);
        }
    }
}

#[test]
fn of_two_figures_with_their_arms_before_one_another_the_nearer_is_met_and_each_once() {
    let near = another("near", [1.0, 0.0, 0.5], HELD_WIDE);
    let far = someone(HELD_WIDE);

    for parts in [format!("{far}{near}"), format!("{near}{far}")] {
        let (mut game, _) = begun(&parts);

        plays(&mut game, 30);

        let [someone, near] = [entity(&game, "someone"), entity(&game, "near")];
        let at = DVec3::new(0.5, hand_of(&game, "someone").y, 0.0);
        let from = at.with_z(at.z + FROM_AHEAD);

        let first = ray(&mut game.world, from, Vec3::NEG_Z, 10.0, Past::default());
        let behind = ray(&mut game.world, from, Vec3::NEG_Z, 10.0, Past::one(near));
        let all = ray_all(&mut game.world, from, Vec3::NEG_Z, 10.0, Past::default());

        let order: Vec<Entity> = all.iter().map(|aimed| aimed.met.entity).collect();

        assert_eq!(first.map(|aimed| aimed.met.entity), Some(near));
        assert_eq!(behind.map(|aimed| aimed.met.entity), Some(someone));
        assert_eq!(order, [near, someone]);
        assert!(all.iter().all(|aimed| aimed.joint.is_some()), "{all:?}");
    }
}

#[test]
fn a_hand_held_wide_of_a_scaled_figure_is_hit_where_it_is() {
    let (mut game, _) = begun(&someone(HELD_WIDE).replace(
        "place.at = [0.0, 0.0, 0.0]",
        "place.at = [0.0, 0.0, 0.0]\nplace.scale = 2.0",
    ));

    plays(&mut game, 30);

    let hand = hand_of(&game, "someone");

    let palm = hand + DVec3::X * PAST_THE_WRIST;

    assert!(hand.x > 1.2, "{hand}");
    assert_eq!(joint_of(shoots(&mut game, palm)), "left hand");

    let beside = hand + DVec3::X;

    assert!(shoots(&mut game, beside).is_none());
}

#[test]
fn a_hand_held_wide_in_a_flat_scene_is_hit_from_the_side() {
    let (mut game, _) = begun(&format!("{}\n[flat]\n", someone(HELD_WIDE)));

    plays(&mut game, 30);

    let hand = hand_of(&game, "someone");

    let aimed = ray(
        &mut game.world,
        hand.with_x(hand.x + FROM_AHEAD).with_z(7.0),
        Vec3::NEG_X,
        10.0,
        Past::default(),
    )
    .expect("met");

    assert_eq!(aimed.joint.as_deref(), Some("left hand"));
    assert_eq!(aimed.met.at.z, 7.0);
}

#[test]
fn a_hand_held_wide_of_a_resting_figure_is_not_met_and_of_a_hidden_one_is() {
    let mut game = held_wide(HELD_WIDE);

    let hand = hand_of(&game, "someone");
    let someone = entity(&game, "someone");

    game.world
        .entity_mut(someone)
        .insert(Hidden { is_hidden: true });
    plays(&mut game, 2);

    assert_eq!(joint_of(shoots(&mut game, hand)), "left hand");

    game.world
        .entity_mut(someone)
        .insert(Resting { rests: true });
    plays(&mut game, 2);

    assert!(shoots(&mut game, hand).is_none());
}

#[test]
fn a_limb_made_wider_is_hit_as_wide_as_it_is_made() {
    let mut game = held_wide(&format!(
        "{HELD_WIDE}\n[entities.wide]\nparent = \"someone\"\nbone = {{ joint = \"left hand\" }}\n"
    ));

    let beside = past_the_hand(&mut game, "someone");

    assert!(shoots(&mut game, beside).is_none());

    let wide = entity(&game, "wide");

    game.world.get_mut::<Bone>(wide).expect("a bone").width = Some(1.0);
    plays(&mut game, 2);

    assert_eq!(joint_of(shoots(&mut game, beside)), "left hand");
}

#[test]
#[ignore = "a measurement, run by hand"]
fn what_a_ray_costs_with_a_thousand_standing_figures_none_near_it() {
    let many: String = (0..1000)
        .map(|index| {
            let (row, column) = (index / 40, index % 40);

            another(
                &format!("crowd-{index}"),
                [f64::from(column) * 2.0, 0.0, f64::from(row) * 2.0],
                "motion.clip = \"stand\"\nragdoll = {}",
            )
        })
        .collect();
    let (mut game, _) = begun(&many);

    plays(&mut game, 30);

    let from = DVec3::new(-20.0, 1.4, -20.0);
    let ray_once =
        |game: &mut Game| ray(&mut game.world, from, Vec3::NEG_Z, 500.0, Past::default());

    ray_once(&mut game);

    let asked = Instant::now();

    for _ in 0..1000 {
        ray_once(&mut game);
    }

    let settled = asked.elapsed() / 1000;
    let mut anew = Duration::ZERO;

    for _ in 0..50 {
        game.advance(A_SIXTIETH);

        let asked = Instant::now();

        ray_once(&mut game);
        anew += asked.elapsed();
    }

    let asked = Instant::now();

    for _ in 0..1000 {
        game.world
            .run_system_cached(reaches_are_measured)
            .expect("they are measured");
    }

    let measured = asked.elapsed() / 1000;

    eprintln!(
        "{settled:?} a ray, {:?} the first after a frame, {measured:?} a frame to measure reaches",
        anew / 50
    );
}
