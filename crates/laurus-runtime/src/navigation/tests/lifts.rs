use std::time::Duration;

use glam::DVec3;
use laurus_navigation::By;
use laurus_scene::Scene;
use laurus_script::{Faults, Scripts};

use super::{A_SIXTIETH, after_steps, at, entity, has_arrived, saved, until};
use crate::{
    game::Game,
    navigation::{Headings, Navigates},
    saves::{changes_in, comes_back_in},
};

const RATES: [u32; 3] = [30, 60, 144];
const HALF_A_LIFT: [f64; 2] = [0.8, 0.6];
const ITS_MIDDLE: f64 = 3.2;
const HALF_ITS_THICKNESS: f64 = 0.05;
const ON_ITS_FLOOR_WITHIN: f64 = 0.3;

const A_TOWER: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [60.0, 1.0, 60.0]

[entities.tower]
place.at = [-8.0, 1.5, 0.0]
solid.size = [22.0, 3.0, 5.0]
"#;

const A_LADDER_FAR_OFF: &str = r#"
[entities.ladder]
place.at = [-18.0, 1.5, 2.55]
solid = { size = [0.6, 3.0, 0.1], is_climbed = true }
"#;

const GOES_BY_THE_CLOCK: &str = r#"
let still = 0.0;
let is_up = false;

fn each_step(seconds) {
    let left = (if is_up { 2.95 } else { -0.03 }) - me.place.at.y;

    if abs(left) > 0.0001 {
        me.place.at += vec(0.0, max(min(left, seconds), -seconds), 0.0);
    } else {
        still += seconds;

        if still > 6.0 {
            still = 0.0;
            is_up = !is_up;
        }
    }
}
"#;

const COMES_WHEN_ASKED: &str = r#"
let is_up = true;
let left = 0.0;

fn each_step(seconds) {
    left = (if is_up { 2.95 } else { -0.03 }) - me.place.at.y;

    me.place.at += vec(0.0, max(min(left, seconds), -seconds), 0.0);
}

fn told(what, who) {
    if what == "asks_to_pass" && abs(left) < 0.0001 {
        let is_above = who.place.at.y > 1.5;
        let is_aboard = abs(who.place.at.y - me.place.at.y - 0.05) < 0.3;

        is_up = if is_aboard { !is_above } else { is_above };
    }
}
"#;

const LEAVES_AS_ONE_COMES: &str = r#"
let has_left = false;
let is_up = false;
let still = 0.0;

fn each_step(seconds) {
    let left = (if is_up { 2.95 } else { -0.03 }) - me.place.at.y;

    me.place.at += vec(0.0, max(min(left, seconds), -seconds), 0.0);

    if !has_left && find("guard").place.at.z < 4.35 {
        has_left = true;
        is_up = true;
    }

    if has_left && abs(left) < 0.0001 {
        still += seconds;

        if still > 6.0 {
            still = 0.0;
            is_up = !is_up;
        }
    }
}
"#;

const BEFORE_IT: [f64; 3] = [1.0, 0.02, 7.0];
const ON_THE_TOWER: [f64; 3] = [0.0, 3.0, -1.5];

fn a_lift_at(height: f64, script: &str) -> String {
    let script = if script.is_empty() {
        String::new()
    } else {
        format!("script.file = \"{script}\"\n")
    };

    format!(
        r#"
[entities.way]
place.at = [0.0, 0.0, 4.6]
crossing = {{ by = "lift", to = [0.0, 3.0, -2.8] }}

[entities.lift]
parent = "way"
place.at = [0.0, {height:?}, -1.4]
solid.size = [1.6, 0.1, 1.2]
body = {{ moves = "led" }}
{script}"#
    )
}

fn a_guard(id: &str, at: [f64; 3], to: [f64; 3]) -> String {
    format!("\n[entities.{id}]\nplace.at = {at:?}\nwalker = {{}}\nnavigates.to = {to:?}\n")
}

fn knowing_the_lifts() -> Game {
    let mut game = Game::default();

    for (name, script) in [
        ("clock.rhai", GOES_BY_THE_CLOCK),
        ("asked.rhai", COMES_WHEN_ASKED),
        ("leaves.rhai", LEAVES_AS_ONE_COMES),
    ] {
        game.world
            .resource_mut::<Scripts>()
            .read(name, script)
            .expect("a script");
    }

    game
}

fn begun(scene: &str) -> Game {
    let mut game = knowing_the_lifts();

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn navigates<'a>(game: &'a Game, id: &str) -> &'a Navigates {
    game.world
        .get::<Navigates>(entity(game, id))
        .expect("it navigates")
}

fn sends(game: &mut Game, id: &str, to: [f64; 3]) {
    let entity = entity(game, id);

    game.world
        .get_mut::<Navigates>(entity)
        .expect("it navigates")
        .to = Some(to);
}

fn crosses_by(game: &Game, id: &str) -> Option<By> {
    game.world
        .resource::<Headings>()
        .crosses_by(entity(game, id))
}

fn is_over_the_shaft(feet: DVec3) -> bool {
    feet.x.abs() < HALF_A_LIFT[0] && (feet.z - ITS_MIDDLE).abs() < HALF_A_LIFT[1]
}

fn its_floor(game: &Game) -> f64 {
    at(game, "lift").y + HALF_ITS_THICKNESS
}

fn is_aboard(game: &Game, id: &str) -> bool {
    let feet = at(game, id);

    is_over_the_shaft(feet) && (feet.y - its_floor(game)).abs() < ON_ITS_FLOOR_WITHIN
}

fn goes_nowhere_it_should_not(game: &Game, id: &str) {
    let feet = at(game, id);

    assert!(
        !is_over_the_shaft(feet) || is_aboard(game, id),
        "{id} is in the shaft at {feet}, the lift at {}",
        its_floor(game)
    );
    assert!(feet.y > -0.1, "{id} is at {feet}");
}

fn arrives(game: &mut Game, seconds: usize, everyone: &[&str]) -> usize {
    let mut most_aboard = 0;

    for _ in 0..seconds * 60 {
        game.advance(A_SIXTIETH);

        for id in everyone {
            goes_nowhere_it_should_not(game, id);
        }

        let aboard = everyone.iter().filter(|id| is_aboard(game, id)).count();

        most_aboard = most_aboard.max(aboard);

        if everyone.iter().all(|id| has_arrived(game, id)) {
            break;
        }
    }

    for id in everyone {
        assert!(
            has_arrived(game, id),
            "{id} is at {} and the lift at {}: {:?}",
            at(game, id),
            its_floor(game),
            game.world.resource::<Headings>()
        );
    }

    most_aboard
}

#[test]
fn a_walker_asks_for_a_lift_rides_it_up_and_comes_down_by_it_again() {
    let mut game = begun(&format!(
        "{A_TOWER}{}{}",
        a_lift_at(2.95, "asked.rhai"),
        a_guard("guard", BEFORE_IT, ON_THE_TOWER)
    ));

    let rides = until(&mut game, 30, |game| {
        goes_nowhere_it_should_not(game, "guard");

        is_aboard(game, "guard")
    });

    assert!(rides, "{}", at(&game, "guard"));
    assert_eq!(crosses_by(&game, "guard"), Some(By::Lift));

    arrives(&mut game, 30, &["guard"]);

    let up = at(&game, "guard");

    assert!(up.distance(DVec3::from(ON_THE_TOWER)) < 0.4, "{up}");
    assert_eq!(crosses_by(&game, "guard"), None);

    sends(&mut game, "guard", BEFORE_IT);
    game.advance(A_SIXTIETH);
    arrives(&mut game, 40, &["guard"]);

    let down = at(&game, "guard");
    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
    assert!(down.distance(DVec3::from(BEFORE_IT)) < 0.4, "{down}");
}

#[test]
fn four_go_up_by_a_lift_with_room_for_two_while_two_come_down() {
    const UP: [&str; 4] = ["up-1", "up-2", "up-3", "up-4"];
    const DOWN: [&str; 2] = ["down-1", "down-2"];

    let mut scene = format!("{A_TOWER}{}", a_lift_at(-0.03, "clock.rhai"));

    for (nth, id) in UP.iter().enumerate() {
        let across = nth as f64 * 0.8 - 1.2;

        scene.push_str(&a_guard(id, [across, 0.02, 7.0], [across, 3.0, -1.8]));
    }

    for (nth, id) in DOWN.iter().enumerate() {
        let across = nth as f64 * 0.9 - 6.0;

        scene.push_str(&a_guard(id, [across, 3.02, -1.0], [across, 0.0, 9.0]));
    }

    let mut game = begun(&scene);

    let most_aboard = arrives(&mut game, 120, &[UP.as_slice(), &DOWN].concat());

    assert_eq!(most_aboard, 2);
}

#[test]
fn a_lift_that_never_comes_is_given_up_for_another_way() {
    let stuck = format!(
        "{A_TOWER}{}{}",
        a_lift_at(1.5, ""),
        a_guard("guard", BEFORE_IT, ON_THE_TOWER)
    );
    let mut alone = begun(&stuck);
    let mut by_a_ladder = begun(&format!("{stuck}{A_LADDER_FAR_OFF}"));

    let falls_short = until(&mut alone, 45, |game| {
        goes_nowhere_it_should_not(game, "guard");

        navigates(game, "guard").falls_short
    });

    assert!(falls_short, "{}", at(&alone, "guard"));

    let waits = until(&mut by_a_ladder, 10, |game| {
        at(game, "guard").distance(DVec3::new(0.0, 0.0, 4.6)) < 1.6
    });

    assert!(waits, "{}", at(&by_a_ladder, "guard"));

    arrives(&mut by_a_ladder, 90, &["guard"]);
}

#[test]
fn a_lift_that_leaves_as_one_comes_to_it_is_not_stepped_after() {
    let mut game = begun(&format!(
        "{A_TOWER}{}{}",
        a_lift_at(-0.03, "leaves.rhai"),
        a_guard("guard", BEFORE_IT, ON_THE_TOWER)
    ));

    let has_left = until(&mut game, 20, |game| its_floor(game) > 1.0);

    assert!(has_left && at(&game, "guard").y < 0.1);

    arrives(&mut game, 60, &["guard"]);
}

#[test]
fn a_save_made_aboard_a_lift_goes_on_from_there() {
    let mut game = knowing_the_lifts();

    let scene = Scene::read(
        &format!(
            "{A_TOWER}{}{}",
            a_lift_at(-0.03, "clock.rhai"),
            a_guard("guard", BEFORE_IT, ON_THE_TOWER)
        ),
        game.registry(),
    )
    .expect("a scene");

    game.begin(&scene).expect("it begins");

    let is_between = until(&mut game, 40, |game| {
        is_aboard(game, "guard") && its_floor(game) > 1.5
    });

    assert!(is_between, "{}", at(&game, "guard"));

    let section = saved(&mut game, &scene);
    let mut back = knowing_the_lifts();

    let changed = changes_in(&section, back.registry())
        .and_then(|changes| changes.made_to(scene.clone()))
        .expect("a scene");

    back.fill(&changed).expect("it is filled");
    comes_back_in(&mut back.world, &section);
    back.comes_to_life();

    assert!(is_aboard(&back, "guard"), "{}", at(&back, "guard"));

    arrives(&mut back, 60, &["guard"]);

    let up = at(&back, "guard");

    assert!(up.distance(DVec3::from(ON_THE_TOWER)) < 0.4, "{up}");
}

#[test]
fn a_ride_ends_alike_at_every_rate_of_frames() {
    let scene = format!(
        "{A_TOWER}{}{}",
        a_lift_at(-0.03, "clock.rhai"),
        a_guard("guard", BEFORE_IT, ON_THE_TOWER)
    );

    let ends = RATES.map(|rate| {
        let mut game = begun(&scene);

        after_steps(&mut game, 25 * 60, |_| {
            Duration::from_nanos(u64::from(1_000_000_000 / rate + 1))
        });

        at(&game, "guard")
    });

    assert!(ends[0].y > 2.9, "{}", ends[0]);
    assert_eq!(ends[0], ends[1]);
    assert_eq!(ends[1], ends[2]);
}

#[test]
fn who_only_passes_goes_round_the_shaft_of_a_lift_that_is_away() {
    let mut game = begun(&format!(
        "{A_TOWER}{}{}",
        a_lift_at(2.95, ""),
        a_guard("guard", [5.0, 0.02, ITS_MIDDLE], [-5.0, 0.0, ITS_MIDDLE])
    ));

    let mut farthest_out = f64::MIN;

    for _ in 0..20 * 60 {
        game.advance(A_SIXTIETH);

        let feet = at(&game, "guard");

        assert!(!is_over_the_shaft(feet), "{feet}");

        farthest_out = farthest_out.max(feet.z);
    }

    assert!(has_arrived(&game, "guard"), "{}", at(&game, "guard"));
    assert!(farthest_out > ITS_MIDDLE + HALF_A_LIFT[1], "{farthest_out}");
}

#[test]
fn a_crossing_by_lift_with_no_led_body_below_it_leads_nobody() {
    let mut game = begun(&format!(
        "{A_TOWER}{}{}",
        a_lift_at(-0.03, "").replace("led", "loose"),
        a_guard("guard", BEFORE_IT, ON_THE_TOWER)
    ));

    let falls_short = until(&mut game, 15, |game| navigates(game, "guard").falls_short);

    assert!(falls_short, "{}", at(&game, "guard"));
    assert!(at(&game, "guard").y < 0.2);
}

#[test]
fn a_walker_sent_elsewhere_while_aboard_gets_off_where_its_new_way_goes_on() {
    let mut game = begun(&format!(
        "{A_TOWER}{}{}",
        a_lift_at(-0.03, "clock.rhai"),
        a_guard("guard", BEFORE_IT, ON_THE_TOWER)
    ));

    let is_between = until(&mut game, 40, |game| {
        is_aboard(game, "guard") && its_floor(game) > 1.5
    });

    assert!(is_between, "{}", at(&game, "guard"));

    sends(&mut game, "guard", BEFORE_IT);
    game.advance(A_SIXTIETH);
    arrives(&mut game, 60, &["guard"]);

    let down = at(&game, "guard");

    assert!(down.distance(DVec3::from(BEFORE_IT)) < 0.4, "{down}");
}

#[test]
fn a_lift_that_stands_between_its_floors_with_one_aboard_is_said_to_lead_nowhere() {
    let stuck = r#"
fn each_step(seconds) {
    if find("guard").place.at.z < 3.4 && me.place.at.y < 1.5 {
        me.place.at += vec(0.0, seconds, 0.0);
    }
}
"#;
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("stuck.rhai", stuck)
        .expect("a script");

    let scene = Scene::read(
        &format!(
            "{A_TOWER}{}{}",
            a_lift_at(-0.03, "stuck.rhai"),
            a_guard("guard", BEFORE_IT, ON_THE_TOWER)
        ),
        game.registry(),
    )
    .expect("a scene");

    game.begin(&scene).expect("it begins");

    let falls_short = until(&mut game, 90, |game| {
        goes_nowhere_it_should_not(game, "guard");

        navigates(game, "guard").falls_short
    });

    assert!(falls_short && is_aboard(&game, "guard"));
}
