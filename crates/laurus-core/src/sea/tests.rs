use std::f32::consts::TAU;

use glam::{DVec2, Vec2};

use super::{Phased, Sea};

const SECONDS: f64 = 1e5;

fn blown_by(metres_a_second: f32) -> Phased {
    Sea::raised_by(Vec2::X, metres_a_second).phased(SECONDS, DVec2::ZERO)
}

fn steepness(of: &Phased) -> f32 {
    of.iter().map(|wave| wave[3] * wave[3] * 0.5).sum()
}

fn metres_long(wave: &[f32; 4]) -> f32 {
    TAU / wave[0].hypot(wave[1])
}

#[test]
fn nothing_waves_where_nothing_blows() {
    let calm = Sea::raised_by(Vec2::X, 0.0);
    let still = calm.at(12.0).lifted(DVec2::new(3.0, 4.0), 0.0, 1.0);

    assert!(calm.is_calm());
    assert!(
        blown_by(0.0)
            .iter()
            .all(|wave| wave[3].abs() < f32::EPSILON)
    );
    assert_eq!(still, super::Lifted::default());
}

#[test]
fn a_harder_wind_raises_steeper_longer_and_higher_waves() {
    let longest = |of: &Phased| {
        of.iter()
            .map(|wave| metres_long(wave) * wave[3] * wave[3])
            .sum::<f32>()
            / of.iter().map(|wave| wave[3] * wave[3]).sum::<f32>()
    };
    let [breath, gale] = [2.0, 15.0].map(blown_by);
    let [low, high] = [4.0, 12.0].map(|speed| Sea::raised_by(Vec2::X, speed).highest());

    assert!((steepness(&blown_by(5.0)) - 0.0286).abs() < 1e-4);
    assert!(steepness(&gale) > 3.0 * steepness(&breath));
    assert!(longest(&gale) > 4.0 * longest(&breath));
    assert!(high > 4.0 * low, "{low} and {high}");
}

#[test]
fn most_waves_go_where_the_wind_does() {
    let blown = blown_by(5.0);
    let [with, against] = [1.0_f32, -1.0].map(|way| {
        blown
            .iter()
            .filter(|wave| wave[0] * way > 0.0)
            .map(|wave| wave[3] * wave[3])
            .sum::<f32>()
    });

    assert!(with > 4.0 * against, "{with} and {against}");
}

#[test]
fn a_wave_stays_where_it_was_as_the_eye_moves_far_from_the_origin() {
    let far = DVec2::new(80_000.0, -45_000.0);
    let step = DVec2::new(0.4, -0.3);
    let sea = Sea::raised_by(Vec2::X, 5.0);

    let [here, there] = [far, far + step].map(|eye| sea.phased(SECONDS, eye));

    for (before, after) in here.iter().zip(&there) {
        let wanted = before[0] * step.x as f32 + before[1] * step.y as f32;
        let turned = (after[2] - before[2] - wanted).rem_euclid(TAU);

        assert!(turned.min(TAU - turned) < 2e-3, "{before:?} and {after:?}");
    }
}

#[test]
fn water_goes_as_fast_as_its_face_rises_and_stands_still_far_beneath() {
    let sea = Sea::raised_by(Vec2::new(1.0, 0.5), 9.0);
    let within = 1e-3;

    for place in [DVec2::ZERO, DVec2::new(311.0, -47.0)] {
        for seconds in [0.0, 71.3] {
            let [before, now, after] =
                [-within, 0.0, within].map(|aside| sea.at(seconds + aside).lifted(place, 0.0, 1.0));

            let rises = (after.height - before.height) / (2.0 * within);
            let deep = sea.at(seconds).lifted(place, 60.0, 1.0);

            assert!((rises - now.velocity.y).abs() < 0.2, "{rises} and {now:?}");
            assert!(now.height.abs() < sea.highest());
            assert!(deep.velocity.length() < 0.02, "{deep:?}");
        }
    }
}
