use super::*;
use crate::ragdolls::{Aimed, ray, ray_all};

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
