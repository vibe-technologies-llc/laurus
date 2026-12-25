use std::{
    env, fs,
    fs::File,
    io::{Cursor, Seek as _, SeekFrom},
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicUsize, Ordering},
};

use super::{Cut, Tailoring, tailored};
use crate::{Clip, Error, Piece, RATE, wave::wave};

const LOUD: i16 = 16_384;

static WRITTEN: AtomicUsize = AtomicUsize::new(0);

struct Source(PathBuf);

impl Source {
    fn of(channels: u16, samples: &[i16]) -> Self {
        let path = env::temp_dir().join(format!(
            "laurus-tailoring-{}-{}.wav",
            process::id(),
            WRITTEN.fetch_add(1, Ordering::Relaxed)
        ));

        fs::write(&path, wave(channels, RATE, samples)).expect("a file");

        Self(path)
    }

    fn cut(&self, tailoring: Tailoring) -> (Cut, Vec<u8>) {
        let mut into = Cursor::new(Vec::new());

        let cut = tailored(
            (&self.0, |path: &Path| Ok(Box::new(File::open(path)?))),
            &tailoring,
            &mut into,
        )
        .expect("a sound");

        (cut, into.into_inner())
    }

    fn heard(&self, tailoring: Tailoring) -> (Cut, Vec<f32>) {
        let (cut, bytes) = self.cut(tailoring);
        let clip = Clip::read(bytes, None).expect("a clip");

        assert_eq!(clip.frames() as u64, cut.frames);
        assert_eq!((clip.rate(), clip.channels()), (cut.rate, cut.channels));

        (cut, clip.samples().to_vec())
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        fs::remove_file(&self.0).ok();
    }
}

fn quiet_around(loud: usize, quiet: [usize; 2]) -> Vec<i16> {
    [
        vec![3; quiet[0]],
        [LOUD, -LOUD].repeat(loud / 2),
        vec![-3; quiet[1]],
    ]
    .concat()
}

fn walk(frames: usize) -> Vec<i16> {
    let mut at = 12_345_u32;

    (0..frames)
        .map(|_| {
            at = at.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);

            (at >> 18) as i16 - 8_192
        })
        .collect()
}

fn as_heard(samples: &[i16]) -> Vec<f32> {
    samples
        .iter()
        .map(|sample| f32::from(*sample) / 32_768.0)
        .collect()
}

#[test]
fn a_sound_made_mono_is_the_mean_of_its_channels_and_never_clips() {
    let source = Source::of(
        2,
        &[i16::MIN, i16::MIN, LOUD, 0, LOUD, -LOUD, i16::MAX, i16::MAX],
    );

    let (cut, samples) = source.heard(Tailoring {
        mono: true,
        ..Tailoring::default()
    });

    assert_eq!(cut.channels, 1);
    assert_eq!(samples, [-1.0, 0.25, 0.0, 32_767.0 / 32_768.0]);
}

#[test]
fn quiet_is_cut_but_for_a_few_milliseconds_that_fade() {
    let source = Source::of(1, &quiet_around(4_800, [24_000, 12_000]));

    let (cut, samples) = source.heard(Tailoring {
        silence_under: Some(-60.0),
        ..Tailoring::default()
    });

    assert_eq!(cut.cut_before, 24_000 - 240);
    assert_eq!(cut.frames, 4_800 + 2 * 240);
    assert!(samples[0].abs() < 1e-6);
    assert!(samples[samples.len() - 1].abs() < 1e-6);
    assert!(samples[..240].is_sorted());
    assert_eq!(samples[240..5_040], as_heard(&quiet_around(4_800, [0, 0])));
}

#[test]
fn a_sound_that_is_loud_to_its_ends_is_left_as_it_is() {
    let samples = quiet_around(4_800, [100, 0]);

    let (cut, heard) = Source::of(1, &samples).heard(Tailoring {
        silence_under: Some(-60.0),
        ..Tailoring::default()
    });

    assert_eq!(cut.cut_before, 0);
    assert_eq!(heard, as_heard(&samples));
}

#[test]
fn a_sound_that_is_all_quiet_is_kept_as_a_short_silence_and_told() {
    let (cut, samples) = Source::of(2, &[2; 96_000]).heard(Tailoring {
        silence_under: Some(-60.0),
        loops_over: Some(0.1),
        ..Tailoring::default()
    });

    assert!(cut.is_all_quiet);
    assert_eq!(cut.frames, 480);
    assert!(samples.iter().all(|sample| *sample == 0.0));
}

#[test]
fn a_loop_goes_on_at_its_end_with_the_very_sample_it_begins_with() {
    let recorded = walk(9_600);
    let whole = as_heard(&recorded);

    let (cut, samples) = Source::of(1, &recorded).heard(Tailoring {
        loops_over: Some(0.05),
        ..Tailoring::default()
    });

    assert_eq!((cut.frames, cut.looped_over), (7_200, 2_400));
    assert_eq!(samples[0], whole[7_200]);
    assert_eq!(samples[7_199], whole[7_199]);
    assert_eq!(samples[2_400..], whole[2_400..7_200]);

    let halfway = (whole[1_200] + whole[8_400]) * 0.5_f32.sqrt();

    assert!((samples[1_200] - halfway).abs() < 1e-6);
}

#[test]
fn a_loop_longer_than_half_of_a_sound_is_faded_over_half_of_it() {
    let (cut, _) = Source::of(1, &walk(1_000)).heard(Tailoring {
        loops_over: Some(20.0),
        ..Tailoring::default()
    });

    assert_eq!((cut.frames, cut.looped_over), (500, 500));
}

#[test]
fn all_three_are_done_in_their_order() {
    let mut recorded = Vec::new();

    for (at, sample) in walk(48_000).into_iter().enumerate() {
        let is_heard = (4_800..43_200).contains(&at);

        recorded.extend(if is_heard {
            [sample, sample / 2]
        } else {
            [LOUD, -LOUD]
        });
    }

    let mono: Vec<f32> = as_heard(&recorded)
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| (pair[0] + pair[1]) / 2.0)
        .collect();
    let first = mono.iter().position(|one| one.abs() > 0.01).expect("loud");
    let last = mono.iter().rposition(|one| one.abs() > 0.01).expect("loud");

    let (cut, samples) = Source::of(2, &recorded).heard(Tailoring {
        mono: true,
        silence_under: Some(-40.0),
        loops_over: Some(0.1),
    });

    let from = first - 240;
    let frames = last + 1 + 240 - from - 4_800;

    assert_eq!(cut.cut_before, from as u64);
    assert_eq!(cut.frames, frames as u64);
    assert_eq!(samples[4_800..], mono[from + 4_800..from + frames]);
}

#[test]
fn a_long_one_is_streamed_as_it_would_be_read_whole_and_says_how_long_it_is() {
    let source = Source::of(1, &walk(RATE as usize * 40));
    let (cut, bytes) = source.cut(Tailoring {
        loops_over: Some(1.0),
        ..Tailoring::default()
    });
    let whole = Clip::read(bytes.clone(), None).expect("a clip");
    let kept = Source(source.0.with_extension("kept"));

    fs::write(&kept.0, bytes).expect("a file");

    let Piece::Reel(reel) = Piece::read(&kept.0).expect("a piece") else {
        panic!("a long sound is streamed");
    };
    let mut decoding = reel.decoded().expect("a reel");
    let mut streamed = Vec::new();
    let mut packet = Vec::new();

    while decoding.next(&mut packet).expect("a packet").is_some() {
        streamed.extend_from_slice(&packet);
    }

    assert_eq!(cut.frames, u64::from(RATE) * 39);
    assert_eq!(reel.frames(), cut.frames);
    assert!(streamed == whole.samples());
}

#[test]
fn what_is_written_after_something_else_stands_after_it_whole() {
    let source = Source::of(1, &walk(4_800));
    let tailoring = Tailoring {
        loops_over: Some(0.01),
        ..Tailoring::default()
    };

    let (_, alone) = source.cut(tailoring);
    let mut into = Cursor::new(b"before".to_vec());

    into.seek(SeekFrom::End(0)).expect("a place");
    tailored(
        (&source.0, |path: &Path| Ok(Box::new(File::open(path)?))),
        &tailoring,
        &mut into,
    )
    .expect("a sound");

    assert_eq!(into.into_inner(), [b"before".as_slice(), &alone].concat());
}

#[test]
fn what_holds_no_sound_is_refused() {
    let source = Source::of(1, &[]);
    let refused = tailored(
        (&source.0, |path: &Path| Ok(Box::new(File::open(path)?))),
        &Tailoring::default(),
        &mut Cursor::new(Vec::new()),
    );

    assert!(matches!(
        refused,
        Err(Error::HoldsNoSound | Error::OfNoKnownForm { .. } | Error::BreaksOff { .. })
    ));
}
