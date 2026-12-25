use std::{
    fs::{self, File},
    path::PathBuf,
    process,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    thread::sleep,
    time::{Duration, Instant},
};

use glam::{DVec3, Vec3};
use laurus_audio::{
    Bands, Clip, Desk, Ears, Heard, MOST_REFLECTIONS, Mixer, Piece, RATE as MIXED, Sounding,
    Taping, VoiceId, desk_and_mixer,
};

use crate::{ogg::Recording, wave::wave};

const RATE: u32 = 8_000;
const LASTS: u32 = 40;
const SPEAKERS: usize = 2;
const FRAMES_OF_A_BLOCK: usize = 64;
const FRAMES_COMPARED: usize = 4_000;
const A_LONG_WAIT: Duration = Duration::from_secs(10);

struct Music {
    form: &'static str,
    bytes: Vec<u8>,
}

struct Scratch {
    folder: PathBuf,
}

impl Scratch {
    fn new() -> Self {
        static MADE: AtomicU32 = AtomicU32::new(0);

        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "streams-{}-{}",
            process::id(),
            MADE.fetch_add(1, Ordering::Relaxed)
        ));

        fs::create_dir_all(&folder).expect("a scratch folder");

        Self { folder }
    }

    fn holding(&self, music: &Music) -> PathBuf {
        let path = self.folder.join("music").with_extension(music.form);

        fs::write(&path, &music.bytes).expect("a file");

        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.folder).ok();
    }
}

fn music(seconds: u32) -> [Music; 2] {
    [
        Music {
            form: "wav",
            bytes: waves(seconds),
        },
        Music {
            form: "opus",
            bytes: Recording::lasting(seconds as usize).written(),
        },
    ]
}

fn waves(seconds: u32) -> Vec<u8> {
    let samples: Vec<i16> = (0..seconds * RATE)
        .flat_map(|frame| {
            let at = f64::from(frame) / f64::from(RATE);
            let rising = (at * at * 60.0).sin();
            let steady = (at * 900.0).sin();

            [rising, steady].map(|sample| (sample * 12_000.0) as i16)
        })
        .collect();

    wave(2, RATE, &samples)
}

fn everywhere() -> Heard {
    Ears {
        at: DVec3::ZERO,
        ahead: Vec3::NEG_Z,
        up: Vec3::Y,
    }
    .hear(&Sounding {
        at: DVec3::ZERO,
        decibels: 0.0,
        pitch: 1.0,
        across: 0.1,
        is_everywhere: true,
        comes_nearer: 0.0,
        passes: Bands::OPEN,
        bent: None,
        sent: 0.0,
        mirrored: [None; MOST_REFLECTIONS],
        parted: None,
        faces: None,
        spread: 0.0,
        falls: None,
    })
}

fn block(mixer: &mut Mixer) -> Vec<f32> {
    let mut samples = vec![0.0; FRAMES_OF_A_BLOCK * SPEAKERS];

    mixer.fill(&mut samples);

    samples
}

fn first_heard(piece: &Piece, from: f64, loops: bool) -> (Desk, VoiceId, Vec<f32>) {
    let (mut desk, mut mixer) = desk_and_mixer();
    let began = Instant::now();
    let mut heard = Vec::new();

    let voice = desk
        .begin(piece, from, loops, everywhere())
        .expect("a voice");

    while heard.len() < FRAMES_COMPARED * SPEAKERS {
        let samples = block(&mut mixer);

        if heard.is_empty() && samples.iter().all(|sample| *sample == 0.0) {
            assert!(began.elapsed() < A_LONG_WAIT, "nothing is heard");

            sleep(Duration::from_millis(2));
        } else {
            heard.extend(samples);
        }
    }

    (desk, voice, heard)
}

fn farthest(one: &[f32], other: &[f32]) -> f32 {
    one.iter()
        .zip(other)
        .map(|(one, other)| (one - other).abs())
        .fold(0.0, f32::max)
}

#[test]
fn music_is_heard_as_the_same_sound_read_whole_is_from_anywhere_in_it_and_round_its_end() {
    let scratch = Scratch::new();

    for written in music(LASTS) {
        let form = written.form;
        let music = Piece::read(&scratch.holding(&written)).expect("music");
        let whole = Piece::Clip(Arc::new(
            Clip::read(written.bytes, Some(form)).expect("a sound read whole"),
        ));

        assert!(matches!(music, Piece::Reel(_)), "{music:?}");
        assert_eq!(music.lasts(), Duration::from_secs(LASTS.into()));

        for from in [1.25, 20.031_25, f64::from(LASTS) - 0.05] {
            let (streaming, streamed_voice, streamed) = first_heard(&music, from, true);
            let (reading, read_voice, read) = first_heard(&whole, from, true);

            let strays_by = farthest(&streamed[SPEAKERS * 64..], &read[SPEAKERS * 64..]);
            let heard_at = [
                streaming.heard_at(streamed_voice),
                reading.heard_at(read_voice),
            ]
            .map(|at| at.expect("where the voice is heard"));
            let should_be = (from + FRAMES_COMPARED as f64 / f64::from(MIXED)) % f64::from(LASTS);

            assert!(read.iter().any(|sample| sample.abs() > 0.05));
            assert!(strays_by < 0.01, "{form} from {from}: {strays_by}");
            assert!(
                heard_at
                    .iter()
                    .all(|at| (at - should_be).abs()
                        < 2.0 * FRAMES_OF_A_BLOCK as f64 / f64::from(MIXED)),
                "{form} from {from}: {heard_at:?} against {should_be}"
            );
        }
    }
}

#[test]
fn music_comes_to_its_end_and_its_voice_is_free() {
    let scratch = Scratch::new();

    for written in music(LASTS) {
        let music = Piece::read(&scratch.holding(&written)).expect("music");

        let (mut desk, mut mixer) = desk_and_mixer();
        let began = Instant::now();
        let voice = desk
            .begin(&music, f64::from(LASTS) - 0.5, false, everywhere())
            .expect("a voice");
        let mut most: f32 = 0.0;

        while desk.is_heard(voice) {
            assert!(began.elapsed() < A_LONG_WAIT, "the music never ends");

            most = block(&mut mixer).into_iter().fold(most, f32::max);
            desk.tidy();
            sleep(Duration::from_micros(500));
        }

        assert!(most > 0.1, "{most}");
    }
}

#[test]
fn a_file_that_goes_while_it_is_named_is_silent_and_a_short_one_is_read_whole() {
    let scratch = Scratch::new();

    for (long, short) in music(LASTS).into_iter().zip(music(2)) {
        let path = scratch.holding(&long);

        let gone = Piece::read(&path).expect("music");
        let (mut desk, mut mixer) = desk_and_mixer();

        fs::remove_file(&path).expect("a file to remove");

        let began = Instant::now();
        let voice = desk.begin(&gone, 0.0, true, everywhere()).expect("a voice");

        while desk.is_heard(voice) {
            assert!(began.elapsed() < A_LONG_WAIT, "the silence never ends");
            assert!(block(&mut mixer).iter().all(|sample| *sample == 0.0));

            desk.tidy();
            sleep(Duration::from_millis(1));
        }

        let short = Piece::read(&scratch.holding(&short)).expect("a sound");

        assert!(matches!(short, Piece::Clip(_)), "{short:?}");
    }
}

#[test]
fn how_long_a_file_lasts_is_told_without_hearing_it_through() {
    let scratch = Scratch::new();

    for music in music(2).into_iter().chain(music(LASTS)) {
        let path = scratch.holding(&music);

        let told =
            Piece::told_to_last(&path, |path| Ok(Box::new(File::open(path)?))).expect("a length");
        let heard = Piece::read(&path).expect("a piece").lasts();

        assert!(
            told.abs_diff(heard) < Duration::from_millis(1),
            "{} {told:?} {heard:?}",
            music.form
        );
    }
}

#[test]
fn a_tape_of_music_read_as_it_goes_misses_nothing_of_it_from_the_first_frame_on() {
    let scratch = Scratch::new();
    let taped = |piece: &Piece| {
        let (mut desk, mixer) = desk_and_mixer();
        let mut taping = Taping::of(mixer);
        let mut heard = Vec::new();

        desk.begin(piece, 0.0, false, everywhere())
            .expect("a voice");

        for picture in 1..=24 * u64::from(LASTS) / 2 {
            heard.extend(taping.until(picture * 2000));
        }

        heard
    };

    for written in music(LASTS) {
        let form = written.form;
        let music = Piece::read(&scratch.holding(&written)).expect("music");
        let whole = Piece::Clip(Arc::new(
            Clip::read(written.bytes, Some(form)).expect("a sound read whole"),
        ));

        let read = taped(&whole);
        let streamed = taped(&music);

        assert_eq!(streamed.len(), read.len());
        assert!(read.iter().any(|sample| sample.abs() > 0.05));
        assert!(farthest(&streamed, &read) < 0.01, "{form}");
        assert!(streamed == taped(&music), "{form} is taped otherwise again");
    }
}

#[test]
fn a_sound_begun_with_a_picture_is_on_the_tape_within_a_block_of_that_picture() {
    let (mut desk, mixer) = desk_and_mixer();
    let mut taping = Taping::of(mixer);
    let click = Piece::Clip(Arc::new(
        Clip::of(48_000, 1, vec![0.5; 480]).expect("a click"),
    ));
    let mut heard = Vec::new();

    for picture in 0..48_u64 {
        if picture % 12 == 0 {
            desk.begin(&click, 0.0, false, everywhere())
                .expect("a voice");
        }

        heard.extend(taping.until((picture + 1) * 2000));
        desk.tidy();
    }

    for picture in (0..48).step_by(12) {
        let begins = picture * 2000 * SPEAKERS;
        let late = heard[begins..]
            .iter()
            .position(|sample| *sample != 0.0)
            .expect("a click")
            / SPEAKERS;

        assert!(late <= FRAMES_OF_A_BLOCK, "{late} frames after {picture}");
        assert!(
            picture == 0
                || heard[begins - 2000 * SPEAKERS..begins]
                    .iter()
                    .all(|sample| *sample == 0.0)
        );
    }
}
