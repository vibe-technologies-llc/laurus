use std::time::{Duration, Instant};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf};
use glam::DVec3;
use laurus_platform::{Event, PadButton, PadId, Press};
use laurus_scene::{Clock, Id, Known, Place, Resting, Scene};
use laurus_script::{Faults, Said, Scripts, script_keeps_the};
use toml::Table;

use super::{By, Mind, Minded, minded, minds_think};
use crate::{
    SoundGroups,
    game::{Bound, Game},
    regions::with_the_regions,
    saves::{changes_in, comes_back_in, names_what_has_none, section_of},
    sound::{PlayedBy, Sound},
};

mod many;
mod rounds;

const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const STEPS_A_SECOND: u64 = 60;

const A_YARD: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]
"#;

const A_PATROL: &str = r#"
[entities.post-1]
place.at = [-4.0, 0.0, -4.0]

[entities.post-2]
place.at = [4.0, 0.0, -4.0]

[entities.post-3]
place.at = [4.0, 0.0, 4.0]

[entities.patrol]
place.at = [-4.0, 0.02, 2.0]
walker = {}
mind = {}

[entities.patrol-1]
parent = "patrol"
intent = { name = "to-1", does = "go", at = "post-1", then = "to-2", begins = true }

[entities.patrol-2]
parent = "patrol"
intent = { name = "to-2", does = "go", at = "post-2", then = "to-3" }

[entities.patrol-3]
parent = "patrol"
intent = { name = "to-3", does = "go", at = "post-3", then = "to-1" }
"#;

const A_GUARD: &str = r#"
[entities.wall]
place.at = [0.0, 1.0, -11.0]
solid.size = [8.0, 2.0, 1.0]

[entities.guard]
place.at = [0.0, 0.02, 0.0]
walker = {}
mind = { watches = "intruder", sight = 12.0 }

[entities.guard-watches]
parent = "guard"
intent = { name = "watches", begins = true }

[entities.guard-chases]
parent = "guard"
intent = { name = "chases", does = "follow", within = 1.5, speed = 2.5 }

[entities.guard-returns]
parent = "guard"
intent = { name = "returns", does = "go", to = [0.0, 0.0, 0.0], then = "watches" }

[entities.guard-spots]
parent = "guard"
turn = { to = "chases", when = "sees" }

[entities.guard-loses]
parent = "guard"
turn = { from = "chases", to = "returns", when = "unseen > 1.5" }
"#;

const AN_INTRUDER_BEHIND: &str = r#"
[entities.intruder]
place.at = [0.0, 0.02, 6.0]
walker = {}
"#;

const AN_INTRUDER_CROSSING: &str = r#"
[entities.intruder]
place.at = [8.0, 0.02, -6.0]
walker = {}
navigates = { to = [-8.0, 0.0, -6.0], speed = 1.0 }
"#;

const TWO_WHO_PLAY: &str = r#"
[entities.first]
place.at = [0.0, 0.02, -8.0]
walker = {}
person = { is_played = true }

[entities.first-eyes]
parent = "first"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.second]
place.at = [0.0, 0.02, 12.0]
walker = {}
person = { player = 2, is_played = false }

[entities.lookout]
place.at = [0.0, 0.02, 0.0]
walker = {}
mind = { view = 360.0, sight = 40.0 }

[entities.lookout-waits]
parent = "lookout"
intent = { name = "waits", begins = true }
"#;

const A_PLAYED_INTRUDER: &str = r#"
[entities.intruder]
place.at = [0.0, 0.02, -6.0]
walker = {}
person = { is_played = true }

[entities.intruder-eyes]
parent = "intruder"
place.at = [0.0, 1.6, 0.0]
view = {}
"#;

const A_SCREEN_BEFORE_THE_FIRST: &str = r#"
[entities.screen]
place.at = [0.0, 1.0, -4.0]
solid.size = [6.0, 4.0, 0.5]
"#;

const A_DEER: &str = r#"
[entities.deer]
place.at = [0.0, 0.02, 0.0]
walker = {}
mind = { watches = "wolf" }

[entities.deer-grazes]
parent = "deer"
intent = { name = "grazes", does = "wander", reach = 3.0, to = [0.0, 0.0, 0.0], begins = true }

[entities.deer-flees]
parent = "deer"
intent = { name = "flees", does = "flee", at = "wolf", reach = 8.0, speed = 3.0, then = "looks" }

[entities.deer-looks]
parent = "deer"
intent = { name = "looks", does = "look", at = "wolf", lasts = 1.5, then = "grazes" }

[entities.deer-startles]
parent = "deer"
turn = { from = "grazes", to = "flees", when = "distance < 5" }

[entities.wolf]
place.at = [0.0, 0.02, 14.0]
walker = {}
"#;

const A_SENTRY: &str = r#"
[entities.sentry]
place.at = [0.0, 0.02, 0.0]
walker = {}
mind = {}
script.file = "sentry.rhai"

[entities.sentry-rests]
parent = "sentry"
intent = { name = "rests", begins = true }

[entities.sentry-alarmed]
parent = "sentry"
intent = { name = "alarmed", does = "look", to = [0.0, 0.0, 5.0] }

[entities.sentry-hears]
parent = "sentry"
turn = { from = "rests", to = "alarmed", when = "alarm" }
"#;

const SENTRY: &str = r#"
let turned = [];
let refused = "";
let read = "";
let put_back = false;

fn each_step(seconds) {
    let state = mind_state(me);

    if state == "rests" && me.mind.seconds > 0.5 && turned.len() == 1 {
        signal(me, "alarm");
    }

    if state == "alarmed" && me.mind.seconds > 0.3 && !put_back {
        set_mind_state(me, "rests");
        put_back = true;
    }
}

fn turns_to(state) {
    turned.push(state);
    read = mind_state(me);

    if state == "alarmed" {
        try {
            set_mind_state(me, "nowhere");
        } catch (why) {
            refused = `${why}`;
        }
    }
}
"#;

fn read(scene: &str, game: &Game) -> Scene {
    Scene::read(&format!("{A_YARD}{scene}"), game.registry()).expect("a scene")
}

fn begun(scene: &str) -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("sentry.rhai", SENTRY)
        .expect("a script");

    let scene = read(scene, &game);

    game.begin(&scene).expect("it begins");
    game
}

fn entity(game: &Game, id: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))
        .expect("it is known")
}

fn at(game: &Game, id: &str) -> DVec3 {
    DVec3::from(
        game.world
            .get::<Place>(entity(game, id))
            .expect("a place")
            .at,
    )
}

fn mind(game: &Game, id: &str) -> Mind {
    game.world
        .get::<Mind>(entity(game, id))
        .cloned()
        .expect("a mind")
}

fn apart(one: DVec3, other: DVec3) -> f64 {
    one.with_y(0.0).distance(other.with_y(0.0))
}

fn put(game: &mut Game, id: &str, to: [f64; 3]) {
    let entity = entity(game, id);

    game.world.get_mut::<Place>(entity).expect("a place").at = to;
}

fn steps(game: &mut Game, many: u64) {
    let until = game.world.resource::<Clock>().steps + many;

    while game.world.resource::<Clock>().steps < until {
        game.advance(A_SIXTIETH);
    }
}

fn until(game: &mut Game, most_seconds: u64, holds: impl Fn(&Game) -> bool) -> bool {
    for _ in 0..most_seconds * STEPS_A_SECOND {
        if holds(game) {
            return true;
        }

        steps(game, 1);
    }

    holds(game)
}

fn told(game: &Game, id: &str) -> Minded {
    minded(&game.world, entity(game, id)).expect("a mind")
}

#[test]
fn a_mind_tells_what_it_sees_and_which_turn_brought_it_to_its_state() {
    let mut game = begun(&format!("{A_GUARD}{AN_INTRUDER_BEHIND}"));

    steps(&mut game, 5);

    let watching = told(&game, "guard");

    assert_eq!(watching.mind.state, "watches");
    assert_eq!(watching.took, None);
    assert!(!watching.senses.sees);
    assert!(watching.watched.is_some());
    assert!(watching.ahead.distance(DVec3::NEG_Z) < 1e-6);

    put(&mut game, "intruder", [0.0, 0.02, -6.0]);
    steps(&mut game, 5);

    let chasing = told(&game, "guard");
    let took = chasing.took.expect("a turn");

    assert!(chasing.senses.sees);
    assert_eq!(
        (took.from.as_str(), took.to.as_str()),
        ("watches", "chases")
    );
    assert!(matches!(took.by, By::ItsTurn(turn) if turn.when == "sees"));
    assert!(chasing.goes_to.is_some_and(|to| to.z < -5.0));

    put(&mut game, "intruder", [0.0, 0.02, 30.0]);
    steps(&mut game, 2 * STEPS_A_SECOND);

    let returning = told(&game, "guard");

    assert_eq!(returning.mind.state, "returns");
    assert_eq!(returning.goes_to, Some(DVec3::ZERO));

    let of_the_guard = entity(&game, "guard");

    game.world
        .get_mut::<Mind>(of_the_guard)
        .expect("a mind")
        .state = "chases".to_owned();
    steps(&mut game, 1);

    assert!(
        told(&game, "guard")
            .took
            .is_some_and(|took| took.by == By::AnotherHand && took.from == "returns")
    );
}

#[test]
fn a_state_that_was_done_tells_that_it_went_on_by_being_done() {
    let mut game = begun(A_DEER);

    let deer = entity(&game, "deer");

    game.world.get_mut::<Mind>(deer).expect("a mind").state = "looks".to_owned();
    steps(&mut game, 2 * STEPS_A_SECOND);

    let took = told(&game, "deer").took.expect("a turn");

    assert_eq!((took.from.as_str(), took.to.as_str()), ("looks", "grazes"));
    assert_eq!(took.by, By::BeingDone);
}

#[test]
fn where_a_box_of_a_state_stands_is_written_only_where_it_was_put() {
    let game = Game::default();
    let before = read(A_GUARD, &game);

    let guard = &before.entities[&Id::new("guard-watches").expect("an id")];
    let mut intent = guard.part::<super::Intent>().expect("an intent");

    assert_eq!((intent.x, intent.y), (None, None));
    assert!(!before.written(game.registry()).contains("x ="));

    intent.x = Some(120.0);

    let written = laurus_scene::Part::written(&intent);

    assert_eq!(
        written.get("x").and_then(toml::Value::as_float),
        Some(120.0)
    );
    assert!(written.get("y").is_none());
}

#[test]
fn a_patrol_visits_its_points_in_order_and_goes_round_again() {
    let mut game = begun(A_PATROL);

    let mut left = Vec::new();
    let mut state = mind(&game, "patrol").state;

    for _ in 0..90 * STEPS_A_SECOND {
        steps(&mut game, 1);

        let now = mind(&game, "patrol").state;

        if now != state {
            if !state.is_empty() {
                left.push((state, at(&game, "patrol")));
            }

            state = now;
        }

        if left.len() == 5 {
            break;
        }
    }

    let order: Vec<&str> = left.iter().map(|(state, _)| state.as_str()).collect();

    assert_eq!(order, ["to-1", "to-2", "to-3", "to-1", "to-2"]);

    for (state, there) in &left {
        let post = at(&game, &state.replace("to", "post"));

        assert!(apart(*there, post) < 0.75, "{state} left at {there}");
    }
}

#[test]
fn a_guard_chases_who_it_sees_loses_them_behind_a_wall_and_goes_back() {
    let mut game = begun(&format!("{A_GUARD}{AN_INTRUDER_BEHIND}"));

    steps(&mut game, STEPS_A_SECOND);

    let unseen_behind = mind(&game, "guard");

    put(&mut game, "intruder", [0.0, 0.02, -7.0]);

    let chases = until(&mut game, 1, |game| mind(game, "guard").state == "chases");

    steps(&mut game, 2 * STEPS_A_SECOND);

    let chased_to = at(&game, "guard");

    put(&mut game, "intruder", [0.0, 0.02, -15.0]);

    let hidden_within_sight = apart(at(&game, "guard"), at(&game, "intruder"));
    let returns = until(&mut game, 10, |game| mind(game, "guard").state == "returns");
    let lost = mind(&game, "guard");
    let watches = until(&mut game, 20, |game| mind(game, "guard").state == "watches");

    assert_eq!(unseen_behind.state, "watches");
    assert!(unseen_behind.seen_at.is_none());
    assert!(chases, "{:?}", mind(&game, "guard"));
    assert!(chased_to.z < -3.0, "{chased_to}");
    assert!(hidden_within_sight < 12.0, "{hidden_within_sight}");
    assert!(returns, "{:?}", mind(&game, "guard"));
    assert!(
        lost.seen_at
            .is_some_and(|seen| apart(DVec3::from(seen), DVec3::new(0.0, 0.0, -7.0)) < 0.5),
        "{lost:?}"
    );
    assert!(watches, "{:?}", mind(&game, "guard"));
    assert!(apart(at(&game, "guard"), DVec3::ZERO) < 0.75);
}

fn bearing_toward(from: DVec3, to: DVec3) -> f64 {
    (to.x - from.x).atan2(from.z - to.z).to_degrees()
}

#[test]
fn a_deer_wanders_where_it_grazes_flees_what_comes_near_and_turns_to_look_at_it() {
    let mut game = begun(A_DEER);

    let mut farthest: f64 = 0.0;

    for _ in 0..6 * STEPS_A_SECOND {
        steps(&mut game, 1);
        farthest = farthest.max(apart(at(&game, "deer"), DVec3::ZERO));
    }

    let grazed = mind(&game, "deer");
    let wolf = at(&game, "deer") + DVec3::new(2.0, 0.0, 0.0);

    put(&mut game, "wolf", wolf.to_array());

    let flees = until(&mut game, 1, |game| mind(game, "deer").state == "flees");
    let looks = until(&mut game, 10, |game| mind(game, "deer").state == "looks");
    let fled = apart(at(&game, "deer"), wolf);

    steps(&mut game, STEPS_A_SECOND);

    let facing = f64::from(
        game.world
            .get::<Place>(entity(&game, "deer"))
            .expect("a place")
            .bearing,
    );
    let toward = bearing_toward(at(&game, "deer"), wolf);
    let grazes = until(&mut game, 2, |game| mind(game, "deer").state == "grazes");

    assert_eq!(grazed.state, "grazes");
    assert!(farthest > 0.5 && farthest < 3.75, "{farthest}");
    assert!(flees, "{:?}", mind(&game, "deer"));
    assert!(looks, "{:?}", mind(&game, "deer"));
    assert!(fled > 7.0, "{fled}");
    assert!(
        ((facing - toward + 540.0).rem_euclid(360.0) - 180.0).abs() < 10.0,
        "{facing} {toward}"
    );
    assert!(grazes, "{:?}", mind(&game, "deer"));
}

#[test]
fn a_signal_turns_a_mind_and_a_script_hears_each_state_it_turns_to() {
    let mut game = begun(A_SENTRY);

    let sentry = entity(&game, "sentry");

    let heard = until(&mut game, 5, |game| {
        script_keeps_the(&game.world, sentry, "put_back") == Some(Said::Flag(true))
            && mind(game, "sentry").state == "rests"
            && mind(game, "sentry").seconds > 0.0
    });
    let kept = |name: &str| script_keeps_the(&game.world, sentry, name);
    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
    assert!(heard, "{:?}", mind(&game, "sentry"));
    assert_eq!(
        kept("turned"),
        Some(Said::List(
            ["rests", "alarmed", "rests"]
                .map(|state| Said::Text(state.to_owned()))
                .to_vec()
        ))
    );
    assert_eq!(kept("read"), Some(Said::Text("rests".to_owned())));
    assert!(
        matches!(kept("refused"), Some(Said::Text(refused)) if refused.contains("nowhere")),
        "{:?}",
        kept("refused")
    );
    assert!(mind(&game, "sentry").heard.is_empty());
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

fn back_from(section: &Table, scene: &Scene) -> Game {
    let mut back = Game::default();

    let changed = changes_in(section, back.registry())
        .and_then(|changes| changes.made_to(scene.clone()))
        .expect("a scene");

    back.fill(&changed).expect("it is filled");
    comes_back_in(&mut back.world, section);
    back.comes_to_life();

    back
}

#[test]
fn a_save_made_midway_through_a_state_comes_back_in_it_and_goes_on() {
    let mut game = begun(A_PATROL);

    let scene = read(A_PATROL, &game);

    until(&mut game, 30, |game| mind(game, "patrol").state == "to-2");
    steps(&mut game, STEPS_A_SECOND);

    let was = mind(&game, "patrol");
    let section = saved(&mut game, &scene);
    let mut back = back_from(&section, &scene);

    let came_back = mind(&back, "patrol");
    let goes_on = until(&mut back, 30, |game| mind(game, "patrol").state == "to-3");

    assert_eq!(came_back, was);
    assert!(was.seconds > 0.5, "{was:?}");
    assert!(goes_on, "{:?}", mind(&back, "patrol"));
    assert!(apart(at(&back, "patrol"), at(&back, "post-2")) < 0.75);
}

fn after_steps(game: &mut Game, steps: u64, frame: impl Fn(u64) -> Duration) {
    let mut frames = 0;

    while game.world.resource::<Clock>().steps < steps {
        game.advance(frame(frames));
        frames += 1;
    }
}

#[test]
fn the_same_tape_ends_alike_at_thirty_and_at_a_hundred_and_forty_four_frames_a_second() {
    const STEPS: u64 = 12 * STEPS_A_SECOND;

    let scene = format!("{A_PATROL}{A_GUARD}{AN_INTRUDER_CROSSING}");

    let mut slow = begun(&scene);
    let mut fast = begun(&scene);
    let mut replayed = begun(&scene);

    slow.record();
    after_steps(&mut slow, STEPS, |_| {
        Duration::from_nanos(1_000_000_000 / 30)
    });
    after_steps(&mut fast, STEPS, |_| {
        Duration::from_nanos(1_000_000_000 / 144)
    });

    for taped in slow.recorded() {
        replayed.replay(&taped);
    }

    let ends = |game: &Game| {
        (
            mind(game, "guard"),
            mind(game, "patrol"),
            at(game, "guard"),
            at(game, "patrol"),
        )
    };

    assert!(mind(&slow, "guard").seen_at.is_some());
    assert_eq!(ends(&slow), ends(&fast));
    assert_eq!(ends(&slow), ends(&replayed));
}

#[test]
fn the_sample_patrol_goes_round_its_posts_and_its_guard_gives_chase_and_comes_back() {
    let mut game = Game::default();

    let scene = Scene::read(
        include_str!("../../../../scenes/watch.toml"),
        game.registry(),
    )
    .expect("the sample");

    game.world
        .resource_mut::<Scripts>()
        .read(
            "scripts/crosses.rhai",
            include_str!("../../../../scenes/scripts/crosses.rhai"),
        )
        .expect("its script");
    game.begin(&scene).expect("it begins");

    let mut patrolled = Vec::new();
    let mut guarded = Vec::new();

    for _ in 0..90 * STEPS_A_SECOND {
        steps(&mut game, 1);

        for (id, been) in [("patrol", &mut patrolled), ("guard", &mut guarded)] {
            let state = mind(&game, id).state;

            if been.last() != Some(&state) {
                been.push(state);
            }
        }
    }

    let faults = &game.world.resource::<Faults>().0;
    let has_been = |been: &[String], state: &str| been.iter().any(|was| was == state);

    assert!(faults.is_empty(), "{faults:?}");
    assert!(
        [
            "to-1", "at-1", "to-2", "at-2", "to-3", "at-3", "to-4", "at-4"
        ]
        .iter()
        .all(|state| has_been(&patrolled, state)),
        "{patrolled:?}"
    );
    assert!(
        ["chases", "returns", "faces"]
            .iter()
            .all(|state| has_been(&guarded, state)),
        "{guarded:?}"
    );
}

const A_LISTENER: &str = r#"
[entities.listener]
place.at = [0.0, 0.02, 0.0]
walker = {}
mind = { hearing = 8.0 }

[entities.listener-rests]
parent = "listener"
intent = { name = "rests", begins = true }

[entities.listener-looks-into-it]
parent = "listener"
intent = { name = "looks into it", does = "go", by = "sound", within = 1.0 }

[entities.listener-hears]
parent = "listener"
turn = { from = "rests", to = "looks into it", when = "hears" }

[entities.bell]
place.at = [0.0, 1.0, -6.0]
sound = { file = "bell.wav", plays = false }
"#;

const A_THICK_WALL: &str = r#"
[entities.wall]
place.at = [0.0, 2.0, -3.0]
solid.size = [40.0, 30.0, 1.0]
"#;

const STATE_OF_WHO_HEARD: &str = "looks into it";

fn sounds(game: &mut Game, id: &str, change: impl FnOnce(&mut Sound)) {
    let entity = entity(game, id);

    change(&mut game.world.get_mut::<Sound>(entity).expect("a sound"));
}

#[test]
fn a_mind_goes_to_where_it_heard_a_sound_and_heeds_none_that_is_silent() {
    let mut game = begun(A_LISTENER);

    steps(&mut game, STEPS_A_SECOND);

    assert_eq!(mind(&game, "listener").state, "rests");
    assert_eq!(mind(&game, "listener").heard_at, None);

    sounds(&mut game, "bell", |sound| sound.plays = true);
    steps(&mut game, 2);
    sounds(&mut game, "bell", |sound| sound.plays = false);

    assert_eq!(mind(&game, "listener").state, STATE_OF_WHO_HEARD);
    assert_eq!(mind(&game, "listener").heard_at, Some([0.0, 1.0, -6.0]));

    let bell = at(&game, "bell");

    assert!(until(&mut game, 20, |game| apart(
        at(game, "listener"),
        bell
    ) < 1.2));
    assert!(mind(&game, "listener").unheard > 1.0);
}

#[test]
fn a_mind_hears_a_sound_of_a_group_of_ones_own_that_is_of_voices_and_none_of_one_of_music() {
    let heard_in = |group: &str| {
        let mut game = begun(A_LISTENER);
        let said = [("radio", "voices"), ("tune", "music")]
            .map(|(name, of)| (name.to_owned(), of.to_owned()));

        game.world
            .insert_resource(SoundGroups::of(&said.into_iter().collect()));
        sounds(&mut game, "bell", |sound| {
            group.clone_into(&mut sound.group);
            sound.plays = true;
        });
        steps(&mut game, STEPS_A_SECOND);

        mind(&game, "listener").heard_at.is_some()
    };

    assert!(heard_in("radio"));
    assert!(!heard_in("tune"));
}

#[test]
fn a_louder_sound_is_heard_from_farther_and_one_behind_a_wall_from_nearer() {
    let hears = |scene: &str, decibels: f32, away: f64| {
        let mut game = begun(scene);

        put(&mut game, "bell", [0.0, 1.0, -away]);
        sounds(&mut game, "bell", |sound| {
            sound.decibels = decibels;
            sound.plays = true;
        });
        steps(&mut game, 3);

        mind(&game, "listener").state == STATE_OF_WHO_HEARD
    };
    let walled = format!("{A_LISTENER}{A_THICK_WALL}");

    assert!(hears(A_LISTENER, 0.0, 7.0));
    assert!(!hears(A_LISTENER, 0.0, 12.0));
    assert!(hears(A_LISTENER, 6.0, 12.0));
    assert!(!hears(A_LISTENER, -6.0, 7.0));
    assert!(!hears(&walled, 0.0, 7.0));
}

#[test]
fn a_mind_hears_by_the_same_falling_as_the_ears() {
    let hears = |carries: f32, falls: &str, away: f64| {
        let mut game = begun(A_LISTENER);

        put(&mut game, "bell", [0.0, 1.0, -away]);
        sounds(&mut game, "bell", |sound| {
            sound.carries = Some(carries);
            sound.falls = falls.to_owned();
            sound.plays = true;
        });
        steps(&mut game, 3);

        mind(&game, "listener").state == STATE_OF_WHO_HEARD
    };

    assert!(hears(100.0, "naturally", 7.0));
    assert!(!hears(5.0, "naturally", 7.0));
    assert!(!hears(100.0, "naturally", 12.0));
    assert!(hears(100.0, "evenly", 12.0));
    assert!(!hears(10.0, "evenly", 12.0));
}

#[test]
fn a_mind_hears_neither_itself_nor_music_nor_what_is_everywhere() {
    let hears = |change: fn(&mut Game)| {
        let mut game = begun(A_LISTENER);

        change(&mut game);
        sounds(&mut game, "bell", |sound| sound.plays = true);
        steps(&mut game, 3);

        mind(&game, "listener").state == STATE_OF_WHO_HEARD
    };

    assert!(hears(|_| {}));
    assert!(!hears(|game| sounds(game, "bell", |sound| sound
        .everywhere =
        true)));
    assert!(!hears(|game| sounds(game, "bell", |sound| {
        sound.group = "music".to_owned();
    })));
    assert!(!hears(|game| {
        let (bell, listener) = (entity(game, "bell"), entity(game, "listener"));

        game.world.entity_mut(bell).insert(PlayedBy(listener));
    }));
    assert!(!hears(|game| {
        let (bell, listener) = (entity(game, "bell"), entity(game, "listener"));

        game.world.entity_mut(bell).insert(ChildOf(listener));
    }));
}

#[test]
fn a_mind_that_is_sent_where_no_way_leads_turns_once_it_falls_short() {
    const A_SEEKER: &str = r#"
[entities.island]
place.at = [30.0, 0.0, 0.0]
solid.size = [6.0, 1.0, 6.0]

[entities.seeker]
place.at = [17.0, 0.02, 0.0]
walker = {}
mind = {}

[entities.seeker-goes]
parent = "seeker"
intent = { name = "goes", does = "go", to = [30.0, 0.5, 0.0], begins = true }

[entities.seeker-returns]
parent = "seeker"
intent = { name = "returns", does = "go", to = [14.0, 0.0, 0.0] }

[entities.seeker-gives-up]
parent = "seeker"
turn = { from = "goes", to = "returns", when = "falls_short" }
"#;

    let mut game = begun(A_SEEKER);

    let gives_up = until(&mut game, 20, |game| {
        mind(game, "seeker").state == "returns"
    });
    let turned_at = at(&game, "seeker");
    let is_back = until(&mut game, 10, |game| {
        apart(at(game, "seeker"), DVec3::new(14.0, 0.0, 0.0)) < 0.4
    });

    assert!(gives_up && turned_at.x > 19.0, "{turned_at}");
    assert!(is_back, "{}", at(&game, "seeker"));
}

#[test]
fn a_mind_hears_a_long_sound_from_the_nearest_place_of_it() {
    let mut game = begun(A_LISTENER);

    steps(&mut game, STEPS_A_SECOND);
    sounds(&mut game, "bell", |sound| {
        sound.along = "box".to_owned();
        sound.size = Some([20.0, 1.0, 1.0]);
        sound.plays = true;
    });
    steps(&mut game, 2);

    let [across, up, away] = mind(&game, "listener").heard_at.expect("heard");

    assert!(across.abs() < 0.1, "{across}");
    assert!((up - 1.0).abs() < 0.6, "{up}");
    assert!((away + 5.5).abs() < 1e-6, "{away}");
}

#[test]
fn a_mind_at_rest_stays_in_its_state_and_goes_on_with_its_round_once_it_wakes() {
    let mut game = begun(A_PATROL);

    let patrol = entity(&game, "patrol");

    let goes = until(&mut game, 30, |game| mind(game, "patrol").state == "to-2");

    steps(&mut game, 60);
    game.world.entity_mut(patrol).insert(Resting::default());
    steps(&mut game, 1);

    let before = (mind(&game, "patrol"), at(&game, "patrol"));

    steps(&mut game, 600);

    let meanwhile = (mind(&game, "patrol"), at(&game, "patrol"));

    game.world.entity_mut(patrol).remove::<Resting>();

    let goes_on = until(&mut game, 30, |game| mind(game, "patrol").state == "to-3");
    let left_at = at(&game, "patrol");

    assert!(goes);
    assert_eq!(meanwhile, before);
    assert!(goes_on);
    assert!(apart(left_at, at(&game, "post-2")) < 0.75, "{left_at}");
}

const A_SEA_AND_WHO_LISTENS: &str = r#"
[entities.sea]
place.at = [0.0, 10.0, 0.0]
water = { wide = 400.0, long = 400.0, ripples = 0.0 }

[entities.listener]
place = {}
mind = { hearing = 100.0 }

[entities.listener-rests]
parent = "listener"
intent = { name = "rests", begins = true }

[entities.bell]
place = {}
sound = { file = "bell.wav" }
"#;

const A_POND_OF_A_FLAT_SCENE: &str = r#"
[flat]

[entities.pond]
place.at = [0.0, 8.0, 0.0]
solid = { size = [200.0, 4.0, 1.0], lets_through = true }
fluid = {}

[entities.listener]
place.at = [0.0, 9.0, 0.0]
mind = { hearing = 100.0 }

[entities.listener-rests]
parent = "listener"
intent = { name = "rests", begins = true }

[entities.bell]
place.at = [-30.0, 11.5, 0.0]
sound = { file = "bell.wav" }
"#;

const SEA_UP: f64 = 10.0;

fn hears_after_a_few_steps(game: &mut Game) -> bool {
    let listener = entity(game, "listener");

    game.world
        .get_mut::<Mind>(listener)
        .expect("a mind")
        .heard_at = None;
    steps(game, 3);

    mind(game, "listener").heard_at.is_some()
}

fn hears_across_a_sea(game: &mut Game, ears_up: f64, bell_up: f64, away: f64) -> bool {
    put(game, "listener", [0.0, SEA_UP + ears_up, 0.0]);
    put(game, "bell", [0.0, SEA_UP + bell_up, -away]);
    steps(game, 1);

    hears_after_a_few_steps(game)
}

#[test]
fn a_mind_that_dives_hears_a_voice_on_the_bank_only_from_near() {
    let mut game = begun(A_SEA_AND_WHO_LISTENS);

    assert!(hears_across_a_sea(&mut game, 1.0, 1.5, 60.0));
    assert!(!hears_across_a_sea(&mut game, -1.0, 1.5, 60.0));
    assert!(!hears_across_a_sea(&mut game, -1.0, 1.5, 6.0));
    assert!(hears_across_a_sea(&mut game, -1.0, 1.5, 1.0));
    assert!(hears_across_a_sea(&mut game, 1.0, 1.5, 60.0));
}

#[test]
fn a_mind_on_the_bank_hears_a_voice_under_water_only_from_near() {
    let mut game = begun(A_SEA_AND_WHO_LISTENS);

    assert!(!hears_across_a_sea(&mut game, 1.0, -2.0, 6.0));
    assert!(hears_across_a_sea(&mut game, 0.6, -0.7, 1.0));
}

#[test]
fn a_mind_under_water_hears_what_is_under_water_as_far_as_in_air() {
    let mut game = begun(A_SEA_AND_WHO_LISTENS);

    assert!(hears_across_a_sea(&mut game, -3.0, -3.0, 95.0));
    assert!(!hears_across_a_sea(&mut game, -3.0, -3.0, 110.0));
    assert!(hears_across_a_sea(&mut game, 3.0, 3.0, 95.0));
    assert!(!hears_across_a_sea(&mut game, 3.0, 3.0, 110.0));
}

#[test]
fn a_sound_at_the_face_is_heard_by_a_mind_above_and_by_one_below() {
    let mut game = begun(A_SEA_AND_WHO_LISTENS);

    assert!(hears_across_a_sea(&mut game, 2.0, 0.0, 60.0));
    assert!(hears_across_a_sea(&mut game, -2.0, 0.0, 60.0));
}

#[test]
fn a_pond_of_a_flat_scene_stops_what_a_mind_hears_from_the_side_alone() {
    let hears = |scene: &str| {
        let mut game = begun(scene);

        steps(&mut game, 2);

        hears_after_a_few_steps(&mut game)
    };
    let from_above = A_POND_OF_A_FLAT_SCENE.replace("[flat]", "[flat]\nfalls = false");
    let of_wind = A_POND_OF_A_FLAT_SCENE.replace("fluid = {}", "fluid = { density = 1.2 }");
    let of_a_shape = A_POND_OF_A_FLAT_SCENE.replace(
        "solid = { size = [200.0, 4.0, 1.0], lets_through = true }",
        "shape = { wide = 200.0, high = 4.0 }\nsolid = { shape = \"hull\", lets_through = true }",
    );
    let of_tiles = A_POND_OF_A_FLAT_SCENE
        .replace("place.at = [0.0, 8.0, 0.0]", "place.at = [-2.0, 10.0, 0.0]")
        .replace(
            "solid = { size = [200.0, 4.0, 1.0], lets_through = true }",
            "tilemap = { tileset = \"water.png\", metres = 1.0, tiles = \"1 1 1 1\\n1 1 1 1\" }\nsolid = { shape = \"mesh\", lets_through = true }",
        );

    assert!(!hears(A_POND_OF_A_FLAT_SCENE));
    assert!(!hears(&of_a_shape));
    assert!(!hears(&of_tiles));
    assert!(hears(&from_above));
    assert!(hears(&of_wind));
}

fn a_crowd_of_listeners_and_noises(of_the_water: &str) -> String {
    let listeners: String = (0..100)
        .map(|number| {
            format!(
                "[entities.listener-{number}]\nplace.at = [{}.0, 11.0, {}.0]\nmind = {{ hearing = 100.0 }}\n\n\
                 [entities.listener-{number}-rests]\nparent = \"listener-{number}\"\nintent = {{ name = \"rests\", begins = true }}\n\n",
                number % 10 * 3,
                number / 10 * 3,
            )
        })
        .collect();
    let bells: String = (0..20)
        .map(|number| {
            format!(
                "[entities.bell-{number}]\nplace.at = [{}.0, 11.5, -4.0]\nsound = {{ file = \"bell.wav\" }}\n\n",
                number * 2,
            )
        })
        .collect();

    format!("{of_the_water}{listeners}{bells}")
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_hundred_minds_and_twenty_noises_beside_a_sea_cost_a_step() {
    const A_SEA_THAT_WAVES: &str = "[wind]\nspeed = 12.0\n\n[entities.sea]\nplace.at = [0.0, 10.0, 0.0]\nwater = { wide = 400.0, long = 400.0 }\n\n";
    const TIMES_THOUGHT: usize = 2000;

    for (of_the_water, named) in [("", "with no water"), (A_SEA_THAT_WAVES, "beside a sea")] {
        let mut game = begun(&a_crowd_of_listeners_and_noises(of_the_water));

        steps(&mut game, 60);

        let fastest = (0..TIMES_THOUGHT)
            .map(|_| {
                let began = Instant::now();

                minds_think(&mut game.world);
                began.elapsed()
            })
            .min()
            .expect("it was timed");

        println!("{named}: {fastest:?} for the minds of a step");
    }
}

fn second_joins(game: &mut Game) {
    game.world
        .resource_mut::<Bound>()
        .0
        .first_keeps_to_the_keyboard(true);

    for press in [Press::Pressed, Press::Released] {
        game.world
            .resource_mut::<Bound>()
            .0
            .hear(&Event::PadButton {
                pad: PadId(1),
                button: PadButton::Back,
                press,
            });
        steps(game, 1);
    }

    steps(game, 2);
}

#[test]
fn a_mind_sees_the_second_player_while_the_first_is_hidden() {
    let mut game = begun(&format!("{TWO_WHO_PLAY}{A_SCREEN_BEFORE_THE_FIRST}"));

    steps(&mut game, 5);

    assert!(!told(&game, "lookout").senses.sees);
    assert!(mind(&game, "lookout").has.is_empty());

    second_joins(&mut game);

    let lookout = mind(&game, "lookout");

    assert!(told(&game, "lookout").senses.sees);
    assert_eq!(lookout.has, "second");
    assert!(
        apart(
            DVec3::from(lookout.seen_at.expect("seen")),
            at(&game, "second")
        ) < 0.1
    );
}

#[test]
fn a_mind_changes_over_only_to_one_clearly_nearer_and_does_not_flap() {
    let mut game = begun(TWO_WHO_PLAY);

    steps(&mut game, 5);
    second_joins(&mut game);

    assert_eq!(mind(&game, "lookout").has, "first");

    for [first, second] in [[8.0, 7.0], [7.0, 8.0], [8.0, 7.0], [8.0, 6.6]] {
        put(&mut game, "first", [0.0, 0.02, -first]);
        put(&mut game, "second", [0.0, 0.02, second]);
        steps(&mut game, 2);

        assert_eq!(mind(&game, "lookout").has, "first", "{first} {second}");
    }

    put(&mut game, "second", [0.0, 0.02, 5.0]);
    steps(&mut game, 2);

    assert_eq!(mind(&game, "lookout").has, "second");

    for first in [4.6, 5.4, 4.6] {
        put(&mut game, "first", [0.0, 0.02, -first]);
        steps(&mut game, 2);

        assert_eq!(mind(&game, "lookout").has, "second", "{first}");
    }

    put(&mut game, "first", [0.0, 0.02, -3.0]);
    steps(&mut game, 2);

    assert_eq!(mind(&game, "lookout").has, "first");
}

#[test]
fn one_player_alone_leads_a_mind_as_one_watched_by_name_does() {
    let guard_of = |watches: &str| {
        let guard = A_GUARD.replace("watches = \"intruder\", ", watches);

        begun(&format!("{guard}{A_PLAYED_INTRUDER}"))
    };
    let mut unnamed = guard_of("");
    let mut named = guard_of("watches = \"intruder\", ");

    for _ in 0..600 {
        steps(&mut unnamed, 1);
        steps(&mut named, 1);

        let [mut as_played, as_named] = [&unnamed, &named].map(|game| mind(game, "guard"));

        assert!(as_played.has.is_empty());

        as_played.watches.clone_from(&as_named.watches);

        assert_eq!(as_played, as_named);
        assert_eq!(at(&unnamed, "guard"), at(&named, "guard"));
    }

    assert_ne!(mind(&unnamed, "guard").state, "watches");
}

#[test]
fn a_save_keeps_whom_a_mind_has_and_an_older_one_without_it_loads() {
    let mut game = begun(TWO_WHO_PLAY);

    let scene = read(TWO_WHO_PLAY, &game);

    steps(&mut game, 5);
    second_joins(&mut game);

    let section = saved(&mut game, &scene);
    let came_back = |section: &Table| {
        let mut back = Game::default();

        let changed = changes_in(section, back.registry())
            .and_then(|changes| changes.made_to(scene.clone()))
            .expect("a scene");

        back.fill(&changed).expect("it is filled");
        comes_back_in(&mut back.world, section);
        mind(&back, "lookout")
    };

    let written = section.to_string();
    let older: Table = written
        .lines()
        .filter(|line| !line.contains("has = "))
        .collect::<Vec<_>>()
        .join("\n")
        .parse()
        .expect("a section");

    assert_eq!(came_back(&section).has, "first");
    assert!(came_back(&older).has.is_empty());
    assert_eq!(came_back(&older).state, "waits");
}
