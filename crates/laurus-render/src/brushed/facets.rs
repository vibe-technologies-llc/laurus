use std::f64::consts::{PI, TAU};

use glam::{DVec2, DVec3};

const SAMPLES: u32 = 4096;
const FIRST_OF_TWO: f64 = 0.754_877_666_246_692_7;
const SECOND_OF_TWO: f64 = 0.569_840_290_998_053_2;

#[derive(Clone, Copy, Debug)]
pub struct Facets {
    pub along: f64,
    pub across: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Given {
    pub lost: f64,
    pub of_an_edge: f64,
}

pub fn spread_evenly() -> impl Iterator<Item = DVec2> {
    (0..SAMPLES).map(|sample| {
        let place = f64::from(sample) + 0.5;

        DVec2::new(
            (place * FIRST_OF_TWO).fract(),
            (place * SECOND_OF_TWO).fract(),
        )
    })
}

pub fn at_an_edge(cosine: f64) -> f64 {
    (1.0 - cosine).max(0.0).powi(5)
}

impl Facets {
    pub fn with_a_grain(roughness: f64, strength: f64) -> Self {
        let across = roughness * roughness;

        Self {
            along: across + (1.0 - across) * strength * strength,
            across,
        }
    }

    pub fn drawn_out(self, way: DVec3) -> DVec3 {
        DVec3::new(way.x * self.along, way.y * self.across, way.z)
    }

    pub fn spread(self, facet: DVec3) -> f64 {
        let leans = DVec3::new(facet.x / self.along, facet.y / self.across, facet.z);

        (PI * self.along * self.across * leans.length_squared().powi(2)).recip()
    }

    pub fn hides(self, way: DVec3) -> f64 {
        0.5 * (self.drawn_out(way).length() / way.z.max(1e-9) - 1.0)
    }

    pub fn passes(self, from: DVec3, toward: DVec3) -> f64 {
        (1.0 + self.hides(from) + self.hides(toward)).recip()
    }

    pub fn facet(self, from: DVec3, chance: DVec2) -> DVec3 {
        let stretched = self.drawn_out(from).normalize();
        let height = (1.0 - chance.y) * (1.0 + stretched.z) - stretched.z;
        let out = (1.0 - height * height).max(0.0).sqrt();
        let (sine, cosine) = (TAU * chance.x).sin_cos();

        let halfway = DVec3::new(out * cosine, out * sine, height) + stretched;

        self.drawn_out(DVec3::new(halfway.x, halfway.y, halfway.z.max(1e-6)))
            .normalize()
    }

    pub fn given(self, from: DVec3) -> Given {
        let hidden = self.hides(from);

        let (kept, of_an_edge) = spread_evenly()
            .map(|chance| {
                let facet = self.facet(from, chance);
                let cosine = from.dot(facet);

                let toward = facet * (2.0 * cosine) - from;

                if toward.z <= 0.0 {
                    return (0.0, 0.0);
                }

                let passes = (1.0 + hidden) * self.passes(from, toward);

                (passes, passes * at_an_edge(cosine))
            })
            .fold((0.0, 0.0), |sum, one| (sum.0 + one.0, sum.1 + one.1));

        Given {
            lost: 1.0 - kept / f64::from(SAMPLES),
            of_an_edge: of_an_edge / f64::from(SAMPLES),
        }
    }
}
