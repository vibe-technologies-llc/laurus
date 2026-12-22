use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, LazyLock},
    time::{Duration, Instant},
};

use bevy_ecs::{
    resource::Resource,
    system::{Query, Res, ResMut},
    world::Mut,
};
use glam::{DVec3, Vec3};
use laurus_asset::{Plain, Rig};
use laurus_physics::{Walker, Walking};
use laurus_scene::{Clock, Id, Place, Scene};
use toml::{Table, Value as Said};

use super::{
    midway::{loaded_into, saved},
    treading::{GROUND, HEADER, entity, feet_of, joints, rig_of, stands},
};
use crate::{
    game::{Fixed, Game, STEP},
    motion::{Foot, Mark, Motion, Posture, Rigs, Value, matched::turn_to_choose},
};

const BALLS: [&str; 2] = ["left toes", "right toes"];
const BALLS_ARE_AT: f64 = 0.03;
const DOWN_WITHIN: f64 = 0.012;

#[derive(Clone, Copy)]
struct Leg {
    lasts: f32,
    pace: f32,
    turns: f32,
}

const fn leg(lasts: f32, pace: f32, turns: f32) -> Leg {
    Leg { lasts, pace, turns }
}

const NOWHERE: &[Leg] = &[leg(60.0, 0.0, 0.0)];

const ROUND_THE_YARD: &[Leg] = &[
    leg(1.0, 0.0, 0.0),
    leg(2.5, 1.4, 0.0),
    leg(2.0, 1.4, 60.0),
    leg(3.0, 1.4, -45.0),
    leg(2.0, 3.0, 0.0),
    leg(0.6, 3.0, 150.0),
    leg(1.5, 3.0, 0.0),
    leg(2.0, 1.4, 0.0),
    leg(2.0, 0.0, 0.0),
    leg(1.2, 0.0, 150.0),
    leg(1.0, 0.0, 0.0),
    leg(2.5, 0.8, 0.0),
    leg(1.5, 0.0, 0.0),
];

#[derive(Clone, Copy, Resource)]
struct Course {
    legs: &'static [Leg],
    gathers: f32,
}

#[derive(Clone, Copy, Default, Resource)]
struct Bearing(f32);

fn is_led(
    course: Res<'_, Course>,
    clock: Res<'_, Clock>,
    mut bearing: ResMut<'_, Bearing>,
    mut walkers: Query<'_, '_, (&mut Walking, &mut Place, &mut Walker)>,
) {
    let now = clock.steps as f32 * STEP.as_secs_f32();
    let mut faces = 0.0;
    let mut begun = 0.0;
    let mut wanted = 0.0;

    for leg in course.legs {
        if now < begun {
            break;
        }

        faces += leg.turns * (now - begun).min(leg.lasts);
        wanted = leg.pace;
        begun += leg.lasts;
    }

    let faces = faces.to_radians();
    let share = 1.0 - (-STEP.as_secs_f32() / course.gathers).exp();

    bearing.0 += (faces - bearing.0) * share;

    for (mut walking, mut place, mut walker) in &mut walkers {
        walking.wanted = Vec3::new(faces.sin(), 0.0, faces.cos()) * wanted;
        place.bearing = -bearing.0.to_degrees();
        walker.gathers = course.gathers;
    }
}

fn lasts(course: &[Leg]) -> f32 {
    course.iter().map(|leg| leg.lasts).sum()
}

fn rover() -> Arc<Rig> {
    static ROVER: LazyLock<Arc<Rig>> = LazyLock::new(|| rig_of(Plain::Rover));

    Arc::clone(&ROVER)
}

const MATCHED: &str = r#"
[entities.someone]
model.file = "rover.glb"
place.at = [0.0, 0.02, 0.0]
motion.clip = "legs"
walker = {}

[entities.legs]
parent = "someone"
repertoire = { name = "legs", feet = "left foot, right foot" }
"#;

const BY_A_GRAPH: &str = r#"
[entities.someone]
model.file = "rover.glb"
place.at = [0.0, 0.02, 0.0]
motion.clip = "body"
walker = {}

[entities.legs]
parent = "someone"
repertoire = { name = "legs", feet = "left foot, right foot" }

[entities.stands]
parent = "someone"
state = { of = "body", name = "stands", plays = "stand", begins = true }

[entities.goes]
parent = "someone"
state = { of = "body", name = "goes", plays = "paces" }

[entities.paces]
parent = "someone"
space = { name = "paces", x = "going_along", y = "" }

[entities.strolls]
parent = "someone"
gait = { of = "paces", clip = "stroll", x = 0.8 }

[entities.walks]
parent = "someone"
gait = { of = "paces", clip = "walk", x = 1.4 }

[entities.jogs]
parent = "someone"
gait = { of = "paces", clip = "jog", x = 3.0 }

[entities.sets-off]
parent = "someone"
way = { of = "body", from = "stands", to = "goes", when = "going_along > 0.2", over = 0.3 }

[entities.halts]
parent = "someone"
way = { of = "body", from = "goes", to = "stands", when = "going_along < 0.2", over = 0.3 }
"#;

const A_SECOND: Duration = Duration::from_secs(1);
const GATHERS_OVER: f32 = 0.2;

fn with_a_rover(legs: &'static [Leg]) -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Rigs>()
        .keep("rover.glb", &mut rover());
    game.world.insert_resource(Course {
        legs,
        gathers: GATHERS_OVER,
    });
    game.world.init_resource::<Bearing>();
    game.every_step(Fixed::Decide, is_led);
    game
}

fn read(parts: &str, game: &Game) -> Scene {
    Scene::read(&format!("{HEADER}{GROUND}{parts}"), game.registry()).expect("a scene")
}

fn begun(parts: &str, legs: &'static [Leg]) -> Game {
    let mut game = with_a_rover(legs);

    let scene = read(parts, &game);

    game.begin(&scene).expect("it begins");
    game
}

fn motion(game: &Game) -> &Motion {
    game.world.get(entity(game, "someone")).expect("a motion")
}

fn motion_mut(game: &mut Game) -> Mut<'_, Motion> {
    let someone = entity(game, "someone");

    game.world.get_mut(someone).expect("a motion")
}

fn posture(game: &Game) -> &Posture {
    game.world.get(entity(game, "someone")).expect("a posture")
}

fn clip(game: &Game) -> String {
    posture(game).matches().expect("a clip chosen").clip
}

fn balls(game: &Game) -> [DVec3; 2] {
    BALLS.map(|ball| stands(game, "someone", ball).0)
}

#[derive(Clone, Copy, Debug, Default)]
struct Slid {
    farthest: f64,
    whole: f64,
    down_for: f64,
    quickest: f32,
}

impl Slid {
    fn a_second(&self) -> f64 {
        self.whole / self.down_for
    }
}

fn slid(game: &mut Game, frames: u32, frame: Duration) -> Slid {
    let mut slid = Slid::default();
    let mut this_step = [0.0; 2];
    let mut stood = balls(game);
    let mut held = joints(game, "someone");

    for _ in 0..frames {
        game.advance(frame);

        let now = balls(game);

        for ball in 0..2 {
            let is_down = stood[ball].y.max(now[ball].y) < BALLS_ARE_AT + DOWN_WITHIN;

            if is_down {
                let by = (now[ball] - stood[ball]).with_y(0.0).length();

                this_step[ball] += by;
                slid.whole += by;
                slid.down_for += frame.as_secs_f64();
            } else {
                this_step[ball] = 0.0;
            }

            slid.farthest = slid.farthest.max(this_step[ball]);
        }

        let holds = joints(game, "someone");
        let quickest = held
            .iter()
            .zip(&holds)
            .map(|(was, is)| was.translation.distance(is.translation) / frame.as_secs_f32())
            .fold(0.0, f32::max);

        slid.quickest = slid.quickest.max(quickest);
        stood = now;
        held = holds;
    }

    slid
}

fn slid_round_the_yard(parts: &str) -> Slid {
    let mut game = begun(parts, ROUND_THE_YARD);

    slid(
        &mut game,
        (lasts(ROUND_THE_YARD) * 60.0) as u32,
        A_SECOND / 60,
    )
}

#[test]
fn a_figure_matched_to_its_walk_slides_no_farther_than_one_led_by_a_graph() {
    let matched = slid_round_the_yard(MATCHED);
    let graphed = slid_round_the_yard(BY_A_GRAPH);

    assert!(matched.farthest < 0.35, "{matched:?}");
    assert!(matched.a_second() < 0.09, "{matched:?}");
    assert!(matched.a_second() < graphed.a_second() * 0.7);
    assert!(matched.farthest < graphed.farthest * 0.7);
    assert!(matched.quickest < 8.0, "{matched:?}");
}

#[test]
fn feet_that_are_held_where_they_were_put_down_do_not_slide_at_all() {
    let held = feet_of("someone", ", holds = 0.3");
    let matched = slid_round_the_yard(&format!("{MATCHED}{held}"));
    let graphed = slid_round_the_yard(&format!("{BY_A_GRAPH}{held}"));

    assert!(matched.farthest < 0.01, "{matched:?}");
    assert!(matched.farthest <= graphed.farthest + 0.01, "{graphed:?}");
    assert!(matched.quickest < 12.0, "{matched:?}");
}

type Told = BTreeMap<u64, (String, f32)>;

fn told_at_every_step(frames_a_second: u32) -> Told {
    let mut game = begun(MATCHED, ROUND_THE_YARD);
    let mut told = Told::new();

    for _ in 0..(lasts(ROUND_THE_YARD) * frames_a_second as f32) as u32 {
        game.advance(A_SECOND / frames_a_second);

        let steps = game.world.resource::<Clock>().steps;

        if let Some(truth) = posture(&game).truth() {
            told.insert(steps, truth);
        }
    }

    told
}

#[test]
fn the_same_way_led_is_matched_by_the_same_clips_at_any_frame_rate() {
    let [slow, usual, fast] = [30, 60, 144].map(told_at_every_step);
    let clips: BTreeSet<&str> = usual.values().map(|(clip, _)| clip.as_str()).collect();

    assert!(clips.len() > 12, "{clips:?}");
    assert_eq!(usual, told_at_every_step(60));

    for told in [&slow, &fast] {
        let both: Vec<_> = usual
            .iter()
            .filter_map(|(step, usual)| Some((step, usual, told.get(step)?)))
            .collect();

        assert!(both.len() > 600, "{}", both.len());

        for (step, one, other) in both {
            assert_eq!(one, other, "at step {step}");
        }
    }
}

const AMONG_OTHERS: &str = r#"
[entities.someone]
model.file = "rover.glb"
place.at = [0.0, 0.02, 0.0]
motion.clip = "body"
walker = {}

[entities.legs]
parent = "someone"
repertoire = { name = "legs", feet = "left foot, right foot" }

[entities.goes]
parent = "someone"
state = { of = "body", name = "goes", plays = "legs", begins = true }

[entities.waits]
parent = "someone"
state = { of = "body", name = "waits", plays = "stand" }

[entities.is-tired]
parent = "someone"
value = { name = "is_tired", is = "flag" }

[entities.sits]
parent = "someone"
way = { of = "body", from = "goes", to = "waits", when = "is_tired" }

[entities.goes-on]
parent = "someone"
way = { of = "body", from = "waits", to = "goes", when = "not is_tired" }
"#;

fn is_tired(game: &mut Game, is: bool) {
    let tired = entity(game, "is-tired");

    game.world.get_mut::<Value>(tired).expect("a value").set = is;
}

fn advanced(game: &mut Game, frames: u32) {
    for _ in 0..frames {
        game.advance(A_SECOND / 60);
    }
}

const WALKS_ON: &[Leg] = &[leg(1.0, 0.0, 0.0), leg(60.0, 1.4, 0.0)];
const WALKS_AT_ONCE: &[Leg] = &[leg(60.0, 1.4, 0.0)];

#[test]
fn a_matched_state_is_one_among_others_in_a_graph() {
    let mut game = begun(AMONG_OTHERS, WALKS_AT_ONCE);

    advanced(&mut game, 180);

    let walking = motion(&game).state.clone();

    is_tired(&mut game, true);
    advanced(&mut game, 60);

    let tired = motion(&game).state.clone();
    let matches_nothing = posture(&game).matches().is_none();

    is_tired(&mut game, false);
    advanced(&mut game, 1);

    let taken_up = motion(&game).state.clone();
    let is_eased = posture(&game).is_eased();

    assert_eq!(walking, "goes/walk");
    assert_eq!(tired, "waits");
    assert!(matches_nothing);
    assert!(taken_up.starts_with("goes/"), "{taken_up}");
    assert_ne!(taken_up, "goes/stand");
    assert!(is_eased);
}

#[test]
fn a_script_that_writes_a_clip_of_it_into_the_state_sends_a_repertoire_there() {
    for (parts, before) in [(MATCHED, ""), (AMONG_OTHERS, "goes/")] {
        let mut game = begun(parts, WALKS_ON);

        advanced(&mut game, 30);
        motion_mut(&mut game).state = format!("{before}turn left");
        advanced(&mut game, 1);

        let sent = motion(&game).clone();

        advanced(&mut game, 200);

        assert_eq!(sent.state, format!("{before}turn left"));
        assert!(sent.seconds < 0.05, "{}", sent.seconds);
        assert_eq!(motion(&game).state, format!("{before}walk"));
    }
}

const CARRIES_ITSELF: &str = r#"
[entities.someone]
model.file = "rover.glb"
place.at = [0.0, 0.0, 0.0]
motion = { clip = "legs", carries = "hips" }

[entities.legs]
parent = "someone"
repertoire = { name = "legs", feet = "left foot, right foot", gives = 0.0 }
"#;

#[test]
fn a_repertoire_that_carries_its_entity_goes_as_it_is_asked_and_never_slides() {
    let mut game = begun(CARRIES_ITSELF, NOWHERE);

    let still = slid(&mut game, 60, A_SECOND / 60);
    let begins_at = stands(&game, "someone", "hips").0;

    motion_mut(&mut game).along = 1.4;

    let walked = slid(&mut game, 240, A_SECOND / 60);
    let walks = clip(&game);
    let walked_to = stands(&game, "someone", "hips").0;

    motion_mut(&mut game).along = 0.0;

    let halted = slid(&mut game, 180, A_SECOND / 60);
    let halts = clip(&game);
    let halted_at = stands(&game, "someone", "hips").0;

    advanced(&mut game, 60);

    let went = walked_to.z - begins_at.z;

    assert!((4.6..5.9).contains(&went), "{went}");
    assert!((0.1..1.6).contains(&(halted_at.z - walked_to.z)));
    assert!(stands(&game, "someone", "hips").0.distance(halted_at) < 0.01);
    assert_eq!(walks, "walk");
    assert_ne!(halts, "walk");

    for slid in [still, walked, halted] {
        assert!(slid.farthest < 0.06, "{slid:?}");
    }
}

fn marked(clip: &str, entered: &str) -> String {
    let name = clip.replace(' ', "-");

    format!(
        "\n[entities.{name}-is-{entered}]\nparent = \"someone\"\n\
         mark = {{ clip = \"{clip}\", lasts = 60.0, entered = \"{entered}\" }}\n"
    )
}

fn clips_entered(parts: &str, legs: &'static [Leg], frames: u32) -> BTreeSet<String> {
    let mut game = begun(parts, legs);
    let mut entered = BTreeSet::new();

    for _ in 0..frames {
        game.advance(A_SECOND / 60);
        entered.insert(clip(&game));
    }

    entered
}

#[test]
fn what_a_mark_keeps_a_repertoire_from_is_not_entered_and_what_it_draws_it_to_is() {
    let freely = clips_entered(MATCHED, WALKS_ON, 240);
    let first = freely
        .iter()
        .find(|clip| clip.starts_with("set off"))
        .expect("a way to set off");

    let kept_from = clips_entered(
        &format!("{MATCHED}{}", marked(first, "never")),
        WALKS_ON,
        240,
    );
    let other = if first.ends_with("left") {
        first.replace("left", "right")
    } else {
        first.replace("right", "left")
    };
    let [as_before, drawn_to] = ["alike", "rather"].map(|entered| {
        clips_entered(
            &format!("{MATCHED}{}", marked(&other, entered)),
            WALKS_ON,
            240,
        )
    });

    assert!(!kept_from.contains(first), "{kept_from:?}");
    assert!(kept_from.contains("walk"), "{kept_from:?}");
    assert_eq!(as_before, freely);
    assert!(drawn_to.contains(&other), "{drawn_to:?}");
    assert!(!drawn_to.contains(first), "{drawn_to:?}");
}

#[test]
fn a_crowd_takes_turns_to_choose_and_spreads_them_over_the_steps() {
    let steps = 6;
    let mut choosing = vec![0; steps as usize];

    for figure in 0..600 {
        let id = Id::new(&format!("rover-{figure}")).expect("an id");

        choosing[(turn_to_choose(Some(&id)) % steps) as usize] += 1;
    }

    assert!(
        choosing.iter().all(|choosing| (60..140).contains(choosing)),
        "{choosing:?}"
    );
}

#[derive(Default, Resource)]
struct Heard(u32);

#[test]
fn a_mark_of_a_clip_chosen_is_told_once_each_time_it_comes_by_at_any_frame_rate() {
    let times_told = |frames_a_second: u32| {
        let steps = "\n[entities.steps]\nparent = \"someone\"\n\
                     mark = { clip = \"walk\", seconds = 0.5, tells = \"step\" }\n";
        let mut game = begun(&format!("{MATCHED}{steps}"), WALKS_AT_ONCE);

        game.world.init_resource::<Heard>();

        for _ in 0..12 * frames_a_second {
            game.advance(A_SECOND / frames_a_second);

            let told = posture(&game)
                .passages
                .iter()
                .filter(|passage| passage.clip == "walk" && passage.comes_by(0.5))
                .count();

            game.world.resource_mut::<Heard>().0 += told as u32;
        }

        game.world.resource::<Heard>().0
    };

    let told = [30, 60, 144].map(times_told);

    assert!((5..=12).contains(&told[0]), "{told:?}");
    assert_eq!(told[0], told[1]);
    assert_eq!(told[0], told[2]);
}

#[test]
fn a_game_saved_while_it_is_matched_comes_back_in_the_clip_it_was_in() {
    for frames in [20, 47, 130] {
        let mut game = with_a_rover(NOWHERE);

        let scene = read(CARRIES_ITSELF, &game);

        game.begin(&scene).expect("it begins");
        motion_mut(&mut game).along = 1.4;
        advanced(&mut game, frames);

        let section = saved(&mut game, &scene);
        let mut back = loaded_into(with_a_rover(NOWHERE), &section, &scene);

        for _ in 0..4 {
            advanced(&mut game, 1);
            advanced(&mut back, 1);

            let [is, was] = [&back, &game].map(|game| joints(game, "someone"));

            assert_eq!(motion(&back).state, motion(&game).state);
            assert!((motion(&back).seconds - motion(&game).seconds).abs() < 0.001);

            for (is, was) in is.iter().zip(&was) {
                assert!(is.translation.distance(was.translation) < 0.001);
            }
        }
    }
}

const ALWAYS_WALKING: &[Leg] = &[leg(600.0, 1.4, 0.0)];
const ALWAYS_TURNING: &[Leg] = &[leg(600.0, 1.4, 40.0)];

#[test]
fn a_figure_matched_to_its_walk_goes_on_after_a_save_in_the_stride_it_was_in() {
    for (legs, frames) in [
        (ALWAYS_WALKING, 90),
        (ALWAYS_WALKING, 143),
        (ALWAYS_TURNING, 100),
        (ALWAYS_TURNING, 171),
    ] {
        let mut game = with_a_rover(legs);

        let scene = read(MATCHED, &game);

        game.begin(&scene).expect("it begins");
        advanced(&mut game, frames);

        let section = saved(&mut game, &scene);
        let mut back = loaded_into(with_a_rover(legs), &section, &scene);
        let steps = game.world.resource::<Clock>().steps;
        let bearing = *game.world.resource::<Bearing>();

        back.world.resource_mut::<Clock>().steps = steps;
        back.world.insert_resource(bearing);

        for frame in 0..60 {
            advanced(&mut game, 1);
            advanced(&mut back, 1);

            let [is, was] = [&back, &game].map(|game| joints(game, "someone"));
            let farthest = is
                .iter()
                .zip(&was)
                .map(|(is, was)| is.translation.distance(was.translation))
                .fold(0.0, f32::max);

            assert!(farthest < 0.005, "{frame} after {frames}: {farthest}");
        }

        assert_eq!(clip(&back), clip(&game));
    }
}

#[test]
fn a_save_that_says_nothing_of_a_clip_chosen_loads_and_begins_with_the_first_that_suits() {
    let mut game = with_a_rover(WALKS_AT_ONCE);

    let scene = read(AMONG_OTHERS, &game);

    game.begin(&scene).expect("it begins");
    advanced(&mut game, 20);

    let mut section = saved(&mut game, &scene);

    forgets_what_was_chosen(&mut section);

    let mut back = loaded_into(with_a_rover(WALKS_AT_ONCE), &section, &scene);

    advanced(&mut back, 30);

    assert!(motion(&back).state.starts_with("goes/"));
}

fn forgets_what_was_chosen(table: &mut Table) {
    table.remove("chosen");

    for value in table.iter_mut().map(|(_, value)| value) {
        match value {
            Said::Table(table) => forgets_what_was_chosen(table),
            Said::Array(all) => all
                .iter_mut()
                .filter_map(Said::as_table_mut)
                .for_each(forgets_what_was_chosen),
            _ => {}
        }
    }
}

#[test]
fn marks_and_feet_written_before_repertoires_were_read_mean_what_they_did() {
    let game = with_a_rover(NOWHERE);
    let older = "\n[entities.someone]\nmodel.file = \"rover.glb\"\nmotion.clip = \"walk\"\n\
                 \n[entities.step]\nparent = \"someone\"\n\
                 mark = { clip = \"walk\", seconds = 0.5, tells = \"step\" }\n\
                 foot = { joint = \"left foot\" }\nwalker = {}\n";

    let scene = read(older, &game);
    let mut game = game;

    game.begin(&scene).expect("it begins");

    let step = entity(&game, "step");
    let mark = game.world.get::<Mark>(step).expect("a mark");
    let foot = game.world.get::<Foot>(step).expect("a foot");
    let walker = game.world.get::<Walker>(step).expect("a walker");

    assert_eq!((mark.lasts, mark.entered.as_str()), (0.0, "alike"));
    assert_eq!(foot.holds.to_bits(), 0.0_f32.to_bits());
    assert_eq!(walker.gathers.to_bits(), 0.08_f32.to_bits());
}

#[test]
fn a_clip_the_model_does_not_have_leaves_the_rest_of_a_repertoire_to_be_matched() {
    let parts = MATCHED.replace(
        "name = \"legs\",",
        "name = \"legs\", clips = \"stand, walk, no such clip\",",
    );
    let entered = clips_entered(&parts, WALKS_ON, 200);

    assert_eq!(
        entered.iter().map(String::as_str).collect::<Vec<_>>(),
        ["stand", "walk"]
    );
}

const FIGURES: usize = 1000;
const FRAMES_MEASURED: u32 = 240;

fn a_frame_of_a_crowd(parts: &str) -> Duration {
    let mut game = with_a_rover(ROUND_THE_YARD);
    let crowd: String = (0..FIGURES)
        .map(|figure| {
            let at = format!("[{}.0, 0.02, {}.0]", figure % 40 * 2, figure / 40 * 2);

            parts
                .replace("[entities.", &format!("[entities.of-{figure}-"))
                .replace("\"someone\"", &format!("\"of-{figure}-someone\""))
                .replace("[0.0, 0.02, 0.0]", &at)
        })
        .collect();

    let scene = read(&crowd, &game);

    game.begin(&scene).expect("it begins");
    advanced(&mut game, 60);

    let begun = Instant::now();

    advanced(&mut game, FRAMES_MEASURED);

    begun.elapsed() / FRAMES_MEASURED
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_crowd_that_is_matched_costs() {
    let still = MATCHED.replace("motion.clip = \"legs\"", "motion.clip = \"walk\"");

    for (how, parts) in [
        ("playing a clip", still.as_str()),
        ("by a graph", BY_A_GRAPH),
        ("matched", MATCHED),
    ] {
        println!(
            "{FIGURES} walkers {how}: {:?} a frame",
            a_frame_of_a_crowd(parts)
        );
    }
}
