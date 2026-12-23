use std::{
    convert::Infallible,
    fs,
    fs::File,
    path::{Path, PathBuf},
    process,
    sync::{
        Arc,
        mpsc::{Sender, channel},
    },
    thread::sleep,
    time::Duration,
};

use laurus_core::av1::{Frame, Sequence};
use laurus_render::{Gpu, Projector, Samples};
use laurus_video::{Film, Handover, MediaSource, Rolling, Screen, Shot, Still, Stopped};
use laurus_vk::{Device, FilmDecoder, FilmPicture, Instance, Validation};

use crate::{films::from_half, gpu_is_skipped};

const A_TURN_OF_THE_DECODER: Duration = Duration::from_millis(1);
const A_STILL: f64 = 1.0 / 24.0;
const A_STILL_AND_A_HALF: f64 = 1.5 * A_STILL;
const TURNS_UNTIL_A_GAP_IS_PASSED_OVER: u32 = 1_000;
const A_TICK: f64 = 1e-6;
const MOST_LIGHT_APART: f64 = 2e-3;
const BYTES_SPOILED: usize = 4;
const LENGTH_OF_A_PICTURE_AT: usize = 3_796;
const HEADERS_OF_PICTURES_AT: [usize; 3] = [3_797, 3_803, 5_876];
const TILES_OF_PICTURES_AT: [usize; 3] = [2_152, 2_734, 3_254];

type Codes = [Vec<u16>; 3];

struct AsDecoded {
    card: Option<Device>,
    decoder: Option<FilmDecoder>,
    handed_over: Sender<Handover<laurus_vk::Error>>,
}

impl Screen for AsDecoded {
    type Texels = Codes;
    type Taken = FilmPicture;
    type Error = laurus_vk::Error;

    fn decodes_films(&self) -> bool {
        self.card.is_some()
    }

    fn takes(&mut self, sequence: &Sequence) -> Result<(), laurus_vk::Error> {
        self.decoder = match &self.card {
            Some(card) => Some(FilmDecoder::new(card, sequence)?),
            None => None,
        };

        Ok(())
    }

    fn decodes(&mut self, frame: &Frame<'_>) -> Result<FilmPicture, laurus_vk::Error> {
        self.decoder
            .as_mut()
            .expect("a decoder that took the film")
            .decode(frame)
    }

    fn develops(&mut self, shot: Shot<'_, FilmPicture>) -> Result<Codes, laurus_vk::Error> {
        match shot {
            Shot::Taken(picture) => picture.samples(),
            Shot::Decoded(planes) => Ok(planes.samples.clone()),
        }
    }

    fn hands_over(&mut self, why: Handover<laurus_vk::Error>) {
        self.handed_over.send(why).ok();
    }
}

fn opened(path: &Path) -> std::io::Result<Box<dyn MediaSource>> {
    Ok(Box::new(File::open(path)?))
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../laurus-video/tests")
        .join(name)
}

struct Shown {
    stills: Vec<Still<Codes>>,
    handed_over: Option<Handover<laurus_vk::Error>>,
    failed: Option<String>,
}

struct Rolled<S: Screen> {
    stills: Vec<Still<S::Texels>>,
    failed: Option<Stopped<S::Error>>,
}

fn all_of<S: Screen>(mut rolling: Rolling<S>) -> Rolled<S> {
    let mut stills = Vec::new();
    let mut at = 0.0;
    let mut asked_for = 0;

    while !rolling.has_ended() {
        asked_for += 1;

        if let Some(still) = rolling.at(at) {
            at = still.seconds + A_STILL_AND_A_HALF;
            asked_for = 0;
            stills.push(still);
        } else if asked_for > TURNS_UNTIL_A_GAP_IS_PASSED_OVER {
            at += A_STILL;
        } else {
            sleep(A_TURN_OF_THE_DECODER);
        }
    }

    Rolled {
        stills,
        failed: rolling.take_failure(),
    }
}

fn all_shown(path: &Path, card: Option<&Device>) -> Shown {
    let film = Film::open(path, opened).expect("a film");
    let (handed_over, why) = channel();
    let screen = AsDecoded {
        card: card.cloned(),
        decoder: None,
        handed_over,
    };

    let Rolled { stills, failed } = all_of(film.rolls_on(screen, 0.0).expect("a film rolling"));

    Shown {
        stills,
        handed_over: why.iter().reduce(|first, _| first),
        failed: failed.map(|failure| format!("{failure:?}")),
    }
}

fn are_the_same(name: &str, by_the_card: &Shown, by_the_processor: &Shown) {
    assert_eq!(
        by_the_card.stills.len(),
        by_the_processor.stills.len(),
        "{name}"
    );

    for (nth, (found, wanted)) in by_the_card
        .stills
        .iter()
        .zip(&by_the_processor.stills)
        .enumerate()
    {
        assert_eq!(found.size, wanted.size, "{name} {nth}");
        assert!(
            (found.seconds - wanted.seconds).abs() < A_TICK,
            "{name} {nth}"
        );
        assert!(found.texels == wanted.texels, "{name} {nth}");
    }
}

struct Projects {
    projector: Projector,
    _rolls: Sender<Infallible>,
}

impl Screen for Projects {
    type Texels = Vec<u8>;
    type Taken = laurus_render::FilmPicture;
    type Error = laurus_render::Error;

    fn decodes_films(&self) -> bool {
        true
    }

    fn takes(&mut self, sequence: &Sequence) -> laurus_render::Result<()> {
        self.projector.begins(sequence)
    }

    fn decodes(&mut self, frame: &Frame<'_>) -> laurus_render::Result<Self::Taken> {
        self.projector.decodes(frame)
    }

    fn develops(&mut self, shot: Shot<'_, Self::Taken>) -> laurus_render::Result<Vec<u8>> {
        match shot {
            Shot::Taken(picture) => self.projector.projects(picture),

            Shot::Decoded(planes) => self.projector.projects_samples(&Samples {
                size: planes.size,
                subsampled: planes.subsampled,
                planes: [0, 1, 2].map(|plane| &*planes.samples[plane]),
            }),
        }?
        .halves()
    }

    fn hands_over(&mut self, _: Handover<laurus_render::Error>) {}
}

fn every_still_through(film: &Film, projector: Projector) -> Vec<Still<Vec<u8>>> {
    let (rolls, has_ended) = channel();
    let screen = Projects {
        projector,
        _rolls: rolls,
    };

    let stills = all_of(film.rolls_on(screen, 0.0).expect("a film rolling")).stills;

    has_ended.recv().ok();

    stills
}

#[test]
fn what_the_card_decodes_becomes_the_light_the_processor_makes_of_it() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = Gpu::without_a_window(c"laurus tests", laurus_render::Validation::Required)
        .expect("a gpu")
        .compiling_once_used();

    for name in ["hidden.webm", "grained.webm", "whole_colour.webm"] {
        let film = Film::open(&fixture(name), opened).expect("a film");
        let projector = Projector::new(&gpu, Arc::clone(film.tabled())).expect("a projector");

        let found = every_still_through(&film, projector);
        let wanted = all_of(film.rolls(0.0).expect("a film rolling")).stills;

        assert_eq!(found.len(), wanted.len(), "{name}");

        for (found, wanted) in found.iter().zip(&wanted) {
            let parts = |still: &Still<Vec<u8>>| -> Vec<f64> {
                still
                    .texels
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|pair| from_half(u16::from_ne_bytes(*pair)))
                    .collect()
            };
            let farthest = parts(found)
                .iter()
                .zip(parts(wanted))
                .map(|(found, wanted)| (found - wanted).abs() / wanted.abs().max(1.0))
                .fold(0.0, f64::max);

            assert_eq!(found.size, wanted.size, "{name}");
            assert!(farthest < MOST_LIGHT_APART, "{name}: {farthest}");
        }
    }

    let complaints = gpu.complaints();

    assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
}

fn a_card() -> (Instance, Device) {
    let instance = Instance::new(c"laurus tests", Validation::Required).expect("an instance");
    let card = Device::open(&instance).expect("a device that can trace rays");

    (instance, card)
}

#[test]
fn the_card_decodes_every_picture_to_the_very_samples_the_processor_does() {
    if gpu_is_skipped() {
        return;
    }

    let (instance, card) = a_card();

    for (name, stills) in [
        ("opus.webm", 12),
        ("pq.webm", 2),
        ("hidden.webm", 24),
        ("grained.webm", 17),
    ] {
        let by_the_processor = all_shown(&fixture(name), None);
        let by_the_card = all_shown(&fixture(name), Some(&card));

        match &by_the_card.handed_over {
            None => {}
            Some(Handover::Refused {
                source: laurus_vk::Error::FilmNotDecodedHere { .. },
            }) => return,
            Some(why) => panic!("{name}: {why:?}"),
        }

        assert_eq!(by_the_processor.stills.len(), stills, "{name}");

        are_the_same(name, &by_the_card, &by_the_processor);
    }

    let complaints = instance.complaints();

    assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
}

#[test]
fn a_film_the_card_does_not_decode_is_shown_whole_by_the_processor() {
    if gpu_is_skipped() {
        return;
    }

    let (instance, card) = a_card();
    let film = fixture("whole_colour.webm");

    let by_the_processor = all_shown(&film, None);
    let by_the_card = all_shown(&film, Some(&card));
    let complaints = instance.complaints();

    assert!(matches!(
        by_the_card.handed_over,
        Some(Handover::Refused {
            source: laurus_vk::Error::FilmNotDecodedHere { .. }
        })
    ));
    assert!(!by_the_processor.stills.is_empty());

    are_the_same("whole_colour.webm", &by_the_card, &by_the_processor);

    assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
}

struct Spoiled(PathBuf);

impl Spoiled {
    fn at(bytes: usize) -> Self {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("decoding-{}-{bytes}", process::id()));
        let mut film = fs::read(fixture("hidden.webm")).expect("a film");

        for byte in &mut film[bytes..bytes + BYTES_SPOILED] {
            *byte ^= u8::MAX;
        }

        fs::create_dir_all(&folder).expect("a folder");
        fs::write(folder.join("spoiled.webm"), film).expect("written");

        Self(folder)
    }

    fn film(&self) -> PathBuf {
        self.0.join("spoiled.webm")
    }
}

impl Drop for Spoiled {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

#[test]
fn a_film_whose_headers_are_damaged_ends_as_it_does_on_the_processor() {
    if gpu_is_skipped() {
        return;
    }

    let (instance, card) = a_card();

    for at in [LENGTH_OF_A_PICTURE_AT]
        .into_iter()
        .chain(HEADERS_OF_PICTURES_AT)
    {
        let spoiled = Spoiled::at(at);

        let by_the_processor = all_shown(&spoiled.film(), None);
        let by_the_card = all_shown(&spoiled.film(), Some(&card));

        assert!(by_the_processor.failed.is_some(), "{at}");
        assert!(by_the_card.handed_over.is_some(), "{at}");
        assert_eq!(by_the_card.failed, by_the_processor.failed, "{at}");

        are_the_same("spoiled.webm", &by_the_card, &by_the_processor);
    }

    let complaints = instance.complaints();

    assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
}

#[test]
fn a_film_whose_tiles_are_damaged_comes_to_its_end_on_the_card_and_nothing_is_told_wrongly() {
    if gpu_is_skipped() {
        return;
    }

    let (instance, card) = a_card();

    for at in TILES_OF_PICTURES_AT {
        let spoiled = Spoiled::at(at);

        let by_the_processor = all_shown(&spoiled.film(), None);
        let by_the_card = all_shown(&spoiled.film(), Some(&card));

        assert!(
            by_the_card.stills.len() >= by_the_processor.stills.len(),
            "{at}"
        );
    }

    let sound = all_shown(&fixture("hidden.webm"), Some(&card));
    let wanted = all_shown(&fixture("hidden.webm"), None);
    let complaints = instance.complaints();

    are_the_same("hidden.webm", &sound, &wanted);

    assert_eq!(complaints.heard, 0, "{:?}", complaints.kept);
}
