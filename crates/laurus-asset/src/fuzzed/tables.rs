use laurus_color::Expects;
use laurus_fuzz::{Fuzzer, Verdict};

use crate::cube::{
    read,
    tests::{A_CUBE, BOTH, CURVES, written},
};

const LIGHTS: [[f64; 3]; 4] = [
    [0.0; 3],
    [0.18, 0.05, 0.4],
    [65_504.0, 1.0, 0.0],
    [-3.0, 0.5, 1e-9],
];

#[test]
fn a_cube_of_any_text_is_a_table_that_gives_finite_light_or_refused() {
    let words = [
        " ",
        "\n",
        "\r\n",
        "#",
        "-",
        "0",
        "2",
        "65536",
        "129",
        "-65504",
        "1e39",
        "NaN",
        "inf",
        "TITLE",
        "LUT_1D_SIZE",
        "LUT_3D_SIZE",
        "DOMAIN_MIN",
        "DOMAIN_MAX",
        "LUT_1D_INPUT_RANGE",
        "LUT_3D_INPUT_RANGE",
        "LUT_IN_VIDEO_RANGE",
        "LUT_OUT_VIDEO_RANGE",
    ]
    .map(str::to_owned);

    Fuzzer::of_text([A_CUBE, CURVES, BOTH], words).texts(|text| {
        let read_from_it = read(text.as_bytes());

        if let Ok(table) = &read_from_it {
            let again = read(written(table).as_bytes()).expect("a table");

            assert_eq!(&again, table);

            for expects in [Expects::FinishedPicture, Expects::AcesCct, Expects::LogC3] {
                for light in LIGHTS {
                    let led = table.led(expects, light).expect("a matrix");

                    assert!(led.iter().all(|part| (*part as f32).is_finite()));
                }
            }
        }

        Verdict::of(&read_from_it)
    });
}
