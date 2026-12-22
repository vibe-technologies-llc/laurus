use std::{
    fs,
    time::{Duration, Instant},
};

use laurus_core::{Doing, OfAThread, are_spans_recorded};
use laurus_render::Overlay;
use laurus_runtime::{
    Around, FrameTold, Game, HeldBesides, Nobody, Overseer, Oversight, Stage, resident,
};

use crate::{
    gpu_is_skipped,
    hosted::Compositor,
    presenting::{SETTLES_WITHIN, session_in},
    staging::{Scratch, gpu},
};

const FRAMES_TOLD: usize = 12;
const FRAMES_ON_THEIR_WAY: usize = 4;
const LEAST_APART: Duration = Duration::from_micros(500);
const FRAMES_MEASURED: usize = 120;
const ROUNDS_MEASURED: usize = 4;
const SAMPLES: u32 = 4800;
const A_HUM: &str = "
[entities.hum]
place = {}
sound = { file = \"sounds/hum.wav\" }
";
const A_CRATE: &str = "
[entities.crate]
place.at = [0.0, 4.0, 0.0]
solid.shape = \"box\"
body = {}
script.file = \"counts.rhai\"

[entities.panel]
panel = {}

[entities.title]
parent = \"panel\"
panel = {}
words.says = \"Counting\"
";
const COUNTS: &str = "let seen = [];\n\nfn each_frame(seconds) {\n    seen.push(seconds);\n}\n";
const FRAMES_PLAYED: usize = 30;

#[derive(Default)]
struct Watching {
    asks: bool,
    told: Vec<FrameTold>,
}

impl Overseer for Watching {
    fn oversees(&mut self, mut around: Around<'_>) -> laurus_runtime::Result<Oversight> {
        let is_playing = around.watched.is_some();

        self.told.extend(around.told.take());

        Ok(Oversight {
            asks_for_spans: self.asks && is_playing,
            ..Nobody.oversees(around)?
        })
    }

    fn overlay(&self) -> Option<Overlay<'_>> {
        None
    }
}

fn the_frames_own(told: &FrameTold) -> &OfAThread {
    told.threads
        .iter()
        .find(|of| of.took_them)
        .expect("the thread the frame ran on")
}

fn has(told: &FrameTold, name: &str, doing: Doing) -> bool {
    the_frames_own(told)
        .spans
        .iter()
        .any(|span| (span.name, span.doing) == (name, doing))
}

#[test]
fn a_session_tells_each_frame_by_its_spans_and_the_card_by_the_frame_that_asked_only_while_asked() {
    if gpu_is_skipped() {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };

    let scratch = Scratch::with_a_scene();
    let mut session = session_in(&compositor);
    let mut watching = Watching::default();
    let began = Instant::now();

    session
        .play(&scratch.path("scene.toml"), None, scratch.folders(), || {
            Ok(Game::default())
        })
        .expect("a thread to open a scene on");

    while !session.is_playing() {
        assert!(began.elapsed() < SETTLES_WITHIN);

        session.frame_under(&mut watching).expect("a frame");
    }

    assert!(watching.told.is_empty());

    watching.asks = true;

    while watching.told.len() < FRAMES_TOLD {
        assert!(began.elapsed() < SETTLES_WITHIN);

        session.frame_under(&mut watching).expect("a frame");
    }

    let told = std::mem::take(&mut watching.told);

    for pair in told.windows(2) {
        assert_eq!(pair[0].began + pair[0].took, pair[1].began);
    }

    for frame in &told {
        let of = the_frames_own(frame);

        assert!(frame.meant_to_take > Duration::ZERO);
        assert_eq!(of.missed, 0);
        assert!(has(frame, "play the game", Doing::Working));
        assert!(
            frame
                .threads
                .iter()
                .flat_map(|of| &of.spans)
                .any(|span| span.name == "everything_stands")
        );
        assert!(has(frame, "wait until a frame is due", Doing::Waiting));

        for span in &of.spans {
            assert!(span.began >= frame.began, "{span:?}");
            assert!(span.ended() <= frame.began + frame.took, "{span:?}");
        }
    }

    let drawn = told
        .iter()
        .filter(|frame| frame.run.is_some())
        .collect::<Vec<_>>();
    let mut landed = 0;

    for frame in &drawn[..drawn.len() - FRAMES_ON_THEIR_WAY] {
        let measured = told
            .iter()
            .map(|later| &later.measured)
            .find(|measured| Some(measured.run) == frame.run)
            .expect("the card is heard of a few frames later");

        assert!(!measured.passes.is_empty());

        landed += 1;

        if let Some(began) = measured.began {
            assert!(began + LEAST_APART >= frame.began);
        }
    }

    assert!(landed > 0);

    watching.asks = false;
    session.frame_under(&mut watching).expect("a frame");
    watching.told.clear();

    for _ in 0..3 {
        session.frame_under(&mut watching).expect("a frame");
    }

    assert!(watching.told.is_empty());
    assert!(!are_spans_recorded());
}

pub fn a_hum(samples: u32) -> Vec<u8> {
    let bytes = samples * 2;
    let rate = 48_000_u32;

    [
        b"RIFF".as_slice(),
        &(36 + bytes).to_le_bytes(),
        b"WAVEfmt ",
        &16_u32.to_le_bytes(),
        &1_u16.to_le_bytes(),
        &1_u16.to_le_bytes(),
        &rate.to_le_bytes(),
        &(rate * 2).to_le_bytes(),
        &2_u16.to_le_bytes(),
        &16_u16.to_le_bytes(),
        b"data",
        &bytes.to_le_bytes(),
    ]
    .concat()
    .into_iter()
    .chain((0..bytes).map(|_| 0))
    .collect()
}

#[test]
fn a_stage_tells_what_its_sounds_and_parts_hold_and_no_more_than_the_system_does() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let scene = scratch.path("scene.toml");
    let written = fs::read_to_string(&scene).expect("a scene");

    fs::create_dir_all(scratch.path("sounds")).expect("a folder");
    fs::write(scratch.path("sounds/hum.wav"), a_hum(SAMPLES)).expect("a sound");

    let gpu = gpu();
    let held = |written: &str| {
        fs::write(&scene, written).expect("a scene");

        Stage::open(&gpu, &scene, &scratch.folders(), Game::default())
            .expect("a stage")
            .holds()
    };
    let of = |held: &[(HeldBesides, u64)], what: HeldBesides| {
        held.iter()
            .find_map(|(of, bytes)| (*of == what).then_some(*bytes))
            .expect("every kind is told")
    };

    let without = held(&written);
    let with = held(&format!("{written}{A_HUM}"));

    assert_eq!(of(&without, HeldBesides::Sounds), 0);
    assert_eq!(
        of(&with, HeldBesides::Sounds),
        u64::from(SAMPLES) * size_of::<f32>() as u64
    );
    assert!(of(&with, HeldBesides::Parts) > of(&without, HeldBesides::Parts));

    let together: u64 = with.iter().map(|(_, bytes)| bytes).sum();

    assert!(resident().is_some_and(|resident| together < resident));
}

#[test]
fn a_stage_tells_what_its_solid_shapes_scripts_and_interface_hold_once_it_played() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let scene = scratch.path("scene.toml");
    let written = fs::read_to_string(&scene).expect("a scene");

    fs::write(scratch.path("counts.rhai"), COUNTS).expect("a script");

    let gpu = gpu();
    let held = |written: &str| {
        fs::write(&scene, written).expect("a scene");

        let mut stage =
            Stage::open(&gpu, &scene, &scratch.folders(), Game::default()).expect("a stage");

        for _ in 0..FRAMES_PLAYED {
            stage.advance(Duration::from_secs(1) / 60);
        }

        stage.holds()
    };

    let without = held(&written);
    let with = held(&format!("{written}{A_CRATE}"));

    for what in [
        HeldBesides::Solids,
        HeldBesides::Scripts,
        HeldBesides::Interface,
    ] {
        let of = |held: &[(HeldBesides, u64)]| {
            held.iter()
                .find_map(|(of, bytes)| (*of == what).then_some(*bytes))
                .expect("every kind is told")
        };

        assert!(
            of(&with) > of(&without),
            "{what:?} in {with:?}, {without:?}"
        );
    }
}

fn time_this_thread_has_worked() -> Duration {
    let told = fs::read_to_string("/proc/thread-self/schedstat").expect("the system tells");
    let nanoseconds = told.split_whitespace().next().expect("a number");

    Duration::from_nanos(nanoseconds.parse().expect("a number"))
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_frame_costs_while_nobody_looks_and_while_somebody_does() {
    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };
    let scratch = Scratch::with_a_scene();
    let mut session = session_in(&compositor);
    let mut watching = Watching::default();
    let began = Instant::now();
    let mut costs = [Vec::new(), Vec::new()];
    let mut spans = 0;

    session
        .play(&scratch.path("scene.toml"), None, scratch.folders(), || {
            Ok(Game::default())
        })
        .expect("a thread to open a scene on");

    while !session.is_playing() {
        assert!(began.elapsed() < SETTLES_WITHIN);

        session.frame_under(&mut watching).expect("a frame");
    }

    for _ in 0..FRAMES_MEASURED {
        session.frame_under(&mut watching).expect("a frame");
    }

    for round in 0..ROUNDS_MEASURED * 2 {
        let asks = round % 2 == 1;

        watching.asks = asks;
        session.frame_under(&mut watching).expect("a frame");
        session.frame_under(&mut watching).expect("a frame");
        watching.told.clear();

        let before = time_this_thread_has_worked();

        for _ in 0..FRAMES_MEASURED {
            session.frame_under(&mut watching).expect("a frame");
        }

        costs[usize::from(asks)]
            .push((time_this_thread_has_worked() - before) / FRAMES_MEASURED as u32);
        spans = watching.told.last().map_or(spans, |told| {
            told.threads.iter().map(|of| of.spans.len()).sum()
        });
    }

    for of in &mut costs {
        of.sort_unstable();
    }

    println!("a frame while nobody looks {:?}", costs[0]);
    println!(
        "a frame while somebody does {:?}, of {spans} spans",
        costs[1]
    );
}
