use std::f32::consts::PI;

use laurus_fuzz::{Fuzzer, Verdict};

use crate::photometry::{
    read,
    tests::{A_DOWNLIGHT, A_FLOODLIGHT, A_HEADLIGHT, A_STREETLIGHT, written},
};

const TOWARD: [[f32; 3]; 5] = [
    [0.0, 0.0, 1.0],
    [0.0, 0.0, -1.0],
    [1.0, 0.0, 0.0],
    [0.0, -1.0, 0.0],
    [-0.6, 0.0, 0.8],
];

#[test]
fn an_ies_file_of_any_text_is_a_lamp_that_gives_finite_light_or_refused() {
    let words = [
        " ",
        "\n",
        "\r\n",
        ",",
        "-",
        ".",
        "0",
        "1",
        "2",
        "3",
        "90",
        "180",
        "270",
        "360",
        "-90",
        "3601",
        "4000000000",
        "1e12",
        "1e-30",
        "1e39",
        "NaN",
        "inf",
        "TILT=",
        "TILT=NONE",
        "TILT=INCLUDE",
    ]
    .map(str::to_owned);

    Fuzzer::of_text(
        [A_DOWNLIGHT, A_STREETLIGHT, A_FLOODLIGHT, A_HEADLIGHT],
        words,
    )
    .texts(|text| {
        let read_from_it = read(text.as_bytes());

        if let Ok((measured, photometry)) = &read_from_it {
            let (again, _) = read(written(measured).as_bytes()).expect("a lamp");
            let told = [
                photometry.lumens,
                photometry.times_its_mean_at_the_most,
                photometry.lights_ahead,
                photometry.lights_around,
                photometry.lights_within,
            ];

            assert_eq!(&again, measured);
            assert!(told.iter().all(|number| number.is_finite()), "{told:?}");
            assert!(photometry.times_its_mean_at_the_most >= 0.99);
            assert!((0.0..=1.01).contains(&photometry.lights_around));
            assert!((0.0..=PI * 1.02).contains(&photometry.lights_within));

            for toward in TOWARD {
                let candela = measured.candela_toward(toward);

                assert!(candela.is_finite() && candela >= 0.0);
            }
        }

        Verdict::of(&read_from_it)
    });
}
