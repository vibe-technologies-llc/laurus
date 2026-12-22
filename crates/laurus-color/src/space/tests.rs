use super::{ColoursIn, Pieces, Space, Tone};
use crate::{
    coded::Curve,
    matrix::Matrix,
    primaries::{Chromaticity, Primaries},
    transfer::Transfer,
};

const POWER_OF_ADOBE_RGB: f64 = 563.0 / 256.0;
const ADOBE_RGB: Primaries = Primaries {
    red: Chromaticity::at(0.64, 0.33),
    green: Chromaticity::at(0.21, 0.71),
    blue: Chromaticity::at(0.15, 0.06),
    white: Chromaticity::D65,
};
const PROPHOTO: Primaries = Primaries {
    red: Chromaticity::at(0.7347, 0.2653),
    green: Chromaticity::at(0.1596, 0.8404),
    blue: Chromaticity::at(0.0366, 0.0001),
    white: Chromaticity::at(0.3457, 0.3585),
};
const ADOBE_RGB_AS_ITS_PROFILE_CARRIES_IT: Matrix = Matrix::of_rows([
    [0.609_74, 0.205_28, 0.149_19],
    [0.311_11, 0.625_67, 0.063_22],
    [0.019_47, 0.060_87, 0.744_57],
]);
const SRGB_AS_ITS_PROFILE_CARRIES_IT: Matrix = Matrix::of_rows([
    [0.436_07, 0.385_15, 0.143_07],
    [0.222_49, 0.716_87, 0.060_61],
    [0.013_92, 0.097_08, 0.714_10],
]);
const PROPHOTO_AS_IT_IS_PUBLISHED: Matrix = Matrix::of_rows([
    [0.797_674_9, 0.135_191_7, 0.031_353_4],
    [0.288_040_2, 0.711_874_1, 0.000_085_7],
    [0.0, 0.0, 0.825_21],
]);
const SRGB_AS_A_PROFILE_WRITES_IT: Pieces = Pieces {
    power: 2.4,
    scale: 1.0 / 1.055,
    offset: 0.055 / 1.055,
    raised_by: 0.0,
    straight_below: 0.040_45,
    slope: 1.0 / 12.92,
    straight_raised_by: 0.0,
};

fn alike(tone: Tone) -> [Tone; 3] {
    [tone.clone(), tone.clone(), tone]
}

fn close(found: [f64; 3], wanted: [f64; 3], tolerance: f64) -> bool {
    (0..3).all(|part| (found[part] - wanted[part]).abs() < tolerance)
}

fn light_of(space: &Space, signal: [f64; 3]) -> [f64; 3] {
    space.working([0, 1, 2].map(|part| space.channel(part, signal[part])))
}

fn kept_as(space: &Space, signal: [f64; 3]) -> [f64; 3] {
    space
        .taken_into(space.narrowest())
        .expect("a gamut")
        .signal([0, 1, 2].map(|part| space.channel(part, signal[part])))
}

#[test]
fn a_profile_and_the_primaries_it_was_made_of_are_one_space() {
    let power = || alike(Tone::Power(POWER_OF_ADOBE_RGB));

    for (primaries, profile) in [
        (ADOBE_RGB, ADOBE_RGB_AS_ITS_PROFILE_CARRIES_IT),
        (PROPHOTO, PROPHOTO_AS_IT_IS_PUBLISHED),
        (Primaries::BT709, SRGB_AS_ITS_PROFILE_CARRIES_IT),
    ] {
        let named = Space::of(primaries, power()).expect("a space");
        let carried = Space::of_a_profile(profile, power()).expect("a space");

        for signal in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.2, 0.5, 0.9], [1.0; 3]] {
            let [named, carried] = [&named, &carried].map(|space| light_of(space, signal));

            assert!(close(named, carried, 2e-3), "{named:?} {carried:?}");
        }
    }
}

#[test]
fn white_of_any_space_is_the_white_everything_is_lit_in() {
    for primaries in [ADOBE_RGB, PROPHOTO, Primaries::DISPLAY_P3] {
        let space = Space::of(primaries, alike(Tone::Power(1.8))).expect("a space");

        assert!(close(light_of(&space, [1.0; 3]), [1.0; 3], 1e-9));
        assert!(close(kept_as(&space, [1.0; 3]), [1.0; 3], 1e-9));
    }
}

#[test]
fn adobe_rgb_is_taken_to_the_srgb_that_little_cms_takes_it_to() {
    let space = Space::of(ADOBE_RGB, alike(Tone::Power(POWER_OF_ADOBE_RGB))).expect("a space");
    let to_srgb = space.taken_into(ColoursIn::Bt709).expect("a gamut");

    let stepped = |signal: [f64; 3]| {
        to_srgb
            .signal([0, 1, 2].map(|part| space.channel(part, signal[part] / 255.0)))
            .map(|part| part * 255.0)
    };

    for (signal, srgb) in [
        ([128.0; 3], [129.0; 3]),
        ([219.0, 0.0, 0.0], [255.0, 0.0, 0.0]),
        ([200.0, 120.0, 60.0], [224.0, 121.0, 53.0]),
        ([60.0, 100.0, 140.0], [20.0, 100.0, 143.0]),
        ([90.0, 140.0, 80.0], [53.0, 141.0, 75.0]),
        ([150.0, 130.0, 170.0], [159.0, 131.0, 173.0]),
    ] {
        let found = stepped(signal);

        assert!(close(found, srgb, 1.0), "{signal:?} {found:?}");
    }

    assert_eq!(space.narrowest(), ColoursIn::Working);
    assert_eq!(space.is_already_in(), None);
}

#[test]
fn what_is_srgb_however_it_is_written_is_told_to_be_srgb_and_gamma_22_is_not() {
    let table = (0..1024)
        .map(|step| Transfer::Srgb.decoded(f64::from(step) / 1023.0))
        .collect();

    for tone in [
        Tone::SRGB,
        Tone::Pieces(SRGB_AS_A_PROFILE_WRITES_IT),
        Tone::Table(table),
    ] {
        let space =
            Space::of_a_profile(SRGB_AS_ITS_PROFILE_CARRIES_IT, alike(tone)).expect("a space");

        assert_eq!(space.is_already_in(), Some(ColoursIn::Bt709));
    }

    let with = |primaries, tone| {
        Space::of(primaries, alike(tone))
            .expect("a space")
            .is_already_in()
    };

    assert_eq!(with(Primaries::BT709, Tone::Power(2.2)), None);
    assert_eq!(
        with(Primaries::DISPLAY_P3, Tone::SRGB),
        Some(ColoursIn::DisplayP3)
    );
    assert_eq!(
        with(Primaries::BT2020, Tone::SRGB),
        Some(ColoursIn::Working)
    );
    assert_eq!(with(ADOBE_RGB, Tone::SRGB), None);
}

#[test]
fn a_space_is_kept_in_the_narrowest_that_holds_it() {
    let narrowest = |primaries| {
        Space::of(primaries, alike(Tone::Power(2.2)))
            .expect("a space")
            .narrowest()
    };

    assert_eq!(narrowest(Primaries::BT709), ColoursIn::Bt709);
    assert_eq!(narrowest(Primaries::DISPLAY_P3), ColoursIn::DisplayP3);
    assert_eq!(narrowest(ADOBE_RGB), ColoursIn::Working);
    assert_eq!(narrowest(PROPHOTO), ColoursIn::Working);
}

#[test]
fn a_colour_nothing_here_holds_is_paled_and_never_cut_off_a_channel_at_a_time() {
    let space = Space::of(PROPHOTO, alike(Tone::Of(Curve::Linear))).expect("a space");
    let green = light_of(&space, [0.0, 1.0, 0.0]);
    let kept = kept_as(&space, [0.0, 1.0, 0.0]);

    assert!(green.iter().any(|part| *part < -0.01), "{green:?}");
    assert!(kept.iter().all(|part| (0.0..=1.0).contains(part)));
    assert!(
        (kept[1] - 1.0).abs() < 1e-9 && kept.contains(&0.0),
        "{kept:?}"
    );
}

#[test]
fn white_of_an_hdr_picture_is_white_and_what_is_brighter_is_held_there() {
    let pq = Space::of(Primaries::BT2020, alike(Tone::Of(Curve::Pq))).expect("a space");
    let hlg = Space::of(Primaries::BT2020, alike(Tone::Of(Curve::Hlg))).expect("a space");

    let white_as_bt2408_prints_it = [0.5807; 3];
    let white_of_hlg_as_bt2408_prints_it = [0.75; 3];

    assert!(close(
        light_of(&pq, white_as_bt2408_prints_it),
        [1.0; 3],
        2e-3
    ));
    assert!(close(
        light_of(&hlg, white_of_hlg_as_bt2408_prints_it),
        [1.0; 3],
        5e-3
    ));
    assert!(close(kept_as(&pq, [1.0; 3]), [1.0; 3], 1e-9));
}

#[test]
fn what_gives_no_number_or_spans_nothing_is_no_space() {
    let flat = Primaries {
        green: Primaries::BT709.red,
        ..Primaries::BT709
    };
    let endless = Tone::Pieces(Pieces {
        power: -1.0,
        offset: 0.0,
        straight_below: 0.0,
        ..SRGB_AS_A_PROFILE_WRITES_IT
    });

    assert_eq!(Space::of(flat, alike(Tone::SRGB)), None);
    assert_eq!(
        Space::of_a_profile(Matrix::of_rows([[0.0; 3]; 3]), alike(Tone::SRGB)),
        None
    );

    for tone in [endless, Tone::Power(f64::NAN)] {
        assert_eq!(Space::of(Primaries::BT709, alike(tone)), None);
    }
}

#[test]
fn a_table_is_read_between_its_steps_and_held_at_its_ends() {
    let tone = Tone::Table(vec![0.0, 0.25, 1.0]);

    for (signal, light) in [
        (-1.0, 0.0),
        (0.0, 0.0),
        (0.25, 0.125),
        (0.5, 0.25),
        (0.75, 0.625),
        (1.0, 1.0),
        (2.0, 1.0),
    ] {
        assert!((tone.light(signal) - light).abs() < 1e-12, "{signal}");
    }
}
