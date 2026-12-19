use std::f32::consts::TAU;

use glam::{DVec2, DVec3, Vec2};

use super::{Waves, waves};
use crate::crowd::Wind;

const BREEZE: Wind = Wind {
    toward: Vec2::X,
    metres_a_second: 5.0,
    blown: DVec2::ZERO,
    seconds: 1e5,
};

fn blown_by(metres_a_second: f32) -> Waves {
    waves(
        Some(&Wind {
            metres_a_second,
            ..BREEZE
        }),
        DVec3::ZERO,
    )
}

fn steepness(of: &Waves) -> f32 {
    of.iter().map(|wave| wave[3] * wave[3] * 0.5).sum()
}

fn metres_long(wave: &[f32; 4]) -> f32 {
    TAU / wave[0].hypot(wave[1])
}

#[test]
fn nothing_waves_where_nothing_blows() {
    for calm in [waves(None, DVec3::ONE), blown_by(0.0)] {
        assert!(calm.iter().flatten().all(|part| *part == 0.0));
    }
}

#[test]
fn a_harder_wind_raises_steeper_and_longer_waves() {
    let longest = |of: &Waves| {
        of.iter()
            .map(|wave| metres_long(wave) * wave[3] * wave[3])
            .sum::<f32>()
            / of.iter().map(|wave| wave[3] * wave[3]).sum::<f32>()
    };
    let [breath, gale] = [2.0, 15.0].map(blown_by);

    assert!((steepness(&blown_by(5.0)) - 0.0286).abs() < 1e-4);
    assert!(steepness(&gale) > 3.0 * steepness(&breath));
    assert!(longest(&gale) > 4.0 * longest(&breath));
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
    let far = DVec3::new(80_000.0, 3.0, -45_000.0);
    let step = DVec3::new(0.4, 0.0, -0.3);

    let [here, there] = [far, far + step].map(|eye| waves(Some(&BREEZE), eye));

    for (before, after) in here.iter().zip(&there) {
        let wanted = before[0] * step.x as f32 + before[1] * step.z as f32;
        let turned = (after[2] - before[2] - wanted).rem_euclid(TAU);

        assert!(turned.min(TAU - turned) < 2e-3, "{before:?} and {after:?}");
    }
}
