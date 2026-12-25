use std::time::{Duration, Instant};

use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_physics::{Blowing, Rope, Solid};
use laurus_scene::{Clock, Id, Known, Place, Scene, Standing};
use toml::Table;

use super::{
    Cable,
    leaning::pulls_toward,
    slung::Slung,
    spans::{Span, spans_of},
};
use crate::{
    cloths::Blows,
    game::Game,
    regions::{LooksFrom, Regions},
    saves::{comes_back_in, names_what_has_none, section_of},
    shelter::ShelteredAlong,
};

mod climbed;
mod crossed;
mod parted;

const SLOWEST: Duration = Duration::from_nanos(1_000_000_000 / 30 + 1);
const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const FAST: Duration = Duration::from_nanos(1_000_000_000 / 144);
const STEPS_A_ROPE_TWANGS: usize = 25;
const RATES: [Duration; 3] = [SLOWEST, A_SIXTIETH, FAST];

const ROPES: &str = r#"
laurus = "scene"
version = 1

[wind]
toward = 180.0
speed = 7.0

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.hook]
place.at = [0.0, 4.0, 0.0]
rope.length = 2.0
cable.meets_solids = true

[entities.weight]
parent = "hook"
place.at = [1.6, -0.8, 0.0]
solid = { shape = "ball", size = [0.3, 0.3, 0.3] }
body.kilograms = 5.0

[entities.crate]
place.at = [6.0, 0.5, 0.0]
solid = {}
static = {}

[entities.thrown]
place.at = [5.7, 1.05, 0.0]
cable = { length = 2.4, meets_solids = true, drag = 0.0 }

[entities.line]
cable = { length = 12.0, meets_solids = true, to = "end" }

[entities.line-2]
parent = "line"
place.at = [-4.0, 4.0, 4.0]
point.rank = 2

[entities.line-1]
parent = "line"
place.at = [-8.0, 4.0, 4.0]
point.rank = 1

[entities.end]
place.at = [2.0, 4.0, 4.0]
"#;

const SWUNG: &str = r#"
laurus = "scene"
version = 1

[entities.hook]
place.at = [0.0, 4.0, 0.0]
rope.length = 1.55
cable.meets_solids = true

[entities.weight]
parent = "hook"
place.at = [0.7, -1.38, 0.0]
solid = { shape = "ball", size = [0.3, 0.3, 0.3] }
body.kilograms = 12.0
"#;

const LYING_FLAT: &str = r#"
laurus = "scene"
version = 1

[flat]
falls = FALLS

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 1.0]

[entities.crate]
place.at = [0.0, 0.5, 2.0]
solid = {}
static = {}

[entities.rope]
place.at = [-1.5, 2.0, 3.0]
cable = { length = 4.0, meets_solids = true, to = "end" }

[entities.end]
place.at = [1.5, 2.0, -4.0]
"#;

fn begun(text: &str) -> (Game, Scene) {
    let mut game = Game::default();

    let scene = Scene::read(text, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");

    (game, scene)
}

fn entity(game: &Game, name: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&Id::new(name).expect("an id"))
        .expect("it is known")
}

fn plays_until(game: &mut Game, frame: Duration, steps: u64) {
    while game.world.resource::<Clock>().steps < steps {
        game.advance(frame);
    }
}

fn spans(game: &Game, name: &str) -> Vec<Span> {
    spans_of(&game.world, entity(game, name), |entity| {
        *game.world.get::<Standing>(entity).expect("it stands")
    })
}

fn shown(game: &Game, name: &str, span: usize) -> Vec<DVec3> {
    let hangs = game
        .world
        .get::<Slung>(entity(game, name))
        .and_then(|slung| slung.shown(span))
        .expect("it hangs");

    hangs
        .at
        .iter()
        .map(|at| hangs.about + at.as_dvec3())
        .collect()
}

fn long(way: &[DVec3]) -> f64 {
    way.windows(2).map(|two| two[0].distance(two[1])).sum()
}

fn lies_over_the_crate(game: &Game) {
    let way = shown(game, "thrown", 0);
    let is_on_top = way.iter().filter(|at| at.y > 1.0 && at.x > 5.6).count();

    for at in &way {
        let is_in_the_crate = (at.x - 6.0).abs() < 0.49 && at.z.abs() < 0.49 && at.y < 0.99;

        assert!(!is_in_the_crate && at.y > 0.0, "{at}");
    }

    assert!(is_on_top >= 3, "{is_on_top}");
}

#[test]
fn a_cable_goes_through_its_points_in_their_order_and_on_to_what_it_says() {
    let (game, _) = begun(ROPES);
    let spans = spans(&game, "line");

    let ends: Vec<[f64; 2]> = spans
        .iter()
        .map(|span| [span.pivot().x, span.to.expect("both ends").at.x])
        .collect();

    assert_eq!(ends, [[-8.0, -4.0], [-4.0, 2.0]]);
    assert!((spans[0].metres - 4.8).abs() < 1e-5, "{}", spans[0].metres);
    assert!((spans[1].metres - 7.2).abs() < 1e-5, "{}", spans[1].metres);
}

#[test]
fn a_cable_that_goes_to_what_is_not_there_is_not_drawn_and_one_that_goes_nowhere_hangs_down() {
    let (mut game, _) = begun(ROPES);
    let line = entity(&game, "line");
    let hangs = spans(&game, "thrown");

    assert_eq!(hangs.len(), 1);
    assert!(hangs[0].to.is_none());
    assert!(
        hangs[0]
            .hangs()
            .at(1.0)
            .distance(DVec3::new(5.7, -1.35, 0.0))
            < 1e-5
    );

    "nowhere".clone_into(&mut game.world.get_mut::<Cable>(line).expect("a cable").to);

    assert!(spans(&game, "line").is_empty());
}

#[test]
fn a_cable_beside_a_rope_goes_to_what_hangs_from_it_and_hangs_loose_once_it_has_broken() {
    let (mut game, _) = begun(ROPES);
    let hook = entity(&game, "hook");
    let weight = entity(&game, "weight");
    let holds = spans(&game, "hook");

    assert_eq!(holds.len(), 1);
    assert_eq!(holds[0].to.expect("what hangs from it").by, weight);
    assert_eq!(holds[0].metres, 2.0);

    plays_until(&mut game, A_SIXTIETH, 120);

    let held = shown(&game, "hook", 0);

    game.world.get_mut::<Rope>(hook).expect("a rope").is_broken = true;
    game.advance(A_SIXTIETH);

    let after = shown(&game, "hook", 0);

    assert!(spans(&game, "hook")[0].to.is_none());
    assert!(
        held.last()
            .expect("an end")
            .distance(*after.last().expect("an end"))
            < 0.2,
        "it falls from where it hung"
    );

    plays_until(&mut game, A_SIXTIETH, 700);

    let end = *shown(&game, "hook", 0).last().expect("an end");

    assert!((end.y - 2.0).abs() < 0.3, "{end}");
}

#[test]
fn a_rope_is_as_long_as_its_joint_and_straight_where_that_is_taut() {
    let (mut game, _) = begun(ROPES);
    let mut straight = 0;
    let mut bowed = 0;

    plays_until(&mut game, A_SIXTIETH, 10);

    while game.world.resource::<Clock>().steps < 240 {
        game.advance(A_SIXTIETH);

        let way = shown(&game, "hook", 0);
        let span = spans(&game, "hook")[0];
        let apart = span.apart().expect("both ends");

        assert!((way[0] - span.pivot()).length() < 1e-5);
        assert!((way[way.len() - 1] - span.to.expect("both ends").at).length() < 1e-5);
        assert!(
            (long(&way) / 2.0_f64.max(apart) - 1.0).abs() < 0.03,
            "{}",
            long(&way)
        );

        if apart > 1.995 {
            let goes = (span.to.expect("both ends").at - span.pivot()) / apart;
            let aside = way
                .iter()
                .map(|at| (*at - span.pivot()).reject_from_normalized(goes).length())
                .fold(0.0, f64::max);

            let most = if straight < STEPS_A_ROPE_TWANGS {
                0.2
            } else {
                0.01
            };

            assert!(aside < most, "{aside} for {apart}");

            straight += 1;
        } else {
            bowed += 1;
        }
    }

    assert!(
        straight > 60 && bowed > 0,
        "{straight} straight, {bowed} not"
    );
}

#[test]
fn a_taut_rope_is_as_straight_between_two_steps_as_upon_them() {
    let (mut game, _) = begun(SWUNG);

    plays_until(&mut game, A_SIXTIETH, 60);

    for _ in 0..4 * 144 {
        game.advance(FAST);

        let way = shown(&game, "hook", 0);
        let goes = (way[way.len() - 1] - way[0]).normalize();

        for at in &way {
            let aside = (*at - way[0]).reject_from_normalized(goes).length();

            assert!(aside < 0.005, "{aside}");
        }
    }
}

#[test]
fn ropes_hang_to_the_bit_alike_at_every_frame_rate() {
    let [slowest, sixtieth, fast] = RATES.map(|frame| {
        let (mut game, _) = begun(ROPES);

        plays_until(&mut game, frame, 300);

        ["hook", "thrown", "line"].map(|name| {
            game.world
                .get::<Slung>(entity(&game, name))
                .expect("it hangs")
                .lies()
        })
    });

    assert!(slowest == sixtieth && sixtieth == fast);
}

#[test]
fn a_rope_thrown_over_a_crate_lies_over_its_edge_and_rests() {
    let (mut game, _) = begun(ROPES);

    plays_until(&mut game, A_SIXTIETH, 1500);

    lies_over_the_crate(&game);

    let way = shown(&game, "thrown", 0);

    game.advance(A_SIXTIETH);

    assert_eq!(way, shown(&game, "thrown", 0));
}

#[test]
fn a_rope_is_laid_anew_over_a_crate_that_turns_solid_after_it_fell() {
    let (mut game, _) = begun(ROPES);

    let crated = entity(&game, "crate");
    let solid = game
        .world
        .entity_mut(crated)
        .take::<Solid>()
        .expect("it is solid");

    plays_until(&mut game, A_SIXTIETH, 120);

    let fell = shown(&game, "thrown", 0);

    assert!(
        fell.iter()
            .any(|at| (at.x - 6.0).abs() < 0.45 && at.y < 0.9)
    );

    game.world.entity_mut(crated).insert(solid);
    plays_until(&mut game, A_SIXTIETH, 1500);

    lies_over_the_crate(&game);
}

#[test]
fn a_rope_hung_through_a_wall_lies_over_it() {
    let text = ROPES
        .replace("[entities.crate]", "[entities.wall]\nplace.at = [-1.0, 1.75, 4.0]\nsolid.size = [0.3, 3.5, 6.0]\nstatic = {}\n\n[entities.crate]")
        .replace("length = 12.0", "length = 13.5");
    let (mut game, _) = begun(&text);

    assert!(spans(&game, "line")[1].hangs().at(0.5).y < 3.4);

    plays_until(&mut game, A_SIXTIETH, 400);

    let way = shown(&game, "line", 1);

    assert!(way.iter().any(|at| (at.x + 1.0).abs() < 0.2));
    assert!(way.iter().all(|at| (at.x + 1.0).abs() > 0.15 || at.y > 3.5));
}

#[test]
fn a_rope_comes_back_from_a_save_as_it_hung() {
    let (mut game, scene) = begun(ROPES);

    plays_until(&mut game, A_SIXTIETH, 200);
    names_what_has_none(&mut game.world, &Regions::default());

    let all = ["hook", "thrown", "line"].map(|name| entity(&game, name));
    let section = section_of(&mut game.world, &scene, &all).to_string();
    let read: Table = section.parse().expect("toml");
    let (mut back, _) = begun(ROPES);

    comes_back_in(&mut back.world, &read);
    back.advance(Duration::ZERO);

    for name in ["hook", "thrown", "line"] {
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
fn a_rope_saved_before_ropes_were_kept_hangs_anew() {
    let (mut game, scene) = begun(ROPES);

    plays_until(&mut game, A_SIXTIETH, 200);
    names_what_has_none(&mut game.world, &Regions::default());

    let all = ["hook", "thrown", "line"].map(|name| entity(&game, name));
    let mut section = section_of(&mut game.world, &scene, &all);
    let (mut back, _) = begun(ROPES);

    assert!(section.remove("cables").is_some());

    comes_back_in(&mut back.world, &section);
    back.advance(A_SIXTIETH);
    back.advance(A_SIXTIETH);

    let way = shown(&back, "line", 1);

    assert!((long(&way) / 7.2 - 1.0).abs() < 0.03, "{}", long(&way));
}

#[test]
fn a_rope_no_eye_is_near_waits_and_is_carried_along_with_what_holds_it() {
    let (mut game, _) = begun(ROPES);

    plays_until(&mut game, A_SIXTIETH, 100);
    game.world
        .insert_resource(LooksFrom::Here(DVec3::X * 900.0));
    game.advance(A_SIXTIETH);

    let left = shown(&game, "line", 1);

    plays_until(&mut game, A_SIXTIETH, 160);

    assert_eq!(shown(&game, "line", 1), left);

    for name in ["line-2", "end"] {
        let moved = entity(&game, name);
        let mut place = game.world.get_mut::<Place>(moved).expect("a place");

        place.at[2] += 30.0;
    }

    plays_until(&mut game, A_SIXTIETH, 170);

    let carried = shown(&game, "line", 1);

    for (at, was) in carried.iter().zip(&left) {
        assert!(
            at.distance(*was + DVec3::Z * 30.0) < 1e-3,
            "{at} from {was}"
        );
    }
}

#[test]
fn a_cable_that_no_longer_meets_solids_only_hangs() {
    let (mut game, _) = begun(ROPES);
    let line = entity(&game, "line");

    plays_until(&mut game, A_SIXTIETH, 30);

    assert!(game.world.get::<Slung>(line).is_some());

    game.world
        .get_mut::<Cable>(line)
        .expect("a cable")
        .meets_solids = false;
    game.advance(A_SIXTIETH);

    assert!(game.world.get::<Slung>(line).is_none());
}

#[test]
fn the_wind_takes_a_rope_and_leaves_one_it_does_not_reach() {
    let (mut game, _) = begun(ROPES);
    let line = entity(&game, "line");
    let mut leans = 0.0;

    plays_until(&mut game, A_SIXTIETH, 120);

    for _ in 0..120 {
        game.advance(A_SIXTIETH);

        let way = shown(&game, "line", 1);

        leans += (way[way.len() / 2].z - 4.0) / 120.0;
    }

    assert!(leans > 0.15, "{leans}");

    game.world.get_mut::<Cable>(line).expect("a cable").drag = 0.0;
    plays_until(&mut game, A_SIXTIETH, 1800);

    let way = shown(&game, "line", 1);

    assert!((way[way.len() / 2].z - 4.0).abs() < 0.02);
}

#[test]
fn no_air_goes_by_while_nothing_plays() {
    let (mut game, _) = begun(ROPES);

    game.stand();

    let blowing = game.world.resource::<Blows>().blowing();
    let cable = game
        .world
        .get::<Cable>(entity(&game, "line"))
        .expect("a cable");

    let pulled = pulls_toward(&blowing, DVec3::ZERO, &cable.wears(1.0), 1.0);

    assert!(blowing.is_still());
    assert_eq!(pulled.normalize(), DVec3::NEG_Y);
}

#[test]
fn a_rope_of_a_flat_scene_stays_in_its_plane_and_lies_over_what_is_there() {
    let (mut game, _) = begun(&LYING_FLAT.replace("FALLS", "true"));

    plays_until(&mut game, A_SIXTIETH, 600);

    let way = shown(&game, "rope", 0);

    assert!(way.iter().all(|at| at.z.abs() < 1e-6));
    assert!(way.iter().any(|at| at.y < 1.05 && at.x.abs() < 0.5));

    for at in &way {
        assert!(!(at.x.abs() < 0.49 && at.y < 0.99), "{at}");
    }
}

#[test]
fn a_rope_of_a_scene_seen_from_above_lies_as_it_is_left() {
    let (mut game, _) = begun(&LYING_FLAT.replace("FALLS", "false"));

    plays_until(&mut game, A_SIXTIETH, 5);

    let before = shown(&game, "rope", 0);

    plays_until(&mut game, A_SIXTIETH, 300);

    let after = shown(&game, "rope", 0);

    assert!(after.iter().all(|at| at.z.abs() < 1e-6));
    assert!((long(&after) / 4.0 - 1.0).abs() < 0.02);

    for (at, was) in after.iter().zip(&before) {
        assert!(at.distance(*was) < 0.35, "{at} was at {was}");
    }
}

fn milliseconds_a_step(text: &str) -> f64 {
    const STEPS: u64 = 600;

    let (mut game, _) = begun(text);

    plays_until(&mut game, A_SIXTIETH, 60);

    let began = Instant::now();

    plays_until(&mut game, A_SIXTIETH, 60 + STEPS);

    began.elapsed().as_secs_f64() * 1e3 / STEPS as f64
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_ropes_cost_a_step() {
    let scene = |ropes: usize, solved: bool| {
        let mut text = ROPES
            .split("[entities.hook]")
            .next()
            .expect("a floor")
            .to_owned();

        for rope in 0..ropes {
            let z = rope as f64 * 1.5 - 7.0;

            text.push_str(&format!(
                "[entities.rope-{rope}]\nplace.at = [-3.0, 2.0, {z}]\n\
                 cable = {{ length = 7.0, meets_solids = {solved}, to = \"end-{rope}\" }}\n\
                 [entities.end-{rope}]\nplace.at = [3.0, 2.0, {z}]\n"
            ));
        }

        text
    };

    for round in 0..4 {
        let none = milliseconds_a_step(&scene(0, true));
        let ten = milliseconds_a_step(&scene(10, true));
        let hanging = milliseconds_a_step(&scene(100, false));

        println!(
            "round {round}: none {none:.3} ms, ten solved {ten:.3} ms, a hundred that hang {hanging:.3} ms"
        );
    }
}

const BETWEEN_HOUSES: &str = r#"
laurus = "scene"
version = 1

[wind]
toward = 90.0
speed = 8.0

[entities.open]
place.at = [0.0, 3.0, 0.0]
cable = { length = 12.4, to = "open-end" }

[entities.open-end]
place.at = [0.0, 3.0, 12.0]

[entities.sheltered]
place.at = [20.0, 3.0, 0.0]
cable = { length = 12.4, to = "sheltered-end" }

[entities.sheltered-end]
place.at = [20.0, 3.0, 12.0]

[entities.house]
place.at = [18.0, 2.0, 3.0]
solid.size = [1.0, 6.0, 5.0]
static = {}
"#;

fn leans_of(game: &Game, name: &str) -> DVec3 {
    let along = game.world.get::<ShelteredAlong>(entity(game, name));
    let share = along.map_or(1.0, |along| along.share_of_the_wind(0));
    let span = spans(game, name).remove(0);
    let cable = game
        .world
        .get::<Cable>(entity(game, name))
        .expect("a cable");
    let blowing = game.world.resource::<Blows>().blowing();
    let middle = span.hangs().at(0.5);

    pulls_toward(
        &Blowing {
            velocity: blowing.velocity * share,
            ..blowing
        },
        middle,
        &cable.wears(1.0),
        0.5,
    )
}

#[test]
fn a_wire_behind_a_house_leans_less_and_one_nothing_shelters_leans_as_it_did() {
    let [slowest, sixtieth, fast] = RATES.map(|frame| {
        let (mut game, _) = begun(BETWEEN_HOUSES);

        plays_until(&mut game, frame, 240);

        let along = |name: &str| {
            game.world
                .get::<ShelteredAlong>(entity(&game, name))
                .cloned()
                .expect("it is looked along")
        };

        (
            along("open"),
            along("sheltered"),
            leans_of(&game, "open"),
            leans_of(&game, "sheltered"),
        )
    });
    let (open, sheltered, leans, leans_less) = sixtieth.clone();

    for other in [&slowest, &fast] {
        for (is, was) in [(&other.0, &sixtieth.0), (&other.1, &sixtieth.1)] {
            assert_eq!(
                is.share_of_the_wind(0).to_bits(),
                was.share_of_the_wind(0).to_bits()
            );
        }
    }

    assert_eq!(open.share_of_the_wind(0).to_bits(), 1.0_f64.to_bits());
    assert!(
        sheltered.share_of_the_wind(0) < 0.9,
        "{}",
        sheltered.share_of_the_wind(0)
    );
    assert!(leans_less.x.abs() < leans.x.abs(), "{leans_less} {leans}");
}

#[test]
fn a_long_wire_is_looked_at_in_three_places_and_a_short_one_at_its_middle() {
    let short = BETWEEN_HOUSES
        .replace("length = 12.4", "length = 6.0")
        .replace("0.0, 3.0, 12.0", "0.0, 3.0, 5.0");

    for (text, places) in [(BETWEEN_HOUSES.to_owned(), 3), (short, 1)] {
        let (mut game, _) = begun(&text);

        plays_until(&mut game, A_SIXTIETH, 10);

        let written = game
            .world
            .get::<ShelteredAlong>(entity(&game, "open"))
            .and_then(ShelteredAlong::written)
            .expect("it is looked along");

        assert_eq!(written[0].as_array().map(Vec::len), Some(places));
    }
}

#[test]
fn what_shelters_a_wire_is_kept_by_a_save_and_forgotten_once_the_air_is_still() {
    let (mut game, scene) = begun(BETWEEN_HOUSES);

    plays_until(&mut game, A_SIXTIETH, 120);
    names_what_has_none(&mut game.world, &Regions::default());

    let all: Vec<Entity> = ["open", "sheltered"]
        .map(|name| entity(&game, name))
        .to_vec();
    let section = section_of(&mut game.world, &scene, &all).to_string();
    let read: Table = section.parse().expect("toml");
    let (mut back, _) = begun(BETWEEN_HOUSES);

    comes_back_in(&mut back.world, &read);

    let along = |game: &Game, name: &str| {
        game.world
            .get::<ShelteredAlong>(entity(game, name))
            .map(|along| along.share_of_the_wind(0))
    };

    assert_eq!(along(&back, "sheltered"), along(&game, "sheltered"));
    assert!(along(&back, "sheltered").is_some());

    let (mut still, _) = begun(&BETWEEN_HOUSES.replace("speed = 8.0", "speed = 0.0"));

    comes_back_in(&mut still.world, &read);
    plays_until(&mut still, A_SIXTIETH, 2);

    assert_eq!(along(&still, "sheltered"), None);
}

fn wires_between_houses(wires: usize) -> String {
    let mut text =
        "laurus = \"scene\"\nversion = 1\n[wind]\ntoward = 90.0\nspeed = 8.0\n".to_owned();

    for wire in 0..wires {
        let x = (wire % 40) as f64 * 14.0;
        let z = (wire / 40) as f64 * 6.0;

        text.push_str(&format!(
            "[entities.wire-{wire}]\nplace.at = [{x}, 5.0, {z}]\n\
             cable = {{ length = 12.4, to = \"end-{wire}\" }}\n\
             [entities.end-{wire}]\nplace.at = [{x}, 5.0, {}]\n",
            z + 12.0
        ));

        if wire % 4 == 0 {
            text.push_str(&format!(
                "[entities.house-{wire}]\nplace.at = [{}, 4.0, {z}]\n\
                 solid.size = [2.0, 8.0, 5.0]\nstatic = {{}}\n",
                x - 3.0
            ));
        }
    }

    text
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_thousand_wires_that_hang_cost_a_step() {
    for round in 0..4 {
        let none = milliseconds_a_step(&wires_between_houses(0));
        let thousand = milliseconds_a_step(&wires_between_houses(1000));

        println!("round {round}: none {none:.3} ms, a thousand wires {thousand:.3} ms");
    }
}
