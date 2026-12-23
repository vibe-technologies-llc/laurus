use std::{f32::consts::PI, fmt::Write as _};

use super::{Measured, Misprint, Photometry, TurnsAbout, read};
use crate::{error::Error, panorama::unpacked_light};

pub(crate) const A_DOWNLIGHT: &str = "IESNA:LM-63-2002\r
[TEST] none, made by hand\r
[MANUFAC] nobody\r
[_NOTE] TILT is said below\r
TILT=NONE\r
1 1000 2.0 3 1 1 2 0 0 0\r
1.0 1 12\r
0 45\r
90\r
0\r
100, 50\r
\r
0\r
";
pub(crate) const A_STREETLIGHT: &str = "Made by hand, as in 1986
TILT=INCLUDE
1
3
0 45
90
1 .95 0.9
1 -1 1 5 3 1 1 .5 1.5 0
1 1 100
0 30 60 80 90
0 90 180
300 400 700 200 0 300 300 200 50 0
300 200 60 10 0
";
pub(crate) const A_FLOODLIGHT: &str = "IESNA91
TILT=some lamp.tlt
1 2000 1 3 3 2 2 0 0 0 1 1 250
-30 0 30
0 10 40
10 80 20
5 60 10
0 0 0
";
pub(crate) const A_HEADLIGHT: &str = "IESNA:LM-63-1995
TILT=NONE
1 700 1 3 4 3 2 0 0 0 1 1 55
-20 0 20 -40 -10 10 40
0 0 0 900 1000 100 90 100 10 0 0 0
";

fn sent(text: &str) -> (Measured, Photometry) {
    read(text.as_bytes()).expect("it is read")
}

fn toward(right: f32, up: f32, ahead: f32) -> [f32; 3] {
    let far = right.hypot(up).hypot(ahead);

    [right / far, up / far, ahead / far]
}

fn turned(degrees: f32) -> (f32, f32) {
    degrees.to_radians().sin_cos()
}

fn about(found: f32, wanted: f32) -> bool {
    (found - wanted).abs() <= wanted.abs().max(1.0) * 1e-3
}

pub(crate) fn written(measured: &Measured) -> String {
    let kind = match measured.turns {
        TurnsAbout::WhereItPoints => 1,
        TurnsAbout::ItsBreadth => 2,
        TurnsAbout::ItsHeight => 3,
    };
    let mut text = format!(
        "IESNA:LM-63-2002\nTILT=NONE\n1 -1 1 {} {} {kind} 2 0 0 0\n1 1 0\n",
        measured.vertical.len(),
        measured.horizontal.len()
    );

    for numbers in [&measured.vertical, &measured.horizontal, &measured.candela] {
        for number in numbers {
            write!(text, "{number} ").expect("it is written into a string");
        }

        text.push('\n');
    }

    text
}

#[test]
fn a_lamp_gives_what_was_measured_and_straight_lines_between_however_its_lines_break() {
    let (measured, _) = sent(A_DOWNLIGHT);

    for (degrees, candela) in [
        (0.0, 200.0),
        (22.5, 150.0),
        (45.0, 100.0),
        (67.5, 50.0),
        (91.0, 0.0),
        (180.0, 0.0),
    ] {
        for around in [0.0, 77.0, 200.0] {
            let (aside, ahead) = turned(degrees);
            let (up, right) = turned(around);

            let found = measured.candela_toward([right * aside, up * aside, ahead]);

            assert!(about(found, candela), "{degrees} {around}: {found}");
        }
    }

    let in_one_line = A_DOWNLIGHT.replace("\r\n0 45\r\n90\r\n", " 0 45 90 ");
    let of_an_old_machine = A_DOWNLIGHT.replace("\r\n", "\r");

    assert_eq!(sent(&in_one_line).0, measured);
    assert_eq!(sent(&of_an_old_machine).0, measured);
}

#[test]
fn half_a_lamp_that_was_measured_is_mirrored_and_how_it_dims_leant_over_is_passed_by() {
    let (measured, _) = sent(A_STREETLIGHT);
    let (aside, ahead) = turned(60.0);

    let toward = |around: f32| {
        let (up, right) = turned(around);

        measured.candela_toward([right * aside, up * aside, ahead])
    };

    for (around, candela) in [
        (0.0, 700.0),
        (90.0, 200.0),
        (270.0, 200.0),
        (180.0, 60.0),
        (45.0, 450.0),
        (315.0, 450.0),
        (225.0, 130.0),
    ] {
        let found = toward(around);

        assert!(about(found, candela), "{around}: {found}");
    }
}

#[test]
fn planes_are_mirrored_where_they_end_and_joined_where_they_go_all_the_way_round() {
    let around_at = |planes: &str, candela: &str, asked: [f32; 4]| {
        let count = planes.split(' ').count();
        let (measured, _) = sent(&format!(
            "TILT=NONE\n1 1 1 2 {count} 1 1 0 0 0 1 1 1\n0 180\n{planes}\n{candela}"
        ));

        asked.map(|around| {
            let (up, right) = turned(around);

            measured.candela_toward([right, up, 0.0]).round()
        })
    };

    assert_eq!(
        around_at("0 90", "10 10 20 20", [0.0, 90.0, 180.0, 270.0]),
        [10.0, 20.0, 10.0, 20.0]
    );
    assert_eq!(
        around_at("90 180 270", "10 10 20 20 30 30", [90.0, 0.0, 180.0, 270.0]),
        [10.0, 20.0, 20.0, 30.0]
    );
    assert_eq!(
        around_at(
            "0 90 180 270",
            "10 10 20 20 30 30 40 40",
            [0.0, 180.0, 270.0, 315.0]
        ),
        [10.0, 30.0, 40.0, 25.0]
    );
    assert_eq!(
        around_at(
            "0 120 240 360",
            "10 10 20 20 30 30 10 10",
            [0.0, 120.0, 240.0, 300.0]
        ),
        [10.0, 20.0, 30.0, 20.0]
    );
}

#[test]
fn what_was_turned_about_its_breadth_or_its_height_points_where_a_lamp_points() {
    let (floodlight, _) = sent(A_FLOODLIGHT);
    let (headlight, _) = sent(A_HEADLIGHT);

    let (up, ahead) = turned(30.0);
    let (right, before) = turned(10.0);

    for (found, wanted) in [
        (floodlight.candela_toward([0.0, 0.0, 1.0]), 80.0),
        (floodlight.candela_toward([0.0, up, ahead]), 20.0),
        (floodlight.candela_toward([0.0, -up, ahead]), 10.0),
        (floodlight.candela_toward([right, 0.0, before]), 60.0),
        (floodlight.candela_toward([-right, 0.0, before]), 60.0),
        (
            floodlight.candela_toward([right, up * before, ahead * before]),
            10.0,
        ),
        (floodlight.candela_toward([0.0, 0.0, -1.0]), 0.0),
        (headlight.candela_toward([right, 0.0, before]), 100.0),
        (headlight.candela_toward([-right, 0.0, before]), 1000.0),
        (headlight.candela_toward([0.0, 0.0, 1.0]), 550.0),
        (headlight.candela_toward(toward(0.0, -1.0, 1.0)), 0.0),
    ] {
        assert!(about(found, wanted), "{found} for {wanted}");
    }
}

#[test]
fn a_table_of_a_lamp_holds_its_strongest_as_one_and_gives_as_much_light_as_was_measured() {
    let (_, photometry) = sent(A_DOWNLIGHT);
    let finest = &photometry.levels[0];

    let row = |degrees: f32| {
        let row = (degrees / 180.0 * photometry.height as f32) as usize;

        unpacked_light(finest.as_chunks().0[row])[0]
    };

    let lumens = 2.0 * PI * 400.0 / PI * (PI * 0.5 - 1.0);

    assert_eq!((photometry.width, photometry.levels.len()), (1, 10));
    assert!((photometry.lumens - lumens).abs() < lumens * 1e-3);
    assert!((photometry.times_its_mean_at_the_most * lumens / (4.0 * PI) - 200.0).abs() < 1.0);
    assert!((row(0.1) - 1.0).abs() < 0.005);
    assert!((row(45.0) - 0.5).abs() < 0.005);
    assert_eq!(row(95.0), 0.0);
    assert!((90.0..92.0).contains(&photometry.lights_within.to_degrees()));
}

#[test]
fn the_coarsest_of_a_table_is_the_mean_of_the_sphere_whichever_way_it_was_measured() {
    for text in [A_DOWNLIGHT, A_STREETLIGHT, A_FLOODLIGHT, A_HEADLIGHT] {
        let (_, photometry) = sent(text);
        let coarsest = photometry.levels.last().expect("a level");
        let [mean, _, _] = unpacked_light(coarsest.as_chunks().0[0]);

        assert!(
            (mean * photometry.times_its_mean_at_the_most - 1.0).abs() < 0.01,
            "{mean} {}",
            photometry.times_its_mean_at_the_most
        );
    }
}

#[test]
fn the_ball_a_lamp_lights_holds_all_it_lights_and_is_small_about_a_narrow_beam() {
    let (_, beam) = sent("TILT=NONE\n1 1 1 4 1 1 1 0 0 0 1 1 1\n0 10 11 180\n0\n1000 1000 0 0");
    let (_, all_ways) = sent("TILT=NONE\n1 1 1 2 1 1 1 0 0 0 1 1 1\n0 180\n0\n5 5");

    let [ahead, around] = [beam.lights_ahead, beam.lights_around];

    assert!((ahead - 0.52).abs() < 0.03, "{ahead}");
    assert!((around - 0.52).abs() < 0.03, "{around}");
    assert!((all_ways.lights_ahead).abs() < 0.01);
    assert!((all_ways.lights_around - 1.0).abs() < 0.01);
    assert!((all_ways.times_its_mean_at_the_most - 1.0).abs() < 1e-3);
    assert!(all_ways.lights_within >= PI);
}

#[test]
fn what_is_misprinted_says_in_which_line_and_what_is_wrong() {
    let with = |numbers: &str| format!("IESNA91\nTILT=NONE\n{numbers}");

    for (text, line, why) in [
        ("IESNA91\nno tilt\n".to_owned(), 2, Misprint::NoTilt),
        (String::new(), 0, Misprint::NoTilt),
        (
            with("1 1 1 2 1 1 1 0 0 0\n1 1 1\n0 90\n0\n5"),
            7,
            Misprint::TooFewNumbers,
        ),
        (with("1 one 1"), 3, Misprint::Number),
        (with("1 1 1e39"), 3, Misprint::TooFar),
        (with("1 1 nan"), 3, Misprint::TooFar),
        (with("1 1 1 2.5 1"), 3, Misprint::Count),
        (with("1 1 1 1 1"), 3, Misprint::Count),
        (with("1 1 1 -2 1"), 3, Misprint::Count),
        (with("1 1 1 4000000000 1"), 3, Misprint::Count),
        (with("1 1 1 3000 3000 1"), 3, Misprint::TooManyDirections),
        (with("1 1 0 2 1 1"), 3, Misprint::Multiplier),
        (with("1 1 1 2 1 4"), 3, Misprint::Kind),
        (with("1 1 1 2 1 1 1 0 0 0 1 1 1\n90 0"), 4, Misprint::Angles),
        (
            with("1 1 1 2 1 1 1 0 0 0 1 1 1\n0 181"),
            4,
            Misprint::Angles,
        ),
        (
            with("1 1 1 2 2 1 1 0 0 0 1 1 1\n0 90\n0 45"),
            5,
            Misprint::Planes,
        ),
        (
            with("1 1 1 2 1 2 1 0 0 0 1 1 1\n0 90\n0"),
            5,
            Misprint::Planes,
        ),
        (
            with("1 1 1 2 1 1 1 0 0 0 1 1 1\n0 90\n0\n-1 0"),
            6,
            Misprint::Dark,
        ),
    ] {
        let found = read(text.as_bytes());

        assert!(
            matches!(
                found,
                Err(Error::MisprintedPhotometry { line: at, why: told }) if (at, told) == (line, why)
            ),
            "{text}: {found:?}"
        );
    }
}
