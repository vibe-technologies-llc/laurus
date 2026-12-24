use std::{io::Cursor, time::Duration};

use laurus_audio::Clip;
use laurus_video::Rate;

use super::{frames_heard_by, pictures_within, time_of, wave::Wave};

const AN_HOUR_IN_PICTURES: u64 = 60 * 60 * 24;

#[test]
fn a_time_has_every_picture_that_begins_in_it_and_none_for_a_rounding_of_its_end() {
    let within = |milliseconds, rate| pictures_within(Duration::from_millis(milliseconds), rate);

    assert_eq!(within(1000, Rate::TwentyFour), 24);
    assert_eq!(within(1000, Rate::Thirty), 30);
    assert_eq!(within(1000, Rate::Sixty), 60);
    assert_eq!(within(1005, Rate::Thirty), 30);
    assert_eq!(within(1020, Rate::Thirty), 31);
    assert_eq!(within(0, Rate::Thirty), 0);
}

#[test]
fn the_time_and_the_sound_of_a_picture_do_not_stray_over_an_hour() {
    let hour = time_of(AN_HOUR_IN_PICTURES, Rate::TwentyFour);

    assert_eq!(hour, Duration::from_secs(60 * 60));
    assert_eq!(frames_heard_by(hour), 48_000 * 60 * 60);
    assert_eq!(frames_heard_by(time_of(1, Rate::Sixty)), 800);
    assert_eq!(frames_heard_by(time_of(1, Rate::Thirty)), 1600);
    assert_eq!(frames_heard_by(time_of(1, Rate::TwentyFour)), 2000);
}

#[test]
fn a_wave_is_read_as_it_was_written_past_what_whole_numbers_hold() {
    let mut wave = Wave::begins(Cursor::new(Vec::new()), 2, 48_000).expect("a wave");

    for samples in [&[0.0, 0.25][..], &[-0.5, 1.5]] {
        wave.hears(samples).expect("samples");
    }

    let written = wave.ends().expect("a whole wave").into_inner();
    let clip = Clip::read(written, Some("wav")).expect("a clip");

    assert_eq!((clip.rate(), clip.channels()), (48_000, 2));
    assert_eq!(clip.samples(), [0.0, 0.25, -0.5, 1.5]);
}
