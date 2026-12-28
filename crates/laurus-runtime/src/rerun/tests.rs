use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
    thread::sleep,
    time::{Duration, Instant, SystemTime},
};

use bevy_ecs::system::{Query, Res};
use glam::DVec3;
use laurus_platform::{Event, Key, Press};
use laurus_scene::{Clock, Id, Known, Name, Place, Scene};

use super::{Happening, Keeper, Stray, looking::Looking, past::Past, run::Bounds};
use crate::{
    choices::BoundAnew,
    course::Makes,
    game::{Bound, Game, Phase, Plugin},
    record::Record,
    saves::Saves,
    scenario::Scenario,
    stage::Folders,
};

const COMES_WITHIN: Duration = Duration::from_secs(60);
const NEEDS_WHAT_IS_NOT_HERE: [&str; 9] = [
    "bistro",
    "bistro-day",
    "bistro-fog",
    "intel-sponza",
    "smash",
    "sponza",
    "sponza-night",
    "valley",
    "valley-night",
];
const END_AS_THEY_WERE_PLAYED: [&str; 35] = [
    "along", "arrival", "campfire", "cape", "cave", "cloths", "court", "dive", "dressed",
    "effects", "fabrics", "figure", "gate", "gels", "lantern", "lens", "looks", "menu", "plates",
    "point", "polished", "roams", "rooms", "satchel", "sketches", "skins", "speaks", "spray",
    "stencils", "struck", "swings", "watch", "weather", "wired", "worked",
];
const FRAMES_OF_A_SAMPLE: u32 = 400;
const SEEN_TO_STAND_ELSEWHERE: f64 = 0.05;
const YARD: &str = r#"laurus = "scene"
version = 1

[entities.floor]
static = {}
place = { at = [0, -0.5, 0] }
solid = { size = [40, 1, 40] }

[entities.wanderer]
place = { at = [0, 0, 3] }
script.file = "wanderer.rhai"

[entities.eyes]
place = { at = [0, 2, 9] }
view = {}
"#;
const WANDERER: &str = r#"let steps = 0;
let far = 0.0;
let marks = [];

fn each_step(seconds) {
    steps += 1;
    far += random() * 0.01;
    me.place.at = vec(far, 0.0, 3.0);

    if steps % 40 == 0 {
        marks.push(steps);
        save("a-place");
        record("farthest", far);
        remove_save("kept");
        set_volume("whole", 0.5);
    }

    if steps == 150 {
        let nothing = find("nobody").place;
    }
}
"#;

const BETWEEN_FOOTINGS: Duration = Duration::from_secs(2);

struct Scratch(PathBuf, laurus_fuzz::Scratch);

struct Playing {
    scenario: Scenario,
    keeper: Keeper,
    frames: u32,
}

impl Scratch {
    fn new() -> Self {
        let scratch = laurus_fuzz::Scratch::named("laurus-rerun");
        let folder = scratch.folder().to_path_buf();

        Self(folder, scratch)
    }

    fn folders(&self) -> Folders {
        Folders {
            sources: self.1.path("sources"),
            library: self.1.path("library"),
            settings: self.1.path("settings"),
            saves: self.1.path("saves"),
            upscalers: self.1.path("data"),
            packs: self.1.path("packs"),
        }
    }
}

fn makes() -> Makes {
    Makes::from(|| Ok(Game::default()))
}

fn samples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes")
}

impl Playing {
    fn of(path: &Path, scratch: &Scratch, game: Game) -> Self {
        let folders = scratch.folders();
        let scenario = Scenario::open_undrawn(path, &folders, None, game).expect("a scene");
        let mut keeper = Keeper::begin()
            .expect("a keeper")
            .footed_every(BETWEEN_FOOTINGS);

        keeper.follows_another_game(scenario.whence(path, &folders), None);

        Self {
            scenario,
            keeper,
            frames: 0,
        }
    }

    fn goes_on_for(&mut self, frames: u32) {
        for _ in 0..frames {
            let key = |key, press| Event::Key { key, press };
            let events = match self.frames % 97 {
                5 => vec![key(Key::KeyW, Press::Pressed)],
                60 => vec![key(Key::KeyW, Press::Released)],

                70 => vec![
                    key(Key::Space, Press::Pressed),
                    key(Key::Space, Press::Released),
                ],

                _ => Vec::new(),
            };
            let passed = Duration::from_micros(5000 + u64::from(self.frames) * 7919 % 21_000);

            self.keeper.before_a_frame(&mut self.scenario.game, passed);
            self.scenario.advance(passed, &events);
            self.keeper.after_a_frame(&mut self.scenario.game);
            self.frames += 1;
        }
    }

    fn looked_back_on_from(&mut self, stretch: usize) -> Past {
        self.keeper.stands_still(&mut self.scenario.game);

        let run = self.keeper.run();
        let from = &run.stretches[stretch];
        let mut past = Past::begun(&from.footing, from.first, &makes()).expect("a moment");

        while past.is_led_on_by(run.shot(past.frame() + 1)) {}

        past
    }
}

fn strayed_farthest(played: &Scene, past: &Scene) -> f64 {
    let place = |scene: &Scene, id: &Id| {
        let written = scene.entities.get(id)?.part::<Place>()?;

        Some(DVec3::from(written.at))
    };

    played
        .entities
        .keys()
        .filter_map(|id| Some(place(played, id)?.distance(place(past, id)?)))
        .fold(0.0, f64::max)
}

fn played_again(name: &str, scratch: &Scratch) -> (Playing, Past) {
    let path = samples().join(name).with_extension("toml");
    let mut playing = Playing::of(&path, scratch, Game::default());

    playing.goes_on_for(FRAMES_OF_A_SAMPLE);

    let past = playing.looked_back_on_from(1);

    (playing, past)
}

fn end_as_they_were_played(share: usize) {
    let scratch = Scratch::new();

    for name in END_AS_THEY_WERE_PLAYED.iter().skip(share).step_by(4) {
        let (mut playing, mut past) = played_again(name, &scratch);

        assert_eq!(
            past.scenario.snapshot(),
            playing.scenario.snapshot(),
            "{name}"
        );
        assert_eq!(past.strayed(), None, "{name}");
    }
}

#[test]
fn a_first_quarter_of_the_samples_ends_as_played_when_gone_through_from_the_middle() {
    end_as_they_were_played(0);
}

#[test]
fn a_second_quarter_of_the_samples_ends_as_played_when_gone_through_from_the_middle() {
    end_as_they_were_played(1);
}

#[test]
fn a_third_quarter_of_the_samples_ends_as_played_when_gone_through_from_the_middle() {
    end_as_they_were_played(2);
}

#[test]
fn a_last_quarter_of_the_samples_ends_as_played_when_gone_through_from_the_middle() {
    end_as_they_were_played(3);
}

fn others() -> Vec<String> {
    let mut all: Vec<String> = fs::read_dir(samples())
        .expect("the samples")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "toml")
        })
        .filter_map(|path| Some(path.file_stem()?.to_str()?.to_owned()))
        .filter(|name| {
            let name = name.as_str();

            !NEEDS_WHAT_IS_NOT_HERE.contains(&name) && !END_AS_THEY_WERE_PLAYED.contains(&name)
        })
        .collect();

    all.sort();
    all
}

fn say_so_where_they_stray(share: usize) {
    let scratch = Scratch::new();

    for name in others().iter().skip(share).step_by(2) {
        let (mut playing, mut past) = played_again(name, &scratch);

        let strayed = strayed_farthest(&playing.scenario.snapshot(), &past.scenario.snapshot());

        assert!(
            strayed < SEEN_TO_STAND_ELSEWHERE || past.strayed().is_some(),
            "{name} strays by {strayed} m and says nothing"
        );
    }
}

#[test]
fn half_of_the_other_samples_say_so_where_they_stray() {
    say_so_where_they_stray(0);
}

#[test]
fn the_other_half_of_the_other_samples_say_so_where_they_stray() {
    say_so_where_they_stray(1);
}

fn a_yard(scratch: &Scratch) -> PathBuf {
    let path = scratch.0.join("yard/yard.toml");

    fs::create_dir_all(scratch.0.join("yard")).expect("a folder");
    fs::write(&path, YARD).expect("a scene");
    fs::write(scratch.0.join("yard/wanderer.rhai"), WANDERER).expect("a script");

    path
}

struct Looked {
    playing: Playing,
    looking: Looking,
}

impl Looked {
    fn at_a_yard(scratch: &Scratch, frames: u32) -> Self {
        let mut playing = Playing::of(&a_yard(scratch), scratch, Game::default());

        playing.goes_on_for(frames);
        playing.keeper.stands_still(&mut playing.scenario.game);

        let gone = strayed_farthest(
            &playing.scenario.snapshot(),
            &Scene::read(YARD, playing.scenario.game.registry()).expect("a scene"),
        );

        assert!(gone > 0.1, "the script moved the wanderer by {gone} m");

        Self {
            playing,
            looking: Looking::begin(makes()).expect("a thread"),
        }
    }

    fn goes_to(&mut self, frame: u64) {
        self.looking.goes_to(&self.playing.keeper, frame);
    }

    fn waits(&mut self) {
        self.looking
            .waits_until_there(&mut self.playing.scenario.game, &self.playing.keeper);
    }

    fn steps_taken(&self) -> u64 {
        self.playing.scenario.game.world.resource::<Clock>().steps
    }

    fn steps_at(&self, frame: u64) -> u64 {
        self.playing
            .keeper
            .moment(frame)
            .expect("a moment kept")
            .steps
    }

    fn is_at(&self, frame: u64) {
        assert_eq!(self.looking.frame(), Some(frame));
        assert_eq!(self.looking.strayed(), None);
        assert_eq!(self.steps_taken(), self.steps_at(frame));
    }
}

#[test]
fn one_goes_to_a_moment_back_and_forth_and_no_farther_back_than_is_kept() {
    let scratch = Scratch::new();
    let mut looked = Looked::at_a_yard(&scratch, 400);

    for frame in [250, 260, 390, 40, 41, 399, 0] {
        looked.goes_to(frame);
        looked.waits();
        looked.is_at(frame);
    }

    looked.playing.keeper = looked.playing.keeper.within(Bounds {
        time: Duration::from_secs(4),
        bytes: usize::MAX,
    });

    assert!(looked.looking.comes_back(&mut looked.playing.scenario.game));

    looked.playing.goes_on_for(60);

    let first = *looked.playing.keeper.frames().expect("a run").start();

    assert!(first > 0);

    looked.goes_to(3);
    looked.waits();

    assert_eq!(looked.looking.frame(), Some(first));
}

#[test]
fn of_two_wishes_the_newest_is_the_one_that_is_shown() {
    let scratch = Scratch::new();
    let mut looked = Looked::at_a_yard(&scratch, 400);

    looked.goes_to(390);
    looked.goes_to(120);
    looked.waits();
    looked.is_at(120);

    looked.goes_to(130);
    looked.goes_to(60);
    looked.waits();
    looked.is_at(60);

    looked.goes_to(300);
    looked.goes_to(61);
    looked.waits();
    looked.is_at(61);
}

#[test]
fn a_moment_wished_for_again_at_every_frame_is_come_to_all_the_same() {
    let scratch = Scratch::new();
    let mut looked = Looked::at_a_yard(&scratch, 400);
    let began = Instant::now();

    while looked.looking.frame() != Some(250) {
        assert!(began.elapsed() < COMES_WITHIN, "it never comes");

        looked.goes_to(250);
        sleep(Duration::from_millis(2));
        looked.looking.follows(
            &mut looked.playing.scenario.game,
            &looked.playing.keeper,
            Duration::from_millis(8),
        );
        sleep(Duration::from_millis(5));
    }

    looked.is_at(250);
}

#[test]
fn a_game_looked_back_on_goes_on_as_one_never_looked_back_on() {
    let scratch = Scratch::new();
    let mut looked = Looked::at_a_yard(&scratch, 300);
    let mut other = Looked::at_a_yard(&scratch, 300).playing;

    looked.goes_to(100);
    looked.waits();
    looked.goes_to(110);
    looked.waits();

    assert!(looked.looking.comes_back(&mut looked.playing.scenario.game));

    looked.playing.goes_on_for(200);
    other.goes_on_for(200);

    assert_eq!(
        looked.playing.scenario.snapshot(),
        other.scenario.snapshot()
    );
}

#[test]
fn a_game_whose_run_is_kept_goes_as_one_whose_is_not() {
    let scratch = Scratch::new();

    for name in ["heads-up", "wreck"] {
        let path = samples().join(name).with_extension("toml");
        let mut kept = Playing::of(&path, &scratch, Game::default());
        let mut other = Playing::of(&path, &scratch, Game::default());

        other.keeper = Keeper::begin().expect("a keeper");
        kept.goes_on_for(300);
        other.goes_on_for(300);

        assert_eq!(
            kept.scenario.snapshot(),
            other.scenario.snapshot(),
            "{name}"
        );
    }
}

fn files_under(folder: &Path) -> BTreeMap<PathBuf, (u64, SystemTime)> {
    let mut found = BTreeMap::new();
    let mut left = vec![folder.to_owned()];

    while let Some(folder) = left.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let told = entry.metadata().expect("a file");

            if told.is_dir() {
                left.push(entry.path());
            } else {
                found.insert(entry.path(), (told.len(), told.modified().expect("a time")));
            }
        }
    }

    found
}

#[test]
fn looking_back_writes_and_takes_away_no_file() {
    let scratch = Scratch::new();
    let path = a_yard(&scratch);
    let folders = scratch.folders();

    let mut game = Game::default();
    let saves = Saves::of_the_game_of(&path, None, &folders.saves);
    let kept = saves.path(&Id::new("kept").expect("an id"));

    fs::create_dir_all(saves.folder()).expect("a folder");
    game.world.insert_resource(saves);
    game.world
        .insert_resource(Record::of_the_game_of(&path, None, &folders.saves));

    let mut playing = Playing::of(&path, &scratch, game);

    playing.goes_on_for(300);
    playing
        .scenario
        .game
        .world
        .resource::<Record>()
        .waits_until_written();
    fs::write(&kept, "a save").expect("a save");

    let before = files_under(&scratch.0);
    let mut looked = Looked {
        playing,
        looking: Looking::begin(makes()).expect("a thread"),
    };

    for frame in [10, 299] {
        looked.goes_to(frame);
        looked.waits();
        looked.is_at(frame);
    }

    assert!(kept.is_file());
    assert_eq!(files_under(&scratch.0), before);
}

#[test]
fn a_run_is_kept_within_its_time_and_its_memory() {
    let scratch = Scratch::new();
    let mut playing = Playing::of(&a_yard(&scratch), &scratch, Game::default());
    let time = Duration::from_secs(10);

    playing.keeper = playing.keeper.within(Bounds {
        time,
        bytes: usize::MAX,
    });
    playing.goes_on_for(2000);

    let frames = playing.keeper.frames().expect("a run");
    let in_ten_seconds = playing.keeper.bytes_kept();

    assert!(playing.keeper.time_kept() <= time + Duration::from_secs(1));
    assert!(playing.keeper.time_kept() > time / 2);
    assert!(*frames.start() > 0);
    assert_eq!(*frames.end(), 2000);
    assert!(
        playing
            .keeper
            .happened()
            .iter()
            .all(|happened| happened.frame >= *frames.start())
    );

    playing.keeper = playing.keeper.within(Bounds {
        time,
        bytes: in_ten_seconds / 2,
    });
    playing.goes_on_for(300);

    assert!(playing.keeper.bytes_kept() <= in_ten_seconds / 2 + in_ten_seconds / 8);
    assert!(playing.keeper.frames().is_some());
}

#[test]
fn what_a_script_did_wrong_is_noted_at_its_moment() {
    let scratch = Scratch::new();
    let looked = Looked::at_a_yard(&scratch, 300);

    let failed: Vec<u64> = looked
        .playing
        .keeper
        .happened()
        .iter()
        .filter(|happened| matches!(happened.what, Happening::ScriptFailed { .. }))
        .map(|happened| happened.frame)
        .collect();

    assert_eq!(failed.len(), 1);
    assert!(looked.steps_at(failed[0]) >= 150);
    assert!(looked.steps_at(failed[0] - 1) < 150);
}

struct ReadsAClock;

fn is_put_by_a_clock(clock: Res<'_, Clock>, mut places: Query<'_, '_, (&Id, &mut Place)>) {
    static TIMES: AtomicU32 = AtomicU32::new(0);

    let times = TIMES.fetch_add(1, Ordering::Relaxed);

    for (id, mut place) in &mut places {
        if id.as_str() == "eyes" && clock.steps > 0 {
            place.at[1] = f64::from(times) * 0.001;
        }
    }
}

impl Plugin for ReadsAClock {
    fn plugged(&self, into: &mut Game) -> crate::error::Result<()> {
        into.every_frame(Phase::Think, is_put_by_a_clock);

        Ok(())
    }
}

#[test]
fn a_run_that_strays_from_what_was_says_what_strays_first() {
    let scratch = Scratch::new();
    let game = || Game::with(&[&ReadsAClock]);

    let mut playing = Playing::of(&a_yard(&scratch), &scratch, game().expect("a game"));

    playing.goes_on_for(300);
    playing.keeper.stands_still(&mut playing.scenario.game);

    let mut looked = Looked {
        playing,
        looking: Looking::begin(Makes::from(game)).expect("a thread"),
    };

    looked.goes_to(300);
    looked.waits();

    let strayed = looked.looking.strayed().expect("it strays");

    assert!(
        matches!(&strayed.how, Stray::StandsElsewhere { id, .. } if id.as_str() == "eyes"),
        "{}",
        strayed.how
    );
    assert!(strayed.frame <= 300);
}

#[test]
fn a_change_from_outside_is_never_gone_through_as_if_it_had_been_played() {
    let scratch = Scratch::new();
    let mut looked = Looked::at_a_yard(&scratch, 200);

    let eyes = looked
        .playing
        .scenario
        .game
        .world
        .resource::<Known>()
        .entity(&Id::new("eyes").expect("an id"))
        .expect("it is there");

    looked
        .playing
        .scenario
        .game
        .world
        .get_mut::<Place>(eyes)
        .expect("a place")
        .at[1] = 7.0;
    looked.playing.keeper.is_changed_from_outside();
    looked.playing.goes_on_for(300);
    looked
        .playing
        .keeper
        .stands_still(&mut looked.playing.scenario.game);

    let last = *looked.playing.keeper.frames().expect("a run").end();

    for frame in [150, last - 1] {
        looked.goes_to(frame);
        looked.waits();
        looked.is_at(frame);
    }
}

const LISTENING_YARD: &str = r#"laurus = "scene"
version = 1

[entities.asker]
script.file = "asker.rhai"
"#;

const ASKER: &str = r#"fn begins() {
    asks("go", "KeyG");
    asks("take", "KeyT");
    asks("jump", "KeyJ");
    asks("duck", "KeyC");
}

fn each_frame(seconds) {
    if pressed("go") { bind("scripted/jump"); }
    if pressed("take") { settle_clash("take"); }
}

fn told(what, with_it) {
    me.name += `|${what}`;
}
"#;

const FRAMES_LISTENED_FOR: u32 = 260;

fn name_of_the_asker(game: &Game) -> String {
    let world = &game.world;
    let asker = world
        .resource::<Known>()
        .entity(&Id::new("asker").expect("an id"))
        .expect("the asker");

    world
        .get::<Name>(asker)
        .map(|name| name.0.clone())
        .unwrap_or_default()
}

impl Playing {
    fn hears_for(&mut self, events: &[Event], frames: u32) {
        let passed = Duration::from_millis(16);

        for frame in 0..frames {
            let events = if frame == 0 { events } else { &[] };

            self.keeper.before_a_frame(&mut self.scenario.game, passed);
            self.scenario.advance(passed, events);
            self.keeper.after_a_frame(&mut self.scenario.game);
            self.frames += 1;
        }
    }

    fn taps(&mut self, key: Key, frames: u32) {
        for press in [Press::Pressed, Press::Released] {
            self.hears_for(&[Event::Key { key, press }], 1);
        }

        self.hears_for(&[], frames);
    }
}

#[test]
fn a_rerun_from_a_footing_taken_while_listening_hears_the_binding_once() {
    for (presses, told) in [
        (vec![Key::KeyK], "|bound"),
        (vec![Key::KeyC, Key::KeyT], "|binding clashes|bound"),
    ] {
        let scratch = Scratch::new();
        let path = scratch.0.join("asks/asks.toml");

        fs::create_dir_all(scratch.0.join("asks")).expect("a folder");
        fs::write(&path, LISTENING_YARD).expect("a scene");
        fs::write(scratch.0.join("asks/asker.rhai"), ASKER).expect("a script");

        let mut playing = Playing::of(&path, &scratch, Game::default());

        playing.hears_for(&[], 2);
        playing.taps(Key::KeyG, FRAMES_LISTENED_FOR);

        let asked_by = u64::from(playing.frames - FRAMES_LISTENED_FOR);

        for key in presses {
            playing.taps(key, FRAMES_LISTENED_FOR);
        }

        playing.keeper.stands_still(&mut playing.scenario.game);

        let stretch = playing
            .keeper
            .run()
            .stretches
            .iter()
            .position(|stretch| {
                stretch.first > asked_by
                    && stretch.first < asked_by + u64::from(FRAMES_LISTENED_FOR)
            })
            .expect("a footing while listening");
        let past = playing.looked_back_on_from(stretch);

        assert_eq!(name_of_the_asker(&playing.scenario.game), told);
        assert_eq!(name_of_the_asker(&past.scenario.game), told);
        assert_eq!(past.strayed(), None);
        assert!(!past.scenario.game.world.resource::<BoundAnew>().0);
        assert_eq!(
            past.scenario.game.world.resource::<Bound>().0.changes(),
            playing.scenario.game.world.resource::<Bound>().0.changes()
        );
    }
}
