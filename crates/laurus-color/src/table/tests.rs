use super::{Expects, GradingTable, Runs};
use crate::{
    matrix::Matrix,
    primaries::{Chromaticity, Primaries},
    transfer::Transfer,
};

const WHOLE: [[f32; 3]; 2] = [[0.0; 3], [1.0; 3]];
const LIGHTS: [[f64; 3]; 10] = [
    [-0.05; 3],
    [-0.2, 0.5, 0.01],
    [0.0; 3],
    [0.001, 0.002, 0.0005],
    [0.18; 3],
    [0.42, 0.27, 0.19],
    [0.9, 0.05, 0.02],
    [1.0; 3],
    [12.0, 7.0, 3.0],
    [900.0, 4.0, 0.0],
];

fn cube(across: u32, gives: impl Fn([f32; 3]) -> [f32; 3]) -> GradingTable {
    let share = |step: u32| step as f32 / (across - 1) as f32;

    let nodes = (0..across.pow(3))
        .map(|at| {
            gives([
                share(at % across),
                share(at / across % across),
                share(at / across.pow(2)),
            ])
        })
        .collect();

    GradingTable::of(Runs::ThroughACube, across, WHOLE, nodes).expect("a table")
}

fn curves(across: u32, gives: impl Fn(f32) -> [f32; 3]) -> GradingTable {
    let nodes = (0..across)
        .map(|step| gives(step as f32 / (across - 1) as f32))
        .collect();

    GradingTable::of(Runs::AlongEachChannel, across, WHOLE, nodes).expect("a table")
}

fn close(found: [f64; 3], wanted: [f64; 3], tolerance: f64) -> bool {
    let brightest = wanted.iter().map(|part| part.abs()).fold(1.0, f64::max);

    (0..3).all(|part| (found[part] - wanted[part]).abs() < tolerance * brightest)
}

#[test]
fn the_log_curves_put_light_where_their_makers_publish_it() {
    for (expects, light, published, within) in [
        (Expects::AcesCct, 0.0, 0.072_905_5, 1e-5),
        (Expects::AcesCct, 0.18, 0.413_588, 1e-5),
        (Expects::AcesCct, 1.0, 0.554_795, 1e-5),
        (Expects::LogC3, 0.0, 0.092_809, 1e-5),
        (Expects::LogC3, 0.010_591, 0.149_658, 1e-5),
        (Expects::LogC3, 0.18, 0.391_007, 1e-5),
        (Expects::SLog3, 0.0, 95.0 / 1023.0, 0.5 / 1023.0),
        (Expects::SLog3, 0.011_25, 171.210_294_692_9 / 1023.0, 1e-9),
        (Expects::SLog3, 0.18, 420.0 / 1023.0, 1e-9),
        (Expects::SLog3, 0.9, 598.0 / 1023.0, 0.5 / 1023.0),
        (Expects::VLog, 0.0, 128.0 / 1023.0, 0.5 / 1023.0),
        (Expects::VLog, 0.18, 433.0 / 1023.0, 0.5 / 1023.0),
        (Expects::VLog, 0.9, 602.0 / 1023.0, 0.5 / 1023.0),
        (Expects::LogC4, 0.0, 0.0929, 5e-5),
        (Expects::LogC4, 0.18, 0.2784, 5e-5),
        (Expects::Log3G10, -0.01, 0.0, 1e-9),
        (Expects::Log3G10, 0.0, 0.091_551, 1e-6),
        (Expects::Log3G10, 0.18, 0.333_333, 1e-6),
        (Expects::Log3G10, 1.0, 0.493_449, 1e-6),
        (Expects::Log3G10, 184.322, 1.0, 1e-6),
        (Expects::DaVinciIntermediate, -0.01, -0.104_443, 1e-6),
        (Expects::DaVinciIntermediate, 0.0, 0.0, 1e-9),
        (Expects::DaVinciIntermediate, 0.18, 0.336_043, 1e-6),
        (Expects::DaVinciIntermediate, 1.0, 0.513_837, 1e-6),
        (Expects::DaVinciIntermediate, 10.0, 0.756_599, 1e-6),
        (Expects::DaVinciIntermediate, 40.0, 0.903_125, 1e-6),
        (Expects::DaVinciIntermediate, 100.0, 1.0, 1e-6),
    ] {
        let found = expects.encoded(light);

        assert!(
            (found - published).abs() < within,
            "{expects:?} {light} {found}"
        );
    }
}

#[test]
fn log_c4_reaches_the_light_arri_publishes_at_its_two_ends() {
    let [black, white] = [0.0, 1.0].map(|code| Expects::LogC4.decoded(code));

    assert!((black - -0.0181).abs() < 5e-5, "{black}");
    assert!((white - 469.80).abs() < 5e-3, "{white}");
}

#[test]
fn every_curve_brings_light_below_zero_and_far_above_one_back() {
    for expects in Expects::ALL {
        for light in [
            -5.0, -0.5, -0.02, -0.0181, -0.01, -0.001, 0.0, 0.0001, 0.0026, 0.0027, 0.0078, 0.0079,
            0.0099, 0.0101, 0.0105, 0.0106, 0.0112, 0.0113, 0.18, 1.0, 40.0, 500.0, 60_000.0,
        ] {
            let again = expects.decoded(expects.encoded(light));

            assert!(
                (again - light).abs() < 1e-6 * light.abs().max(1.0),
                "{expects:?} {light} {again}"
            );
        }
    }
}

#[test]
fn the_two_pieces_of_every_curve_meet_at_its_cut() {
    for expects in Expects::ALL {
        let Some(curve) = expects.curve() else {
            continue;
        };

        let below = expects.encoded(curve.cut);
        let above = expects.encoded(curve.cut + 1e-9);

        assert!((above - below).abs() < 1e-5, "{expects:?} {below} {above}");
    }
}

#[test]
fn white_stays_white_and_each_primary_is_led_to_its_published_chromaticity() {
    let working = Primaries::WORKING.to_xyz().expect("a matrix");
    let table = cube(2, |code| code);

    for (expects, published) in [
        (
            Expects::SLog3,
            [[0.766, 0.275], [0.225, 0.800], [0.089, -0.087]],
        ),
        (
            Expects::VLog,
            [[0.730, 0.280], [0.165, 0.840], [0.100, -0.030]],
        ),
        (
            Expects::LogC4,
            [[0.7347, 0.2653], [0.1424, 0.8576], [0.0991, -0.0308]],
        ),
        (
            Expects::Log3G10,
            [
                [0.780_308, 0.304_253],
                [0.121_595, 1.493_994],
                [0.095_612, -0.084_589],
            ],
        ),
        (
            Expects::DaVinciIntermediate,
            [[0.8000, 0.3130], [0.1682, 0.9877], [0.0790, -0.1155]],
        ),
    ] {
        let laid = table.laid_for(expects).expect("a matrix");

        for matrix in [laid.into_it, laid.out_of_it] {
            let white = matrix * [1.0; 3];

            assert!(close(white, [1.0; 3], 1e-9), "{expects:?} {white:?}");
        }

        for (primary, [x, y]) in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
            .into_iter()
            .zip(published)
        {
            let [wide_x, wide_y, wide_z] = working * (laid.out_of_it * primary);

            let sum = wide_x + wide_y + wide_z;
            let found = Chromaticity::at(wide_x / sum, wide_y / sum);

            assert!((found.x - x).abs() < 1e-9, "{expects:?} {found:?}");
            assert!((found.y - y).abs() < 1e-9, "{expects:?} {found:?}");
        }
    }
}

#[test]
fn the_primaries_give_the_matrices_to_xyz_their_makers_print() {
    for (expects, published) in [
        (
            Expects::VLog,
            [
                [0.679_644, 0.152_211, 0.118_600],
                [0.260_686, 0.774_894, -0.035_580],
                [-0.009_310, -0.004_612, 1.102_980],
            ],
        ),
        (
            Expects::LogC4,
            [
                [0.704_858_320_4, 0.129_760_295_2, 0.115_837_311_5],
                [0.254_524_176_4, 0.781_477_732_7, -0.036_001_909_1],
                [0.0, 0.0, 1.089_057_750_8],
            ],
        ),
        (
            Expects::Log3G10,
            [
                [0.735_275, 0.068_609, 0.146_571],
                [0.286_694, 0.842_979, -0.129_673],
                [-0.079_681, -0.347_343, 1.516_081],
            ],
        ),
        (
            Expects::DaVinciIntermediate,
            [
                [0.700_622_39, 0.148_774_82, 0.101_058_72],
                [0.274_118_51, 0.873_631_90, -0.147_750_41],
                [-0.098_962_91, -0.137_895_33, 1.325_915_99],
            ],
        ),
    ] {
        let found = expects.primaries().to_xyz().expect("a matrix");
        let printed = Matrix::of_rows(published);

        for (found, printed) in found
            .rows
            .iter()
            .flatten()
            .zip(printed.rows.iter().flatten())
        {
            assert!(
                (found - printed).abs() < 2e-6,
                "{expects:?} {found} {printed}"
            );
        }
    }
}

#[test]
fn a_table_that_changes_nothing_leaves_every_light_and_every_colour_of_it() {
    for expects in Expects::ALL {
        for table in [cube(17, |code| code), curves(64, |code| [code; 3])] {
            for light in LIGHTS {
                let found = table.led(expects, light).expect("a matrix");

                assert!(
                    close(found, light, 1e-5),
                    "{expects:?} {:?} {light:?} {found:?}",
                    table.runs()
                );
            }
        }
    }
}

#[test]
fn a_table_is_read_red_first_and_between_its_nodes_along_a_straight_line() {
    let mixes = cube(2, |[red, green, blue]| [green, blue, red]);
    let bends = curves(3, |code| [code * code, code, 1.0 - code]);

    assert!(close(mixes.gives([0.2, 0.5, 0.9]), [0.5, 0.9, 0.2], 1e-7));
    assert!(close(
        bends.gives([0.25, 0.25, 0.25]),
        [0.125, 0.25, 0.75],
        1e-7
    ));
    assert!(close(bends.gives([-1.0, 2.0, 7.0]), [0.0, 1.0, 0.0], 1e-7));
}

#[test]
fn what_a_table_for_a_finished_picture_gives_is_what_that_picture_has() {
    let table = cube(2, |[red, green, blue]| {
        [red * 0.8 + 0.1, green * 0.5, blue * 0.5 + 0.2]
    });

    let light = [0.12, 0.09, 0.05];
    let shown = |light: [f64; 3]| {
        let there = Primaries::WORKING.to(Primaries::BT709).expect("a matrix");

        super::contrasted(there * light, super::CONTRAST).map(|part| Transfer::Srgb.encoded(part))
    };

    let [red, green, blue] = shown(light);
    let found = shown(
        table
            .led(Expects::FinishedPicture, light)
            .expect("a matrix"),
    );

    assert!(
        close(
            found,
            [red * 0.8 + 0.1, green * 0.5, blue * 0.5 + 0.2],
            1e-6
        ),
        "{found:?}"
    );
}

#[test]
fn light_past_the_end_of_a_table_is_led_as_its_brightest_is_and_kept_as_bright() {
    for expects in Expects::ALL {
        let table = cube(9, |[red, green, blue]| [red, green * 0.95, blue * 0.9]);
        let [_, most] = [0, 1].map(|_| table.laid_for(expects).expect("a matrix").most[0]);

        let mut before = 0.0;

        for times in [0.25, 0.5, 0.99, 1.0, 1.01, 2.0, 20.0] {
            let [red, _, blue] = table.led(expects, [most * times; 3]).expect("a matrix");

            assert!(red > before, "{expects:?} {times}");
            assert!(blue < red);

            before = red;
        }

        let [near, far] =
            [1.0, 50.0].map(|times| table.led(expects, [most * times; 3]).expect("a matrix"));

        assert!(far[0] > near[0] * 20.0, "{expects:?} {near:?} {far:?}");
    }
}

#[test]
fn what_is_no_whole_table_is_none() {
    let runs = Runs::ThroughACube;

    assert!(GradingTable::of(runs, 2, WHOLE, vec![[0.0; 3]; 7]).is_none());
    assert!(GradingTable::of(runs, 1, WHOLE, vec![[0.0; 3]; 1]).is_none());
    assert!(GradingTable::of(runs, u32::MAX, WHOLE, vec![[0.0; 3]; 8]).is_none());
    assert!(GradingTable::of(runs, 2, WHOLE, vec![[f32::NAN; 3]; 8]).is_none());
    assert!(GradingTable::of(runs, 2, [[0.0; 3]; 2], vec![[0.0; 3]; 8]).is_none());
    assert!(GradingTable::of(runs, 2, WHOLE, vec![[0.5; 3]; 8]).is_some());
}

#[test]
fn a_curve_that_changes_nothing_before_a_cube_changes_nothing_of_it() {
    let bent = |[red, green, blue]: [f32; 3]| [green, blue * 0.5, red];
    let alone = cube(5, bent);
    let after = cube(5, bent)
        .after(curves(17, |code| [code; 3]))
        .expect("a curve before a cube");

    for expects in Expects::ALL {
        for light in LIGHTS {
            let [wanted, found] =
                [&alone, &after].map(|table| table.led(expects, light).expect("a matrix"));

            assert!(close(found, wanted, 1e-6), "{expects:?} {light:?}");
        }
    }
}

#[test]
fn what_a_curve_gives_is_what_the_cube_after_it_reads() {
    let table = cube(2, |[red, green, blue]| [blue, red * 0.5, green])
        .after(curves(3, |code| [code * code, code, 1.0 - code]))
        .expect("a curve before a cube");

    assert!(close(
        table.gives([0.25, 0.25, 0.25]),
        [0.75, 0.0625, 0.25],
        1e-7
    ));
    assert!(close(table.gives([1.0, 0.5, 0.0]), [1.0, 0.5, 0.5], 1e-7));
}

#[test]
fn what_a_curve_gives_past_the_range_of_its_cube_is_held_to_it() {
    let table = cube(2, |code| code)
        .after(curves(2, |code| [code * 3.0 - 1.0; 3]))
        .expect("a curve before a cube");

    assert!(close(table.gives([0.0, 0.5, 1.0]), [0.0, 0.5, 1.0], 1e-7));
}

#[test]
fn light_is_held_to_the_range_of_the_curve_that_is_read_first() {
    let wide = [[0.0; 3], [2.0; 3]];
    let curve = GradingTable::of(Runs::AlongEachChannel, 2, wide, vec![[0.0; 3], [1.0; 3]])
        .expect("a curve");
    let table = cube(2, |code| code)
        .after(curve)
        .expect("a curve before a cube");

    let laid = table.laid_for(Expects::AcesCct).expect("a matrix");

    assert_eq!(laid.most, [Expects::AcesCct.decoded(2.0); 3]);
}

#[test]
fn only_a_curve_goes_before_a_cube_and_only_one() {
    let curve = || curves(2, |code| [code; 3]);
    let bare = || cube(2, |code| code);

    let both = || bare().after(curve()).expect("a curve before a cube");

    assert!(curve().after(curve()).is_none());
    assert!(bare().after(bare()).is_none());
    assert!(curve().after(bare()).is_none());
    assert!(both().after(curve()).is_none());
    assert!(bare().after(both()).is_none());
}

#[test]
fn a_table_that_changes_nothing_of_video_codes_changes_nothing_once_they_are_full() {
    let range = [0.0, 1.0].map(|end| [super::full_of_video(end); 3]);
    let nodes = cube(5, |code| code.map(super::full_of_video))
        .nodes()
        .to_vec();

    let table = GradingTable::of(Runs::ThroughACube, 5, range, nodes).expect("a table");

    for expects in Expects::ALL {
        for light in LIGHTS {
            let found = table.led(expects, light).expect("a matrix");

            assert!(close(found, light, 1e-5), "{expects:?} {light:?} {found:?}");
        }
    }
}

#[test]
fn whatever_a_table_holds_the_light_it_gives_is_a_number() {
    for expects in Expects::ALL {
        for held in [-65_504.0, 65_504.0] {
            let table = cube(2, |_| [held; 3]);

            for light in LIGHTS {
                let found = table.led(expects, light).expect("a matrix");

                assert!(found.iter().all(|part| (*part as f32).is_finite()));
            }
        }
    }
}
