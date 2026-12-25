use std::time::Duration;

use glam::DVec3;
use laurus_scene::{Clock, Scene};
use rayon::ThreadPoolBuilder;
use toml::Table;

use super::{A_SIXTIETH, FAST, RATES, begun, entity, milliseconds_a_step, plays_until, shown};
use crate::{
    cables::{
        Cable,
        crossed::{MOST_SPANS_THAT_MEET_OTHERS, TooManyMeet},
        slung::{Slung, SlungAs},
    },
    game::{Game, STEP},
    regions::{LooksFrom, Regions},
    saves::{comes_back_in, names_what_has_none, section_of},
};

const NAMES: [&str; 3] = ["line", "over", "coil"];

const CROSSED: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.line]
place.at = [-2.0, 1.5, 0.0]
cable = { to = "line-end", length = 4.05, meets_solids = true, meets_cables = true }

[entities.line-end]
place.at = [2.0, 1.5, 0.0]

[entities.over]
place.at = [0.1, 2.0, -1.5]
cable = { to = "over-end", length = 3.2, meets_solids = true, meets_cables = true }

[entities.over-end]
place.at = [0.1, 2.0, 1.5]

[entities.coil]
place.at = [6.0, 3.6, 0.0]
cable = { length = 3.5, parted = 0.0, meets_solids = true, meets_itself = true }
"#;

fn lies(game: &Game, name: &str) -> SlungAs {
    game.world
        .get::<Slung>(entity(game, name))
        .expect("it hangs")
        .lies()
}

fn is_cut(game: &mut Game, name: &str, at: f32) {
    let rope = entity(game, name);

    game.world.get_mut::<Cable>(rope).expect("a cable").parted = Some(at);
}

fn played(frame: Duration) -> Game {
    let (mut game, _) = begun(CROSSED);

    plays_until(&mut game, frame, 60);
    is_cut(&mut game, "over", 0.0);
    plays_until(&mut game, frame, 300);

    game
}

fn over_the_line(game: &Game) -> f64 {
    shown(game, "over", 0)
        .iter()
        .filter(|at| at.z.abs() < 0.2)
        .map(|at| at.y)
        .fold(0.0, f64::max)
}

#[test]
fn ropes_that_meet_hang_to_the_bit_alike_at_every_frame_rate_and_across_a_cut() {
    let [slowest, sixtieth, fast] = RATES.map(|frame| {
        let game = played(frame);

        NAMES.map(|name| lies(&game, name))
    });

    assert!(slowest == sixtieth && sixtieth == fast);
}

#[test]
fn ropes_that_meet_hang_to_the_bit_alike_on_one_thread_and_on_many() {
    let [one, many] = [1, 8].map(|threads| {
        ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .expect("threads")
            .install(|| {
                let game = played(A_SIXTIETH);

                NAMES.map(|name| lies(&game, name))
            })
    });

    assert!(one == many);
}

fn comes_back(game: &mut Game, scene: &Scene) -> Game {
    names_what_has_none(&mut game.world, &Regions::default());

    let all = NAMES.map(|name| entity(game, name));
    let section = section_of(&mut game.world, scene, &all).to_string();
    let read: Table = section.parse().expect("toml");
    let (mut back, _) = begun(CROSSED);

    is_cut(&mut back, "over", 0.0);
    back.world.insert_resource(*game.world.resource::<Clock>());
    comes_back_in(&mut back.world, &read);

    back
}

#[test]
fn ropes_that_meet_go_on_to_the_bit_from_a_save_made_as_they_fell_on_one_another() {
    let (mut game, scene) = begun(CROSSED);

    plays_until(&mut game, A_SIXTIETH, 60);
    is_cut(&mut game, "over", 0.0);

    for steps in [90, 130, 400] {
        plays_until(&mut game, A_SIXTIETH, steps);

        let mut back = comes_back(&mut game, &scene);

        for _ in 0..120 {
            game.advance(STEP);
            back.advance(STEP);
        }

        for name in NAMES {
            assert_eq!(lies(&game, name), lies(&back, name), "{steps}: {name}");
        }
    }
}

#[test]
fn a_rope_cut_loose_above_a_line_stays_over_it_and_one_that_says_nothing_falls_through() {
    let kept = played(A_SIXTIETH);
    let mut through = {
        let (mut game, _) = begun(&CROSSED.replace(", meets_cables = true", ""));

        plays_until(&mut game, A_SIXTIETH, 60);
        is_cut(&mut game, "over", 0.0);

        game
    };

    plays_until(&mut through, A_SIXTIETH, 300);

    let [line, bare] = [&kept, &through].map(|game| {
        shown(game, "line", 0)
            .iter()
            .map(|at| at.y)
            .fold(f64::INFINITY, f64::min)
    });

    assert!(over_the_line(&kept) > line, "{}", over_the_line(&kept));
    assert!(
        over_the_line(&through) < bare - 0.2,
        "{}",
        over_the_line(&through)
    );
}

#[test]
fn a_rope_let_fall_lies_in_a_coil_and_rests_until_another_falls_on_it() {
    let text = CROSSED
        .replace("place.at = [0.1, 2.0, -1.5]", "place.at = [6.0, 5.0, -1.0]")
        .replace("place.at = [0.1, 2.0, 1.5]", "place.at = [6.0, 5.0, 1.0]")
        .replace(
            "meets_itself = true",
            "meets_itself = true, meets_cables = true",
        );
    let (mut game, _) = begun(&text);

    plays_until(&mut game, A_SIXTIETH, 900);

    let lay = shown(&game, "coil", 0);
    let highest = lay.iter().map(|at| at.y).fold(0.0, f64::max);

    game.advance(A_SIXTIETH);

    assert!((0.03..0.3).contains(&highest), "{highest}");
    assert_eq!(shown(&game, "coil", 0), lay);

    is_cut(&mut game, "over", 0.0);

    let end = entity(&game, "over-end");

    game.world.despawn(end);
    plays_until(&mut game, A_SIXTIETH, 1800);

    assert_ne!(shown(&game, "coil", 0), lay);
}

#[test]
fn ropes_no_eye_was_near_go_on_from_where_they_were_and_nothing_jumps() {
    let (mut game, _) = begun(CROSSED);

    plays_until(&mut game, A_SIXTIETH, 60);
    is_cut(&mut game, "over", 0.0);
    plays_until(&mut game, A_SIXTIETH, 240);
    game.world
        .insert_resource(LooksFrom::Here(DVec3::X * 900.0));
    plays_until(&mut game, A_SIXTIETH, 400);

    let mut was = shown(&game, "over", 0);

    game.world.insert_resource(LooksFrom::Here(DVec3::ZERO));

    for _ in 0..60 {
        game.advance(A_SIXTIETH);

        let is = shown(&game, "over", 0);
        let farthest = is
            .iter()
            .zip(&was)
            .map(|(is, was)| is.distance(*was))
            .fold(0.0, f64::max);

        assert!(farthest < 0.1, "{farthest}");

        was = is;
    }

    assert!(over_the_line(&game) > 1.2);
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_ropes_that_meet_cost_a_step() {
    let floor = CROSSED.split("[entities.line]").next().expect("a floor");
    let apart = |says: &str| {
        (0..10).fold(floor.to_owned(), |text, rope| {
            let z = f64::from(rope) * 1.5 - 7.0;

            format!(
                "{text}[entities.rope-{rope}]\nplace.at = [-2.6, 2.0, {z}]\n\
                 cable = {{ length = 6.0, meets_solids = true, to = \"end-{rope}\"{says} }}\n\
                 [entities.end-{rope}]\nplace.at = [2.6, 2.0, {z}]\n"
            )
        })
    };
    let loose = |ropes: u32, metres: f64, says: &str| {
        (0..ropes).fold(floor.to_owned(), |text, rope| {
            let [x, z] = [rope % 4, rope / 4].map(|along| f64::from(along) * 0.12);

            format!(
                "{text}[entities.rope-{rope}]\nplace.at = [{x}, {}, {z}]\n\
                 cable = {{ length = {metres}, parted = 0.0, meets_solids = true{says} }}\n",
                metres + 0.3
            )
        })
    };
    let windy = |text: String| format!("{text}[wind]\ntoward = 0.0\nspeed = 5.0\n");

    let both = ", meets_itself = true, meets_cables = true";
    let scenes = [
        ("nothing", floor.to_owned()),
        ("ten of 6 m that hang", apart("")),
        (
            "ten of 6 m that meet themselves",
            apart(", meets_itself = true"),
        ),
        (
            "ten of 6 m in one heap that say nothing",
            loose(10, 6.0, ""),
        ),
        ("ten of 6 m in one heap that say both", loose(10, 6.0, both)),
        ("a coil of 20 m that says nothing", loose(1, 20.0, "")),
        ("a coil of 20 m", loose(1, 20.0, ", meets_itself = true")),
    ];

    for round in 0..3 {
        for (what, text) in &scenes {
            let costs = milliseconds_a_step(&windy(text.clone()));

            println!("round {round}: {what} {costs:.3} ms");
        }
    }
}

#[test]
fn ropes_that_meet_hang_to_the_bit_alike_as_a_tape_is_played_back() {
    let text = CROSSED.replace("length = 3.2,", "length = 3.2, parted = 0.0,");
    let [(mut game, _), (mut again, _)] = [begun(&text), begun(&text)];

    game.record();
    plays_until(&mut game, FAST, 200);

    for taped in &game.recorded() {
        again.replay(taped);
    }

    for name in NAMES {
        assert_eq!(lies(&game, name), lies(&again, name), "{name}");
    }
}

#[test]
fn ropes_past_the_most_that_meet_go_through_the_others() {
    let floor = CROSSED.split("[entities.line]").next().expect("a floor");
    let mut text = floor.to_owned();

    for rope in 0..=MOST_SPANS_THAT_MEET_OTHERS {
        let [x, z] = [rope % 20, rope / 20].map(|along| along as f64 * 1.5);

        text.push_str(&format!(
            "[entities.rope-{rope}]\nplace.at = [{x}, 1.0, {z}]\n\
             cable = {{ length = 0.5, meets_solids = true, meets_cables = true }}\n"
        ));
    }

    let (mut game, _) = begun(&text);

    plays_until(&mut game, A_SIXTIETH, 4);

    assert!(game.world.contains_resource::<TooManyMeet>());

    let (mut fewer, _) = begun(CROSSED);

    plays_until(&mut fewer, A_SIXTIETH, 4);

    assert!(!fewer.world.contains_resource::<TooManyMeet>());
}
