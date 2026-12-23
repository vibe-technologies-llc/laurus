use std::f64::consts::PI;

use glam::DVec3;

use super::fit::{Fitted, GIVEN, LEANT, LEAST_COSINE, LEAST_ROUGHNESS, NARROWED, POWERS};

pub const TERMS: usize = POWERS * POWERS;

#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub roughness: f64,
    pub cosine: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Lobe {
    pub given: f64,
    pub narrowed: f64,
    pub leant: f64,
}

pub struct Kept {
    pub narrowed: Fitted,
    pub leant: Fitted,
    pub given: Fitted,
}

pub const KEPT: Kept = Kept {
    narrowed: NARROWED,
    leant: LEANT,
    given: GIVEN,
};

impl Seen {
    pub fn sine(self) -> f64 {
        (1.0 - self.cosine * self.cosine).sqrt()
    }

    pub fn terms(self) -> [f64; TERMS] {
        let roughness = self.roughness.max(LEAST_ROUGHNESS);
        let cosine = self.cosine.max(LEAST_COSINE);

        std::array::from_fn(|term| {
            roughness.powi((term / POWERS) as i32) * cosine.powi((term % POWERS) as i32)
        })
    }

    fn of(self, fitted: &Fitted) -> f64 {
        self.terms()
            .iter()
            .zip(fitted.as_flattened())
            .map(|(term, times)| term * times)
            .sum()
    }
}

impl Kept {
    pub fn lobe(&self, seen: Seen) -> Lobe {
        Lobe {
            given: seen.of(&self.given).exp(),
            narrowed: seen.of(&self.narrowed),
            leant: seen.of(&self.leant) * seen.sine(),
        }
    }
}

impl Lobe {
    pub fn density(self, toward: DVec3) -> f64 {
        let along = self.narrowed * toward.x + self.leant * toward.z;
        let aside = self.narrowed * toward.y;

        let reached = along * along + aside * aside + toward.z * toward.z;

        self.narrowed * self.narrowed * toward.z.max(0.0) / (PI * reached * reached)
    }
}
