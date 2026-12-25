use std::time::Duration;

use glam::DVec3;
use laurus_navigation::By;
use laurus_physics::Walking;
use laurus_scene::{Clock, Place, Scene};

use super::{A_SIXTIETH, after_steps, at, entity, has_arrived, saved, until};
use crate::{
    cables::Cable,
    game::Game,
    navigation::{Headings, Navigates, Navigation},
    saves::{changes_in, comes_back_in},
};

const RATES: [u32; 3] = [30, 60, 144];

const A_ROPE_BESIDE_A_SHELF: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.shelf]
place.at = [6.0, 2.0, 0.0]
solid.size = [6.0, 4.0, 10.0]

[entities.rope]
place.at = [AWAY, 8.0, 0.0]
cable = { length = LONG, is_climbed = true }
"#;

const BELOW: [f64; 3] = [-3.0, 0.02, 1.0];
const ON_THE_SHELF: [f64; 3] = [6.0, 4.0, 1.0];
const ABLE: &str = "leaps = 4.0, runs = 4.0";

fn a_scene(away: f64, long: f64) -> String {
    A_ROPE_BESIDE_A_SHELF
        .replace("AWAY", &format!("{:?}", 3.0 - away))
        .replace("LONG", &format!("{long:?}"))
}

fn begun(scene: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn one(id: &str, at: [f64; 3], to: [f64; 3], more: &str) -> String {
    format!(
        "\n[entities.{id}]\nplace.at = {at:?}\nwalker = {{}}\nnavigates = {{ to = {to:?}, {more} }}\n"
    )
}

fn hangs(game: &Game, id: &str) -> bool {
    game.world
        .get::<Walking>(entity(game, id))
        .is_some_and(|walking| walking.on_a_rope().is_some())
}

fn comes_to(game: &Game, id: &str, goal: [f64; 3]) {
    assert!(
        at(game, id).distance(DVec3::from(goal)) < 0.4,
        "{id} is at {}: {:?}",
        at(game, id),
        game.world.resource::<Headings>()
    );
}

fn links_by_rope(game: &Game) -> usize {
    game.world
        .resource::<Navigation>()
        .meshes()
        .flat_map(laurus_navigation::Mesh::links)
        .filter(|link| link.by == By::Rope)
        .count()
}

#[test]
fn a_walker_climbs_a_rope_to_where_it_is_sent_and_comes_down_by_it_again() {
    for (away, long) in [(1.2, 7.0), (0.8, 7.9), (1.6, 5.4)] {
        let mut game = begun(&format!(
            "{}{}",
            a_scene(away, long),
            one("guard", BELOW, ON_THE_SHELF, ABLE)
        ));

        let climbs = until(&mut game, 20, |game| hangs(game, "guard"));
        let by = game
            .world
            .resource::<Headings>()
            .crosses_by(entity(&game, "guard"));

        assert!(climbs && by == Some(By::Rope), "{away} {by:?}");
        assert!(
            until(&mut game, 30, |game| has_arrived(game, "guard")),
            "{away} {}",
            at(&game, "guard")
        );

        comes_to(&game, "guard", ON_THE_SHELF);

        let guard = entity(&game, "guard");

        game.world
            .get_mut::<Navigates>(guard)
            .expect("it navigates")
            .to = Some(BELOW);
        game.advance(A_SIXTIETH);

        assert!(
            until(&mut game, 20, |game| hangs(game, "guard")),
            "{away} {}",
            at(&game, "guard")
        );
        assert!(
            until(&mut game, 30, |game| has_arrived(game, "guard")),
            "{away}"
        );

        comes_to(&game, "guard", BELOW);
    }
}

#[test]
fn a_ledge_farther_than_a_step_is_swung_to() {
    let mut game = begun(&format!(
        "{}{}",
        a_scene(2.3, 7.0),
        one("guard", BELOW, ON_THE_SHELF, ABLE)
    ));
    let rope = 3.0 - 2.3;
    let mut furthest_back: f64 = 0.0;

    while !has_arrived(&game, "guard") {
        game.advance(A_SIXTIETH);

        if hangs(&game, "guard") {
            furthest_back = furthest_back.max(rope - at(&game, "guard").x);
        }

        assert!(game.world.resource::<Clock>().steps < 60 * 60);
    }

    assert!(furthest_back > 0.45, "{furthest_back}");

    comes_to(&game, "guard", ON_THE_SHELF);
}

#[test]
fn a_rope_is_climbed_alike_at_every_frame_rate() {
    let scene = format!(
        "{}{}",
        a_scene(1.8, 7.0),
        one("guard", BELOW, ON_THE_SHELF, ABLE)
    );
    let ends = RATES.map(|rate| {
        [600, 1200, 2400].map({
            let mut game = begun(&scene);

            move |steps| {
                after_steps(&mut game, steps, |_| {
                    Duration::from_nanos(u64::from(1_000_000_000 / rate + 1))
                });

                at(&game, "guard")
            }
        })
    });

    assert_eq!(ends[0], ends[1]);
    assert_eq!(ends[1], ends[2]);
    assert!(ends[0][2].distance(DVec3::from(ON_THE_SHELF)) < 0.4);
}

#[test]
fn one_loaded_halfway_up_a_rope_goes_on_to_where_it_was_sent() {
    let text = format!(
        "{}{}",
        a_scene(1.2, 7.0),
        one("guard", BELOW, ON_THE_SHELF, ABLE)
    );
    let mut game = begun(&text);

    assert!(until(&mut game, 30, |game| {
        hangs(game, "guard") && at(game, "guard").y > 1.5
    }));

    let scene = Scene::read(&text, game.registry()).expect("a scene");
    let section = saved(&mut game, &scene);
    let mut back = Game::default();

    let changed = changes_in(&section, back.registry())
        .and_then(|changes| changes.made_to(scene.clone()))
        .expect("a scene");

    back.fill(&changed).expect("it is filled");
    comes_back_in(&mut back.world, &section);
    back.comes_to_life();

    assert!(at(&back, "guard").y > 1.5 && hangs(&back, "guard"));

    let mut lowest = f64::INFINITY;

    while !has_arrived(&back, "guard") {
        back.advance(A_SIXTIETH);
        lowest = lowest.min(at(&back, "guard").y);

        assert!(back.world.resource::<Clock>().steps < 60 * 60);
    }

    assert!(lowest > 1.3, "{lowest}");

    comes_to(&back, "guard", ON_THE_SHELF);
}

#[test]
fn some_who_go_up_and_down_one_rope_take_it_in_turn_and_all_arrive() {
    let across = |one: i32| f64::from(one) * 1.4 - 1.4;
    let mut scene = a_scene(1.2, 7.0);
    let mut goals = Vec::new();

    for number in 0..3 {
        let up = format!("up-{number}");
        let to = [7.5, 4.0, across(number)];

        scene.push_str(&one(&up, [-3.0, 0.02, across(number)], to, ABLE));
        goals.push((up, to));
    }

    for number in 0..2 {
        let down = format!("down-{number}");
        let to = [-6.0, 0.0, across(number)];

        scene.push_str(&one(&down, [5.0, 4.02, across(number)], to, ABLE));
        goals.push((down, to));
    }

    let mut game = begun(&scene);

    for _ in 0..240 * 60 {
        game.advance(A_SIXTIETH);

        let hang = goals.iter().filter(|(id, _)| hangs(&game, id)).count();

        assert!(hang <= 1, "{hang}");

        if goals.iter().all(|(id, _)| has_arrived(&game, id)) {
            break;
        }
    }

    for (id, goal) in &goals {
        comes_to(&game, id, *goal);
    }
}

#[test]
fn a_rope_leads_nobody_once_it_is_cut_and_again_where_it_is_hung_anew() {
    let mut game = begun(&format!(
        "{}{}",
        a_scene(1.2, 7.0),
        one("guard", BELOW, BELOW, ABLE)
    ));

    let rope = entity(&game, "rope");

    after_steps(&mut game, 60, |_| A_SIXTIETH);

    assert!(links_by_rope(&game) >= 2);

    game.world.get_mut::<Cable>(rope).expect("a cable").parted = Some(2.0);
    after_steps(&mut game, 120, |_| A_SIXTIETH);

    assert_eq!(links_by_rope(&game), 0);

    game.world.get_mut::<Cable>(rope).expect("a cable").parted = None;
    after_steps(&mut game, 180, |_| A_SIXTIETH);

    assert!(links_by_rope(&game) >= 2);

    game.world.get_mut::<Place>(rope).expect("a place").at[0] = -6.0;
    after_steps(&mut game, 240, |_| A_SIXTIETH);

    assert_eq!(links_by_rope(&game), 0);
}

#[test]
fn no_rope_leads_who_does_not_climb_or_leap_or_whose_game_says_never() {
    for more in [
        "leaps = 0.0, runs = 4.0",
        "leaps = 4.0, climbs = false",
        "leaps = 4.0, costs = 'rope: never'",
    ] {
        let mut game = begun(&format!(
            "{}{}",
            a_scene(1.2, 7.0),
            one("guard", BELOW, ON_THE_SHELF, more)
        ));
        let mut hung = false;

        for _ in 0..12 * 60 {
            game.advance(A_SIXTIETH);
            hung |= hangs(&game, "guard");
        }

        assert!(!hung && at(&game, "guard").y < 0.1, "{more}");
        assert!(
            game.world
                .get::<Navigates>(entity(&game, "guard"))
                .is_some_and(|navigates| navigates.falls_short),
            "{more}"
        );
    }
}

#[test]
fn one_whose_game_lets_ropes_be_is_not_led_up_one() {
    let mut game = begun(&format!(
        "{}{}",
        a_scene(1.2, 7.0),
        one("guard", BELOW, ON_THE_SHELF, ABLE)
    ));

    let guard = entity(&game, "guard");

    game.advance(A_SIXTIETH);

    for _ in 0..12 * 60 {
        game.world
            .get_mut::<Walking>(guard)
            .expect("it walks")
            .lets_ropes_be();
        game.advance(A_SIXTIETH);

        assert!(!hangs(&game, "guard"));
    }

    assert!(at(&game, "guard").y < 0.1);
}

#[test]
fn who_is_led_elsewhere_goes_past_a_rope_though_it_could_climb_it() {
    let mut game = begun(&format!(
        "{}{}",
        a_scene(1.2, 7.0),
        one("guard", [1.8, 0.02, -5.0], [1.8, 0.0, 5.0], ABLE)
    ));

    while !has_arrived(&game, "guard") {
        game.advance(A_SIXTIETH);

        assert!(!hangs(&game, "guard"));
        assert!(game.world.resource::<Clock>().steps < 20 * 60);
    }
}

#[test]
fn one_whose_rope_is_cut_above_them_falls_and_looks_for_another_way() {
    let mut game = begun(&format!(
        "{}{}",
        a_scene(1.2, 7.0),
        one("guard", BELOW, ON_THE_SHELF, ABLE)
    ));

    assert!(until(&mut game, 30, |game| {
        hangs(game, "guard") && at(game, "guard").y > 1.5
    }));

    let rope = entity(&game, "rope");

    game.world.get_mut::<Cable>(rope).expect("a cable").parted = Some(1.0);

    assert!(until(&mut game, 30, |game| {
        game.world
            .get::<Navigates>(entity(game, "guard"))
            .is_some_and(|navigates| navigates.falls_short)
    }));
    assert!(at(&game, "guard").y < 0.1);
    assert_eq!(
        game.world
            .resource::<Headings>()
            .crosses_by(entity(&game, "guard")),
        None
    );
}

#[test]
fn one_waits_below_a_rope_somebody_nobody_leads_hangs_from() {
    let climber = "\n[entities.other]\nplace.at = [1.5, 0.02, 0.0]\nwalker = {}\n";
    let mut game = begun(&format!(
        "{}{climber}{}",
        a_scene(1.2, 7.0),
        one("guard", BELOW, ON_THE_SHELF, ABLE)
    ));

    let other = entity(&game, "other");

    game.advance(A_SIXTIETH);

    let wishes = |game: &mut Game, up: f32| {
        game.world
            .get_mut::<Walking>(other)
            .expect("it walks")
            .wanted
            .y = up;
        game.advance(A_SIXTIETH);
    };

    while at(&game, "other").y < 1.5 {
        wishes(&mut game, 1.4);

        assert!(game.world.resource::<Clock>().steps < 10 * 60);
    }

    for _ in 0..8 * 60 {
        wishes(&mut game, 0.0);

        assert!(hangs(&game, "other") && !hangs(&game, "guard"));
    }

    while hangs(&game, "other") {
        wishes(&mut game, -1.4);
    }

    game.world.despawn(other);

    assert!(until(&mut game, 60, |game| has_arrived(game, "guard")));

    comes_to(&game, "guard", ON_THE_SHELF);
}

#[test]
fn a_rope_with_a_wall_or_a_ceiling_between_it_and_a_ledge_leads_nobody_there() {
    const A_WALL: &str =
        "\n[entities.wall]\nplace.at = [2.6, 5.0, 0.0]\nsolid.size = [0.2, 10.0, 14.0]\n";
    const A_CEILING: &str =
        "\n[entities.ceiling]\nplace.at = [0.0, 3.0, 0.0]\nsolid.size = [6.0, 0.2, 14.0]\n";

    let links = |more: &str| {
        let mut game = begun(&format!(
            "{}{more}{}",
            a_scene(1.2, 7.0),
            one("guard", BELOW, BELOW, ABLE)
        ));

        after_steps(&mut game, 90, |_| A_SIXTIETH);

        game.world
            .resource::<Navigation>()
            .meshes()
            .flat_map(laurus_navigation::Mesh::links)
            .filter(|link| link.by == By::Rope && link.from.y < 1.0 && link.to.y > 3.5)
            .count()
    };

    assert!(links("") > 0);
    assert_eq!(links(A_WALL), 0);
    assert_eq!(links(A_CEILING), 0);
}

#[test]
fn a_rope_that_lies_over_what_is_solid_is_climbed_as_one_that_only_hangs() {
    let scene = a_scene(1.2, 7.0).replace("is_climbed", "meets_solids = true, is_climbed");
    let mut game = begun(&format!(
        "{scene}{}",
        one("guard", BELOW, ON_THE_SHELF, ABLE)
    ));

    assert!(until(&mut game, 40, |game| has_arrived(game, "guard")));

    comes_to(&game, "guard", ON_THE_SHELF);
}
