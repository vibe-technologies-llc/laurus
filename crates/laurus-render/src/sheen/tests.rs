use std::{array, f64::consts::PI, sync::LazyLock};

use glam::DVec3;

use super::{
    fit::{Fitted, LEAST_COSINE, LEAST_ROUGHNESS, POWERS},
    lobe::{KEPT, Kept, Lobe, Seen, TERMS},
};

const ROUGHNESSES: usize = 13;
const COSINES: usize = 17;
const HEIGHTS: usize = 40;
const FINEST_STEP: f64 = 1e-4;
const HEEDED_OF_WHAT_GIVES_NOTHING: f64 = 1e-5;

struct Way {
    toward: DVec3,
    solid_angle: f64,
}

static WAYS: LazyLock<Vec<Way>> = LazyLock::new(|| {
    let around = 2 * HEIGHTS;

    (0..HEIGHTS)
        .flat_map(|height| {
            let root = (height as f64 + 0.5) / HEIGHTS as f64;
            let up = root * root;
            let out = (1.0 - up * up).sqrt();

            (0..around).map(move |turn| {
                let angle = 2.0 * PI * (turn as f64 + 0.5) / around as f64;

                Way {
                    toward: DVec3::new(out * angle.cos(), out * angle.sin(), up),
                    solid_angle: 2.0 * root / HEIGHTS as f64 * 2.0 * PI / around as f64,
                }
            })
        })
        .collect()
});

static FOUND: LazyLock<Vec<(Seen, Lobe)>> = LazyLock::new(|| {
    seen_everywhere()
        .map(|seen| (seen, seen.lobe_nearest_to_gltf()))
        .collect()
});

fn seen_everywhere() -> impl Iterator<Item = Seen> {
    (0..ROUGHNESSES).flat_map(|rougher| {
        let part = rougher as f64 / (ROUGHNESSES - 1) as f64;
        let roughness = LEAST_ROUGHNESS + (1.0 - LEAST_ROUGHNESS) * part;

        (0..COSINES).map(move |steeper| {
            let part = steeper as f64 / (COSINES - 1) as f64;

            Seen {
                roughness,
                cosine: (part * part).clamp(LEAST_COSINE, 0.999),
            }
        })
    })
}

fn hidden_exponent(cosine: f64, alpha: f64) -> f64 {
    let smoothness = (1.0 - alpha) * (1.0 - alpha);
    let [a, b, c, d, e] = [
        (21.5473, 25.3245),
        (3.82987, 3.32435),
        (0.19823, 0.16801),
        (-1.97760, -1.27393),
        (-4.32054, -4.85967),
    ]
    .map(|(rough, smooth)| rough + (smooth - rough) * smoothness);

    a / (1.0 + b * cosine.powf(c)) + d * cosine + e
}

fn hidden(cosine: f64, alpha: f64) -> f64 {
    if cosine < 0.5 {
        hidden_exponent(cosine, alpha).exp()
    } else {
        (2.0 * hidden_exponent(0.5, alpha) - hidden_exponent(1.0 - cosine, alpha)).exp()
    }
}

impl Seen {
    fn from(self) -> DVec3 {
        DVec3::new(self.sine(), 0.0, self.cosine)
    }

    fn of_gltf(self, toward: DVec3) -> f64 {
        let alpha = self.roughness * self.roughness;
        let between = (self.from() + toward).normalize();
        let sine = (1.0 - between.z * between.z).max(0.0).sqrt();

        let spread = (2.0 + 1.0 / alpha) * sine.powf(1.0 / alpha) / (2.0 * PI);
        let hides = 1.0 + hidden(self.cosine, alpha) + hidden(toward.z, alpha);

        spread / (hides * 4.0 * self.cosine)
    }

    fn lobe_nearest_to_gltf(self) -> Lobe {
        let gives: Vec<f64> = WAYS.iter().map(|way| self.of_gltf(way.toward)).collect();
        let given: f64 = gives
            .iter()
            .zip(WAYS.iter())
            .map(|(gives, way)| gives * way.solid_angle)
            .sum();
        let off = |lobe: Lobe| -> f64 {
            WAYS.iter()
                .zip(&gives)
                .map(|(way, gives)| {
                    let apart = lobe.density(way.toward) - gives / given;

                    apart * apart * way.solid_angle
                })
                .sum()
        };

        let mut nearest = Lobe {
            given,
            narrowed: 0.7,
            leant: 0.0,
        };

        let mut least_off = off(nearest);
        let mut step = 0.3;

        while step > FINEST_STEP {
            let tried = [(step, 0.0), (-step, 0.0), (0.0, step), (0.0, -step)].map(|(a, b)| Lobe {
                narrowed: (nearest.narrowed + a).max(FINEST_STEP),
                leant: nearest.leant + b,
                ..nearest
            });
            let better = tried
                .into_iter()
                .map(|lobe| (off(lobe), lobe))
                .min_by(|one, other| one.0.total_cmp(&other.0))
                .filter(|(off, _)| *off < least_off);

            match better {
                Some((off, lobe)) => (least_off, nearest) = (off, lobe),
                None => step *= 0.5,
            }
        }

        nearest.leant /= self.sine();
        nearest
    }
}

impl Lobe {
    fn off_from_gltf_in_shape(self, seen: Seen) -> f64 {
        let given: f64 = WAYS
            .iter()
            .map(|way| seen.of_gltf(way.toward) * way.solid_angle)
            .sum();

        0.5 * WAYS
            .iter()
            .map(|way| {
                (self.density(way.toward) - seen.of_gltf(way.toward) / given).abs()
                    * way.solid_angle
            })
            .sum::<f64>()
    }
}

impl Kept {
    fn fitted() -> Self {
        Self {
            narrowed: least_squares(|_, lobe| (lobe.narrowed, 1.0)),
            leant: least_squares(|seen, lobe| (lobe.leant, seen.sine().powi(2))),
            given: least_squares(|_, lobe| {
                (
                    lobe.given.ln(),
                    lobe.given * lobe.given + HEEDED_OF_WHAT_GIVES_NOTHING,
                )
            }),
        }
    }

    fn written(&self) -> String {
        [
            ("NARROWED", &self.narrowed),
            ("LEANT", &self.leant),
            ("GIVEN", &self.given),
        ]
        .map(|(name, fitted)| {
            let rows = fitted.map(|row| format!("    {row:.6?},\n"));

            format!("pub const {name}: Fitted = [\n{}];\n", rows.concat())
        })
        .concat()
    }
}

fn least_squares(asked: impl Fn(Seen, Lobe) -> (f64, f64)) -> Fitted {
    let mut rows = [[0.0; TERMS + 1]; TERMS];

    for (seen, lobe) in FOUND.iter() {
        let terms = seen.terms();
        let (value, weight) = asked(*seen, *lobe);

        for (row, one) in rows.iter_mut().zip(terms) {
            for (cell, other) in row.iter_mut().zip(terms.into_iter().chain([value])) {
                *cell += weight * one * other;
            }
        }
    }

    solved(rows)
}

fn solved(mut rows: [[f64; TERMS + 1]; TERMS]) -> Fitted {
    for pivot in 0..TERMS {
        let largest = (pivot..TERMS)
            .max_by(|one, other| {
                rows[*one][pivot]
                    .abs()
                    .total_cmp(&rows[*other][pivot].abs())
            })
            .expect("a row that is left");

        rows.swap(pivot, largest);

        let by = rows[pivot];

        for row in rows.iter_mut().skip(pivot + 1) {
            let times = row[pivot] / by[pivot];

            for (cell, above) in row.iter_mut().zip(by) {
                *cell -= times * above;
            }
        }
    }

    let mut found = [0.0; TERMS];

    for row in (0..TERMS).rev() {
        let known: f64 = (row + 1..TERMS)
            .map(|term| rows[row][term] * found[term])
            .sum();

        found[row] = (rows[row][TERMS] - known) / rows[row][row];
    }

    array::from_fn(|row| array::from_fn(|column| found[row * POWERS + column]))
}

fn farthest(apart: impl Fn(Seen, Lobe) -> f64) -> f64 {
    FOUND
        .iter()
        .map(|(seen, lobe)| apart(*seen, *lobe).abs())
        .fold(0.0, f64::max)
}

#[test]
fn what_a_shader_is_told_of_a_sheen_is_what_a_fit_to_the_one_of_gltf_finds() {
    let fresh = Kept::fitted();
    let apart = farthest(|seen, _| {
        let [kept, fresh] = [&KEPT, &fresh].map(|fitted| fitted.lobe(seen));

        [
            kept.given - fresh.given,
            kept.narrowed - fresh.narrowed,
            kept.leant - fresh.leant,
        ]
        .into_iter()
        .map(f64::abs)
        .fold(0.0, f64::max)
    });

    assert!(
        apart < 1e-3,
        "off by {apart}, for it is\n{}",
        fresh.written()
    );
}

#[test]
fn a_sheen_gives_back_as_much_as_the_one_of_gltf_and_never_more_than_it_meets() {
    let apart = farthest(|seen, lobe| KEPT.lobe(seen).given - lobe.given);
    let most = farthest(|seen, _| KEPT.lobe(seen).given);

    assert!(apart < 0.015, "off by {apart}");
    assert!(most < 1.0, "{most} of what it meets");
}

#[test]
fn a_sheen_is_spread_as_the_one_of_gltf_is_wherever_cloth_is_rough() {
    let apart = farthest(|seen, _| {
        if seen.roughness < 0.5 {
            0.0
        } else {
            KEPT.lobe(seen).off_from_gltf_in_shape(seen)
        }
    });

    assert!(apart < 0.17, "a share of {apart} goes elsewhere");
}
