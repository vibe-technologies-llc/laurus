use std::{sync::Arc, time::Duration};

use bevy_ecs::{
    entity::{Entity, EntityHashMap},
    hierarchy::ChildOf,
};
use glam::DVec3;
use laurus_net::Conditions;
use laurus_scene::{Decal, Id, Place, Scene, Standing};
use laurus_script::{Said, Scripts, Telling, Told};

use super::{
    leaves,
    middle::{FAIR, FOUL},
    played::{A_FRAME, Played, entity, shown},
    seeds::over_seeds,
};
use crate::{
    decals::{
        Fading,
        marks::MOST_MARKS,
        tests::{marks, two_joints_apart},
    },
    game::Game,
    motion::{Grip, Rigs},
    net::Net,
};

const FRAMES_A_SECOND: [u32; 3] = [30, 60, 144];
const A_ROUND_TRIP: Duration = Duration::from_millis(250);
const LONGER_THAN_THE_HOST_IS_GIVEN: Duration = Duration::from_millis(1500);
const A_RANGE: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [400.0, 1.0, 400.0]

[entities.someone-1]
place = {}
walker = {}
person.is_played = true

[entities.eyes-1]
parent = "someone-1"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.someone-2]
place.at = [3.0, 0.0, 0.0]
walker = {}
person.player = 2

[entities.eyes-2]
parent = "someone-2"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.wall]
place = { at = [0.0, 1.5, -8.0], bearing = 20.0 }
model.file = "wall.glb"
solid.size = [40.0, 3.0, 0.3]

[entities.crate]
place = { at = [-3.0, 0.5, -3.0], bearing = 30.0 }
model.file = "crate.glb"
solid = {}
body = {}

[entities.figure]
place.at = [6.0, 0.0, -2.0]
model.file = "figure.glb"
motion.clip = "waves"

[entities.keeper]
script.file = "marks.rhai"
"#;
const LEAVES: &str = r#"
let fires = 0;
let since = 0;

fn holes(across) { #{ picture: "marks/hole.png", relief: "marks/hole-normals.png", size: vec(across, across, 0.05), over: 3 } }

fn told(what, with_it) {
    if what == "mark the wall" {
        leave_mark(find("wall"), vec(with_it, 1.5, -8.0), vec(0, 0, 1), holes(0.1));
    }

    if what == "mark the crate" {
        let crate = find("crate");

        leave_mark(crate, stands_at(crate) + vec(0.1, 0.5, with_it), vec(0, 1, 0), holes(0.1));
    }

    if what == "mark the figure" {
        let figure = find("figure");

        leave_mark(figure, stands_at(figure) + vec(with_it, 1.1, 0), vec(1, 0, 0), holes(0.1));
    }

    if what == "throw the crate" {
        set_velocity(find("crate"), vec(1.0, 3.0, -0.5));
        set_spin(find("crate"), vec(2.0, 4.0, 1.0));
    }

    if what == "fire" { fires = with_it; }
}

fn each_step(seconds) {
    if fires == 0 { return; }

    since += fires;

    while since >= 60 {
        since -= 60;

        let met = ray(vec(0, 1.5, -1), vec(random(-0.5, 0.5), random(-0.1, 0.1), -1), 100.0);
        let mark = leave_mark(met, holes(random(0.09, 0.14)));

        mark.place.roll = random(0, 360);
    }
}
"#;

fn a_range() -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Rigs>()
        .keep("figure.glb", &mut Arc::new(two_joints_apart()));
    game.world
        .resource_mut::<Scripts>()
        .read("marks.rhai", LEAVES)
        .expect("a script");

    let scene = Scene::read(A_RANGE, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn two_at_a_range(network: Conditions, frames_a_second: u32) -> Played {
    let mut played = Played::by(a_range(), a_range(), network).at_frames_a_second(frames_a_second);

    played.is_seated();
    played
}

fn is_told(game: &mut Game, what: &str, with_it: f64) {
    let to = entity(game, "keeper").expect("known");

    game.world.resource_mut::<Told>().0.push(Telling {
        to,
        what: what.to_owned(),
        with_it: Said::Number(with_it),
    });
}

#[derive(Clone, Debug, PartialEq)]
struct Lies {
    id: Id,
    under: Id,
    place: Place,
    decal: Decal,
}

fn all_lie(game: &mut Game) -> Vec<Lies> {
    marks(game)
        .into_iter()
        .map(|(entity, decal)| {
            let id = |entity: Entity| game.world.get::<Id>(entity).expect("a name").clone();
            let above = game.world.get::<ChildOf>(entity).expect("it hangs");

            Lies {
                id: id(entity),
                under: id(above.parent()),
                place: game.world.get::<Place>(entity).expect("a place").clone(),
                decal,
            }
        })
        .collect()
}

fn stand(game: &mut Game) -> Vec<DVec3> {
    marks(game)
        .into_iter()
        .map(|(entity, _)| game.world.get::<Standing>(entity).expect("it stands").at)
        .collect()
}

fn joint_gripped(game: &Game, grip: &str) -> String {
    let grip = entity(game, grip).expect("known");

    game.world.get::<Grip>(grip).expect("a grip").joint.clone()
}

#[test]
fn a_mark_on_a_wall_a_crate_that_tumbles_and_a_posed_figure_is_seen_where_the_host_has_it() {
    over_seeds(4, lie_where_the_host_has_them);
}

fn lie_where_the_host_has_them() {
    for frames_a_second in FRAMES_A_SECOND {
        let mut played = two_at_a_range(FOUL, frames_a_second);

        for (what, at) in [
            ("throw the crate", 0.0),
            ("mark the wall", 1.0),
            ("mark the crate", 0.2),
            ("mark the figure", 0.2),
        ] {
            is_told(&mut played.host, what, at);
        }

        let mut path = Vec::new();
        let mut furthest = [0.0_f64; 3];
        let mut seen = 0;

        for _ in 0..frames_a_second * 2 {
            played.frame();
            path.push(stand(&mut played.host));

            let there = stand(&mut played.guest);

            if there.len() < 3 {
                assert!(path.len() < frames_a_second as usize / 2, "{}", there.len());

                continue;
            }

            seen += 1;

            if seen < frames_a_second / 4 {
                continue;
            }

            for (mark, furthest) in furthest.iter_mut().enumerate() {
                let off = path
                    .iter()
                    .rev()
                    .take(frames_a_second as usize / 2)
                    .map(|then| then[mark].distance(there[mark]))
                    .fold(f64::INFINITY, f64::min);

                *furthest = furthest.max(off);
            }
        }

        assert!(
            furthest[0] < 1e-6 && furthest[1] < 0.06 && furthest[2] < 0.06,
            "{frames_a_second}: {furthest:?}"
        );

        played.milliseconds(1000);

        let [here, there] = [&mut played.guest, &mut played.host].map(all_lie);
        let grip = there[2].under.as_str();
        let [joint_here, joint_there] =
            [&played.guest, &played.host].map(|game| joint_gripped(game, grip));

        assert_eq!(here, there);
        assert_eq!(there[0].under.as_str(), "wall");
        assert_eq!(there[1].under.as_str(), "crate");
        assert!(grip.starts_with("figure-joint-"), "{grip}");
        assert_eq!(joint_here, joint_there);
        assert!(shown(&played.guest, "crate").distance(DVec3::new(-3.0, 0.5, -3.0)) > 0.3);
    }
}

#[derive(Clone, Copy, Debug)]
enum First {
    WhoJoined,
    TheHost,
}

fn left_on_both(
    played: &mut Played,
    what: &str,
    first: First,
    [here, there]: [f64; 2],
    there_are: usize,
) {
    let is_left_here_first = matches!(first, First::WhoJoined);
    let ends_first = played.middle.now() + A_ROUND_TRIP;

    if is_left_here_first {
        is_told(&mut played.guest, what, here);
    } else {
        is_told(&mut played.host, what, there);
    }

    while played.middle.now() < ends_first {
        played.frame();

        if is_left_here_first {
            assert_eq!(marks(&mut played.guest).len(), there_are, "{first:?}");
        }
    }

    if is_left_here_first {
        is_told(&mut played.host, what, there);
    } else {
        is_told(&mut played.guest, what, here);
    }

    let ends = played.middle.now() + LONGER_THAN_THE_HOST_IS_GIVEN;

    while played.middle.now() < ends {
        played.frame();

        assert_eq!(marks(&mut played.guest).len(), there_are, "{first:?}");
    }

    assert_eq!(marks(&mut played.host).len(), there_are);
}

#[test]
fn a_mark_the_scripts_of_both_leave_is_one_from_first_to_last_though_each_counts_its_own() {
    for frames_a_second in FRAMES_A_SECOND {
        let mut played = two_at_a_range(FOUL, frames_a_second);

        for alone in [-3.0, -4.0] {
            is_told(&mut played.guest, "mark the wall", alone);
        }

        let all = [
            ("mark the wall", First::WhoJoined),
            ("mark the crate", First::TheHost),
            ("mark the figure", First::TheHost),
        ];

        played.milliseconds(300);

        assert_eq!(marks(&mut played.guest).len(), 2);

        is_told(&mut played.guest, "mark the crate", 0.2);
        played.milliseconds(2000);

        assert!(marks(&mut played.guest).is_empty());

        for (index, (what, first)) in all.into_iter().enumerate() {
            left_on_both(&mut played, what, first, [0.15, 0.2], index + 1);
        }

        let [here, there] = [&mut played.guest, &mut played.host].map(all_lie);

        assert_eq!(here, there);
    }
}

#[test]
fn several_marks_left_at_once_on_both_are_each_the_one_that_lies_nearest() {
    let mut played = two_at_a_range(FOUL, 60);
    let at = [-6.0, 2.0, -2.0, 6.0, 0.0];

    is_told(&mut played.guest, "mark the wall", 9.0);
    played.frame();

    for at in at {
        is_told(&mut played.guest, "mark the wall", at + 0.03);
    }

    played.milliseconds(100);

    for at in at.into_iter().rev() {
        is_told(&mut played.host, "mark the wall", at);
    }

    let mut was = stand(&mut played.guest);
    let entities: Vec<Entity> = marks(&mut played.guest)
        .into_iter()
        .skip(1)
        .map(|(entity, _)| entity)
        .collect();

    assert_eq!(was.len(), 6);

    for _ in 0..90 {
        played.frame();

        let is = stand(&mut played.guest);

        for stands in &is {
            let from = was
                .iter()
                .map(|was| was.distance(*stands))
                .fold(f64::INFINITY, f64::min);

            assert!(from < 0.04, "{from}");
        }

        was = is;
    }

    let mut left: Vec<Entity> = marks(&mut played.guest)
        .into_iter()
        .map(|(entity, _)| entity)
        .collect();

    left.sort_by_key(|entity| entities.iter().position(|first| first == entity));

    assert_eq!(left, entities);
    assert_eq!(all_lie(&mut played.guest), all_lie(&mut played.host));
}

#[test]
fn a_mark_a_script_of_who_joined_leaves_alone_goes_and_the_host_never_hears_of_it() {
    for frames_a_second in FRAMES_A_SECOND {
        let mut played = two_at_a_range(FOUL, frames_a_second);

        for what in ["mark the wall", "mark the crate", "mark the figure"] {
            is_told(&mut played.guest, what, 0.2);
        }

        played.milliseconds(700);

        assert_eq!(marks(&mut played.guest).len(), 3);

        is_told(&mut played.guest, "mark the figure", 0.1);
        played.milliseconds(700);

        assert_eq!(marks(&mut played.guest).len(), 1);

        played.milliseconds(700);

        for game in [&mut played.guest, &mut played.host] {
            assert!(marks(game).is_empty());

            for joint in ["figure-joint-0", "figure-joint-1"] {
                assert_eq!(entity(game, joint), None);
            }
        }
    }
}

fn left_of_what_fades(game: &mut Game) -> EntityHashMap<f32> {
    let mut fading = game.world.query::<(Entity, &Fading)>();

    fading
        .iter(&game.world)
        .map(|(entity, fading)| (entity, fading.left()))
        .collect()
}

#[test]
fn the_first_marks_fade_there_as_on_the_host_once_there_are_too_many() {
    over_seeds(4, the_first_fade_as_on_the_host);
}

fn the_first_fade_as_on_the_host() {
    let mut played = two_at_a_range(FOUL, 60);

    is_told(&mut played.host, "fire", 100.0);
    played.milliseconds(8000);

    let mut was = left_of_what_fades(&mut played.guest);

    assert!(was.len() > 20, "{}", was.len());

    for _ in 0..60 {
        played.frame();

        let is = left_of_what_fades(&mut played.guest);

        for (entity, left) in &is {
            let before = was.get(entity).copied().unwrap_or(1.0);

            assert!((0.0..0.07).contains(&(before - left)), "{before} {left}");
        }

        for (entity, before) in &was {
            assert!(is.contains_key(entity) || *before < 0.07, "{before}");
        }

        was = is;
    }

    is_told(&mut played.host, "fire", 0.0);
    played.milliseconds(2000);

    let [here, there] = [&mut played.guest, &mut played.host].map(all_lie);

    assert_eq!(there.len(), MOST_MARKS);
    assert_eq!(here, there);
    assert!(left_of_what_fades(&mut played.guest).is_empty());
}

#[test]
fn who_joins_late_sees_the_marks_that_live_and_none_twice() {
    let mut host = a_range();

    is_told(&mut host, "fire", 300.0);

    for _ in 0..150 {
        host.advance(A_FRAME);
    }

    is_told(&mut host, "fire", 0.0);

    for what in ["mark the crate", "mark the figure"] {
        is_told(&mut host, what, 0.2);
    }

    for _ in 0..60 {
        host.advance(A_FRAME);
    }

    let mut guest = a_range();

    is_told(&mut guest, "mark the wall", 4.0);
    guest.advance(A_FRAME);

    let mut played = Played::by(host, guest, FOUL);

    played.is_seated();
    played.milliseconds(2000);

    let [here, there] = [&mut played.guest, &mut played.host].map(all_lie);

    assert_eq!(there.len(), MOST_MARKS);
    assert_eq!(here, there);
}

#[test]
fn who_joined_counts_the_marks_themselves_once_the_host_is_gone() {
    let mut played = two_at_a_range(FAIR, 60);

    is_told(&mut played.host, "fire", 300.0);
    played.milliseconds(1600);

    assert!(marks(&mut played.guest).len() > 400);

    let mut guest = played.guest;

    leaves(&mut played.host);
    is_told(&mut guest, "fire", 300.0);

    for _ in 0..180 {
        played.middle.passes(A_FRAME);
        guest.advance(A_FRAME);
    }

    is_told(&mut guest, "fire", 0.0);

    for _ in 0..60 {
        played.middle.passes(A_FRAME);
        guest.advance(A_FRAME);
    }

    assert!(!guest.world.resource::<Net>().is_joined());
    assert_eq!(marks(&mut guest).len(), MOST_MARKS);
    assert!(left_of_what_fades(&mut guest).is_empty());
}

fn bytes_of_a_second_over(played: &mut Played, seconds: u64) -> usize {
    let first = played.middle.bytes_from_the_host;

    played.milliseconds(seconds * 1000);

    (played.middle.bytes_from_the_host - first) / seconds as usize
}

#[test]
fn a_gun_that_leaves_ten_marks_a_second_is_told_in_little_more_than_a_kilobyte_of_it() {
    let mut played = two_at_a_range(FAIR, 60);

    played.milliseconds(3000);

    let of_nothing = bytes_of_a_second_over(&mut played, 4);

    is_told(&mut played.host, "fire", 10.0);

    let at_ten = bytes_of_a_second_over(&mut played, 6) - of_nothing;

    is_told(&mut played.host, "fire", 100.0);

    let at_a_hundred = bytes_of_a_second_over(&mut played, 6) - of_nothing;

    is_told(&mut played.host, "fire", 10.0);

    let at_ten_as_the_first_go = bytes_of_a_second_over(&mut played, 6) - of_nothing;

    assert_eq!(marks(&mut played.host).len(), MOST_MARKS + 5);
    assert!((500..1500).contains(&at_ten), "{at_ten}");
    assert!(at_ten_as_the_first_go < 1700, "{at_ten_as_the_first_go}");
    assert!(at_a_hundred < 13_000, "{at_a_hundred}");
}
