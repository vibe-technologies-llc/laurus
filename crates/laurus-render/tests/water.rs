use std::iter::repeat_n;

use glam::{DVec2, DVec3, Vec2, Vec3};
use laurus_render::{Effort, Exposure, Finish, Inside, Material, Sky, Wind};

use crate::{
    gpu_is_skipped,
    lighting::{Chamber, Lit, NIGHT, NO_STOPS, Square, floor, held, matt, mean_nits, near},
};

const SETTLED: usize = 256;
const LIVED: usize = 64;

const BREEZE: Wind = Wind {
    toward: Vec2::X,
    metres_a_second: 6.0,
    blown: DVec2::ZERO,
    seconds: 100.0,
};

fn water(transmission: f32, waves: f32) -> Square {
    Square {
        centre: Vec3::ZERO,
        right: Vec3::X * 60.0,
        up: Vec3::NEG_Z * 60.0,
        material: Material {
            finish: Finish::MetalAndRoughness {
                metalness: 0.0,
                roughness: 0.0,
                texture: None,
            },
            transmission,
            index: 1.333,
            inside: Inside::Filled {
                left: Vec3::ONE,
                after_metres: 1.0,
            },
            waves,
            ..matt(1.0, 0.0)
        },
    }
}

fn in_a_glowing_room(sheet: Square) -> Lit {
    let walls = Chamber {
        half: 8.0,
        material: matt(0.0, 3.0),
    };

    Lit::of(
        &walls
            .squares()
            .into_iter()
            .chain([sheet])
            .collect::<Vec<_>>(),
    )
}

fn over_a_floor(waves: f32) -> Lit {
    let bed = floor(0.5);

    Lit::of(&[
        Square {
            centre: Vec3::NEG_Y * 1.5,
            right: bed.right * 10.0,
            up: bed.up * 10.0,
            ..bed
        },
        water(0.9, waves),
    ])
}

#[test]
fn waves_in_a_room_that_glows_evenly_cannot_be_told_from_the_room() {
    if gpu_is_skipped() {
        return;
    }

    let looking = Vec3::new(0.1, -0.35, -1.0).normalize();

    for transmission in [1.0, 0.8] {
        let mut lit = in_a_glowing_room(water(transmission, 1.0));

        lit.wind = Some(BREEZE);

        for above in [0.5, 4.0] {
            for effort in [Effort::REFERENCE, Effort::LIVE] {
                let views = repeat_n(held(DVec3::Y * above, looking, Vec3::Y, NO_STOPS), LIVED);
                let found = mean_nits(&lit.filmed(&[], NIGHT, effort, views));

                assert!(
                    near(found, 3.0, 0.03),
                    "{transmission} from {above}: {found}"
                );
            }
        }

        lit.heard_nothing();
    }
}

#[test]
fn water_with_no_wind_over_it_is_as_flat_as_water_that_has_no_waves() {
    if gpu_is_skipped() {
        return;
    }

    let view = held(
        DVec3::Y,
        Vec3::new(0.0, -0.4, -1.0).normalize(),
        Vec3::Y,
        Exposure::Held { stops: 14.0 },
    );

    let [flat, still, blown] =
        [(0.0, None), (1.0, None), (1.0, Some(BREEZE))].map(|(waves, wind)| {
            let mut lit = over_a_floor(waves);

            lit.wind = wind;

            let found = lit.shot(&[], Sky::default(), view, SETTLED as u32);

            lit.heard_nothing();

            found
        });
    let apart = |one: &[[f32; 4]], other: &[[f32; 4]]| {
        one.iter()
            .zip(other)
            .map(|(one, other)| (one[1] - other[1]).abs())
            .sum::<f32>()
            / one.iter().map(|pixel| pixel[1]).sum::<f32>()
    };

    assert!(near(mean_nits(&still) / mean_nits(&flat), 1.0, 0.03));
    assert!(apart(&blown, &still) > 2.0 * apart(&still, &flat));
}

#[test]
fn waves_played_live_are_as_bright_as_waves_traced_to_the_end() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = over_a_floor(1.0);
    let sky = Sky {
        toward_the_sun: Vec3::new(1.0, 1.0, 0.4),
        ..Sky::default()
    };
    let deep_enough = Effort {
        bounces: Effort::LIVE.bounces,
        ..Effort::REFERENCE
    };

    lit.wind = Some(BREEZE);

    for (above, down) in [(1.0, -0.6), (5.0, -0.2), (60.0, -0.4)] {
        let view = held(
            DVec3::Y * above,
            Vec3::new(0.0, down, -1.0).normalize(),
            Vec3::Y,
            Exposure::Held { stops: 14.0 },
        );
        let truth = mean_nits(&lit.filmed(&[], sky, deep_enough, repeat_n(view, SETTLED)));

        for seconds_a_frame in [0.0, 1.0 / 60.0] {
            lit.seconds_a_frame = seconds_a_frame;

            let found = mean_nits(&lit.filmed(&[], sky, Effort::LIVE, repeat_n(view, LIVED)));

            lit.seconds_a_frame = 0.0;

            assert!(
                (found / truth - 1.0).abs().max_element() < 0.06,
                "from {above} with {seconds_a_frame} a frame: {found} against {truth}"
            );
        }
    }

    lit.heard_nothing();
}
