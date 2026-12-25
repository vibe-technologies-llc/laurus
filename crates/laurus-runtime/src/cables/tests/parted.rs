use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_physics::{Rope, Touches};
use laurus_scene::{Hidden, Place, Resting, Scene};
use laurus_script::Scripts;
use toml::Table;

use super::{A_SIXTIETH, LYING_FLAT, RATES, ROPES, begun, entity, long, plays_until, shown, spans};
use crate::{
    cables::{Cable, slung::Slung, spans::Span},
    game::Game,
    regions::Regions,
    saves::{comes_back_in, names_what_has_none, section_of},
};

const LINE: &str = r#"
laurus = "scene"
version = 1

[entities.line]
place.at = [-4.0, 4.0, 0.0]
cable = { to = "end", length = 10.0 }

[entities.end]
place.at = [4.0, 4.0, 0.0]
"#;

const CUTS: &str = r#"
let steps = 0;

fn each_step(seconds) {
    steps += 1;

    if steps == 100 {
        let line = find("line");

        line.cable.parted = 6.0;
        part_rope(find("hook"), vec(0.3, 3.5, 0.0));
    }
}
"#;

fn parts(game: &mut Game, name: &str, parted: Option<f32>) {
    let entity = entity(game, name);

    game.world.get_mut::<Cable>(entity).expect("a cable").parted = parted;
}

fn metres(spans: &[Span]) -> Vec<f64> {
    spans.iter().map(|span| span.metres).collect()
}

fn ends(spans: &[Span]) -> Vec<[Option<Entity>; 2]> {
    spans
        .iter()
        .map(|span| [span.from, span.to].map(|held| held.map(|held| held.by)))
        .collect()
}

fn are_near(found: &[f64], wanted: &[f64]) {
    let is_near = found.len() == wanted.len()
        && found
            .iter()
            .zip(wanted)
            .all(|(one, other)| (one - other).abs() < 1e-4);

    assert!(is_near, "{found:?} for {wanted:?}");
}

#[test]
fn the_halves_of_a_parted_cable_are_as_long_as_was_left_and_each_hangs_from_its_own_end() {
    let (mut game, _) = begun(LINE);
    let [line, end] = [entity(&game, "line"), entity(&game, "end")];

    parts(&mut game, "line", Some(3.0));

    let halves = spans(&game, "line");

    are_near(&metres(&halves), &[3.0, 7.0]);

    assert_eq!(ends(&halves), [[Some(line), None], [None, Some(end)]]);

    let first = halves[0].hangs();
    let second = halves[1].hangs();

    assert!(first.at(0.0).distance(DVec3::new(-4.0, 4.0, 0.0)) < 1e-9);
    assert!(first.at(1.0).distance(DVec3::new(-4.0, 1.0, 0.0)) < 1e-9);
    assert!(second.at(1.0).distance(DVec3::new(4.0, 4.0, 0.0)) < 1e-9);
    assert!(second.at(0.0).distance(DVec3::new(4.0, -3.0, 0.0)) < 1e-9);
}

#[test]
fn a_cut_past_either_end_lets_the_whole_cable_go_there_and_clearing_it_mends_it() {
    let (mut game, _) = begun(LINE);
    let [line, end] = [entity(&game, "line"), entity(&game, "end")];
    let whole = spans(&game, "line");

    for (parted, held) in [(1000.0, [Some(line), None]), (-2.0, [None, Some(end)])] {
        parts(&mut game, "line", Some(parted));

        let halves = spans(&game, "line");

        assert_eq!(ends(&halves), [held], "{parted}");

        are_near(&metres(&halves), &[10.0]);
    }

    parts(&mut game, "line", None);

    assert_eq!(spans(&game, "line"), whole);
}

#[test]
fn the_points_before_a_cut_hold_the_first_half_and_those_after_it_the_second() {
    let (mut game, _) = begun(ROPES);
    let [first, second, end] = ["line-1", "line-2", "end"].map(|name| entity(&game, name));

    parts(&mut game, "line", Some(6.0));

    let halves = spans(&game, "line");

    assert_eq!(
        ends(&halves),
        [
            [Some(first), Some(second)],
            [Some(second), None],
            [None, Some(end)]
        ]
    );

    are_near(&metres(&halves), &[4.8, 1.2, 6.0]);
}

#[test]
fn a_half_nothing_holds_is_gone_where_it_only_hangs_and_falls_where_it_is_solved() {
    let text = ROPES.replace("length = 2.4, meets_solids = true", "length = 2.4");
    let (mut game, _) = begun(&text);

    parts(&mut game, "thrown", Some(1.0));

    are_near(&metres(&spans(&game, "thrown")), &[1.0]);

    let (mut game, _) = begun(&LINE.replace(
        "to = \"end\", length = 10.0",
        "length = 3.0, meets_solids = true",
    ));

    plays_until(&mut game, A_SIXTIETH, 60);
    parts(&mut game, "line", Some(1.0));
    plays_until(&mut game, A_SIXTIETH, 62);

    are_near(&metres(&spans(&game, "line")), &[1.0, 2.0]);

    let lowest = |game: &Game| {
        shown(game, "line", 1)
            .iter()
            .map(|at| at.y)
            .fold(f64::INFINITY, f64::min)
    };
    let before = lowest(&game);

    plays_until(&mut game, A_SIXTIETH, 120);

    assert!(
        lowest(&game) < before - 2.0,
        "{} from {before}",
        lowest(&game)
    );

    are_near(&[shown(&game, "line", 0)[0].y], &[4.0]);
}

#[test]
fn a_cable_whose_end_is_gone_hangs_by_its_first_once_it_is_cut() {
    let (mut game, _) = begun(LINE);
    let line = entity(&game, "line");

    "nowhere".clone_into(&mut game.world.get_mut::<Cable>(line).expect("a cable").to);

    assert!(spans(&game, "line").is_empty());

    parts(&mut game, "line", Some(3.0));

    let halves = spans(&game, "line");

    assert_eq!(ends(&halves), [[Some(line), None]]);

    are_near(&metres(&halves), &[3.0]);
}

#[test]
fn a_parted_rope_of_a_joint_breaks_it_and_is_told_once_and_the_body_falls_with_its_half() {
    let (mut game, _) = begun(ROPES);
    let [hook, weight] = [entity(&game, "hook"), entity(&game, "weight")];
    let mut broke = 0;

    plays_until(&mut game, A_SIXTIETH, 120);

    let height = |game: &Game| game.world.get::<Place>(weight).expect("a place").at[1];
    let hung_at = height(&game);

    parts(&mut game, "hook", Some(0.8));

    for _ in 0..120 {
        game.advance(A_SIXTIETH);

        broke += game
            .world
            .resource::<Touches>()
            .broke
            .iter()
            .filter(|one| **one == hook)
            .count();
    }

    let halves = spans(&game, "hook");

    assert_eq!(broke, 1);
    assert!(game.world.get::<Rope>(hook).expect("a rope").is_broken);
    assert!(
        height(&game) < hung_at - 0.5,
        "{} from {hung_at}",
        height(&game)
    );
    assert_eq!(ends(&halves), [[Some(hook), None], [None, Some(weight)]]);

    are_near(&metres(&halves), &[0.8, 1.2]);
}

#[test]
fn mending_the_joint_leaves_the_cable_cut_and_clearing_that_makes_it_whole() {
    let (mut game, _) = begun(ROPES);
    let hook = entity(&game, "hook");

    parts(&mut game, "hook", Some(0.8));
    plays_until(&mut game, A_SIXTIETH, 5);

    game.world.get_mut::<Rope>(hook).expect("a rope").is_broken = false;
    plays_until(&mut game, A_SIXTIETH, 10);

    assert!(!game.world.get::<Rope>(hook).expect("a rope").is_broken);
    assert_eq!(spans(&game, "hook").len(), 2);

    parts(&mut game, "hook", None);
    plays_until(&mut game, A_SIXTIETH, 20);

    assert_eq!(spans(&game, "hook").len(), 1);
    assert!(spans(&game, "hook")[0].to.is_some());
}

#[test]
fn a_joint_broken_by_its_load_keeps_the_whole_cable_on_it() {
    let (mut game, _) = begun(ROPES);
    let hook = entity(&game, "hook");

    game.world.get_mut::<Rope>(hook).expect("a rope").is_broken = true;

    let hangs = spans(&game, "hook");

    assert_eq!(ends(&hangs), [[Some(hook), None]]);

    are_near(&metres(&hangs), &[2.0]);
}

fn aside(at: DVec3, way: &[DVec3]) -> f64 {
    way.windows(2)
        .map(|two| {
            let goes = two[1] - two[0];
            let share = ((at - two[0]).dot(goes) / goes.length_squared()).clamp(0.0, 1.0);

            at.distance(two[0] + goes * share)
        })
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn a_solved_cable_goes_on_as_it_was_at_the_step_it_is_cut() {
    let (mut game, _) = begun(ROPES);

    plays_until(&mut game, A_SIXTIETH, 200);

    let before = shown(&game, "line", 1);

    parts(&mut game, "line", Some(8.4));
    plays_until(&mut game, A_SIXTIETH, 201);

    let halves = [shown(&game, "line", 1), shown(&game, "line", 2)];

    for at in halves.iter().flatten() {
        assert!(aside(*at, &before) < 0.08, "{at}: {}", aside(*at, &before));
    }

    for (half, metres) in halves.iter().zip([3.6, 3.6]) {
        assert!((long(half) / metres - 1.0).abs() < 0.05, "{}", long(half));
    }
}

fn scripted(text: &str, script: &str) -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("cuts.rhai", script)
        .expect("a script");

    let text = format!("{text}\n[entities.cutter]\nscript = {{ file = \"cuts.rhai\" }}\n");
    let scene = Scene::read(&text, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");

    game
}

#[test]
fn a_cut_made_by_a_script_is_to_the_bit_alike_at_every_frame_rate() {
    let [slowest, sixtieth, fast] = RATES.map(|frame| {
        let mut game = scripted(ROPES, CUTS);

        plays_until(&mut game, frame, 300);

        assert!(
            game.world
                .get::<Cable>(entity(&game, "hook"))
                .expect("a cable")
                .parted
                .is_some()
        );

        ["hook", "line"].map(|name| {
            game.world
                .get::<Slung>(entity(&game, name))
                .expect("it hangs")
                .lies()
        })
    });

    assert!(slowest == sixtieth && sixtieth == fast);
}

#[test]
fn a_parted_cable_comes_back_from_a_save_as_it_hung() {
    let (mut game, scene) = begun(ROPES);

    plays_until(&mut game, A_SIXTIETH, 100);
    parts(&mut game, "line", Some(6.0));
    parts(&mut game, "hook", Some(0.8));
    plays_until(&mut game, A_SIXTIETH, 130);
    names_what_has_none(&mut game.world, &Regions::default());

    let all = ["hook", "weight", "line"].map(|name| entity(&game, name));
    let section = section_of(&mut game.world, &scene, &all).to_string();
    let read: Table = section.parse().expect("toml");
    let (mut back, _) = begun(ROPES);

    parts(&mut back, "line", Some(6.0));
    parts(&mut back, "hook", Some(0.8));
    comes_back_in(&mut back.world, &read);
    back.advance(std::time::Duration::ZERO);

    for name in ["hook", "line"] {
        let lies = |game: &Game| {
            game.world
                .get::<Slung>(entity(game, name))
                .expect("it hangs")
                .lies()
        };

        assert_eq!(lies(&game), lies(&back), "{name}");
    }
}

#[test]
fn a_cable_of_a_flat_scene_is_cut_in_its_plane() {
    let (mut game, _) = begun(&LYING_FLAT.replace("FALLS", "true"));

    plays_until(&mut game, A_SIXTIETH, 30);
    parts(&mut game, "rope", Some(2.0));
    plays_until(&mut game, A_SIXTIETH, 200);

    for span in 0..2 {
        assert!(
            shown(&game, "rope", span)
                .iter()
                .all(|at| at.z.abs() < 1e-6)
        );
    }
}

#[test]
fn a_cable_cut_while_hidden_or_at_rest_shows_its_halves_on_coming_back() {
    for at_rest in [false, true] {
        let (mut game, _) = begun(ROPES);
        let line = entity(&game, "line");

        plays_until(&mut game, A_SIXTIETH, 30);

        if at_rest {
            game.world.entity_mut(line).insert(Resting { rests: true });
        } else {
            game.world
                .entity_mut(line)
                .insert(Hidden { is_hidden: true });
        }

        plays_until(&mut game, A_SIXTIETH, 40);
        parts(&mut game, "line", Some(6.0));
        plays_until(&mut game, A_SIXTIETH, 50);
        game.world.entity_mut(line).remove::<(Hidden, Resting)>();
        plays_until(&mut game, A_SIXTIETH, 70);

        assert!((long(&shown(&game, "line", 2)) / 6.0 - 1.0).abs() < 0.05);
    }
}

#[test]
fn a_script_cuts_a_sagging_line_at_the_place_nearest_to_what_it_says_and_only_within_reach() {
    const ASKS: &str = r#"
        let far = 0;
        let near = 0;
        let again = 0;

        fn begins() {
            let line = find("line");

            far = part_rope(line, vec(0.0, -20.0, 0.0), 1.0);
            near = part_rope(line, vec(0.0, 0.0, 0.0), 2.0);
            again = part_rope(line, vec(0.0, 0.0, 0.0));
        }
    "#;

    let game = scripted(LINE, ASKS);
    let parted = game
        .world
        .get::<Cable>(entity(&game, "line"))
        .expect("a cable")
        .parted
        .expect("it is cut");

    assert!((parted - 5.0).abs() < 0.05, "{parted}");

    are_near(
        &metres(&spans(&game, "line")),
        &[f64::from(parted), 10.0 - f64::from(parted)],
    );
}
