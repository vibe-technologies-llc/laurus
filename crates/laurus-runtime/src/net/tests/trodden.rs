use glam::DVec3;
use laurus_physics::{Track, Tracks};
use laurus_platform::{Key as Pressed, Press};
use laurus_scene::{Place, Scene};
use laurus_script::{Said, Scripts, Telling, Told};

use super::{
    middle::FOUL,
    played::{A_FRAME, Played, entity, place, presses},
    seeds::over_seeds,
};
use crate::game::Game;

const IN_SNOW: &str = r#"
laurus = "scene"
version = 1

[weather]
lies = 0.1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [4000.0, 1.0, 4000.0]

[entities.ball]
place.at = [0.0, 0.4, 6.0]
solid = { shape = "ball", size = [0.8, 0.8, 0.8] }
body = {}
script.file = "pushes.rhai"

[entities.someone-1]
place = {}
walker = {}
person.is_played = true

[entities.eyes-1]
parent = "someone-1"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.someone-2]
place.at = [-3.0, 0.0, 0.0]
walker = {}
person.player = 2

[entities.eyes-2]
parent = "someone-2"
place.at = [0.0, 1.6, 0.0]
view = {}
"#;
const PUSHES: &str = r#"
fn told(what, with_it) { set_velocity(me, vec(0.0, 0.0, 4.0)); }
"#;
const AS_NEAR_AS_IT_IS_TOLD: f64 = 2.0 / 1024.0;

fn in_snow() -> Game {
    let mut game = Game::default();

    let scene = Scene::read(IN_SNOW, game.registry()).expect("a scene");

    game.world
        .resource_mut::<Scripts>()
        .read("pushes.rhai", PUSHES)
        .expect("a script");
    game.begin(&scene).expect("it begins");
    game
}

fn trodden(game: &Game) -> Vec<Track> {
    game.world.resource::<Tracks>().all().copied().collect()
}

fn is_among(track: &Track, all: &[Track]) -> bool {
    all.iter().any(|other| {
        [(track.from, other.from), (track.to, other.to)]
            .iter()
            .all(|(one, other)| one.distance(*other) < AS_NEAR_AS_IT_IS_TOLD)
            && (track.radius - other.radius).abs() < 1e-3
            && (track.pressed - other.pressed).abs() < 1e-3
    })
}

fn is_pushed(game: &mut Game) {
    let to = entity(game, "ball").expect("known");

    game.world.resource_mut::<Told>().0.push(Telling {
        to,
        what: "pushed".to_owned(),
        with_it: Said::Nothing,
    });
}

fn played_after_a_walk() -> (Played, Vec<Track>) {
    let mut host = in_snow();

    presses(&mut host, Pressed::KeyW, Press::Pressed);

    for _ in 0..240 {
        host.advance(A_FRAME);
    }

    presses(&mut host, Pressed::KeyW, Press::Released);

    for _ in 0..60 {
        host.advance(A_FRAME);
    }

    let before = trodden(&host);
    let mut played = Played::by(host, in_snow(), FOUL);

    played.is_seated();

    (played, before)
}

#[test]
fn who_joins_is_told_of_the_tracks_laid_in_the_snow_before_they_came() {
    over_seeds(8, is_told_of_the_tracks_before);
}

fn is_told_of_the_tracks_before() {
    let (played, before) = played_after_a_walk();
    let there = trodden(&played.guest);

    assert!(before.len() > 5, "{before:?}");

    for track in &before {
        assert!(is_among(track, &there), "{track:?} {there:?}");
    }
}

#[test]
fn a_loose_body_the_host_leads_leaves_the_track_there_that_it_leaves_here_and_no_other() {
    let (mut played, before) = played_after_a_walk();

    is_pushed(&mut played.host);

    assert!(played.until(|played| place(&played.host, "ball").z > 14.0));

    let is_behind_the_ball = trodden(&played.guest)
        .iter()
        .all(|track| track.radius < 0.2 || track.to.z <= place(&played.guest, "ball").z + 0.25);

    assert!(is_behind_the_ball);

    played.frames(600);

    let by_the_ball = |game: &Game| -> Vec<Track> {
        trodden(game)
            .into_iter()
            .filter(|track| track.radius > 0.2)
            .collect()
    };
    let [here, there] = [&played.host, &played.guest].map(by_the_ball);

    assert!(here.len() > 3, "{here:?}");
    assert_eq!(here.len(), there.len(), "{here:?} {there:?}");
    assert!(
        here[..here.len() - 1]
            .iter()
            .all(|track| is_among(track, &there))
    );
    assert!(trodden(&played.guest).len() <= trodden(&played.host).len() + before.len() / 5);
}

#[test]
fn what_treads_too_far_off_to_be_told_there_leaves_tracks_to_be_found() {
    let (mut played, _) = played_after_a_walk();

    let walker = entity(&played.host, "someone-1").expect("known");

    played
        .host
        .world
        .get_mut::<Place>(walker)
        .expect("placed")
        .at = [600.0, 0.0, 0.0];
    played.frames(60);
    presses(&mut played.host, Pressed::KeyW, Press::Pressed);
    played.frames(180);
    presses(&mut played.host, Pressed::KeyW, Press::Released);
    played.frames(60);

    let far_off = |game: &Game| -> Vec<Track> {
        trodden(game)
            .into_iter()
            .filter(|track| track.from.distance(DVec3::X * 600.0) < 50.0)
            .collect()
    };
    let [here, there] = [&played.host, &played.guest].map(far_off);

    assert!(entity(&played.guest, "someone-1").is_none());
    assert!(here.len() > 4, "{here:?}");
    assert!(here.iter().all(|track| is_among(track, &there)));
}
