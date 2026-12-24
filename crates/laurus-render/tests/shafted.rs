use glam::{DVec3, Mat3, Vec3};
use laurus_platform::Size;
use laurus_render::{Exposure, Fog, Form, Grading, Inside, Lamp, Lens, Murk, Shutter, Sky, View};

use crate::{
    glass::glass,
    gpu_is_skipped,
    lighting::{Lit, NIGHT, Square, floor, matt, walked},
    particles::RASTERIZED,
    probed::{Compared, Differs, UNTIL_IT_SCATTERS_NO_MORE, compared_by, compared_in},
};

const SEEN: Size = Size {
    width: 256,
    height: 256,
};
pub(crate) const AS_TRACED: Differs = Differs {
    together: 0.04,
    a_block: 0.12,
    a_block_by_the_mean: 0.05,
};

const IN_A_MURK: Differs = Differs {
    together: 0.13,
    a_block: 0.3,
    a_block_by_the_mean: 0.05,
};
pub(crate) const DUSTY: Fog = Fog {
    lost_a_metre: 0.05,
    reflects: Vec3::new(0.9, 0.6, 0.4),
    forward: 0.4,
    level: 6.0,
    thins_over: 2.0,
};
const THICK: Fog = Fog {
    lost_a_metre: 0.03,
    reflects: Vec3::splat(0.95),
    forward: 0.3,
    level: 0.0,
    thins_over: 60.0,
};
const THROUGH_A_PANE: Differs = Differs {
    together: 0.05,
    a_block: 0.15,
    a_block_by_the_mean: 0.05,
};

pub(crate) fn aside(stops: f32) -> View {
    View {
        position: Vec3::new(0.0, 2.0, 9.0).as_dvec3(),
        toward: Vec3::NEG_Z,
        up: Vec3::Y,
        vertical_field: 0.8,
        exposure: Exposure::Held { stops },
        white: None,
        flat: None,
        grade: Grading::NONE,
        lens: Lens::NONE,
        shutter: Shutter::NONE,
    }
}

pub(crate) fn roof() -> Square {
    Square {
        centre: Vec3::new(-2.0, 4.0, 0.0),
        right: Vec3::X * 2.0,
        up: Vec3::NEG_Z * 3.0,
        material: matt(0.3, 0.0),
    }
}

pub(crate) const fn lamp() -> Lamp {
    Lamp {
        at: DVec3::new(1.0, 5.5, 0.0),
        toward: Vec3::NEG_Y,
        candela: Vec3::splat(1000.0),
        radius: 0.05,
        cone: None,
        pattern: None,
    }
}

fn in_dust((lamps, sky): (&[Lamp], Sky), stops: f32) -> Compared {
    let mut lit = Lit::of(&[floor(0.3), roof()]);

    lit.fog = Some(DUSTY);

    compared_in(lit, (lamps, sky), aside(stops))
}

#[test]
fn light_falls_in_shafts_through_dust_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    let noon = Sky {
        toward_the_sun: Vec3::new(0.2, 1.0, 0.0).normalize(),
        ..Sky::default()
    };

    for (light, stops) in [((&[][..], noon), 13.0), ((&[lamp()][..], NIGHT), 4.0)] {
        in_dust(light, stops).is_within(&AS_TRACED);
    }
}

fn grain_of(light: &[[f32; 4]]) -> f32 {
    let greens: Vec<f32> = light.iter().map(|[_, green, _, _]| *green).collect();
    let apart: f32 = greens
        .chunks(SEEN.width as usize)
        .flat_map(|row| row.windows(5))
        .map(|near| (near[2] - 0.5 * (near[0] + near[4])).abs())
        .sum();

    apart / greens.iter().sum::<f32>()
}

#[test]
fn the_steps_a_frame_takes_through_fog_lit_by_a_lamp_are_not_seen_in_it() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.0)]).seen_at(SEEN);

    lit.fog = Some(DUSTY);

    let light = lit.filmed(
        &[lamp()],
        NIGHT,
        RASTERIZED,
        walked(aside(4.0), DVec3::X * 0.01, 3),
    );
    let grain = grain_of(&light);

    assert!(grain < 0.014, "neighbours differ by {grain} of the light");

    lit.heard_nothing();
}

#[test]
fn many_lamps_too_far_to_tell_apart_light_the_dust_together_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    let lamps: Vec<Lamp> = (0..60)
        .map(|number| Lamp {
            at: DVec3::new(
                f64::from(number % 10) * 2.0 - 9.0,
                13.0,
                6.0 - 2.0 * f64::from(number / 10),
            ),
            candela: Vec3::splat(24.0),
            ..lamp()
        })
        .collect();

    in_dust((&lamps, NIGHT), 4.0).is_within(&Differs {
        together: 0.05,
        ..AS_TRACED
    });
}

#[test]
fn a_coloured_murk_glows_with_the_light_that_falls_into_it_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.3), roof()]);
    let round = Murk {
        form: Form::Ball,
        at: Vec3::new(0.5, 1.5, 0.0).as_dvec3(),
        turned: Mat3::IDENTITY,
        half: Vec3::new(2.5, 1.4, 1.5),
        lost_a_metre: 0.6,
        reflects: Vec3::new(0.2, 0.9, 0.4),
        forward: 0.0,
        thins_over: 0.5,
    };

    lit.murks = vec![
        round,
        Murk {
            form: Form::Box,
            at: Vec3::new(-3.0, 1.0, 0.0).as_dvec3(),
            half: Vec3::new(1.0, 1.0, 1.0),
            reflects: Vec3::new(0.9, 0.3, 0.2),
            ..round
        },
    ];

    compared_in(lit, (&[lamp()], NIGHT), aside(4.0)).is_within(&IN_A_MURK);
}

#[test]
fn the_fog_behind_a_pane_glows_as_traced() {
    if gpu_is_skipped() {
        return;
    }

    let noon = Sky {
        toward_the_sun: Vec3::new(0.2, 1.0, 0.0).normalize(),
        ..Sky::default()
    };

    let pane = Square {
        centre: Vec3::new(0.0, 2.0, 6.0),
        right: Vec3::X * 6.0,
        up: Vec3::Y * 6.0,
        material: glass(1.5, Inside::Nothing),
    };
    let mut lit = Lit::of(&[floor(0.3), pane]);

    lit.fog = Some(THICK);

    compared_by(lit, (&[], noon), aside(13.0), UNTIL_IT_SCATTERS_NO_MORE)
        .is_within(&THROUGH_A_PANE);
}
