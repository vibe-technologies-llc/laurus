use std::{collections::BTreeMap, time::Duration};

use bevy_ecs::entity::Entity;
use laurus_interface::Words;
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

const HEARS: &str = r#"
fn told(what, with_it) {
    let notes = find("notes");
    notes.words.says += what + " ";
}

fn finishes(clip, sprite) {
    let notes = find("notes");
    notes.words.says += "done:" + clip + " ";
}
"#;
const THIRTIETH: Duration = Duration::from_nanos(1_000_000_000 / 30);
const A_HUNDRED_AND_FORTY_FOURTH: Duration = Duration::from_nanos(1_000_000_000 / 144);

struct Heard {
    game: Game,
    figure: Entity,
    holder: Entity,
}

fn named(name: &str) -> Id {
    Id::new(name).expect("an id")
}

fn heard_of(clips: &str, clip: &str, next: &str) -> Heard {
    let mut game = Game::default();

    let (sprite, mut flipbook) = a_figure(clip, next);

    flipbook.clips = clips.to_owned();

    let mut figure = Written::default().with(&sprite).with(&flipbook);

    figure.parent = Some(named("holder"));

    let scene = Scene {
        entities: [
            (
                named("holder"),
                Written::default().with(&Script {
                    file: FILE.to_owned(),
                    ..Script::default()
                }),
            ),
            (named("figure"), figure),
            (named("notes"), Written::default().with(&Words::default())),
        ]
        .into(),
        ..Scene::default()
    };

    game.world
        .resource_mut::<Scripts>()
        .read(FILE, HEARS)
        .expect("a script");
    game.begin(&scene).expect("a scene");

    let known = game.world.resource::<Known>();
    let figure = known.entity(&named("figure")).expect("a figure");
    let holder = known.entity(&named("holder")).expect("a holder");

    Heard {
        game,
        figure,
        holder,
    }
}

impl Heard {
    fn says(&self) -> String {
        let notes = self
            .game
            .world
            .resource::<Known>()
            .entity(&named("notes"))
            .expect("notes");

        self.game
            .world
            .get::<Words>(notes)
            .expect("words")
            .says
            .clone()
    }

    fn goes_for(&mut self, frames: u32, frame: Duration) {
        for _ in 0..frames {
            self.game.advance(frame);
        }

        assert!(
            self.game.world.resource::<Faults>().0.is_empty(),
            "{:?}",
            self.game.world.resource::<Faults>().0
        );
    }

    fn restarts(&mut self, clip: &str) {
        let mut flipbook = self
            .game
            .world
            .get_mut::<Flipbook>(self.figure)
            .expect("a flipbook");

        flipbook.clip = clip.to_owned();
        flipbook.seconds = 0.0;
        flipbook.plays = true;
    }
}

fn said_by_the_step(clips: &str, clip: &str, frame: Duration) -> BTreeMap<u64, String> {
    let mut heard = heard_of(clips, clip, "");
    let mut seen = BTreeMap::new();
    let mut passed = Duration::ZERO;

    while passed < PLAYED_FOR {
        heard.goes_for(1, frame);
        passed += frame;
        seen.insert(steps_of(&heard.game), heard.says());
    }

    seen
}

fn words_of(said: &str, word: &str) -> usize {
    said.split_whitespace().filter(|one| *one == word).count()
}

#[test]
fn words_are_told_once_each_time_round_however_long_the_frames_are() {
    let clips = "walk 0-3 12 foot@1 foot@3\n";
    let slow = said_by_the_step(clips, "walk", THIRTIETH);
    let fast = said_by_the_step(clips, "walk", A_HUNDRED_AND_FORTY_FOURTH);

    let both: Vec<u64> = slow
        .keys()
        .filter(|steps| fast.contains_key(steps))
        .copied()
        .collect();

    assert!(both.len() > 60, "{}", both.len());
    assert!(both.iter().all(|steps| slow[steps] == fast[steps]));
    assert_eq!(words_of(&slow[&120], "foot"), 12);
}

#[test]
fn a_clip_that_passes_many_frames_a_step_tells_every_word_of_them_once() {
    let mut heard = heard_of("whirr 0-3 600 a@0 b@2\n", "whirr", "");

    heard.goes_for(6, A_SIXTIETH);

    let reached = 10 * steps_of(&heard.game) as usize;

    assert_eq!(words_of(&heard.says(), "a"), reached / 4 + 1);
    assert_eq!(words_of(&heard.says(), "b"), (reached + 2) / 4);
}

#[test]
fn a_clip_done_says_so_once_after_its_words_and_before_the_next_begins() {
    let mut heard = heard_of(
        "swing 3-5 12 once a@3 hit@4\nrest 6-7 12 z@6\n",
        "swing",
        "rest",
    );

    heard.goes_for(40, A_SIXTIETH);

    let said = heard.says();

    assert!(said.starts_with("a hit done:swing z "), "{said}");
    assert_eq!(words_of(&said, "done:swing"), 1);
    assert_eq!(words_of(&said, "done:rest"), 0);
}

#[test]
fn a_clip_that_stops_or_runs_backwards_says_it_is_done_once_and_a_looping_one_never() {
    let mut backwards = heard_of("down 2-0 12 once last@0\n", "down", "");
    let mut looping = heard_of("walk 0-1 12\n", "walk", "");

    backwards.goes_for(60, A_SIXTIETH);
    looping.goes_for(60, A_SIXTIETH);
    backwards
        .game
        .world
        .get_mut::<Flipbook>(backwards.figure)
        .expect("a flipbook")
        .plays = true;
    backwards.goes_for(20, A_SIXTIETH);

    assert_eq!(backwards.says(), "last done:down ");
    assert_eq!(looping.says(), "");
}

#[test]
fn a_clip_replaced_says_nothing_and_one_started_anew_tells_its_first_words_again() {
    let mut heard = heard_of("swing 0-5 12 once go@0 late@5\nrest 6-7 12\n", "swing", "");

    heard.goes_for(10, A_SIXTIETH);
    heard.restarts("swing");
    heard.goes_for(2, A_SIXTIETH);
    heard.restarts("rest");
    heard.goes_for(60, A_SIXTIETH);

    assert_eq!(heard.says(), "go go ");
}

#[test]
fn seconds_set_midway_tell_nothing_of_the_frames_jumped_over() {
    let mut heard = heard_of("walk 0-9 12 a@0 b@3 c@8\n", "walk", "");

    heard.goes_for(1, A_SIXTIETH);
    heard
        .game
        .world
        .get_mut::<Flipbook>(heard.figure)
        .expect("a flipbook")
        .seconds = 6.0 / 12.0;
    heard.goes_for(15, A_SIXTIETH);

    assert_eq!(heard.says(), "a c ");
}

#[test]
fn nothing_is_told_while_the_world_stands_still() {
    let mut heard = heard_of("walk 0-1 12 a@0 a@1\n", "walk", "");

    for _ in 0..30 {
        heard.game.stand();
    }

    assert_eq!(heard.says(), "");
    assert!(heard.game.world.get::<Sprite>(heard.figure).is_some());
    assert!(heard.game.world.get_entity(heard.holder).is_ok());
}
