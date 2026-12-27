use std::{
    collections::BTreeMap,
    env, fs,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{sleep, spawn},
    time::{Duration, Instant},
};

use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_audio::{Desk, Ears, Mixer, RATE, desk_and_mixer};
use laurus_fuzz::Scratch;
use laurus_physics::{Barrier, Forms, Sounds as Stuff, Traced};
use laurus_render::{Gpu, Validation, World};
use laurus_scene::{Clock, Model, Place, Standing};
use laurus_video::{Film, Handover, Screen, Unfit};

use super::{Developing, Films, LeftToTheProcessor, Playhead, Shows, Video, state_of};
use crate::{
    game::Game,
    music::Playing,
    roots::Roots,
    sound::{
        Sounds, recorded_at,
        told::{Telling, WhyNot},
    },
    stage::hears_what_plays,
    voices::tests::{a_tone, asked, hertz},
    watch::Watcher,
};

const GPU: &str = "LAURUS_GPU";
const SKIPPED: &str = "skip";
const FILM: &[u8] = include_bytes!("../../../laurus-video/tests/opus.webm");
const EARS: Ears = Ears {
    at: DVec3::ZERO,
    ahead: Vec3::NEG_Z,
    up: Vec3::Y,
};
const A_FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);
const A_FRAME_OF_THE_FILM: f64 = 1.0 / 24.0;
const A_TURN_OF_THE_DECODER: Duration = Duration::from_millis(5);
const WAITS_AT_MOST: Duration = Duration::from_secs(20);
const IN_GERMAN: f64 = 700.0;
const IN_FRENCH: f64 = 1500.0;
const ROLLS_ON_FOR: Duration = Duration::from_millis(60);

struct Bench {
    folder: PathBuf,
    _scratch: Scratch,
    game: Game,
    world: World,
    films: Films,
    desk: Desk,
    mixer: Mixer,
    video: Entity,
}

impl Bench {
    fn new(named: &str) -> Option<Self> {
        if env::var(GPU).as_deref() == Ok(SKIPPED) {
            return None;
        }

        let scratch = Scratch::named(&format!("laurus-films-{named}"));
        let folder = scratch.folder().to_path_buf();

        scratch.write("cut.webm", FILM);

        let gpu = Gpu::without_a_window(c"films", Validation::Off)
            .expect("a device")
            .compiling_once_used();
        let roots = Roots::of(&folder.join("scene.toml"), None, &folder);
        let mut game = Game::default();
        let (desk, mixer) = desk_and_mixer();

        let video = game
            .world
            .spawn(Video {
                file: "cut.webm".to_owned(),
                ..Video::default()
            })
            .id();

        Some(Self {
            folder,
            _scratch: scratch,
            world: World::new(&gpu).expect("a world"),
            films: Films::within(roots, &gpu),
            game,
            desk,
            mixer,
            video,
        })
    }

    fn catches_up(&mut self) {
        let began = Instant::now();

        while began.elapsed() < WAITS_AT_MOST {
            self.follows(0.0);

            let seconds = self.playhead().seconds;

            if self
                .shown()
                .is_none_or(|shown| seconds - shown < A_FRAME_OF_THE_FILM)
            {
                return;
            }

            sleep(A_TURN_OF_THE_DECODER);
        }
    }

    fn follows(&mut self, passed: f64) {
        self.films.follow(
            &mut self.game.world,
            &mut self.world,
            Duration::from_secs_f64(passed),
            Shows::AsTheWorldSays,
        );
    }

    fn hears(&mut self, seconds: f64) -> Vec<f32> {
        let channels = self.mixer.bytes_of_a_frame() / size_of::<f32>();
        let frames = (seconds * f64::from(RATE)) as usize;

        self.films.hear(
            &mut self.game.world,
            Some(&mut self.desk),
            (&EARS, 1.0),
            &[],
            None,
        );

        let mut samples = vec![0.0; frames * channels];

        self.mixer.fill(&mut samples);
        self.films.hear(
            &mut self.game.world,
            Some(&mut self.desk),
            (&EARS, 1.0),
            &[],
            None,
        );

        samples.chunks(channels).map(|frame| frame[0]).collect()
    }

    fn playhead(&self) -> Playhead {
        self.game
            .world
            .get::<Playhead>(self.video)
            .copied()
            .unwrap_or_default()
    }

    fn shown(&self) -> Option<f64> {
        self.films.playing.get(&self.video)?.rolling.shown()
    }

    fn state(&self) -> &'static str {
        let video = self.game.world.get::<Video>(self.video).expect("a video");

        state_of(&self.game.world, self.video, video)
    }

    fn follows_until_it_stops_playing(&mut self, a_step: f64) {
        let began = Instant::now();

        while self.video().plays && began.elapsed() < WAITS_AT_MOST {
            self.follows(a_step);
            self.hears(a_step);
            sleep(A_TURN_OF_THE_DECODER);
        }
    }

    fn follows_until_all_is_here(&mut self) {
        self.films.follow_until_all_is_here(
            &mut self.game.world,
            &mut self.world,
            Shows::AsTheWorldSays,
        );
    }

    fn video(&mut self) -> bevy_ecs::world::Mut<'_, Video> {
        self.game
            .world
            .get_mut::<Video>(self.video)
            .expect("a video")
    }
}

fn is_within_a_block_of(found: f64, wanted: f64) -> bool {
    (found - wanted).abs() < 2.0 * 64.0 / f64::from(RATE)
}

#[test]
fn the_picture_follows_where_its_sound_is_heard_and_not_the_clock_of_the_world() {
    let Some(mut bench) = Bench::new("follows") else {
        return;
    };

    bench.films.follow_until_all_is_here(
        &mut bench.game.world,
        &mut bench.world,
        Shows::AsTheWorldSays,
    );

    let first = bench.shown();

    bench.hears(0.25);
    bench.catches_up();

    let heard_at = bench.playhead().seconds;
    let shown = bench.shown().expect("a picture shown");

    assert_eq!(first, Some(0.0));
    assert!(is_within_a_block_of(heard_at, 0.25), "{heard_at}");
    assert!(
        shown <= heard_at && heard_at - shown < A_FRAME_OF_THE_FILM + 1e-3,
        "{shown} at {heard_at}"
    );
    assert!(bench.films.on_screen().is_some());
}

#[test]
fn a_film_is_heard_in_the_language_of_the_voices_and_goes_over_to_another_where_it_is() {
    let Some(mut bench) = Bench::new("dubbed") else {
        return;
    };

    for (language, tone) in [("de", IN_GERMAN), ("fr", IN_FRENCH)] {
        fs::write(
            bench.folder.join(format!("cut.{language}.wav")),
            a_tone(1.0, tone),
        )
        .expect("a voice");
    }

    let follows_in = |bench: &mut Bench, language: &'static str| {
        bench.game.world.insert_resource(asked(Some(language)));
        bench.films.follow_until_all_is_here(
            &mut bench.game.world,
            &mut bench.world,
            Shows::AsTheWorldSays,
        );
    };

    follows_in(&mut bench, "de");

    let in_german = bench.hears(0.15);

    follows_in(&mut bench, "fr");

    let went_over_at = bench.playhead().seconds;
    let in_french = bench.hears(0.15);
    let heard_in = bench.films.heard_in_of("cut.webm");
    let is_near = |heard: f64, meant: f64| (heard - meant).abs() < meant * 0.1;

    bench.follows(0.0);

    assert!(is_near(hertz(&in_german), IN_GERMAN));
    assert!(is_near(hertz(&in_french[in_french.len() / 3..]), IN_FRENCH));
    assert!(is_within_a_block_of(went_over_at, 0.15), "{went_over_at}");
    assert!(is_within_a_block_of(bench.playhead().seconds, 0.3));
    assert_eq!(heard_in, Some("fr"));
    assert_eq!(bench.films.languages(), ["de", "fr"].into_iter().collect());
}

#[test]
fn a_paused_video_holds_its_place_and_its_sound_and_one_played_out_is_over() {
    let Some(mut bench) = Bench::new("paused") else {
        return;
    };

    bench.films.follow_until_all_is_here(
        &mut bench.game.world,
        &mut bench.world,
        Shows::AsTheWorldSays,
    );
    bench.hears(0.1);
    bench.follows(0.0);
    bench.video().paused = true;

    for _ in 0..30 {
        bench.follows(0.1);
        bench.hears(0.1);
    }

    let held = bench.playhead().seconds;

    bench.video().paused = false;
    bench.follows_until_it_stops_playing(0.05);

    assert!(is_within_a_block_of(held, 0.1), "{held}");
    assert!(!bench.video().plays);
    assert_eq!(bench.playhead(), Playhead::default());
    assert!(bench.films.on_screen().is_none());
}

#[test]
fn a_video_says_it_is_opening_playing_paused_over_and_stopped() {
    let Some(mut bench) = Bench::new("states") else {
        return;
    };

    bench.video().plays = false;
    bench.follows(0.0);

    let never_started = bench.state();

    bench.video().plays = true;

    let asked = bench.state();

    bench.follows_until_all_is_here();

    let playing = bench.state();

    bench.video().paused = true;
    bench.follows(0.0);

    let paused = bench.state();

    bench.video().paused = false;
    bench.video().plays = false;

    let asked_to_stop = bench.state();

    bench.follows(0.0);

    let stopped = bench.state();

    bench.video().plays = true;
    bench.follows_until_all_is_here();
    bench.follows_until_it_stops_playing(0.05);
    bench.follows(0.0);

    let over = bench.state();

    assert_eq!(never_started, "stopped");
    assert_eq!(asked, "opening");
    assert_eq!(playing, "playing");
    assert_eq!(paused, "paused");
    assert_eq!(asked_to_stop, "stopped");
    assert_eq!(stopped, "stopped");
    assert_eq!(over, "over");
}

#[test]
fn a_video_that_is_missing_or_cannot_be_read_says_it_failed() {
    let Some(mut bench) = Bench::new("failed") else {
        return;
    };

    fs::write(bench.folder.join("torn.webm"), &FILM[..64]).expect("a torn film");

    for file in ["gone.webm", "torn.webm"] {
        bench.video().file = file.to_owned();
        bench.video().plays = true;

        let asked = bench.state();

        bench.follows_until_all_is_here();

        assert_eq!(asked, "opening", "{file}");
        assert_eq!(bench.state(), "failed", "{file}");
        assert!(!bench.video().plays, "{file}");
    }

    bench.video().file = "cut.webm".to_owned();

    assert_eq!(bench.state(), "stopped");
}

#[test]
fn a_video_that_loops_is_never_over() {
    let Some(mut bench) = Bench::new("looped") else {
        return;
    };

    bench.video().loops = true;
    bench.follows_until_all_is_here();

    let began = Instant::now();
    let mut said = vec![bench.state()];
    let mut before = bench.playhead().seconds;
    let mut has_begun_again = false;

    while !has_begun_again && began.elapsed() < WAITS_AT_MOST {
        bench.follows(0.05);
        sleep(A_TURN_OF_THE_DECODER);
        said.push(bench.state());

        has_begun_again = bench.playhead().seconds < before;
        before = bench.playhead().seconds;
    }

    assert!(has_begun_again);
    assert!(said.iter().all(|state| *state == "playing"), "{said:?}");
}

#[test]
fn a_video_that_is_paused_is_told_to_be_and_one_that_plays_to_be_heard() {
    let Some(mut bench) = Bench::new("told") else {
        return;
    };
    let mut telling = Telling::default();

    bench.follows_until_all_is_here();
    bench.hears(0.1);

    let mut tells = |bench: &mut Bench| {
        telling.begins();
        bench.films.hear(
            &mut bench.game.world,
            None,
            (&EARS, 1.0),
            &[],
            Some(&mut telling),
        );
        telling.ends();

        telling.rows().first().expect("a video").why_not
    };

    let plays = tells(&mut bench);

    bench.video().paused = true;

    assert_eq!(plays, None);
    assert_eq!(tells(&mut bench), Some(WhyNot::VideoPaused));
}

#[test]
fn a_video_is_sought_to_a_place_its_key_picture_lies_before() {
    let Some(mut bench) = Bench::new("sought") else {
        return;
    };

    bench.game.world.entity_mut(bench.video).insert(Playhead {
        seconds: 0.0,
        sought: Some(0.3),
    });
    bench.films.follow_until_all_is_here(
        &mut bench.game.world,
        &mut bench.world,
        Shows::AsTheWorldSays,
    );

    let shown = bench.shown().expect("a picture shown");

    assert!(
        shown <= 0.3 && 0.3 - shown < A_FRAME_OF_THE_FILM + 1e-3,
        "{shown}"
    );
    assert!((bench.playhead().seconds - 0.3).abs() < 1e-9);
}

#[test]
fn a_film_the_card_gave_up_is_not_offered_to_it_again_and_is_waited_for_when_all_is_let_go() {
    let Some(bench) = Bench::new("given-up") else {
        return;
    };
    let gpu = Gpu::without_a_window(c"films", Validation::Off)
        .expect("a device")
        .compiling_once_used();
    let film = Film::open(&bench.folder.join("cut.webm"), recorded_at).expect("a film");
    let developing = Developing::on(&gpu);
    let left = LeftToTheProcessor::default();

    let mut first = developing.developer_of(&film, &left);

    let was_offered = first.decodes_films();

    first.hands_over(Handover::Unfit {
        source: Unfit::EndsEarly,
    });

    let again = developing.developer_of(&film, &left);
    let is_offered = again.decodes_films();
    let has_ended = Arc::new(AtomicBool::new(false));
    let ends = Arc::clone(&has_ended);

    drop(first);
    spawn(move || {
        sleep(ROLLS_ON_FOR);
        ends.store(true, Ordering::Release);
        drop(again);
    });
    drop(developing);

    assert!(was_offered && !is_offered);
    assert!(has_ended.load(Ordering::Acquire));
}

#[test]
fn a_video_stands_at_the_moment_it_is_cued_at_and_the_world_hears_nothing_of_it() {
    let Some(mut bench) = Bench::new("moments") else {
        return;
    };

    let video = bench.video().clone();
    let stands = |bench: &mut Bench, at: Option<f64>| {
        let cued = BTreeMap::from_iter(at.map(|seconds| (bench.video, seconds)));

        let began = Instant::now();

        while began.elapsed() < WAITS_AT_MOST {
            bench.films.follow_until_all_is_here(
                &mut bench.game.world,
                &mut bench.world,
                Shows::AtAMoment(&cued),
            );

            let lasts = bench.films.lasts_of("cut.webm");
            let has_come = at.is_none_or(|at| {
                lasts.is_some_and(|lasts| at >= lasts)
                    || bench
                        .shown()
                        .is_some_and(|shown| (at - shown).abs() <= A_FRAME_OF_THE_FILM)
            });

            if has_come {
                break;
            }

            sleep(A_TURN_OF_THE_DECODER);
        }

        bench.films.on_screen().is_some()
    };

    for at in [0.1, 0.35, 0.05, 0.3] {
        assert!(stands(&mut bench, Some(at)));

        let shown = bench.shown().expect("a still");

        assert!((at - shown).abs() <= A_FRAME_OF_THE_FILM, "{at} {shown}");
    }

    assert!(!stands(&mut bench, Some(7.0)));
    assert!(stands(&mut bench, Some(0.2)));
    assert!(!stands(&mut bench, None));
    assert!(bench.films.playing.is_empty());
    assert_eq!(*bench.video(), video);
    assert_eq!(bench.game.world.get::<Playhead>(bench.video), None);
}

fn stands_at(z: f64) -> (Place, Standing) {
    let at = DVec3::Z * z;
    let place = Place {
        at: at.to_array(),
        ..Place::default()
    };
    let standing = Standing {
        at,
        ..Standing::default()
    };

    (place, standing)
}

fn a_wall(wide: f32) -> Barrier {
    let half = wide / 2.0;
    let points = vec![
        Vec3::new(-half, -half, 0.0),
        Vec3::new(half, -half, 0.0),
        Vec3::new(half, half, 0.0),
        Vec3::new(-half, half, 0.0),
    ];
    let traced = Traced::all_of(Stuff::Stone, points, vec![[0, 1, 2], [0, 2, 3]]);

    Barrier::of(traced, Vec::new()).expect("a wall")
}

impl Bench {
    fn stands_on_a_sheet(&mut self) {
        let sheet = stands_at(-4.0);

        self.video().fills_the_screen = false;
        self.game.world.entity_mut(self.video).insert(sheet);
    }

    fn has_a_wall_before_it(&mut self) {
        let wall = Model {
            file: "wall.glb".to_owned(),
            ..Model::default()
        };

        self.game
            .world
            .resource_mut::<Forms>()
            .keep_barrier(wall.file.clone(), Some(a_wall(40.0)));
        self.game.world.spawn((wall, stands_at(-2.0)));
    }

    fn how_loud_for(&mut self, sounds: &mut Sounds, frames: usize) -> f32 {
        let channels = self.mixer.bytes_of_a_frame() / size_of::<f32>();
        let mut heard = Vec::new();

        for _ in 0..frames {
            let mut samples = vec![0.0; RATE as usize / 60 * channels];

            self.game.advance(A_FRAME);
            hears_what_plays(
                &mut self.game.world,
                (sounds, &mut self.films, &mut Playing::default()),
                Some(&mut self.desk),
                (&EARS, 1.0),
                Vec::new(),
                A_FRAME,
            );
            self.mixer.fill(&mut samples);
            heard.extend(samples);
        }

        (heard.iter().map(|sample| sample * sample).sum::<f32>() / heard.len() as f32).sqrt()
    }
}

#[test]
fn a_film_on_a_sheet_is_muffled_by_the_wall_before_it_and_silent_while_the_world_is_still() {
    const FRAMES: usize = 15;

    let how_loud = |named: &str, is_walled: bool, is_still: bool| {
        let mut bench = Bench::new(named)?;

        let roots = Roots::of(&bench.folder.join("scene.toml"), None, &bench.folder);
        let mut sounds = Sounds::within(roots.clone(), &Watcher::within(roots));

        bench.stands_on_a_sheet();

        if is_walled {
            bench.has_a_wall_before_it();
        }

        bench.films.follow_until_all_is_here(
            &mut bench.game.world,
            &mut bench.world,
            Shows::AsTheWorldSays,
        );
        bench.game.world.resource_mut::<Clock>().is_paused = is_still;

        let loud = bench.how_loud_for(&mut sounds, FRAMES);

        Some(loud)
    };

    let Some(open) = how_loud("open", false, false) else {
        return;
    };
    let walled = how_loud("walled", true, false).expect("a device");
    let still = how_loud("still", false, true).expect("a device");

    assert!(open > 1e-3, "{open}");
    assert!(walled > 0.0 && walled < open / 3.0, "{walled} of {open}");
    assert_eq!(still, 0.0);
}
