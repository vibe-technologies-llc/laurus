use std::{
    collections::BTreeSet,
    fs::File,
    io,
    path::{Path, PathBuf},
    sync::mpsc::{Sender, channel},
    thread::sleep,
    time::{Duration, Instant},
};

use laurus_color::{Curve, Mixing, Primaries, Range};
use laurus_core::{
    av1::{Frame, Sequence},
    records_spans, takes_spans,
};
use laurus_video::{
    Error, Film, Handover, MediaSource, Planes, Rolling, Screen, Shot, Still, Subsampled, Unfit,
};

const SIZE: [u32; 2] = [64, 32];
const FRAMES: u32 = 12;
const FRAMES_A_SECOND: f64 = 24.0;
const TICK: f64 = 1e-3;
const LONGEST_WAIT: Duration = Duration::from_secs(20);

fn opens(path: &Path) -> io::Result<Box<dyn MediaSource>> {
    Ok(Box::new(File::open(path)?))
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(name)
}

fn made_from(frame: u32) -> Planes {
    let [width, height] = SIZE;

    let luma = (0..height)
        .flat_map(|row| {
            (0..width).map(move |column| 16 + (column * 3 + row * 2 + frame * 16) % 220)
        })
        .map(|sample| sample as u16)
        .collect();
    let blue = (0..height / 2)
        .flat_map(|_| (0..width / 2).map(move |column| 64 + (column * 4 + frame * 8) % 128))
        .map(|sample| sample as u16)
        .collect();
    let red = (0..height / 2)
        .flat_map(|row| (0..width / 2).map(move |_| 64 + (row * 6 + frame * 4) % 128))
        .map(|sample| sample as u16)
        .collect();

    Planes {
        size: SIZE,
        bits: 8,
        subsampled: Subsampled::Both,
        samples: [luma, blue, red],
    }
}

fn next_of<S: Screen>(rolling: &mut Rolling<S>, at: f64) -> Option<Still<S::Texels>> {
    let began = Instant::now();

    loop {
        if let Some(still) = rolling.at(at) {
            return Some(still);
        }

        if rolling.has_ended() || began.elapsed() > LONGEST_WAIT {
            return None;
        }

        sleep(Duration::from_millis(1));
    }
}

fn frame_at(seconds: f64) -> u32 {
    (seconds * FRAMES_A_SECOND + 0.5) as u32
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum By {
    TheCard,
    TheProcessor,
}

struct GivesUpAfter {
    pictures: usize,
    says: Sender<Handover<Unfit>>,
}

impl Screen for GivesUpAfter {
    type Texels = By;
    type Taken = ();
    type Error = Unfit;

    fn decodes_films(&self) -> bool {
        true
    }

    fn takes(&mut self, _: &Sequence) -> Result<(), Unfit> {
        Ok(())
    }

    fn decodes(&mut self, _: &Frame<'_>) -> Result<(), Unfit> {
        self.pictures = self.pictures.checked_sub(1).ok_or(Unfit::EndsEarly)?;

        Ok(())
    }

    fn develops(&mut self, shot: Shot<'_, ()>) -> Result<By, Unfit> {
        Ok(match shot {
            Shot::Taken(()) => By::TheCard,
            Shot::Decoded(_) => By::TheProcessor,
        })
    }

    fn hands_over(&mut self, why: Handover<Unfit>) {
        self.says.send(why).ok();
    }
}

fn a_tone_film() -> Film {
    Film::open(&fixture("opus.webm"), opens).expect("a film")
}

#[test]
fn a_film_made_without_loss_is_decoded_to_the_very_samples_it_was_made_from() {
    let film = a_tone_film();
    let converter = film.converter();
    let mut rolling = film.rolls(0.0).expect("a rolling film");

    let mut seen = Vec::new();

    while let Some(still) = next_of(&mut rolling, f64::MAX) {
        seen.push(still);

        if rolling.has_ended() {
            break;
        }

        sleep(Duration::from_millis(20));
    }

    assert_eq!(film.size(), SIZE);
    assert!((film.lasts().expect("how long it lasts") - 0.5).abs() < 0.01);
    assert!(rolling.take_failure().is_none());
    assert!(!seen.is_empty());

    for still in &seen {
        let frame = frame_at(still.seconds);

        assert!((still.seconds - f64::from(frame) / FRAMES_A_SECOND).abs() < TICK);
        assert_eq!(still.size, SIZE);
        assert!(
            still.texels == converter.halves(&made_from(frame)),
            "frame {frame}"
        );
    }
}

#[test]
fn the_thread_that_rolls_a_film_tells_what_it_does() {
    records_spans(true);

    let mut rolling = a_tone_film().rolls(0.0).expect("a rolling film");
    let mut of_the_film = BTreeSet::new();
    let mut of_any = BTreeSet::new();

    while next_of(&mut rolling, f64::MAX).is_some() {
        for of in takes_spans() {
            let named = of.spans.iter().map(|span| span.name);

            of_any.extend(named.clone());

            if of.named.as_deref() == Some("laurus-film") {
                of_the_film.extend(named);
            }
        }
    }

    for name in [
        "find a key picture",
        "decode a picture",
        "develop a picture",
        "wait until a picture is wanted",
    ] {
        assert!(of_the_film.contains(name), "{name} in {of_the_film:?}");
    }

    assert!(of_any.contains("convert rows of a picture"), "{of_any:?}");
}

#[test]
fn every_still_is_shown_in_its_turn_and_none_after_the_last() {
    let film = a_tone_film();
    let mut rolling = film.rolls(0.0).expect("a rolling film");

    let shown: Vec<u32> = (0..FRAMES)
        .filter_map(|frame| next_of(&mut rolling, (f64::from(frame) + 0.5) / FRAMES_A_SECOND))
        .map(|still| frame_at(still.seconds))
        .collect();

    assert_eq!(shown, (0..FRAMES).collect::<Vec<_>>());
    assert!(next_of(&mut rolling, 10.0).is_none());
    assert!(rolling.has_ended());
    assert_eq!(rolling.dropped(), 0);
}

#[test]
fn a_still_shown_early_is_held_and_those_late_are_dropped() {
    let film = a_tone_film();
    let mut rolling = film.rolls(0.0).expect("a rolling film");

    let first = next_of(&mut rolling, 0.0).expect("the first still");

    sleep(Duration::from_millis(500));

    let held = rolling.at(0.03);
    let late = 4.0 / FRAMES_A_SECOND + 0.01;
    let mut shown = Vec::new();

    while shown.last() != Some(&4) {
        shown.push(frame_at(
            next_of(&mut rolling, late).expect("a later still").seconds,
        ));
    }

    assert_eq!(frame_at(first.seconds), 0);
    assert!(held.is_none());
    assert!(shown.is_sorted() && shown.len() < 4, "{shown:?}");
    assert_eq!(shown.len() + rolling.dropped(), 4);
    assert!(rolling.at(late).is_none());
}

#[test]
fn a_film_rolled_from_a_place_shows_what_is_there_though_its_key_is_before_it() {
    let film = a_tone_film();
    let converter = film.converter();

    for (from, frame) in [(0.3, 7), (0.17, 4), (0.45, 10), (0.0, 0)] {
        let mut rolling = film.rolls(from).expect("a rolling film");

        let still = next_of(&mut rolling, from).expect("a still");

        assert_eq!(frame_at(still.seconds), frame, "from {from}");
        assert!(still.seconds <= from + TICK && from < still.seconds + still.lasts);
        assert!(still.texels == converter.halves(&made_from(frame)));
    }
}

#[test]
fn colour_is_read_from_what_the_stream_says_of_it() {
    let tone = a_tone_film();
    let hdr = Film::open(&fixture("pq.webm"), opens).expect("a film");

    assert_eq!(tone.coded().primaries, Primaries::BT709);
    assert_eq!(tone.coded().curve, Curve::Bt1886);
    assert_eq!(tone.coded().range, Range::Limited);
    assert_eq!(hdr.coded().primaries, Primaries::BT2020);
    assert_eq!(hdr.coded().curve, Curve::Pq);
    assert_eq!(
        hdr.coded().mixing,
        Mixing::weighed_as(Primaries::BT2020).expect("weights")
    );
    assert_eq!(hdr.coded().range, Range::Full);
    assert_eq!(hdr.bits(), 10);

    let mut rolling = hdr.rolls(0.0).expect("a rolling film");

    let still = next_of(&mut rolling, 0.0).expect("a still");
    let texel = |x: usize| -> [f32; 3] {
        let at = x * 8;

        [0, 1, 2].map(|part| {
            let bits =
                u16::from_ne_bytes([still.texels[at + part * 2], still.texels[at + part * 2 + 1]]);

            of_a_half(bits)
        })
    };
    let dark = hdr.coded().working([64, 512, 512], 10).expect("a colour");
    let bright = hdr.coded().working([940, 512, 700], 10).expect("a colour");

    for (found, wanted) in texel(0).iter().zip(dark) {
        assert!((f64::from(*found) - wanted).abs() < 1e-3 * wanted.abs().max(1.0));
    }

    for (found, wanted) in texel(31).iter().zip(bright) {
        assert!(
            (f64::from(*found) - wanted).abs() < 3e-3 * wanted.abs().max(1.0),
            "{found} {wanted}"
        );
    }

    assert!(bright[0] > 10.0 && bright[0] > bright[1]);
}

fn of_a_half(bits: u16) -> f32 {
    let sign = if bits & 0x8000 == 0 { 1.0 } else { -1.0 };
    let exponent = i32::from((bits >> 10) & 0x1f);
    let fraction = f32::from(bits & 0x3ff);

    sign * if exponent == 0 {
        fraction * 2f32.powi(-24)
    } else {
        (1.0 + fraction / 1024.0) * 2f32.powi(exponent - 15)
    }
}

#[test]
fn a_file_that_is_no_film_is_refused_and_one_broken_inside_ends_without_a_panic() {
    let scratch =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("films-{}", std::process::id()));

    std::fs::create_dir_all(&scratch).expect("a folder");

    let whole = std::fs::read(fixture("opus.webm")).expect("a film");
    let nonsense = scratch.join("nonsense.webm");
    let cut = scratch.join("cut.webm");
    let spoiled = scratch.join("spoiled.webm");

    std::fs::write(&nonsense, b"this is no film at all").expect("written");
    std::fs::write(&cut, &whole[..whole.len() / 2]).expect("written");

    let mut broken = whole.clone();

    for byte in broken.iter_mut().skip(whole.len() / 3).step_by(7) {
        *byte ^= 0x5a;
    }

    std::fs::write(&spoiled, &broken).expect("written");

    let refused = Film::open(&nonsense, opens);
    let missing = Film::open(&scratch.join("missing.webm"), opens);

    for path in [&cut, &spoiled] {
        if let Ok(film) = Film::open(path, opens) {
            let mut rolling = film.rolls(0.0).expect("a rolling film");

            while next_of(&mut rolling, f64::MAX).is_some() && !rolling.has_ended() {}

            rolling.take_failure();
        }
    }

    std::fs::remove_dir_all(&scratch).ok();

    assert!(matches!(refused, Err(Error::OfNoKnownForm { .. })));
    assert!(matches!(missing, Err(Error::Opening { .. })));
}

#[test]
fn a_card_that_gives_up_hands_the_rest_to_the_processor_and_no_still_is_lost_or_shown_twice() {
    for pictures in [0, 1, 4, 7, usize::MAX] {
        let (says, said) = channel();
        let screen = GivesUpAfter { pictures, says };
        let mut rolling = a_tone_film().rolls_on(screen, 0.0).expect("a rolling film");

        let shown: Vec<(u32, By)> = (0..FRAMES)
            .filter_map(|frame| next_of(&mut rolling, (f64::from(frame) + 0.5) / FRAMES_A_SECOND))
            .map(|still| (frame_at(still.seconds), still.texels))
            .collect();
        let frames: Vec<u32> = shown.iter().map(|(frame, _)| *frame).collect();
        let by_the_card = shown
            .iter()
            .take_while(|(_, by)| *by == By::TheCard)
            .count();

        assert_eq!(frames, (0..FRAMES).collect::<Vec<_>>(), "after {pictures}");
        assert!(by_the_card <= pictures && (by_the_card > 0) == (pictures > 0));
        assert!(
            shown[by_the_card..]
                .iter()
                .all(|(_, by)| *by == By::TheProcessor)
        );
        assert!(next_of(&mut rolling, 10.0).is_none() && rolling.has_ended());
        assert!(rolling.take_failure().is_none());
        assert_eq!(
            said.try_iter().count(),
            usize::from(by_the_card < FRAMES as usize)
        );
    }
}
