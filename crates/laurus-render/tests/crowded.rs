use std::{f32::consts::PI, iter};

use glam::{DVec3, Mat3, Vec3};
use laurus_render::{Cone, Effort, Lamp, Placing, View};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, NO_STOPS, Square, down_at_the_floor, matt, mean_nits, near, walked},
};

const LAMPS_A_SIDE: i32 = 100;
const BETWEEN_LAMPS: f32 = 4.0;
const PANELS_A_SIDE: i32 = 12;
const BETWEEN_PANELS: f32 = 15.0;
const HALF_OF_A_PANEL: f32 = 0.25;
const NITS_OF_A_PANEL: f32 = 4000.0;
const PARTS_OF_A_PANEL: i32 = 8;
const GROWN: f32 = 2.0;
const REFLECTS: f32 = 0.5;

fn around(a_side: i32, apart: f32, above: f32) -> impl Iterator<Item = Vec3> {
    let first = -(a_side - 1) as f32 * 0.5;

    (0..a_side).flat_map(move |x| {
        (0..a_side).map(move |z| {
            Vec3::new(
                (first + x as f32) * apart,
                above,
                (first + z as f32) * apart,
            )
        })
    })
}

fn a_plain() -> Square {
    Square {
        centre: Vec3::ZERO,
        right: Vec3::X * 400.0,
        up: Vec3::NEG_Z * 400.0,
        material: matt(REFLECTS, 0.0),
    }
}

fn lamps() -> Vec<Lamp> {
    around(LAMPS_A_SIDE, BETWEEN_LAMPS, 2.0)
        .zip(0..)
        .map(|(at, number)| Lamp {
            at: at.as_dvec3(),
            toward: Vec3::NEG_Y,
            candela: Vec3::splat(60.0 + (number * 37 % 100) as f32),
            radius: 0.01,
            cone: (number % 3 == 0).then_some(Cone {
                inner: 0.6,
                outer: 1.0,
            }),
            pattern: None,
        })
        .collect()
}

fn panels() -> impl Iterator<Item = Square> {
    around(PANELS_A_SIDE, BETWEEN_PANELS, 3.0).map(|centre| Square {
        centre,
        right: Vec3::X * HALF_OF_A_PANEL / GROWN,
        up: Vec3::Z * HALF_OF_A_PANEL / GROWN,
        material: matt(0.0, NITS_OF_A_PANEL),
    })
}

fn lux_of_the_lamps(lamps: &[Lamp]) -> f32 {
    lamps
        .iter()
        .map(|lamp| {
            let to = lamp.at.as_vec3();
            let cosine = to.y / to.length();
            let aimed = lamp.cone.map_or(1.0, |cone| {
                let edge = cone.outer.cos();
                let share = ((cosine - edge) / (cone.inner.cos() - edge)).clamp(0.0, 1.0);

                share * share
            });

            lamp.candela.x * aimed * cosine / to.length_squared()
        })
        .sum()
}

fn lux_of_the_panels() -> f32 {
    let part = HALF_OF_A_PANEL * 2.0 / PARTS_OF_A_PANEL as f32;

    panels()
        .flat_map(|panel| {
            around(PARTS_OF_A_PANEL, part, 0.0).map(move |aside| panel.centre + aside)
        })
        .map(|to| {
            let cosine = to.y / to.length();

            NITS_OF_A_PANEL * part * part * cosine * cosine / to.length_squared()
        })
        .sum()
}

fn spread_of(light: &[[f32; 4]]) -> f32 {
    let mean = light.iter().map(|[red, ..]| red).sum::<f32>() / light.len() as f32;
    let squares = light
        .iter()
        .map(|[red, ..]| (red / mean - 1.0).powi(2))
        .sum::<f32>();

    (squares / light.len() as f32).sqrt()
}

fn on_the_plain() -> View {
    down_at_the_floor(NO_STOPS)
}

#[test]
fn among_ten_thousand_lights_a_place_is_lit_by_those_that_reach_it_without_sparks() {
    if gpu_is_skipped() {
        return;
    }

    let lamps = lamps();
    let squares: Vec<Square> = iter::once(a_plain()).chain(panels()).collect();
    let mut plain = Lit::of(&squares);
    let grown_and_turned =
        Mat3::from_diagonal(Vec3::splat(GROWN)) * Mat3::from_rotation_y(PI * 0.5);

    let panels: Vec<(u32, Placing)> = plain
        .placings
        .all()
        .skip(1)
        .map(|(slot, panel)| (slot, panel.clone()))
        .collect();

    for (slot, panel) in panels {
        plain.placings.change(
            slot,
            Placing {
                turned: grown_and_turned,
                ..panel
            },
        );
    }

    let mut bare = Lit::of(&[a_plain()]);

    let of_the_lamps = lux_of_the_lamps(&lamps) * REFLECTS / PI;
    let of_both = of_the_lamps + lux_of_the_panels() * REFLECTS / PI;

    for (lit, wanted) in [(&mut bare, of_the_lamps), (&mut plain, of_both)] {
        let traced = lit.filmed(
            &lamps,
            NIGHT,
            Effort::REFERENCE,
            iter::repeat_n(on_the_plain(), 16),
        );
        let live = lit.filmed(
            &lamps,
            NIGHT,
            Effort::LIVE,
            walked(on_the_plain(), DVec3::X * 0.0005, 32),
        );

        let [found, seen] = [&traced, &live].map(|light| mean_nits(light));

        let [spread, spread_live] = [&traced, &live].map(|light| spread_of(light));

        assert!(near(found, wanted, 0.02), "{found} against {wanted}");
        assert!(near(seen, wanted, 0.03), "{seen} against {wanted}");
        assert!(spread < 0.15, "{spread}");
        assert!(spread_live < 0.01, "{spread_live}");

        lit.heard_nothing();
    }
}
