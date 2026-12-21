use std::{collections::BTreeMap, time::Duration};

use bevy_ecs::entity::Entity;
use laurus_scene::{Clock, Flipbook, Id, Known, Scene, Sprite, Written};
use laurus_script::{Faults, Script, Scripts};

use crate::game::Game;

const WALKS_AND_JUMPS: &str = "walk 0-7 12\njump 8-10 12 once\n";
const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60);
const PLAYED_FOR: Duration = Duration::from_secs(3);
const FILE: &str = "figure.rhai";
const LANDS_AND_WALKS: &str = r#"
fn each_step(seconds) {
    if !me.flipbook.plays {
        me.sprite.layer = frame_of(me);
        play_frames(me, "walk");
    }
}
"#;

fn a_figure(clip: &str, next: &str) -> (Sprite, Flipbook) {
    (
        Sprite {
            picture: "figure.png".to_owned(),
            columns: 4,
            rows: 3,
            ..Sprite::default()
        },
        Flipbook {
            clips: WALKS_AND_JUMPS.to_owned(),
            clip: clip.to_owned(),
            next: next.to_owned(),
            ..Flipbook::default()
        },
    )
}

fn shown(game: &Game, figure: Entity) -> (u32, u32, bool) {
    let sprite = game.world.get::<Sprite>(figure).expect("a sprite");
    let flipbook = game.world.get::<Flipbook>(figure).expect("a flipbook");

    (sprite.frame, flipbook.seconds.to_bits(), flipbook.plays)
}

fn steps_of(game: &Game) -> u64 {
    game.world.resource::<Clock>().steps
}

fn walked_by_frames_of(frame: Duration) -> BTreeMap<u64, (u32, u32, bool)> {
    let mut game = Game::default();

    let figure = game.world.spawn(a_figure("walk", "")).id();
    let mut seen = BTreeMap::new();
    let mut passed = Duration::ZERO;

    while passed < PLAYED_FOR {
        game.advance(frame);
        passed += frame;
        seen.insert(steps_of(&game), shown(&game, figure));
    }

    seen
}

#[test]
fn a_clip_goes_on_at_its_rate_by_the_step_however_long_the_frames_are() {
    let slow = walked_by_frames_of(Duration::from_nanos(1_000_000_000 / 30));
    let fast = walked_by_frames_of(Duration::from_nanos(1_000_000_000 / 144));

    let frame_at = |steps: u64| slow.get(&steps).expect("a step").0;
    let both: Vec<u64> = slow
        .keys()
        .filter(|steps| fast.contains_key(steps))
        .copied()
        .collect();

    assert!(both.len() > 60, "{}", both.len());
    assert!(both.iter().all(|steps| slow[steps] == fast[steps]));
    assert_eq!(frame_at(4), 0);
    assert_eq!(frame_at(6), 1);
    assert_eq!(frame_at(30), 6);
    assert_eq!(frame_at(60), 4);
    assert_eq!(frame_at(120), 0);
}

#[test]
fn a_clip_played_from_a_tape_goes_as_it_went() {
    let mut game = Game::default();

    let figure = game.world.spawn(a_figure("walk", "")).id();
    let mut seen = Vec::new();

    game.record();

    for at in 0..200_u32 {
        game.advance(A_SIXTIETH.mul_f32(0.3 + (at % 7) as f32 * 0.4));
        seen.push(shown(&game, figure));
    }

    let tape = game.recorded();
    let mut again = Game::default();

    let figure = again.world.spawn(a_figure("walk", "")).id();
    let replayed: Vec<_> = tape
        .iter()
        .map(|taped| {
            again.replay(taped);

            shown(&again, figure)
        })
        .collect();

    assert_eq!(replayed, seen);
}

#[test]
fn a_clip_played_once_stops_on_its_last_frame_or_goes_on_with_the_next() {
    let mut game = Game::default();

    let stops = game.world.spawn(a_figure("jump", "")).id();
    let walks_on = game.world.spawn(a_figure("jump", "walk")).id();

    for _ in 0..14 {
        game.advance(A_SIXTIETH);
    }

    let midway = shown(&game, stops);

    for _ in 0..30 {
        game.advance(A_SIXTIETH);
    }

    let stopped = shown(&game, stops);
    let walking = game.world.get::<Flipbook>(walks_on).expect("a flipbook");

    assert_eq!((midway.0, midway.2), (10, true));
    assert_eq!((stopped.0, stopped.2), (10, false));
    assert!((f32::from_bits(stopped.1) - 0.25).abs() < 1e-6);
    assert_eq!((walking.clip.as_str(), walking.plays), ("walk", true));
    assert!(
        game.world
            .get::<Sprite>(walks_on)
            .is_some_and(|sprite| sprite.frame <= 7)
    );
}

#[test]
fn another_clip_begins_at_its_start_unless_its_seconds_are_set_with_it() {
    let mut game = Game::default();

    let figure = game.world.spawn(a_figure("walk", "")).id();

    for _ in 0..20 {
        game.advance(A_SIXTIETH);
    }

    game.world
        .get_mut::<Flipbook>(figure)
        .expect("a flipbook")
        .clip = "jump".to_owned();
    game.advance(Duration::ZERO);

    let from_its_start = shown(&game, figure);

    let mut flipbook = game.world.get_mut::<Flipbook>(figure).expect("a flipbook");

    flipbook.clip = "walk".to_owned();
    flipbook.seconds = 0.5;
    game.advance(Duration::ZERO);

    let where_it_was_sent = shown(&game, figure);

    assert_eq!(from_its_start.0, 8);
    assert_eq!(f32::from_bits(from_its_start.1), 0.0);
    assert_eq!(where_it_was_sent.0, 6);
}

#[test]
fn a_script_hears_a_clip_end_reads_its_frame_and_plays_another() {
    let mut game = Game::default();
    let id = Id::new("figure").expect("an id");
    let (sprite, flipbook) = a_figure("jump", "");

    let scene = Scene {
        entities: [(
            id.clone(),
            Written::default()
                .with(&sprite)
                .with(&flipbook)
                .with(&Script {
                    file: FILE.to_owned(),
                    ..Script::default()
                }),
        )]
        .into(),
        ..Scene::default()
    };

    game.world
        .resource_mut::<Scripts>()
        .read(FILE, LANDS_AND_WALKS)
        .expect("a script");
    game.begin(&scene).expect("a scene");

    for _ in 0..30 {
        game.advance(A_SIXTIETH);
    }

    let figure = game
        .world
        .resource::<Known>()
        .entity(&id)
        .expect("a figure");
    let sprite = game.world.get::<Sprite>(figure).expect("a sprite");
    let flipbook = game.world.get::<Flipbook>(figure).expect("a flipbook");

    assert!(
        game.world.resource::<Faults>().0.is_empty(),
        "{:?}",
        game.world.resource::<Faults>().0
    );
    assert_eq!(sprite.layer, 10);
    assert_eq!((flipbook.clip.as_str(), flipbook.plays), ("walk", true));
    assert!(sprite.frame <= 7);
}
