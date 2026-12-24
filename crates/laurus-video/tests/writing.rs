use std::{
    fs::{self, File},
    io::{self, Cursor},
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU32, Ordering},
    thread::sleep,
    time::{Duration, Instant},
};

use laurus_color::{Curve, Primaries, Range, Volume};
use laurus_video::{
    BITS_WRITTEN, Coder, Colours, Error, Film, MediaSource, Planes, Rate, Still, Subsampled,
    Writing,
};

const SIZE: [u32; 2] = [96, 64];
const LONGEST_WAIT: Duration = Duration::from_secs(60);
const HALF_A_TICK: f64 = 0.000_501;
const MOST_OF_THE_LIGHT_LOST: f32 = 0.02;
const HDR: Colours = Colours::Hdr10 {
    mastered: Volume {
        primaries: Primaries::BT2020,
        minimum: 0.005,
        maximum: 1000.0,
    },
};

struct Written(PathBuf);

impl Drop for Written {
    fn drop(&mut self) {
        fs::remove_file(&self.0).ok();
    }
}

fn opens(path: &Path) -> io::Result<Box<dyn MediaSource>> {
    Ok(Box::new(File::open(path)?))
}

fn kept(bytes: &[u8]) -> Written {
    static MADE: AtomicU32 = AtomicU32::new(0);

    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "written-{}-{}.webm",
        process::id(),
        MADE.fetch_add(1, Ordering::Relaxed)
    ));

    fs::write(&path, bytes).expect("a file for the film");

    Written(path)
}

fn picture(coder: &Coder, number: u32) -> Planes {
    let [width, height] = SIZE;

    let signal: Vec<[f32; 3]> = (0..height)
        .flat_map(|y| {
            (0..width).map(move |x| {
                let across = (x + number * 2) as f32 / 200.0;
                let down = y as f32 / height as f32;

                [across.min(1.0), down, 0.5 + 0.4 * (across * 8.0).sin()]
            })
        })
        .collect();

    coder.planes(SIZE, &signal)
}

fn written(rate: Rate, colours: Colours, pictures: u32) -> Vec<u8> {
    let coder = Coder::of(colours).expect("a coder");
    let frames_of_a_picture = 48_000 / rate.a_second() as usize;

    let mut writing =
        Writing::begins(Cursor::new(Vec::new()), SIZE, rate, colours).expect("a film begun");

    for number in 0..pictures {
        writing
            .takes(&picture(&coder, number))
            .expect("a picture taken");
        writing
            .hears(&vec![0.0; frames_of_a_picture * 2])
            .expect("sound taken");
    }

    writing.ends().expect("a film ended").into_inner()
}

fn stills(film: &Film, rate: Rate, pictures: u32) -> Vec<Still> {
    let mut rolling = film.rolls(0.0).expect("a rolling film");

    (0..pictures)
        .map(|number| {
            let at = f64::from(number) / f64::from(rate.a_second()) + 0.002;
            let began = Instant::now();

            loop {
                if let Some(still) = rolling.at(at) {
                    return still;
                }

                assert!(
                    !rolling.has_ended() && began.elapsed() < LONGEST_WAIT,
                    "picture {number} never came"
                );

                sleep(Duration::from_millis(1));
            }
        })
        .collect()
}

#[test]
fn a_film_written_is_read_back_with_every_picture_in_its_place_and_nearly_as_it_was() {
    for (rate, colours) in [(Rate::TwentyFour, Colours::Bt709), (Rate::Sixty, HDR)] {
        let pictures = 60;
        let file = kept(&written(rate, colours, pictures));
        let film = Film::open(&file.0, opens).expect("a film read back");
        let coder = Coder::of(colours).expect("a coder");
        let converter = film.converter();

        assert_eq!(film.size(), SIZE);
        assert_eq!(film.bits(), BITS_WRITTEN);
        assert_eq!(film.coded().range, Range::Limited);
        assert_eq!(
            film.coded().curve,
            match colours {
                Colours::Bt709 => Curve::Bt1886,
                Colours::Hdr10 { .. } => Curve::Pq,
            }
        );

        let lasts = film.lasts().expect("how long it lasts");
        let meant = f64::from(pictures) / f64::from(rate.a_second());

        assert!((lasts - meant).abs() < 0.001, "{lasts} for {meant}");

        let stills = stills(&film, rate, pictures);

        for (number, still) in (0..pictures).zip(&stills) {
            let at = f64::from(number) / f64::from(rate.a_second());
            let halves = converter.halves(&picture(&coder, number));
            let apart = apart(&halves, &still.texels);

            assert!(
                (still.seconds - at).abs() < HALF_A_TICK,
                "{number}: {} for {at}",
                still.seconds
            );
            assert!(
                apart < MOST_OF_THE_LIGHT_LOST,
                "picture {number} of {colours:?} is {apart} of its light off"
            );
        }
    }
}

fn half(bytes: [u8; 2]) -> f32 {
    let bits = u32::from(u16::from_ne_bytes(bytes));
    let exponent = (bits >> 10) & 0x1f;
    let mantissa = bits & 0x3ff;

    if exponent == 0 {
        mantissa as f32 / 16_777_216.0
    } else {
        f32::from_bits(((exponent + 112) << 23) | (mantissa << 13))
    }
}

fn apart(meant: &[u8], found: &[u8]) -> f32 {
    let texels = meant
        .as_chunks::<2>()
        .0
        .iter()
        .zip(found.as_chunks::<2>().0);
    let (lost, all) = texels
        .map(|(meant, found)| (half(*meant), half(*found)))
        .fold((0.0, 0.0), |(lost, all), (meant, found)| {
            (lost + (meant - found).abs(), all + meant)
        });

    lost / all
}

#[test]
fn the_same_pictures_and_sound_are_written_to_the_same_bytes() {
    let one = written(Rate::Thirty, Colours::Bt709, 30);
    let other = written(Rate::Thirty, Colours::Bt709, 30);

    assert!(one == other);
}

#[test]
fn a_size_no_film_is_made_in_is_refused_before_a_byte_is_written() {
    for size in [[95, 64], [96, 0], [8, 8], [20_000, 64]] {
        let refused = Writing::begins(Cursor::new(Vec::new()), size, Rate::Thirty, Colours::Bt709);

        assert!(
            matches!(refused, Err(Error::NoSizeOfAFilm { width, height }) if [width, height] == size)
        );
    }
}

#[test]
fn a_picture_of_another_shape_and_a_film_of_none_are_refused() {
    let begun = || {
        Writing::begins(Cursor::new(Vec::new()), SIZE, Rate::Thirty, Colours::Bt709)
            .expect("a film begun")
    };

    let of_eight_bits = Planes {
        size: SIZE,
        bits: 8,
        subsampled: Subsampled::Both,
        samples: [vec![0; 96 * 64], vec![0; 48 * 32], vec![0; 48 * 32]],
    };

    assert!(matches!(
        begun().takes(&of_eight_bits),
        Err(Error::OfAnotherShape {
            size: SIZE,
            bits: 8
        })
    ));
    assert!(matches!(begun().ends(), Err(Error::HoldsNoPicture)));
}
