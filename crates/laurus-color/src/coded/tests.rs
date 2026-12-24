use super::{Coded, Curve, Mixing, REFERENCE_WHITE_NITS, Range};
use crate::{primaries::Primaries, transfer::Transfer};

const BT709_LIMITED: Coded = Coded {
    primaries: Primaries::BT709,
    curve: Curve::Bt1886,
    mixing: Mixing::Ycbcr {
        red: 0.2126,
        blue: 0.0722,
    },
    range: Range::Limited,
};

fn close(found: f64, published: f64, tolerance: f64) -> bool {
    (found - published).abs() < tolerance
}

fn rows_of(mixing: Option<Mixing>) -> [[f64; 3]; 3] {
    mixing.expect("weights").to_rgb().rows
}

fn within(found: [[f64; 3]; 3], published: [[f64; 3]; 3], tolerance: f64) -> bool {
    found
        .iter()
        .flatten()
        .zip(published.iter().flatten())
        .all(|(found, published)| close(*found, *published, tolerance))
}

#[test]
fn ycbcr_turns_to_rgb_by_the_matrix_each_standard_prints() {
    let bt709 = rows_of(Mixing::weighed_as(Primaries::BT709));
    let bt2020 = rows_of(Mixing::weighed_as(Primaries::BT2020));
    let bt601 = rows_of(Some(Mixing::BT601));

    assert!(
        within(
            bt709,
            [
                [1.0, 0.0, 1.5748],
                [1.0, -0.1873, -0.4681],
                [1.0, 1.8556, 0.0]
            ],
            2e-4
        ),
        "{bt709:?}"
    );
    assert!(
        within(
            bt2020,
            [
                [1.0, 0.0, 1.4746],
                [1.0, -0.16455, -0.57135],
                [1.0, 1.8814, 0.0]
            ],
            2e-4
        ),
        "{bt2020:?}"
    );
    assert!(
        within(
            bt601,
            [
                [1.0, 0.0, 1.402],
                [1.0, -0.344_136, -0.714_136],
                [1.0, 1.772, 0.0]
            ],
            1e-6
        ),
        "{bt601:?}"
    );
}

#[test]
fn limited_range_holds_black_and_white_where_bt709_puts_them_at_every_depth() {
    let mixing = Mixing::Rgb;
    let ycbcr = BT709_LIMITED.mixing;

    for (bits, black, white, middle, most_chroma) in
        [(8, 16, 235, 128, 240), (10, 64, 940, 512, 960)]
    {
        let low = Range::Limited.signal([black, middle, middle], bits, ycbcr);
        let high = Range::Limited.signal([white, most_chroma, most_chroma], bits, ycbcr);
        let as_rgb = Range::Limited.signal([white, white, black], bits, mixing);

        assert!(low.iter().all(|part| close(*part, 0.0, 1e-12)), "{low:?}");
        assert!(close(high[0], 1.0, 1e-12) && close(high[1], 0.5, 1e-12));
        assert_eq!(as_rgb.map(f64::round), [1.0, 1.0, 0.0]);
    }

    let full = Range::Full.signal([1023, 512, 0], 10, ycbcr);

    assert!(close(full[0], 1.0, 1e-12) && close(full[1], 0.0, 1e-12));
    assert!(close(full[2], -512.0 / 1023.0, 1e-12));
}

#[test]
fn pq_and_hlg_put_their_reference_white_where_bt2408_says() {
    let pq = Curve::Pq.light([0.580_69; 3], [0.2627, 0.6780, 0.0593]);
    let hlg = Curve::Hlg.light([0.75; 3], [0.2627, 0.6780, 0.0593]);
    let nits_of_pq = Transfer::Pq.decoded(0.580_69) * Transfer::PQ_PEAK_NITS;

    assert!(close(nits_of_pq, REFERENCE_WHITE_NITS, 0.5), "{nits_of_pq}");
    assert!(pq.iter().all(|part| close(*part, 1.0, 3e-3)), "{pq:?}");
    assert!(hlg.iter().all(|part| close(*part, 1.0, 3e-3)), "{hlg:?}");
}

#[test]
fn sdr_video_is_shown_by_the_power_bt1886_gives_its_display() {
    let grey = Curve::Bt1886.light([0.5, 1.0, -0.25], [0.2126, 0.7152, 0.0722]);

    assert!(close(grey[0], 0.5_f64.powf(2.4), 1e-12));
    assert!(close(grey[1], 1.0, 1e-12));
    assert!(close(grey[2], -(0.25_f64.powf(2.4)), 1e-12));
}

#[test]
fn white_of_a_limited_bt709_video_is_reference_white_in_the_working_space() {
    let white = BT709_LIMITED.working([235, 128, 128], 8).expect("white");
    let black = BT709_LIMITED.working([16, 128, 128], 8).expect("black");
    let red = BT709_LIMITED
        .working([63, 102, 240], 8)
        .expect("the red of bt709");
    let red_in_the_working_space = Primaries::BT709
        .to(Primaries::WORKING)
        .expect("a matrix")
        .rows
        .map(|row| row[0]);

    assert!(
        white.iter().all(|part| close(*part, 1.0, 1e-9)),
        "{white:?}"
    );
    assert!(
        black.iter().all(|part| close(*part, 0.0, 1e-9)),
        "{black:?}"
    );

    for (found, wanted) in red.iter().zip(red_in_the_working_space) {
        assert!(close(*found, wanted, 0.02), "{red:?}");
    }
}

#[test]
fn every_curve_brings_black_to_nothing_and_rises() {
    let weights = [0.2627, 0.6780, 0.0593];

    for curve in [
        Curve::Bt1886,
        Curve::Srgb,
        Curve::Pq,
        Curve::Hlg,
        Curve::Linear,
    ] {
        let mut before = curve.light([0.0; 3], weights);

        assert!(
            before.iter().all(|part| close(*part, 0.0, 1e-6)),
            "{curve:?}"
        );

        for step in 1..=100 {
            let light = curve.light([f64::from(step) / 100.0; 3], weights);

            assert!(light[0] > before[0], "{curve:?} at {step}");

            before = light;
        }
    }
}

#[test]
fn a_signal_turned_to_codes_comes_back_from_them_in_every_range_mixing_and_depth() {
    let mixings = [
        Mixing::BT601,
        Mixing::Rgb,
        Mixing::weighed_as(Primaries::BT709).expect("weights"),
        Mixing::weighed_as(Primaries::BT2020).expect("weights"),
    ];

    for mixing in mixings {
        for (range, bits) in [
            (Range::Limited, 8),
            (Range::Limited, 10),
            (Range::Full, 8),
            (Range::Full, 12),
        ] {
            let coded = Coded {
                mixing,
                range,
                ..BT709_LIMITED
            };
            let of_a_step = 3.0 / f64::from((1u32 << bits) - 1);

            for signal in [
                [0.0, 0.0, 0.0],
                [1.0, 1.0, 1.0],
                [1.0, 0.0, 0.2],
                [0.1, 0.7, 0.4],
            ] {
                let codes = coded.codes(signal, bits).expect("codes");
                let back = coded.signal(codes.map(|code| code.round() as u32), bits);

                assert!(
                    signal
                        .iter()
                        .zip(back)
                        .all(|(asked, came)| close(came, *asked, of_a_step)),
                    "{coded:?} at {bits}: {signal:?} came back as {back:?}"
                );
            }
        }
    }
}

#[test]
fn black_and_white_are_given_the_codes_bt709_prints() {
    let black = BT709_LIMITED.codes([0.0; 3], 10).expect("codes");
    let white = BT709_LIMITED.codes([1.0; 3], 10).expect("codes");

    for (found, printed) in black
        .iter()
        .chain(&white)
        .zip([64.0, 512.0, 512.0, 940.0, 512.0, 512.0])
    {
        assert!(close(*found, printed, 1e-9), "{found} for {printed}");
    }
}

#[test]
fn every_curve_gives_back_the_signal_its_light_was_made_from() {
    for curve in [
        Curve::Bt1886,
        Curve::Srgb,
        Curve::Pq,
        Curve::Hlg,
        Curve::Linear,
    ] {
        for step in 0..=100 {
            let signal = f64::from(step) / 100.0;
            let back = curve.signal(curve.channel(signal));

            assert!(close(back, signal, 1e-5), "{curve:?} at {signal}: {back}");
        }
    }
}
