use std::f64::consts::PI;

use glam::DVec3;

use super::{
    facets::{Facets, Given},
    fit::{Fitted, LOST, NEARER, POWERS, SHARE_ALONG},
};

const ROUGHNESSES: [f64; 6] = [0.05, 0.17, 0.35, 0.55, 0.75, 0.94];
const STRENGTHS: [f64; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];
const COSINES: [f64; 7] = [0.05, 0.1, 0.25, 0.47, 0.73, 0.95, 1.0];
const TURNS: [f64; 4] = [0.0, 30.0, 60.0, 90.0];
const OFF_OF_WHAT_IS_LEFT: f64 = 0.05;
const OFF_OF_AN_EDGE: f64 = 0.03;
const ROWS_ALL_AROUND: u32 = 600;
const OFF_OF_ALL_DIRECTIONS: f64 = 0.004;

fn told(fitted: &Fitted, one: [f64; POWERS], other: [f64; POWERS]) -> f64 {
    fitted
        .iter()
        .zip(one)
        .map(|(row, times)| {
            times
                * row
                    .iter()
                    .zip(other)
                    .map(|(part, by)| part * by)
                    .sum::<f64>()
        })
        .sum()
}

fn seen(cosine: f64, turned: f64) -> DVec3 {
    let out = (1.0 - cosine * cosine).sqrt();
    let (sine, along) = turned.to_radians().sin_cos();

    DVec3::new(out * along, out * sine, cosine)
}

fn density(facets: Facets, from: DVec3, toward: DVec3) -> f64 {
    facets.spread((from + toward).normalize()) / (4.0 * from.z * (1.0 + facets.hides(from)))
}

fn fitted_to(facets: Facets, from: DVec3) -> Given {
    let Facets { along, across } = facets;

    let cosine = from.z;
    let runs = from.x * from.x / (1.0 - cosine * cosine).max(1e-6);
    let toward = (along.powi(2) * runs + across.powi(2) * (1.0 - runs)).sqrt();

    let open = cosine / (toward.powi(2) + (1.0 - toward.powi(2)) * cosine * cosine).sqrt();

    let even = (SHARE_ALONG * along * along + (1.0 - SHARE_ALONG) * across * across).sqrt();
    let as_open = open * even / (1.0 - open * open * (1.0 - even * even)).sqrt();

    let lost_by_even_ones = Facets {
        along: even,
        across: even,
    }
    .given(seen(as_open.min(1.0), 0.0))
    .lost;

    let lost = lost_by_even_ones
        + (along - across)
            * told(
                &LOST,
                [1.0, across, along, across * along],
                [1.0, cosine, cosine * cosine, open],
            );
    let nearer = cosine
        + told(
            &NEARER,
            [1.0, along, toward, along * across],
            [1.0, cosine, open, cosine * open],
        );

    Given {
        lost: lost.clamp(0.0, 1.0),
        of_an_edge: (1.0 - nearer).clamp(0.0, 1.0).powi(5) * (1.0 - lost),
    }
}

#[test]
fn what_facets_along_a_grain_lose_and_give_at_an_edge_is_as_near_as_it_is_said_to_be() {
    let mut farthest = [0.0_f64; 2];

    for facets in ROUGHNESSES
        .iter()
        .flat_map(|roughness| STRENGTHS.map(|strength| Facets::with_a_grain(*roughness, strength)))
    {
        for from in COSINES
            .iter()
            .flat_map(|cosine| TURNS.map(|turned| seen(*cosine, turned)))
        {
            let given = facets.given(from);
            let fitted = fitted_to(facets, from);

            farthest[0] = farthest[0].max((fitted.lost - given.lost).abs() / (1.0 - given.lost));
            farthest[1] = farthest[1].max((fitted.of_an_edge - given.of_an_edge).abs());
        }
    }

    assert!(farthest[0] < OFF_OF_WHAT_IS_LEFT, "{farthest:?}");
    assert!(farthest[1] < OFF_OF_AN_EDGE, "{farthest:?}");
}

#[test]
fn the_density_of_what_is_drawn_along_a_grain_adds_up_to_one_over_all_directions() {
    let row = PI / f64::from(ROWS_ALL_AROUND);

    for facets in [0.35, 0.6]
        .iter()
        .flat_map(|roughness| STRENGTHS.map(|strength| Facets::with_a_grain(*roughness, strength)))
    {
        for from in [0.1, 0.47, 0.95]
            .iter()
            .flat_map(|cosine| TURNS.map(|turned| seen(*cosine, turned)))
        {
            let together = (0..ROWS_ALL_AROUND)
                .map(|at| (f64::from(at) + 0.5) * row)
                .flat_map(|down| {
                    (0..2 * ROWS_ALL_AROUND).map(move |at| (down, (f64::from(at) + 0.5) * row))
                })
                .map(|(down, around)| {
                    let (out, up) = down.sin_cos();
                    let (sine, cosine) = around.sin_cos();

                    let toward = DVec3::new(out * cosine, out * sine, up);

                    if (from + toward).z > 0.0 {
                        density(facets, from, toward) * out
                    } else {
                        0.0
                    }
                })
                .sum::<f64>()
                * row
                * row;

            assert!(
                (together - 1.0).abs() < OFF_OF_ALL_DIRECTIONS,
                "{together} for {facets:?} from {from}"
            );
        }
    }
}
