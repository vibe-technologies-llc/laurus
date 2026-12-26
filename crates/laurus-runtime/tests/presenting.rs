use std::{
    collections::BTreeSet,
    fs, mem,
    num::NonZeroU32,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use glam::Vec3;
use laurus_color::ImageDescription;
use laurus_platform::{Cursor, Decorations, Event, Size, Wait, Window as _};
use laurus_render::{
    Account, Area, Drawn, Flat, Glance, Met, Named, Overlay, Plumb, Plumbs, Sheets, Sounded, Spot,
    View,
};
use laurus_runtime::{
    Around, Arriving, Beside, During, Effort, Error, Extent, EyeId, Folders, Game, Guest, Has,
    Kept, Key, Lit, Net, Nobody, Overseer, Oversight, Pointed, Press, Record, Request, Session,
    Stage, Step, Validation, Window, window_for,
};
use laurus_scene::{Clock, Id};
use laurus_script::Said;
use laurus_vk::{
    Acquired, Device, Error as VulkanError, Graph, Instance, Recorder, Surface, Swapchain,
};

use crate::{
    gpu_is_skipped,
    hosted::Compositor,
    staging::{Scratch, shown},
};

pub const SETTLES_WITHIN: Duration = Duration::from_secs(20);
const FRAMES_SHOWN: usize = 5;

pub fn request() -> Request {
    Request {
        title: "laurus presenting test".to_owned(),
        application: "laurus.test".to_owned(),
        extent: Extent::new(
            NonZeroU32::new(800).expect("a width"),
            NonZeroU32::new(600).expect("a height"),
        ),
        least: None,
        fills_the_screen: false,
        screen: None,
        is_a_game: false,
        icon: Vec::new(),
        decorations: Decorations::ByTheCompositor,
        letters: None,
    }
}

pub fn session_in(compositor: &Compositor) -> Session {
    session_checked(compositor, Validation::Off)
}

fn session_checked(compositor: &Compositor, validation: Validation) -> Session {
    let window = Window::open_over(compositor.connection(), &request()).expect("a window");

    Session::over(window, "laurus runtime tests", validation, None).expect("a session")
}

#[test]
fn frames_presented_through_vulkan_put_the_window_on_screen() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let mut session = session_in(&compositor);
    let began = Instant::now();
    let mut presented = 0;
    let mut given_the_keyboard = false;

    while presented < FRAMES_SHOWN || !given_the_keyboard {
        assert!(
            began.elapsed() < SETTLES_WITHIN,
            "{presented} frames, keyboard {given_the_keyboard}"
        );

        let step = session.frame().expect("a frame");

        assert_ne!(step, Step::Closed);

        presented += usize::from(step == Step::Drew(Drawn::Presented));
        given_the_keyboard |= session
            .events_of_the_last_frame()
            .contains(&Event::Focused(true));
    }

    assert_eq!(
        session.drawn_size(),
        Size {
            width: 800,
            height: 600
        }
    );
    assert_eq!(
        session.complaints().heard,
        0,
        "{:?}",
        session.complaints().kept
    );
}

#[test]
fn a_refused_graph_presents_its_frame_and_the_window_can_show_the_next() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };
    let mut window = Window::open_over(compositor.connection(), &request()).expect("a window");
    let instance =
        Instance::new(c"laurus presentation test", Validation::Required).expect("an instance");

    {
        let surface = Surface::of(window.presented_through(), &instance).expect("a surface");
        let device = Device::open_to_present(&instance, &surface).expect("a device");

        let mut chain = Swapchain::new(&device, &surface, window.size()).expect("a swapchain");
        let mut recorder = Recorder::new(&device).expect("a recorder");
        let mut events = Vec::new();

        for turn in 0..=FRAMES_SHOWN {
            let Acquired::Frame(frame) = chain.acquire(SETTLES_WITHIN).expect("acquiring") else {
                panic!("frame {turn} was not available");
            };

            if turn != 0 {
                window.ask_when_the_next_picture_is_seen();
            }

            if turn == 0 || turn == FRAMES_SHOWN {
                frame.clear([0.0, 0.25, 0.0, 1.0]).expect("a good frame");
            } else {
                let (mut graph, _) = Graph::presenting(frame);

                if turn.is_multiple_of(2) {
                    graph.records(0);

                    assert!(matches!(recorder.run(graph), Err(VulkanError::NoRecords)));
                } else {
                    assert!(matches!(
                        recorder.run(graph),
                        Err(VulkanError::NothingDrawnIntoTheFrame)
                    ));
                }
            }

            let began = Instant::now();

            loop {
                assert!(
                    began.elapsed() < SETTLES_WITHIN,
                    "frame {turn} was never shown"
                );

                events.clear();
                window
                    .pump(Wait::UpTo(Duration::from_millis(100)), &mut events)
                    .expect("a live window");

                assert!(!events.contains(&Event::CloseRequested));

                let reached = if turn == 0 {
                    events.contains(&Event::Focused(true))
                } else {
                    events
                        .iter()
                        .any(|event| matches!(event, Event::Seen { .. }))
                };

                if reached {
                    break;
                }
            }
        }
    }

    let complaints = instance.complaints();

    assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
}

#[test]
fn the_picture_follows_the_scale_of_the_output_it_is_on() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1.5") else {
        return;
    };

    let mut session = session_in(&compositor);
    let began = Instant::now();
    let scaled = Size {
        width: 1200,
        height: 900,
    };
    let mut presented_at_scale = 0;

    while presented_at_scale < FRAMES_SHOWN {
        assert!(
            began.elapsed() < SETTLES_WITHIN,
            "drawing at {:?}",
            session.drawn_size()
        );

        let step = session.frame().expect("a frame");

        presented_at_scale +=
            usize::from(step == Step::Drew(Drawn::Presented) && session.drawn_size() == scaled);
    }

    assert_eq!(
        session.complaints().heard,
        0,
        "{:?}",
        session.complaints().kept
    );
}

#[test]
fn the_pixels_are_described_as_the_compositor_prefers_and_by_nobody_else() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let mut session = session_in(&compositor);
    let began = Instant::now();
    let mut presented = 0;

    assert_eq!(session.pixels(), &ImageDescription::UNDESCRIBED);
    assert_ne!(session.preferred(), ImageDescription::UNDESCRIBED);

    while presented < FRAMES_SHOWN {
        assert!(began.elapsed() < SETTLES_WITHIN, "{presented} frames");

        let step = session
            .frame()
            .expect("a connection no second colour object has ended");

        presented += usize::from(step == Step::Drew(Drawn::Presented));
    }

    assert_eq!(session.pixels(), &session.preferred());
    assert_eq!(
        session.complaints().heard,
        0,
        "{:?}",
        session.complaints().kept
    );
}

#[test]
fn a_scene_is_played_in_a_window_and_closes_without_a_complaint() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let scratch = Scratch::with_a_scene();
    let mut session = session_in(&compositor);

    session
        .play(
            &scratch.path("scene.toml"),
            Some("its own"),
            scratch.folders(),
            || Ok(Game::default()),
        )
        .expect("a thread to open a scene on");

    let began = Instant::now();
    let mut presented = 0;

    while presented < FRAMES_SHOWN {
        assert!(began.elapsed() < SETTLES_WITHIN, "{presented} frames");

        let step = session.frame().expect("a frame");

        presented += usize::from(session.is_playing() && step == Step::Drew(Drawn::Presented));
    }

    assert_eq!(
        session.complaints().heard,
        0,
        "{:?}",
        session.complaints().kept
    );
}

#[test]
fn what_is_wrong_with_a_scene_is_said_by_a_frame_after_it_was_asked_for() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let scratch = Scratch::with_a_scene();
    let mut session = session_in(&compositor);

    session
        .play(
            &scratch.path("scene.toml"),
            Some("nowhere"),
            scratch.folders(),
            || Ok(Game::default()),
        )
        .expect("a thread to open a scene on");

    let began = Instant::now();
    let said = loop {
        assert!(began.elapsed() < SETTLES_WITHIN);

        if let Err(error) = session.frame() {
            break error;
        }
    };

    assert!(matches!(said, Error::NoSuchView { name } if name == "nowhere"));
    assert!(!session.is_playing());
}

#[test]
fn a_session_closed_while_its_scene_opens_gives_the_opening_up() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let scratch = Scratch::with_a_scene();
    let mut session = session_in(&compositor);

    for _ in 0..2 {
        session
            .play(&scratch.path("scene.toml"), None, scratch.folders(), || {
                Ok(Game::default())
            })
            .expect("a thread to open a scene on");
    }

    session.frame().expect("a frame");

    let closing = Instant::now();

    drop(session);

    assert!(closing.elapsed() < SETTLES_WITHIN);
}

const GOES_ON: &str = r#"
laurus = "scene"
version = 1

[entities.guide]
script.file = "guide.rhai"
"#;

const SAYS_WHERE: &str = r#"
let goes_to = "";

fn begins() {
    if goes_to != "" { record("gone", if recorded("gone") == () { 1 } else { recorded("gone") + 1 }); }
}

fn each_frame(seconds) {
    if goes_to == "" {
        if kept("crowns") == 3 && recorded("gone") > 0 {
            record("left", recorded("gone"));
            leave();
        }
    } else {
        keep("crowns", 3);
        go_to(goes_to);
    }
}
"#;

#[test]
fn a_script_goes_to_another_scene_with_what_it_kept_and_leaves() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let scratch = Scratch::with_a_scene();

    for (file, text) in [
        ("guide.rhai", SAYS_WHERE.to_owned()),
        ("second.toml", GOES_ON.to_owned()),
        (
            "scene.toml",
            GOES_ON.replace(
                "script.file = \"guide.rhai\"",
                "script = { file = \"guide.rhai\", goes_to = \"second.toml\" }",
            ),
        ),
    ] {
        fs::write(scratch.path(file), text).expect("a file");
    }

    for runs in 1..=2 {
        let mut session = session_in(&compositor);

        session
            .play(&scratch.path("scene.toml"), None, scratch.folders(), || {
                Ok(Game::default())
            })
            .expect("a thread to open a scene on");

        let began = Instant::now();

        while session.frame().expect("a frame") != Step::Closed {
            assert!(began.elapsed() < SETTLES_WITHIN);
        }

        assert_eq!(
            session.complaints().heard,
            0,
            "{:?}",
            session.complaints().kept
        );

        drop(session);

        let mut again = Game::default();

        again.keeps_the_record_of_this_person(&scratch.path("scene.toml"), &scratch.folders());

        assert_eq!(
            again.world.resource::<Record>().of("left"),
            Some(&Said::Count(runs))
        );
    }
}

const MAKES_THE_NEXT_READY: &str = r#"
let frames = 0;
let was_ready = 0;

fn begins() { make_ready("second.toml"); make_ready("second.toml"); }

fn each_frame(seconds) {
    frames += 1;

    let second = how_ready("second.toml");

    if second.has_failed { record("failed", second.why); leave(); }
    if second.is_ready { was_ready += 1; }

    if was_ready == 3 {
        keep("crowns", frames);
        go_to("second.toml");
    }
}
"#;
const SAYS_WHAT_CAME_ALONG: &str = r#"
fn begins() { record("came", kept("crowns")); }

fn each_frame(seconds) { leave(); }
"#;

#[test]
fn a_scene_made_ready_is_shown_the_frame_after_it_is_gone_to_and_never_waited_for() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let scratch = Scratch::with_a_scene();

    for (file, text) in [
        ("first.rhai", MAKES_THE_NEXT_READY),
        ("second.rhai", SAYS_WHAT_CAME_ALONG),
        ("scene.toml", &GOES_ON.replace("guide.rhai", "first.rhai")),
        ("second.toml", &GOES_ON.replace("guide.rhai", "second.rhai")),
    ] {
        fs::write(scratch.path(file), text).expect("a file");
    }

    let mut session = session_in(&compositor);

    session
        .play(&scratch.path("scene.toml"), None, scratch.folders(), || {
            Ok(Game::default())
        })
        .expect("a thread to open a scene on");

    let began = Instant::now();
    let mut has_played = false;

    while session.frame().expect("a frame") != Step::Closed {
        assert!(began.elapsed() < SETTLES_WITHIN);
        assert!(!has_played || session.is_playing());

        has_played |= session.is_playing();
    }

    assert_eq!(
        session.complaints().heard,
        0,
        "{:?}",
        session.complaints().kept
    );

    drop(session);

    let mut again = Game::default();

    again.keeps_the_record_of_this_person(&scratch.path("scene.toml"), &scratch.folders());

    let record = again.world.resource::<Record>();

    assert_eq!(record.of("failed"), None);
    assert!(matches!(record.of("came"), Some(Said::Count(frames)) if *frames > 3));
}

const A_THEME_THAT_CARRIES: &str = r#"
laurus = "scene"
version = 1

[entities.theme]
music = { carries = true, decibels = -100 }
script.file = "leads-on.rhai"

[entities.theme-bass]
parent = "theme"
layer.file = "bass.ogg"
"#;
const LEADS_ON: &str = r#"
fn beats(music, bar, beat) { if beat == 2 { go_to("second.toml"); } }
"#;
const HEARS_THE_THEME: &str = r#"
fn beats(music, bar, beat) { if music.id == "theme" && bar + beat > 3 { leave(); } }
"#;

#[test]
fn music_that_carries_is_heard_on_in_the_scene_a_script_goes_to() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let scratch = Scratch::with_a_scene();
    let bass =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes/sounds/tunes/calm-bass.ogg");

    fs::copy(bass, scratch.path("bass.ogg")).expect("a sound");

    for (file, text) in [
        ("scene.toml", A_THEME_THAT_CARRIES),
        ("second.toml", GOES_ON),
        ("leads-on.rhai", LEADS_ON),
        ("guide.rhai", HEARS_THE_THEME),
    ] {
        fs::write(scratch.path(file), text).expect("a file");
    }

    let mut session = session_in(&compositor);

    session
        .play(&scratch.path("scene.toml"), None, scratch.folders(), || {
            Ok(Game::default())
        })
        .expect("a thread to open a scene on");

    let began = Instant::now();

    while session.frame().expect("a frame") != Step::Closed {
        assert!(began.elapsed() < SETTLES_WITHIN);
    }
}

const SAVES: &str = r#"
fn begins() {
    if kept("been") == () { keep("been", 1); go_to("second.toml"); }
}

fn comes_back() { leave(); }
"#;

const SAVES_AND_GOES_BACK: &str = r#"
let frames = 0;

fn begins() { keep("been", 2); save("second"); }

fn comes_back() { keep("back", frames); load("first"); }

fn each_frame(seconds) {
    frames += 1;

    if frames == 1 { load("never"); }
}

fn told(what, with_it) {
    if what == "not loaded" && with_it == "never" { load("second"); }
}
"#;

#[test]
fn a_game_comes_back_from_another_scene_to_the_one_it_was_saved_in() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let scratch = Scratch::with_a_scene();
    let saves_first = SAVES.replace("go_to(", "save(\"first\"); go_to(");

    for (file, text) in [
        ("first.rhai", saves_first),
        ("second.rhai", SAVES_AND_GOES_BACK.to_owned()),
        ("scene.toml", GOES_ON.replace("guide.rhai", "first.rhai")),
        ("second.toml", GOES_ON.replace("guide.rhai", "second.rhai")),
    ] {
        fs::write(scratch.path(file), text).expect("a file");
    }

    let mut session = session_in(&compositor);

    session
        .play(&scratch.path("scene.toml"), None, scratch.folders(), || {
            Ok(Game::default())
        })
        .expect("a thread to open a scene on");

    let began = Instant::now();

    while session.frame().expect("a frame") != Step::Closed {
        assert!(began.elapsed() < SETTLES_WITHIN);
    }

    let complaints = session.complaints();

    assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
}

const SAVES_AND_LEAVES: &str = r#"
fn each_frame(seconds) { save("last"); leave(); }
"#;

#[test]
fn a_game_that_saves_and_leaves_at_once_is_saved() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let scratch = Scratch::with_a_scene();
    let folders = scratch.folders();

    fs::write(scratch.path("guide.rhai"), SAVES_AND_LEAVES).expect("a script");
    fs::write(scratch.path("scene.toml"), GOES_ON).expect("a scene");

    let mut session = session_in(&compositor);

    session
        .play(&scratch.path("scene.toml"), None, folders.clone(), || {
            Ok(Game::default())
        })
        .expect("a thread to open a scene on");
    session.run().expect("it is left");

    let mut saved: Vec<PathBuf> = fs::read_dir(&folders.saves)
        .expect("a folder of saves")
        .flatten()
        .flat_map(|game| fs::read_dir(game.path()).expect("a folder"))
        .flatten()
        .map(|file| file.path())
        .collect();

    saved.sort();

    assert_eq!(saved.len(), 2, "{saved:?}");
    assert!(saved[0].ends_with("last.png"), "{saved:?}");
    assert!(saved[1].ends_with("last.toml"), "{saved:?}");
}

const BEHIND_RED: &str = r#"
laurus = "scene"
version = 1

[sky]
lux = 0.0

[entities.square]
place = { at = [10.0, 0.0, 0.0], bearing = 90.0, scale = 2.0 }
model = { file = "models/square.gltf", nits = 100.0 }

[entities.eyes]
place = { at = [5.0, 1.0, 1.0], bearing = 90.0 }
view = { field = 45.0 }

[entities.cover]
panel = { stands = "middle", wide = 5000.0, high = 5000.0, colour = [1.0, 0.0, 0.0], opacity = 1.0 }

[entities.guide]
script.file = "guide.rhai"
"#;

const SAVES_WHAT_IS_SEEN: &str = r#"
let frames = 0;

fn each_frame(seconds) {
    frames += 1;

    draw_ball(vec(10, 1, 0), 0.05, vec(1, 0, 0), 0);
    draw_words(vec(10, 1, 0), "red", vec(1, 0, 0), 0);
    watch("frames", frames);

    if frames == 20 { save("seen"); }
}

fn told(what, with_it) {
    if what == "saved" && saves()[0].picture == "save:seen" { leave(); }
}
"#;

#[test]
fn a_save_has_a_small_picture_beside_it_of_the_world_without_what_is_laid_over_it() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let scratch = Scratch::with_a_scene();
    let folders = scratch.folders();

    fs::write(scratch.path("guide.rhai"), SAVES_WHAT_IS_SEEN).expect("a script");
    fs::write(scratch.path("scene.toml"), BEHIND_RED).expect("a scene");

    let mut session = session_in(&compositor);

    session
        .play(&scratch.path("scene.toml"), None, folders.clone(), || {
            let mut game = Game::default();

            game.shows_sketches(true);

            Ok(game)
        })
        .expect("a thread to open a scene on");

    let began = Instant::now();

    while session.frame().expect("a frame") != Step::Closed {
        assert!(began.elapsed() < SETTLES_WITHIN);
    }

    let complaints = session.complaints();

    assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);

    let game = fs::read_dir(&folders.saves)
        .expect("a folder of saves")
        .flatten()
        .next()
        .expect("a game that was saved");

    let (info, pixels) = shown(&game.path().join("seen.png"));

    let at = |across: usize, down: usize| {
        let first = down * info.line_size + across * 3;

        [0, 1, 2].map(|part| pixels[first + part])
    };

    assert_eq!((info.width, info.height), (480, 360));
    assert_eq!(info.color_type, png::ColorType::Rgb);

    let [middle, corner] = [at(240, 180), at(2, 2)];

    assert!(middle.iter().all(|part| *part > 100), "{middle:?}");
    assert!(corner.iter().all(|part| *part < 10), "{corner:?}");
}

const FILLS_THE_SCREEN_AND_LEAVES: &str = r#"
let was_small = false;

fn each_frame(seconds) {
    if !fills_the_screen() {
        was_small = true;
        fill_the_screen(true);
    } else if was_small {
        leave();
    }
}
"#;

#[test]
fn a_script_fills_the_screen_and_it_is_remembered() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let scratch = Scratch::with_a_scene();
    let folders = scratch.folders();

    fs::write(scratch.path("guide.rhai"), FILLS_THE_SCREEN_AND_LEAVES).expect("a script");
    fs::write(scratch.path("scene.toml"), GOES_ON).expect("a scene");

    let mut session = session_in(&compositor);

    session
        .play(&scratch.path("scene.toml"), None, folders.clone(), || {
            Ok(Game::default())
        })
        .expect("a thread to open a scene on");

    let before = session.drawn_size();
    let began = Instant::now();

    while session.frame().expect("a frame") != Step::Closed {
        assert!(began.elapsed() < SETTLES_WITHIN);
    }

    assert!(session.drawn_size().width > before.width);

    drop(session);

    assert!(window_for(None, &folders).fills_the_screen);
}

struct Editing {
    sheets: Sheets,
    frames: usize,
    looks: Option<View>,
    found: Vec<Option<Pointed>>,
    met: Vec<Sounded>,
    square: Vec<u32>,
    was_still: Vec<bool>,
    accounts: Vec<Option<Account>>,
}

const LIT: Spot = Spot {
    pass: "surface",
    nth: 0,
    through: "diffuse",
};

impl Editing {
    const FRAMES: usize = 20;
    const WORLD_IN: Area = Area {
        at: [200, 100],
        size: Size {
            width: 300,
            height: 300,
        },
    };

    const fn asks_for_an_account(&self) -> bool {
        self.frames >= 10
    }

    fn works_on(&mut self, stage: &mut Stage) {
        let square = Id::new("square").expect("an id");

        if self.looks.is_none() {
            self.looks = stage
                .views()
                .into_iter()
                .find(|named| named.name == "its own")
                .map(|named| named.view);

            return;
        }

        self.frames += 1;
        self.was_still.push(stage.is_still());

        match self.frames {
            5 => {
                let mut written = stage.written().expect("a scene").clone();

                written.entities.remove(&square);
                stage
                    .change(&written, &BTreeSet::from([square]).into())
                    .expect("a change");
            }

            10 => stage.play(Game::default()).expect("a game"),
            15 => stage.stop(),
            _ => {}
        }
    }
}

impl Overseer for Editing {
    fn oversees(&mut self, around: Around<'_>) -> laurus_runtime::Result<Oversight> {
        self.accounts.push(around.account.cloned());

        if let Some(watched) = around.watched {
            if let Some(found) = watched.found {
                self.found.push(found);
            }

            if self.square.is_empty() {
                self.square = watched.stage.things_with_all_below(Id::new("square"));
            }

            self.met.extend(watched.met);

            self.works_on(watched.stage);
        }

        Ok(Oversight {
            world_in: Self::WORLD_IN,
            heard: Vec::new(),
            cursor: Cursor::Crosshair,
            stands_at: self.looks,
            beside: Vec::new(),
            lets_the_pointer_go: true,
            plays_another: None,
            lets_the_game_draw_the_pointer: false,
            asks_what_is_at: self.looks.map(|_| [150, 150]),
            asks_what_is_met: self.looks.map(|looks| {
                Arc::new(Plumbs {
                    number: self.frames as u64,
                    things: Vec::new(),
                    lines: vec![Plumb {
                        from: looks.position,
                        toward: looks.toward,
                        farthest: 100.0,
                        climbs: 0.0,
                        itself: None,
                        passes: 0,
                    }],
                })
            }),
            asks_for_an_account: self.asks_for_an_account(),
            asks_for_rays: false,
            asks_for_spans: false,
            asks_for_a_snapshot: self.frames + 2 >= Self::FRAMES,
            looks_through_the_game: false,
            peeks_at: self.asks_for_an_account().then_some(LIT),
            copies: None,
            selects: None,
            asks_to_paste: false,
            asks_to_paste_the_selection: false,
            writes_at: None,
            steers: None,
            tells: None,
        })
    }

    fn overlay(&self) -> Option<Overlay<'_>> {
        Some(Overlay {
            corners: &[],
            indices: &[],
            pieces: &[],
            sheets: &self.sheets,
        })
    }
}

#[test]
fn a_scene_is_edited_and_played_and_edited_again_by_who_oversees_it() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let scratch = Scratch::with_a_scene();
    let mut session = session_checked(&compositor, Validation::Off);
    let began = Instant::now();

    while !session
        .events_of_the_last_frame()
        .contains(&Event::Focused(true))
    {
        assert!(began.elapsed() < SETTLES_WITHIN);

        session.frame().expect("a frame");
    }

    session
        .edit(&scratch.path("scene.toml"), scratch.folders(), || {
            Ok(Game::default())
        })
        .expect("a thread to open a scene on");

    let mut editing = Editing {
        sheets: Sheets::new(session.gpu()),
        frames: 0,
        looks: None,
        found: Vec::new(),
        met: Vec::new(),
        square: Vec::new(),
        was_still: Vec::new(),
        accounts: Vec::new(),
    };

    while editing.frames < Editing::FRAMES {
        assert!(began.elapsed() < SETTLES_WITHIN, "{}", editing.frames);

        session.frame_under(&mut editing).expect("a frame");

        let is_played = (10..15).contains(&editing.frames);

        assert_eq!(
            session.keeps_the_screen_lit(),
            is_played,
            "{}",
            editing.frames
        );
    }

    session.closes();

    let snapshot = session.take_the_snapshot().expect("a snapshot");

    assert!(!session.is_playing());
    assert_eq!(snapshot.size, Editing::WORLD_IN.size);
    assert_eq!(snapshot.pixels.len(), 300 * 300);
    assert_eq!(session.take_the_snapshot(), None);

    let square = Id::new("square").expect("an id");

    let looks = editing.looks.expect("a view");
    let found = editing.found[2].as_ref().expect("the square");

    assert_eq!(found.id, square);
    assert_eq!(found.slot.as_deref(), Some("material 1"));
    assert!(
        found.facing.dot(looks.toward) < -0.999,
        "{} seen toward {}",
        found.facing,
        looks.toward
    );
    assert_eq!(editing.found.last(), Some(&None));

    let met_first = editing.met[0].met[0];
    let numbers: Vec<u64> = editing.met.iter().map(|sounded| sounded.number).collect();

    assert!(
        matches!(met_first, Met::Something { thing, gap, .. }
            if editing.square == [thing] && (gap - found.metres_ahead).abs() < 0.05),
        "{met_first:?} and not {found:?}"
    );
    assert_eq!(editing.met.last().expect("the last").met, [Met::Nothing]);
    assert!(numbers.is_sorted_by(|one, next| one < next), "{numbers:?}");
    assert!(numbers.len() >= Editing::FRAMES / 2, "{numbers:?}");
    assert!(editing.was_still[..10].iter().all(|is_still| *is_still));
    assert!(editing.was_still[10..15].iter().all(|is_still| !is_still));
    assert!(editing.was_still[15..].iter().all(|is_still| *is_still));

    let last = editing.accounts.len();
    let account = editing.accounts[last - 1].as_ref().expect("an account");
    let (_, laid) = account.ran().last().expect("a pass that ran");

    assert!(editing.accounts[..last - 10].iter().all(Option::is_none));
    assert_eq!(
        (laid.name, account.things[laid.writes[0].thing].named),
        ("laid", Named::Frame)
    );
    assert!(account.ran().any(|(_, told)| told.name == "peeked"));
    assert!(account.presented.is_some() && laid.took().is_some());

    assert_eq!(
        session.complaints().heard,
        0,
        "{:?}",
        session.complaints().kept
    );
}

#[test]
fn the_game_menu_takes_the_keys_and_keeps_what_was_chosen() {
    use laurus_runtime::{Wish, Wished, settings::QUALITY};

    struct Choosing {
        key: Key,
        quality: f32,
        since: Duration,
        wishes: bool,
    }

    impl Overseer for Choosing {
        fn oversees(&mut self, mut around: Around<'_>) -> laurus_runtime::Result<Oversight> {
            if let Some(watched) = &mut around.watched {
                if self.wishes {
                    watched
                        .stage
                        .game
                        .world
                        .resource_mut::<Wished>()
                        .0
                        .push(Wish::OpenSettings);
                }

                self.quality = watched.stage.setting(QUALITY);
                self.since = watched
                    .stage
                    .game
                    .world
                    .resource::<laurus_scene::Clock>()
                    .since_the_start;
            }

            let mut oversight = Nobody.oversees(around)?;

            oversight.heard = [Press::Pressed, Press::Released]
                .map(|press| Event::Key {
                    key: self.key,
                    press,
                })
                .to_vec();

            Ok(oversight)
        }

        fn overlay(&self) -> Option<Overlay<'_>> {
            None
        }
    }

    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };
    let scratch = Scratch::with_a_scene();
    let mut session = session_in(&compositor);

    session
        .play(
            &scratch.path("scene.toml"),
            Some("its own"),
            scratch.folders(),
            || Ok(Game::default()),
        )
        .expect("a scene");

    let began = Instant::now();

    while !session.is_playing() {
        assert!(began.elapsed() < SETTLES_WITHIN);

        session.frame().expect("a frame");
    }

    let mut choosing = Choosing {
        key: Key::F10,
        quality: 0.0,
        since: Duration::ZERO,
        wishes: false,
    };

    session.frame_under(&mut choosing).expect("open settings");

    let since = choosing.since;

    for key in [Key::ArrowDown, Key::ArrowDown, Key::Enter, Key::Escape] {
        choosing.key = key;
        session.frame_under(&mut choosing).expect("a menu frame");

        assert_eq!(choosing.since, since);
    }

    assert_eq!(choosing.quality, 1.0);

    choosing.key = Key::KeyZ;

    let closed = Instant::now();

    while choosing.since == since {
        assert!(
            closed.elapsed() < SETTLES_WITHIN,
            "time stands still after the menu is closed"
        );

        session.frame_under(&mut choosing).expect("a frame");
    }

    choosing.wishes = true;
    session.frame_under(&mut choosing).expect("a frame");

    let wished = Instant::now();
    let since_it_was_closed = choosing.since;

    choosing.wishes = false;

    for _ in 0..3 {
        session.frame_under(&mut choosing).expect("a menu frame");
    }

    assert!(since_it_was_closed > since);
    assert!(choosing.since - since_it_was_closed < wished.elapsed() + Duration::from_millis(100));

    let stands_at = choosing.since;

    session.frame_under(&mut choosing).expect("a menu frame");

    assert_eq!(choosing.since, stands_at);
    assert_eq!(
        session.complaints().heard,
        0,
        "{:?}",
        session.complaints().kept
    );

    drop(session);

    let written =
        fs::read_to_string(scratch.path("settings/preferences.toml")).expect("preferences");

    assert!(written.contains("Quality"), "{written}");
}

#[test]
fn the_console_of_a_scene_being_made_is_opened_by_its_key_and_heeded_between_steps() {
    struct Typing {
        heard: Vec<Event>,
        is_open: bool,
        gives: Option<Said>,
    }

    impl Overseer for Typing {
        fn oversees(&mut self, around: Around<'_>) -> laurus_runtime::Result<Oversight> {
            if let Some(watched) = &around.watched {
                self.is_open = watched.stage.is_its_console_open();
                self.gives = watched
                    .stage
                    .game
                    .world
                    .resource::<Kept>()
                    .0
                    .get("told")
                    .cloned();
            }

            Ok(Oversight {
                heard: mem::take(&mut self.heard),
                ..Nobody.oversees(around)?
            })
        }

        fn overlay(&self) -> Option<Overlay<'_>> {
            None
        }
    }

    fn struck(key: Key) -> [Event; 2] {
        [Press::Pressed, Press::Released].map(|press| Event::Key { key, press })
    }

    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };
    let scratch = Scratch::with_a_scene();
    let mut session = session_in(&compositor);
    let mut typing = Typing {
        heard: Vec::new(),
        is_open: false,
        gives: None,
    };

    session
        .play(&scratch.path("scene.toml"), None, scratch.folders(), || {
            Ok(Game::default())
        })
        .expect("a scene");

    let mut goes_until = |typing: &mut Typing, holds: fn(&Typing, &Session) -> bool| {
        let began = Instant::now();

        while !holds(typing, &session) {
            assert!(began.elapsed() < SETTLES_WITHIN);

            session.frame_under(typing).expect("a frame");
        }
    };

    goes_until(&mut typing, |_, session| session.is_playing());

    typing.heard = struck(Key::F8).to_vec();

    goes_until(&mut typing, |typing, _| typing.is_open);

    typing.heard = "keep(\"told\", 6 * 7)"
        .chars()
        .map(|what| Event::Typed { what })
        .chain(struck(Key::Enter))
        .collect();

    goes_until(&mut typing, |typing, _| typing.gives.is_some());

    assert!(typing.is_open);
    assert_eq!(typing.gives, Some(Said::Count(42)));

    typing.heard = struck(Key::Escape).to_vec();
    session.frame_under(&mut typing).expect("a frame");
    session.frame_under(&mut typing).expect("a frame");

    assert!(!typing.is_open);
    assert_eq!(
        session.complaints().heard,
        0,
        "{:?}",
        session.complaints().kept
    );
}

#[test]
fn the_upscaler_can_change_in_both_directions_in_a_running_session() {
    use laurus_runtime::{
        Folders, Nobody, UpscaledBy, Vendor,
        settings::{Change, QUALITY, UPSCALER},
        upscalers_for,
    };

    const FSR: f32 = 1.0;
    const LAURUS: f32 = 3.0;

    #[derive(Default)]
    struct Switching {
        changes: usize,
        refused: bool,
        said: Vec<String>,
    }

    impl Overseer for Switching {
        fn oversees(&mut self, mut around: Around<'_>) -> laurus_runtime::Result<Oversight> {
            if let Some(watched) = &mut around.watched {
                let stage = &mut watched.stage;
                let said = stage.made_whole().to_string();

                if self.said.last() != Some(&said) {
                    self.said.push(said);
                }

                if stage.upscaler_unavailable().is_some() {
                    self.refused = true;

                    assert_eq!(stage.setting(UPSCALER), LAURUS);
                } else {
                    match self.changes {
                        0 => {
                            stage.adjust(Change::Set(QUALITY, 2.0));
                            stage.adjust(Change::Set(UPSCALER, FSR));
                        }

                        1 => {
                            assert_eq!(stage.setting(UPSCALER), FSR);

                            stage.adjust(Change::Set(UPSCALER, LAURUS));
                        }

                        2 => {
                            assert_eq!(stage.setting(UPSCALER), LAURUS);

                            stage.adjust(Change::Set(UPSCALER, FSR));
                        }

                        _ => assert_eq!(stage.setting(UPSCALER), FSR),
                    }

                    self.changes += 1;
                }
            }

            Nobody.oversees(around)
        }

        fn overlay(&self) -> Option<Overlay<'_>> {
            None
        }
    }

    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };
    let scratch = Scratch::with_a_scene();
    let mut folders = scratch.folders();
    let Ok(person) = Folders::of_this_person() else {
        return;
    };

    folders.upscalers = person.upscalers;

    if upscalers_for(Some(UpscaledBy::Fsr), Vendor::Amd, &folders).is_err() {
        return;
    }

    let mut session = session_in(&compositor);

    session
        .play(
            &scratch.path("scene.toml"),
            Some("its own"),
            folders,
            || Ok(Game::default()),
        )
        .expect("a scene");

    let began = Instant::now();
    let mut switching = Switching::default();

    while !switching.refused && switching.changes < 6 {
        assert!(began.elapsed() < SETTLES_WITHIN);

        session.frame_under(&mut switching).expect("a frame");
    }

    assert_eq!(
        session.complaints().heard,
        0,
        "{:?}",
        session.complaints().kept
    );

    if !switching.refused {
        let [.., fsr_at_first, laurus, fsr_again] = &switching.said[..] else {
            panic!("{:?}", switching.said);
        };

        assert!(fsr_at_first.starts_with("FSR · 4."), "{fsr_at_first}");
        assert_eq!(laurus, "Laurus");
        assert_eq!(fsr_again, fsr_at_first);

        drop(session);

        let written =
            fs::read_to_string(scratch.path("settings/preferences.toml")).expect("preferences");

        assert!(written.contains("upscaler = \"fsr\""), "{written}");
    }
}

const DOORS: &str = r#"
laurus = "scene"
version = 1

[entities.eye]
place.at = [0.0, 0.0, 4.0]
view.field = 45.0

[entities.wall]
place = { at = [-1.0, -1.0, 0.0], scale = 2.0 }
model = { file = "models/square.gltf" }

[entities.behind]
place.at = [0.0, 0.0, -4.0]
panel = { wide = 100.0, high = 40.0 }
label.must_be_seen = true
button.tells = "behind"

[entities.beside]
place.at = [1.6, 0.0, 0.0]
panel = { wide = 60.0, high = 40.0 }
label.must_be_seen = true
button.tells = "beside"
"#;

#[test]
fn a_label_behind_a_wall_is_known_to_be_unseen_until_the_wall_is_gone() {
    use laurus_runtime::{Nobody, Unseen};
    use laurus_scene::{Known, Place};

    struct Looking {
        unseen: BTreeSet<Id>,
        takes_the_wall_away: bool,
    }

    impl Overseer for Looking {
        fn oversees(&mut self, mut around: Around<'_>) -> laurus_runtime::Result<Oversight> {
            if let Some(watched) = &mut around.watched {
                let world = &mut watched.stage.game.world;

                self.unseen.clone_from(&world.resource::<Unseen>().0);

                if self.takes_the_wall_away {
                    let wall = world
                        .resource::<Known>()
                        .entity(&Id::new("wall").expect("an id"))
                        .expect("a wall");

                    world.get_mut::<Place>(wall).expect("placed").at[1] = 50.0;
                }
            }

            Nobody.oversees(around)
        }

        fn overlay(&self) -> Option<Overlay<'_>> {
            None
        }
    }

    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let scratch = Scratch::with_a_scene();

    fs::write(scratch.path("scene.toml"), DOORS).expect("a scene");

    let mut session = session_in(&compositor);

    session
        .play(
            &scratch.path("scene.toml"),
            Some("eye"),
            scratch.folders(),
            || Ok(Game::default()),
        )
        .expect("a thread to open a scene on");

    let began = Instant::now();
    let behind = BTreeSet::from([Id::new("behind").expect("an id")]);
    let mut looking = Looking {
        unseen: BTreeSet::new(),
        takes_the_wall_away: false,
    };

    while looking.unseen != behind {
        assert!(began.elapsed() < SETTLES_WITHIN, "{:?}", looking.unseen);

        session.frame_under(&mut looking).expect("a frame");
    }

    looking.takes_the_wall_away = true;

    while !looking.unseen.is_empty() {
        assert!(began.elapsed() < SETTLES_WITHIN, "{:?}", looking.unseen);

        session.frame_under(&mut looking).expect("a frame");
    }

    assert_eq!(
        session.complaints().heard,
        0,
        "{:?}",
        session.complaints().kept
    );
}

#[derive(Default)]
struct Disturbed {
    strikes: Option<Key>,
    goes_at: Option<f32>,
    is_paused: bool,
}

impl Overseer for Disturbed {
    fn oversees(&mut self, mut around: Around<'_>) -> laurus_runtime::Result<Oversight> {
        if let Some(watched) = &mut around.watched {
            let mut clock = watched.stage.game.world.resource_mut::<Clock>();

            clock.is_paused = self.is_paused;
            clock.pace = self.goes_at.unwrap_or(1.0);
        }

        let mut oversight = Nobody.oversees(around)?;
        let struck = self.strikes.into_iter();

        oversight.heard = struck
            .flat_map(|key| {
                [Press::Pressed, Press::Released].map(|press| Event::Key { key, press })
            })
            .collect();

        Ok(oversight)
    }

    fn overlay(&self) -> Option<Overlay<'_>> {
        None
    }
}

#[test]
fn the_screen_is_kept_lit_only_while_a_game_goes_on_before_whoever_plays_it() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let scratch = Scratch::with_a_scene();
    let mut session = session_in(&compositor);
    let began = Instant::now();

    session
        .play(&scratch.path("scene.toml"), None, scratch.folders(), || {
            Ok(Game::default())
        })
        .expect("a thread to open a scene on");

    while !session.keeps_the_screen_lit() {
        assert!(began.elapsed() < SETTLES_WITHIN);

        session.frame().expect("a frame");
    }

    assert!(session.is_playing());

    let strikes = |key| Disturbed {
        strikes: Some(key),
        ..Disturbed::default()
    };
    let paused = Disturbed {
        is_paused: true,
        ..Disturbed::default()
    };
    let at_no_pace = Disturbed {
        goes_at: Some(0.0),
        ..Disturbed::default()
    };

    for (mut disturbed, is_lit, why) in [
        (paused, false, "paused"),
        (Disturbed::default(), true, "going on"),
        (at_no_pace, false, "at no pace"),
        (strikes(Key::F10), false, "in the settings"),
        (strikes(Key::Escape), true, "out of the settings"),
    ] {
        session.frame_under(&mut disturbed).expect("a frame");

        assert_eq!(session.keeps_the_screen_lit(), is_lit, "{why}");
    }

    let mut over_it = Window::open_over(compositor.connection(), &request()).expect("a window");

    over_it.blank().expect("a blank window");

    while session.keeps_the_screen_lit() {
        assert!(began.elapsed() < SETTLES_WITHIN);

        session.frame().expect("a frame");
    }
}

#[test]
fn who_oversees_a_scene_looks_at_it_straight_on_and_has_another_view_of_it_drawn_beside() {
    struct Looking {
        from_above: Option<View>,
        looked: Vec<View>,
        drew_another: Vec<bool>,
    }

    impl Overseer for Looking {
        fn oversees(&mut self, mut around: Around<'_>) -> laurus_runtime::Result<Oversight> {
            self.drew_another
                .push(around.timed.iter().any(|timed| timed.pass == "other eyes"));

            let asked = around.watched.as_mut().map(|watched| {
                let free = watched.stage.view(None).expect("a view");
                let from_above = View {
                    toward: Vec3::NEG_Y,
                    up: Vec3::NEG_Z,
                    flat: Some(Flat { high: 8.0 }),
                    ..free
                };
                let beside = Beside {
                    eye: EyeId(7),
                    view: free,
                    size: Size {
                        width: 64,
                        height: 48,
                    },
                    effort: Effort {
                        lit: Lit::Rasterized,
                        ..watched.stage.fixed_quality()
                    },
                    reveals: None,
                    one_frame_in: 1,
                    rests_after: None,
                };

                self.looked.push(watched.view);

                (from_above, beside)
            });
            let mut oversight = Nobody.oversees(around)?;

            if let Some((from_above, beside)) = asked {
                self.from_above = Some(from_above);
                oversight.stands_at = Some(from_above);
                oversight.beside = vec![beside];
            }

            Ok(oversight)
        }

        fn overlay(&self) -> Option<Overlay<'_>> {
            None
        }
    }

    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let scratch = Scratch::with_a_scene();
    let mut session = session_in(&compositor);
    let mut looking = Looking {
        from_above: None,
        looked: Vec::new(),
        drew_another: Vec::new(),
    };
    let began = Instant::now();

    session
        .edit(&scratch.path("scene.toml"), scratch.folders(), || {
            Ok(Game::default())
        })
        .expect("a thread to open a scene on");

    while looking.looked.len() < 20 {
        assert!(began.elapsed() < SETTLES_WITHIN);

        session.frame_under(&mut looking).expect("a frame");
    }

    assert_eq!(looking.looked.last().copied(), looking.from_above);
    assert_eq!(looking.drew_another.last(), Some(&true));
    assert!(!looking.drew_another[0]);
    assert_eq!(
        session.complaints().heard,
        0,
        "{:?}",
        session.complaints().kept
    );
}

struct Hosting {
    scene: PathBuf,
    folders: Folders,
    coming: Option<Arriving>,
    guest: Option<Guest>,
    frames_together: usize,
    drew_another: bool,
}

const PLAYED_BY_THE_GUEST_IN: Area = Area {
    at: [400, 0],
    size: Size {
        width: 400,
        height: 300,
    },
};

impl Hosting {
    fn plays_on(&mut self, around: &mut Around<'_>) {
        let Some(watched) = &mut around.watched else {
            return;
        };

        if watched.stage.is_still() {
            let mut game = Game::default();

            game.world
                .insert_resource(Net::on_this_machine().expect("a network"));
            watched.stage.play(game).expect("a game");
            self.coming =
                Some(Arriving::to(around.gpu, &self.scene, &self.folders).expect("a thread"));
        }

        if self.coming.as_ref().is_some_and(Arriving::is_there)
            && let Some(mut arriving) = self.coming.take()
        {
            let stage = arriving
                .take_the_stage()
                .expect("one that came")
                .expect("a stage");
            let host = watched.stage.game.world.resource::<Net>();
            let mut game = Game::default();

            game.world
                .insert_resource(Net::that_joins(host).expect("a network"));
            self.guest =
                Some(Guest::plays(around.gpu, stage, watched.stage, game).expect("one who plays"));
        }

        let Some(guest) = &mut self.guest else {
            return;
        };
        let effort = Effort {
            lit: Lit::Rasterized,
            ..guest.stage().fixed_quality()
        };

        guest
            .goes_on(
                During {
                    gpu: around.gpu,
                    passed: around.passed,
                    spells: around.spells,
                    caps: &around.caps,
                    wired: around.wired,
                    pads: around.pads,
                },
                Has {
                    events: around.events,
                    shown_in: PLAYED_BY_THE_GUEST_IN,
                    desk: around.desk.as_deref_mut(),
                    is_heard: true,
                    effort,
                    one_frame_in: 1,
                },
            )
            .expect("a frame of theirs");

        if guest.net().is_some_and(Net::is_joined) {
            self.frames_together += 1;
        }
    }
}

impl Overseer for Hosting {
    fn oversees(&mut self, mut around: Around<'_>) -> laurus_runtime::Result<Oversight> {
        self.drew_another |= around.timed.iter().any(|timed| timed.pass == "other eyes");
        self.plays_on(&mut around);

        Nobody.oversees(around)
    }

    fn overlay(&self) -> Option<Overlay<'_>> {
        None
    }

    fn overlays_beneath_it(&self) -> Vec<Overlay<'_>> {
        self.guest.as_ref().map(Guest::overlays).unwrap_or_default()
    }

    fn glances(&self, since_the_last: Duration) -> Vec<Glance<'_>> {
        self.guest
            .as_ref()
            .map(|guest| guest.glances(since_the_last))
            .unwrap_or_default()
    }
}

#[test]
fn one_who_joins_plays_beside_the_host_in_its_window_and_leaves_it_to_go_on() {
    const FRAMES_TOGETHER: usize = 30;
    const FRAMES_AFTERWARDS: usize = 10;

    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let scratch = Scratch::with_a_scene();
    let mut session = session_in(&compositor);
    let mut hosting = Hosting {
        scene: scratch.path("scene.toml"),
        folders: scratch.folders(),
        coming: None,
        guest: None,
        frames_together: 0,
        drew_another: false,
    };
    let began = Instant::now();

    session
        .edit(&scratch.path("scene.toml"), scratch.folders(), || {
            Ok(Game::default())
        })
        .expect("a thread to open a scene on");

    while hosting.frames_together < FRAMES_TOGETHER {
        assert!(began.elapsed() < SETTLES_WITHIN);

        session.frame_under(&mut hosting).expect("a frame");
    }

    assert!(hosting.drew_another);

    hosting.guest = None;

    for _ in 0..FRAMES_AFTERWARDS {
        session.frame_under(&mut hosting).expect("a frame");
    }

    assert_eq!(
        session.complaints().heard,
        0,
        "{:?}",
        session.complaints().kept
    );
}
