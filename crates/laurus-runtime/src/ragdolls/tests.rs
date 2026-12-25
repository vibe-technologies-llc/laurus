use std::{
    env, fs,
    path::Path,
    process,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_asset::{Library, Plain, Rig, imported};
use laurus_physics::{
    Bends, Bent, Blow, Laid, Limbs, Limp, Moving, Past, Physics, Sounds, Walking,
};
use laurus_platform::{Event, Key, Press};
use laurus_scene::{Clock, Id, Known, Place, Resting, Scene};
use laurus_script::{Faults, Scripts};
use toml::Table;

use super::{Blows, Bone, Fallen, Lain, Ragdoll, STIFF, plan::planned};
use crate::{
    game::{Bound, Game, Taped},
    motion::{Posture, Rigs, shown_now},
    regions::with_the_regions,
    saves::{changes_in, comes_back_in, names_what_has_none, section_of},
};

mod aimed;

const HEADER: &str = "laurus = \"scene\"\nversion = 1\n";
const GROUND: &str = r#"
[entities.ground]
place.at = [0.0, -0.5, 0.0]
solid.size = [60.0, 1.0, 60.0]
"#;
const FIGURE: &str = "figure.glb";
const FAST: Duration = Duration::from_nanos(1_000_000_000 / 144);
const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const FRAMES_A_SECOND: usize = 144;
const DEGREES_PAST_A_LIMIT: f64 = 2.5;
const A_CENTIMETRE: f64 = 0.01;
const A_WALKER_STANDS_ABOVE_THE_GROUND_BY_AT_MOST: f64 = 0.05;
const STEPS_TAPED: u64 = 720;
const MOST_STEPS_OF_A_FRAME: usize = 8;

static FOLDERS: AtomicUsize = AtomicUsize::new(0);

pub fn figure() -> Arc<Rig> {
    let folder = env::temp_dir().join(format!(
        "laurus-ragdolls-{}-{}",
        process::id(),
        FOLDERS.fetch_add(1, Ordering::Relaxed)
    ));
    let path = folder.join(FIGURE);

    fs::create_dir_all(&folder).expect("a folder");
    fs::write(&path, Plain::Figure.as_glb()).expect("a model");

    let model = imported(&path, &Library::in_folder(folder.join("library")))
        .expect("a model")
        .it;

    fs::remove_dir_all(&folder).ok();

    model.rig
}

fn someone(parts: &str) -> String {
    format!(
        "\n[entities.someone]\nplace.at = [0.0, 0.0, 0.0]\nwalker = {{}}\nmodel.file = \"{FIGURE}\"\n{parts}\n"
    )
}

fn made() -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Rigs>()
        .keep(FIGURE, &mut figure());

    let mut scripts = game.world.resource_mut::<Scripts>();

    scripts.read("strikes.rhai", STRIKES).expect("a script");
    scripts
        .read("strikes-once.rhai", STRIKES_ONCE)
        .expect("a script");
    game
}

fn begun(parts: &str) -> (Game, Scene) {
    let mut game = made();

    let scene = Scene::read(&format!("{HEADER}{GROUND}{parts}"), game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    (game, scene)
}

fn plays(game: &mut Game, frames: usize) {
    for _ in 0..frames {
        game.advance(FAST);
    }
}

fn entity(game: &Game, name: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&Id::new(name).expect("an id"))
        .expect("it is known")
}

fn struck(game: &mut Game, name: &str, at: [f64; 3], impulse: [f64; 3]) {
    let figure = entity(game, name);

    struck_at(
        game,
        figure,
        Blow {
            at: DVec3::from(at),
            impulse: DVec3::from(impulse),
        },
    );
}

pub fn struck_at(game: &mut Game, figure: Entity, blow: Blow) {
    game.world.entity_mut(figure).insert(Blows(vec![blow]));
    game.world
        .get_mut::<Ragdoll>(figure)
        .expect("a ragdoll")
        .is_limp = true;
}

fn limbs<'a>(game: &'a Game, name: &str) -> Option<&'a Limbs> {
    game.world.get::<Limbs>(entity(game, name))
}

fn joints_in_the_world(game: &Game, name: &str) -> Vec<DVec3> {
    let figure = entity(game, name);
    let posture = game.world.get::<Posture>(figure).expect("a posture");
    let shown = shown_now(&game.world, figure);

    posture
        .stood()
        .iter()
        .map(|stand| shown.point(Vec3::from(stand.translation)))
        .collect()
}

fn place(game: &Game, name: &str) -> Place {
    game.world
        .get::<Place>(entity(game, name))
        .expect("placed")
        .clone()
}

fn past_its_limits(limbs: &Limbs) -> Vec<(usize, f64)> {
    limbs
        .bends()
        .into_iter()
        .zip(&limbs.limbs)
        .enumerate()
        .filter_map(|(index, (bent, limb))| {
            let past = match (bent?, limb.bends) {
                (
                    Bent::Socket { leans, twists },
                    Bends::Socket {
                        leans: most,
                        twists: most_twist,
                    },
                ) => (leans - most).max(twists.abs() - most_twist),
                (Bent::Hinge(by), Bends::Hinge { least, most }) => (least - by).max(by - most),
                _ => f64::INFINITY,
            };

            (past.to_degrees() > DEGREES_PAST_A_LIMIT).then_some((index, past.to_degrees()))
        })
        .collect()
}

fn lowest_point(limbs: &Limbs) -> f64 {
    limbs
        .limbs
        .iter()
        .zip(&limbs.is)
        .map(|(limb, laid)| {
            let ends = [laid.at, laid.at + laid.turned * limb.reaches];

            ends.iter().map(|end| end.y).fold(f64::INFINITY, f64::min) - limb.round
        })
        .fold(f64::INFINITY, f64::min)
}

fn hips(game: &Game, name: &str) -> Laid {
    limbs(game, name).expect("limp").is[0]
}

#[test]
fn a_figure_with_no_word_of_its_bones_is_jointed_at_its_knees_and_elbows_by_their_names() {
    let rig = figure();

    let plan = planned(&rig, &[], &vec![false; rig.joints.len()]);
    let named = |joint: usize| rig.joints[joint].name.as_str();

    let limbs: Vec<&str> = plan.iter().map(|limb| named(limb.joint)).collect();
    let hinges: Vec<&str> = plan
        .iter()
        .filter(|limb| matches!(limb.bends, Bends::Hinge { .. }))
        .map(|limb| named(limb.joint))
        .collect();

    assert_eq!(limbs[0], "hips");
    assert!(
        limbs.contains(&"head") && !limbs.contains(&"left toes"),
        "{limbs:?}"
    );
    assert!(
        limbs.contains(&"left hand") && limbs.contains(&"right foot"),
        "{limbs:?}"
    );
    assert_eq!(
        hinges,
        ["left forearm", "right forearm", "left shin", "right shin"],
        "{limbs:?}"
    );
    assert!((plan.iter().map(|limb| limb.share).sum::<f32>() - 1.0).abs() < 1e-5);

    let said = [
        Bone {
            joint: "head".to_owned(),
            width: Some(0.22),
            length: Some(0.2),
            ..Bone::default()
        },
        Bone {
            joint: "left hand".to_owned(),
            bends: STIFF.to_owned(),
            ..Bone::default()
        },
    ];
    let plan = planned(&rig, &said, &vec![false; rig.joints.len()]);
    let head = plan
        .iter()
        .find(|limb| named(limb.joint) == "head")
        .expect("a head");

    assert!((head.round - 0.11).abs() < 1e-6);
    assert!((head.reaches.length() - 0.2).abs() < 1e-5);
    assert!(plan.iter().all(|limb| named(limb.joint) != "left hand"));
}

#[test]
fn a_head_is_as_wide_as_the_skin_about_it_unless_a_bone_says_how_wide() {
    let rig = figure();

    let [skull] = &rig.skulls[..] else {
        panic!("one head, not {}", rig.skulls.len());
    };
    let round = |said: &[Bone]| {
        planned(&rig, said, &vec![false; rig.joints.len()])
            .into_iter()
            .find(|limb| limb.joint == skull.joint as usize)
            .expect("a head")
            .round
    };
    let wide = Bone {
        joint: rig.joints[skull.joint as usize].name.clone(),
        width: Some(0.5),
        ..Bone::default()
    };

    assert_eq!(rig.joints[skull.joint as usize].name, "head");
    assert!((0.05..0.3).contains(&skull.round), "{}", skull.round);
    assert!((round(&[]) - skull.round).abs() < 1e-6);
    assert!((round(&[wide]) - 0.25).abs() < 1e-6);
}

#[test]
fn a_figure_struck_goes_limp_and_its_bones_stay_within_their_limits() {
    let (mut game, _) = begun(&someone("motion.clip = \"stand\"\nragdoll = {}"));

    plays(&mut game, 30);
    struck(&mut game, "someone", [0.0, 1.35, 0.1], [0.0, 0.0, -150.0]);

    let mut worst = Vec::new();

    for _ in 0..FRAMES_A_SECOND * 3 {
        plays(&mut game, 1);

        if let Some(limbs) = limbs(&game, "someone").filter(|limbs| limbs.has_stepped()) {
            worst.extend(past_its_limits(limbs));
        }
    }

    let walker = entity(&game, "someone");

    assert!(worst.is_empty(), "{worst:?}");
    assert!(game.world.get::<Limp>(walker).is_some());
    assert!(
        hips(&game, "someone").at.z < -0.3,
        "{:?}",
        hips(&game, "someone")
    );
}

#[test]
fn a_figure_struck_lands_and_comes_to_rest_on_the_ground() {
    let (mut game, _) = begun(&someone("motion.clip = \"stand\"\nragdoll = {}"));

    plays(&mut game, 30);
    struck(&mut game, "someone", [0.0, 1.35, 0.1], [0.0, 0.0, -150.0]);
    plays(&mut game, FRAMES_A_SECOND * 5);

    let limbs = limbs(&game, "someone").expect("limp");
    let hips = hips(&game, "someone");
    let stands = place(&game, "someone");
    let head = joints_in_the_world(&game, "someone")[4];

    assert!(limbs.lie_still(), "{:?}", limbs.is);
    assert!(
        lowest_point(limbs) > -A_CENTIMETRE,
        "{}",
        lowest_point(limbs)
    );
    assert!(hips.at.y < 0.35, "{hips:?}");
    assert!(head.y < 0.4, "{head}");
    assert!(
        (stands.at[0] - hips.at.x).abs() < 1e-6,
        "{stands:?} {hips:?}"
    );
    assert!(
        (stands.at[2] - hips.at.z).abs() < 1e-6,
        "{stands:?} {hips:?}"
    );
    assert!(stands.at[1].abs() < A_CENTIMETRE, "{stands:?}");
}

#[test]
fn a_figure_rises_and_ends_standing_where_it_lay() {
    let (mut game, _) = begun(&someone(
        "motion = { clip = \"stand\", plays = false }\nragdoll = { rises_after = 1.0 }",
    ));

    plays(&mut game, 30);

    let standing = game
        .world
        .get::<Posture>(entity(&game, "someone"))
        .expect("a posture")
        .stood()
        .to_vec();

    struck(&mut game, "someone", [0.0, 1.35, 0.1], [0.0, 0.0, -150.0]);

    let mut lay = None;

    for _ in 0..FRAMES_A_SECOND * 8 {
        plays(&mut game, 1);

        match limbs(&game, "someone") {
            Some(limbs) if limbs.has_stepped() => lay = Some(limbs.is[0]),
            None if lay.is_some() => break,
            _ => {}
        }
    }

    let lay = lay.expect("it lay");
    let someone = entity(&game, "someone");

    assert!(limbs(&game, "someone").is_none());
    assert!(
        !game
            .world
            .get::<Ragdoll>(someone)
            .expect("a ragdoll")
            .is_limp
    );
    assert!(game.world.get::<Limp>(someone).is_none());

    let rose_at = place(&game, "someone");

    assert!(
        (rose_at.at[0] - lay.at.x).abs() < A_CENTIMETRE,
        "{rose_at:?} {lay:?}"
    );
    assert!(
        (rose_at.at[2] - lay.at.z).abs() < A_CENTIMETRE,
        "{rose_at:?} {lay:?}"
    );

    plays(&mut game, FRAMES_A_SECOND);

    let posture = game.world.get::<Posture>(someone).expect("a posture");
    let stood = place(&game, "someone");
    let walking = game.world.get::<Walking>(someone).expect("it walks");

    assert!(!posture.is_limp());
    assert_eq!(posture.stood(), standing.as_slice());
    assert!(walking.stands, "{walking:?}");
    assert!(
        stood.at[1].abs() < A_WALKER_STANDS_ABOVE_THE_GROUND_BY_AT_MOST,
        "{stood:?}"
    );
    assert!(
        DVec3::from(stood.at).distance(DVec3::from(rose_at.at))
            < A_WALKER_STANDS_ABOVE_THE_GROUND_BY_AT_MOST,
        "{stood:?} {rose_at:?}"
    );
}

#[test]
fn going_limp_keeps_the_pose_of_the_frame_before() {
    let (mut game, _) = begun(&someone(
        "motion = { clip = \"walk\", carries = \"hips\" }\nragdoll = {}",
    ));

    plays(&mut game, FRAMES_A_SECOND);

    let mut before = joints_in_the_world(&game, "someone");
    let mut most_a_frame = 0.0_f64;

    for _ in 0..FRAMES_A_SECOND / 2 {
        plays(&mut game, 1);

        let now = joints_in_the_world(&game, "someone");

        most_a_frame = before
            .iter()
            .zip(&now)
            .map(|(was, is)| was.distance(*is))
            .fold(most_a_frame, f64::max);
        before = now;
    }

    let figure = entity(&game, "someone");

    game.world
        .get_mut::<Ragdoll>(figure)
        .expect("a ragdoll")
        .is_limp = true;

    while !limbs(&game, "someone").is_some_and(Limbs::has_stepped) {
        before = joints_in_the_world(&game, "someone");
        plays(&mut game, 1);
    }

    let after = joints_in_the_world(&game, "someone");
    let jumped = before
        .iter()
        .zip(&after)
        .map(|(was, is)| was.distance(*is))
        .fold(0.0, f64::max);

    assert!(most_a_frame > 0.005, "{most_a_frame}");
    assert!(
        jumped < 2.0 * most_a_frame + A_CENTIMETRE,
        "{jumped} {most_a_frame}"
    );
    assert!(
        game.world
            .get::<Posture>(figure)
            .is_some_and(Posture::is_limp)
    );
}

fn taped_at(frames_a_second: u64) -> (Place, Vec<Laid>, bool) {
    let (mut game, _) = begun(&someone(
        "motion = { clip = \"stand\", plays = false }\nragdoll = { rises_after = 2.0 }\nscript.file = \"strikes-once.rhai\"",
    ));
    let passed = Duration::from_nanos(1_000_000_000 / frames_a_second);
    let mut lay = Vec::new();

    while game.world.resource::<Clock>().steps < STEPS_TAPED {
        game.replay(&Taped {
            passed,
            steps: vec![Default::default(); MOST_STEPS_OF_A_FRAME],
            ..Taped::default()
        });

        if let Some(limbs) = limbs(&game, "someone").filter(|limbs| limbs.has_stepped()) {
            lay.clone_from(&limbs.is);
        }
    }

    let figure = entity(&game, "someone");

    (
        place(&game, "someone"),
        lay,
        game.world
            .get::<Ragdoll>(figure)
            .expect("a ragdoll")
            .is_limp,
    )
}

#[test]
fn a_figure_struck_from_a_tape_ends_alike_at_thirty_and_at_a_hundred_and_forty_four_frames_a_second()
 {
    let slow = taped_at(30);
    let fast = taped_at(144);

    assert!(!slow.1.is_empty());
    assert!(!slow.2, "it rose");
    assert!(slow.0.at[2] < -0.3, "{:?}", slow.0);
    assert_eq!(slow, fast);
}

fn saved(game: &mut Game, scene: &Scene) -> Table {
    with_the_regions(&mut game.world, |regions, world| {
        names_what_has_none(world, regions);
    });

    let everyone: Vec<Entity> = game
        .world
        .query::<(Entity, &Id)>()
        .iter(&game.world)
        .map(|(entity, _)| entity)
        .collect();

    section_of(&mut game.world, scene, &everyone)
}

fn loaded(section: &Table, scene: &Scene) -> Game {
    let mut back = made();

    let changed = changes_in(section, back.registry())
        .and_then(|changes| changes.made_to(scene.clone()))
        .expect("a scene");

    back.fill(&changed).expect("it is filled");
    comes_back_in(&mut back.world, section);
    back.comes_to_life();
    back
}

#[test]
fn a_game_saved_while_a_figure_falls_comes_back_falling_from_where_it_was() {
    let (mut game, scene) = begun(&someone("motion.clip = \"stand\"\nragdoll = {}"));

    plays(&mut game, 30);
    struck(&mut game, "someone", [0.0, 1.35, 0.1], [0.0, 0.0, -150.0]);
    plays(&mut game, 20);

    let lay = limbs(&game, "someone").expect("limp").is.clone();
    let section = saved(&mut game, &scene);
    let mut back = loaded(&section, &scene);

    assert!(section.contains_key("limp"), "{section}");

    for _ in 0..4 {
        back.advance(A_SIXTIETH);
    }

    let again = limbs(&back, "someone").expect("it comes back limp");
    let starts: Vec<Laid> = again.limbs.iter().map(|limb| limb.starts).collect();

    assert_eq!(starts, lay);
    assert!(
        back.world
            .get::<Ragdoll>(entity(&back, "someone"))
            .expect("a ragdoll")
            .is_limp
    );

    plays(&mut game, FRAMES_A_SECOND * 4);
    plays(&mut back, FRAMES_A_SECOND * 4);

    let [was, is] = [&game, &back].map(|game| hips(game, "someone").at);

    assert!(was.distance(is) < 0.1, "{was} {is}");
}

#[test]
fn a_save_written_without_how_a_figure_lay_comes_back_falling_from_how_it_stood() {
    let (mut game, scene) = begun(&someone("motion.clip = \"stand\"\nragdoll = {}"));

    plays(&mut game, 30);
    struck(&mut game, "someone", [0.0, 1.35, 0.1], [0.0, 0.0, -150.0]);
    plays(&mut game, 20);

    let mut section = saved(&mut game, &scene);

    section.remove("limp");

    let mut back = loaded(&section, &scene);

    plays(&mut back, FRAMES_A_SECOND * 4);

    let limbs = limbs(&back, "someone").expect("it comes back limp");

    assert!(
        lowest_point(limbs) > -A_CENTIMETRE,
        "{}",
        lowest_point(limbs)
    );
    assert!(limbs.is[0].at.y < 0.35, "{:?}", limbs.is[0]);
}

fn seconds_until_it_rises(game: &mut Game) -> f64 {
    let begins = game.world.resource::<Clock>().steps;

    for _ in 0..FRAMES_A_SECOND * 10 {
        if limbs(game, "someone").is_none() && game.world.resource::<Clock>().steps > begins + 2 {
            break;
        }

        plays(game, 1);
    }

    (game.world.resource::<Clock>().steps - begins) as f64 / 60.0
}

#[test]
fn a_figure_saved_as_it_lies_rises_when_it_would_have() {
    let (mut game, scene) = begun(&someone(
        "motion = { clip = \"stand\", plays = false }\nragdoll = { rises_after = 3.0 }",
    ));

    plays(&mut game, 30);
    struck(&mut game, "someone", [0.0, 1.35, 0.1], [0.0, 0.0, -150.0]);

    while game
        .world
        .get::<Fallen>(entity(&game, "someone"))
        .is_none_or(|fallen| fallen.still_for < 1.5)
    {
        plays(&mut game, 1);
    }

    let section = saved(&mut game, &scene);
    let mut of_an_older_save = section.clone();

    for lain in of_an_older_save["limp"].as_table_mut().expect("limp") {
        *lain.1 = lain.1["limbs"].clone();
    }

    let mut back = loaded(&section, &scene);
    let mut back_from_an_older_save = loaded(&of_an_older_save, &scene);

    let was = seconds_until_it_rises(&mut game);
    let is = seconds_until_it_rises(&mut back);
    let is_from_an_older_save = seconds_until_it_rises(&mut back_from_an_older_save);

    assert!((was - 1.5).abs() < 0.1, "{was}");
    assert!((is - was).abs() < 0.1, "{was} {is}");
    assert!(
        (is_from_an_older_save - 3.0).abs() < 0.2,
        "{is_from_an_older_save}"
    );
}

#[test]
fn a_figure_saved_halfway_through_rising_goes_on_rising_from_there() {
    let (mut game, scene) = begun(&someone(
        "motion = { clip = \"stand\", plays = false }\nragdoll = { rises_after = 0.5, rises_over = 2.0 }",
    ));

    plays(&mut game, 30);
    struck(&mut game, "someone", [0.0, 1.35, 0.1], [0.0, 0.0, -150.0]);
    seconds_until_it_rises(&mut game);
    plays(&mut game, FRAMES_A_SECOND * 4 / 5);

    let section = saved(&mut game, &scene);
    let mut of_an_older_save = section.clone();

    of_an_older_save["midway"]["someone"]
        .as_table_mut()
        .expect("midway")
        .remove("rising")
        .expect("it was rising");

    let mut back = loaded(&section, &scene);
    let mut back_from_an_older_save = loaded(&of_an_older_save, &scene);
    let head = |game: &Game| joints_in_the_world(game, "someone")[4];
    let mut heads = Vec::new();

    for _ in 0..FRAMES_A_SECOND * 2 {
        plays(&mut game, 1);
        plays(&mut back, 1);
        heads.push((head(&game), head(&back)));
    }

    plays(&mut back_from_an_older_save, 1);

    let apart = heads
        .iter()
        .map(|(was, is)| was.distance(*is))
        .fold(0.0, f64::max);

    assert!(heads[0].0.y < 1.2, "{:?}", heads[0]);
    assert!(heads[heads.len() - 1].0.y > 1.4, "{:?}", heads.last());
    assert!(apart < A_CENTIMETRE, "{apart}");
    assert!(head(&back_from_an_older_save).y > 1.4);
}

fn blown_at(frames_a_second: u64, wind: &str) -> Vec<Laid> {
    let (mut game, _) = begun(&format!(
        "{}{wind}",
        someone(
            "motion = { clip = \"stand\", plays = false }\nragdoll = {}\nscript.file = \"strikes-once.rhai\"",
        )
    ));
    let passed = Duration::from_nanos(1_000_000_000 / frames_a_second);

    while game.world.resource::<Clock>().steps < STEPS_TAPED {
        game.replay(&Taped {
            passed,
            steps: vec![Default::default(); MOST_STEPS_OF_A_FRAME],
            ..Taped::default()
        });
    }

    limbs(&game, "someone").expect("limp").is.clone()
}

#[test]
fn a_storm_blows_a_limp_figure_along_alike_at_every_frame_rate_and_a_breeze_lets_it_lie() {
    let blowing = |speed: f64| format!("\n[wind]\ntoward = 90.0\nspeed = {speed}\n");

    let calm = blown_at(30, "");
    let breeze = blown_at(30, &blowing(4.0));
    let slow = blown_at(30, &blowing(45.0));
    let fast = blown_at(144, &blowing(45.0));

    assert!(calm.iter().all(Laid::lies_still), "{calm:?}");
    assert!(breeze.iter().all(Laid::lies_still), "{breeze:?}");
    assert!(
        (breeze[0].at.x - calm[0].at.x).abs() < 0.5,
        "{:?} {:?}",
        breeze[0],
        calm[0]
    );
    assert!(
        slow[0].at.x > calm[0].at.x + 1.0,
        "{:?} {:?}",
        slow[0],
        calm[0]
    );
    assert_eq!(slow, fast);
}

const WALL_UPWIND: &str = r#"
[entities.wall]
place.at = [-2.0, 1.5, 0.0]
solid.size = [0.2, 3.0, 10.0]
"#;

const A_HOUSE: &str = r#"
[entities.east]
place.at = [6.0, 1.6, 0.0]
solid.size = [0.2, 3.2, 12.0]

[entities.south]
place.at = [0.0, 1.6, 6.0]
solid.size = [12.0, 3.2, 0.2]

[entities.north]
place.at = [0.0, 1.6, -6.0]
solid.size = [12.0, 3.2, 0.2]

[entities.roof]
place.at = [0.0, 3.3, 0.0]
solid.size = [12.2, 0.2, 12.2]

[entities.west-1]
place.at = [-3.0, 1.6, 3.4]
solid.size = [0.2, 3.2, 5.2]

[entities.west-2]
place.at = [-3.0, 1.6, -4.6]
solid.size = [0.2, 3.2, 2.8]

[entities.west-3]
place.at = [-3.0, 2.8, -1.2]
solid.size = [0.2, 0.8, 4.0]
"#;

const ITS_DOOR: &str = r#"
[entities.door]
place.at = [-3.0, 1.2, -1.2]
solid.size = [0.1, 2.4, 4.0]
"#;

#[test]
fn a_storm_leaves_a_limp_figure_be_behind_a_wall_and_in_a_house_until_its_door_is_open() {
    let blowing = |beside: &str| format!("\n[wind]\ntoward = 90.0\nspeed = 60.0\n{beside}");
    let shut = format!("{A_HOUSE}{ITS_DOOR}");
    let went = |beside: &str| blown_at(60, &blowing(beside))[0].at.x;

    for shelter in [WALL_UPWIND, &shut] {
        let calm = blown_at(30, shelter);
        let slow = blown_at(30, &blowing(shelter));
        let fast = blown_at(144, &blowing(shelter));

        assert_eq!(slow, calm);
        assert_eq!(slow, fast);
    }

    let [behind_a_wall, shut, open, outside] = [WALL_UPWIND, &shut, A_HOUSE, ""].map(went);

    assert!(behind_a_wall < 1.0 && shut < 1.0, "{behind_a_wall} {shut}");
    assert!(open > shut + 0.5, "{open} {shut}");
    assert!(outside > open + 1.0, "{outside} {open}");
}

#[test]
fn a_figure_limp_in_water_floats_to_its_top_and_drifts_with_it() {
    let water = "\n[entities.water]\nplace.at = [0.0, 1.5, 0.0]\nsolid.size = [40.0, 3.0, 40.0]\nfluid = { speed = 1.0 }\n";
    let (mut game, _) = begun(&format!(
        "{}{water}",
        someone("motion = { clip = \"stand\", plays = false }\nragdoll = {}")
    ));

    plays(&mut game, 30);
    struck(&mut game, "someone", [0.0, 1.35, 0.1], [0.0, 0.0, -20.0]);
    plays(&mut game, FRAMES_A_SECOND * 10);

    let hips = hips(&game, "someone");

    assert!(hips.at.y > 2.0 && hips.at.y < 3.2, "{hips:?}");
    assert!(hips.at.z < -3.0, "{hips:?}");
}

#[test]
fn a_heavy_ball_thrown_at_a_figure_knocks_it_down_and_a_light_one_does_not() {
    let thrown = |kilograms: f32| {
        let ball = format!(
            "\n[entities.ball]\nplace.at = [0.0, 1.3, 4.0]\nsolid = {{ shape = \"ball\", size = [0.4, 0.4, 0.4] }}\nbody = {{ kilograms = {kilograms}, gravity = 0.0 }}\n"
        );
        let (mut game, _) = begun(&format!(
            "{}{ball}",
            someone("motion.clip = \"stand\"\nragdoll = {}")
        ));

        plays(&mut game, 2);

        let ball = entity(&game, "ball");

        game.world.entity_mut(ball).insert(Moving {
            velocity: Vec3::new(0.0, 0.0, -14.0),
            ..Moving::default()
        });
        plays(&mut game, FRAMES_A_SECOND * 2);

        limbs(&game, "someone").map(|limbs| limbs.is[0].at.z)
    };

    assert_eq!(thrown(0.5), None);
    assert!(
        thrown(20.0).is_some_and(|went| went < -0.2),
        "{:?}",
        thrown(20.0)
    );
}

#[test]
fn a_walker_falling_faster_than_its_ragdoll_bears_goes_limp_in_the_air() {
    let (mut game, _) = begun(
        &someone("motion.clip = \"stand\"\nragdoll = { falls_at = 8.0 }")
            .replace("place.at = [0.0, 0.0, 0.0]", "place.at = [0.0, 12.0, 0.0]"),
    );

    let mut went_limp_at = None;

    for _ in 0..FRAMES_A_SECOND * 3 {
        plays(&mut game, 1);

        if went_limp_at.is_none()
            && let Some(limbs) = limbs(&game, "someone").filter(|limbs| limbs.has_stepped())
        {
            went_limp_at = Some(limbs.is[0].at.y);
        }
    }

    let went_limp_at = went_limp_at.expect("it went limp");

    assert!(went_limp_at > 3.0, "{went_limp_at}");
    assert!(
        hips(&game, "someone").at.y < 0.4,
        "{:?}",
        hips(&game, "someone")
    );
}

const A_PERSON: &str = r#"
[entities.someone]
place.at = [0.0, 0.0, 0.0]
walker = {}
person.is_played = true

[entities.eyes]
parent = "someone"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.body]
parent = "someone"
model.file = "figure.glb"
motion.clip = "stand"
ragdoll = {}
"#;

const STRIKES: &str = r#"
let struck = false;

fn each_step(seconds) {
    if !struck {
        struck = strike(find("body"), vec(0.0, 1.35, 0.1), vec(0.0, 0.0, -150.0));
    }
}
"#;

const STRIKES_ONCE: &str = r#"
let steps = 0;

fn each_step(seconds) {
    steps += 1;

    if steps == 30 && !strike(me, vec(0.1, 1.3, 0.1), vec(20.0, 0.0, -140.0)) {
        throw "a blow this hard fells it";
    }
}
"#;

fn press(game: &mut Game, key: Key, press: Press) {
    game.world
        .resource_mut::<Bound>()
        .0
        .hear(&Event::Key { key, press });
}

fn leaps(game: &mut Game) {
    press(game, Key::Space, Press::Pressed);
    plays(game, 2);
    press(game, Key::Space, Press::Released);
    plays(game, 2);
}

#[test]
fn a_person_struck_by_a_script_lies_limp_out_of_its_walk_and_rises_when_the_leap_is_pressed() {
    let mut game = made();

    let scene = Scene::read(
        &format!("{HEADER}{GROUND}{A_PERSON}\n[entities.ground.script]\nfile = \"strikes.rhai\"\n"),
        game.registry(),
    )
    .expect("a scene");

    game.begin(&scene).expect("it begins");
    plays(&mut game, FRAMES_A_SECOND / 2);
    leaps(&mut game);

    let someone = entity(&game, "someone");
    let eyes = entity(&game, "eyes");

    assert!(
        game.world.get::<Limp>(someone).is_some(),
        "it rose mid fall"
    );

    for _ in 0..FRAMES_A_SECOND * 10 {
        if limbs(&game, "body").is_some_and(Limbs::lie_still) {
            break;
        }

        plays(&mut game, 1);
    }

    let hips = hips(&game, "body");
    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
    assert!(game.world.get::<Limp>(someone).is_some());
    assert!((place(&game, "someone").at[2] - hips.at.z).abs() < 1e-6);

    let looked = shown_now(&game.world, eyes).toward(Vec3::NEG_Z);

    leaps(&mut game);
    plays(&mut game, FRAMES_A_SECOND);

    let walking = game.world.get::<Walking>(someone).expect("it walks");
    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
    assert!(game.world.get::<Limp>(someone).is_none());
    assert!(limbs(&game, "body").is_none());
    assert!(walking.stands, "{walking:?}");

    let looks = shown_now(&game.world, eyes).toward(Vec3::NEG_Z);

    assert!(looked.distance(looks) < 1e-3, "{looked} {looks}");
}

#[test]
fn how_a_figure_lay_is_read_from_a_save_as_it_was_written() {
    let lain = Lain {
        limbs: vec![Laid::still(
            DVec3::new(1.0, 2.0, 3.0),
            glam::DQuat::IDENTITY,
        )],
        still_for: 1.25,
    };

    assert_eq!(Lain::read(&lain.written()), Some(lain));
}

#[test]
fn the_sample_scene_strikes_its_figure_down_and_it_rises_where_it_lay() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes/ragdoll.toml");
    let mut game = Game::default();

    game.world
        .resource_mut::<Rigs>()
        .keep("models/figure.glb", &mut figure());
    game.world
        .resource_mut::<Scripts>()
        .read(
            "scripts/strikes.rhai",
            include_str!("../../../../scenes/scripts/strikes.rhai"),
        )
        .expect("a script");

    let text = fs::read_to_string(&path).expect("the sample scene");
    let scene = Scene::read(&text, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");

    let mut lay = None;

    for _ in 0..FRAMES_A_SECOND * 9 {
        plays(&mut game, 1);

        if let Some(limbs) = limbs(&game, "figure").filter(|limbs| limbs.has_stepped()) {
            lay = Some(limbs.is[0].at);
        }
    }

    let lay = lay.expect("it was struck down");
    let stood = place(&game, "figure");
    let figure = entity(&game, "figure");
    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
    assert!(limbs(&game, "figure").is_none(), "it still lies");
    assert!(
        game.world
            .get::<Walking>(figure)
            .is_some_and(|walking| walking.stands)
    );
    assert!(lay.z < -0.3, "{lay}");
    assert!(
        (stood.at[0] - lay.x).hypot(stood.at[2] - lay.z) < A_CENTIMETRE,
        "{stood:?} {lay}"
    );
}

#[test]
fn a_figure_put_to_rest_as_it_falls_hangs_there_and_falls_on_once_it_wakes() {
    let (mut game, _) = begun(&someone("ragdoll = {}"));

    let someone = entity(&game, "someone");

    plays(&mut game, 30);
    struck(&mut game, "someone", [0.0, 1.4, 0.0], [0.0, 0.0, 200.0]);
    plays(&mut game, 40);

    let fell_to = hips(&game, "someone").at;

    game.world.entity_mut(someone).insert(Resting::default());
    plays(&mut game, 288);
    game.world.entity_mut(someone).remove::<Resting>();
    plays(&mut game, 4);

    let woke_at = hips(&game, "someone").at;

    plays(&mut game, 288);

    let lies_at = hips(&game, "someone").at;

    assert!(woke_at.distance(fell_to) < 0.15, "{fell_to} {woke_at}");
    assert!(lies_at.y < fell_to.y - 0.1, "{fell_to} {lies_at}");
    assert!(lies_at.y > 0.0 && lies_at.y < 0.4, "{lies_at}");
}
