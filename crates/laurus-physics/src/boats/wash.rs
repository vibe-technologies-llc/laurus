use std::f64::consts::PI;

use glam::DVec3;

const TIMES_ITS_WIDTH_A_WASH_REACHES: f64 = 10.0;

pub struct Wash {
    from: DVec3,
    toward: DVec3,
    round: f64,
    adds: f64,
    carries: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Washed {
    pub share_of_the_blade: f64,
    pub share_of_the_wash: f64,
}

impl Wash {
    pub fn behind(
        from: DVec3,
        toward: DVec3,
        across: f64,
        meets: f64,
        thrust_by_density: f64,
    ) -> Self {
        let round = across / 2.0;
        let disc = PI * round * round;
        let meets = meets.max(0.0);

        let leaves = (meets * meets + 2.0 * thrust_by_density / disc).sqrt();

        Self {
            from,
            toward,
            round,
            adds: leaves - meets,
            carries: disc * (meets + leaves) / 2.0 * leaves,
        }
    }

    pub fn adds(&self) -> DVec3 {
        self.toward * self.adds
    }

    pub fn most_it_pushes(&self, density: f64, sine: f64) -> f64 {
        density * self.carries * sine
    }

    pub fn covers(&self, middle: DVec3, down: DVec3, high: f64) -> Washed {
        let away = middle - self.from;
        let along = away.dot(self.toward);
        let is_reached = (0.0..=2.0 * self.round * TIMES_ITS_WIDTH_A_WASH_REACHES).contains(&along);

        let off = away - self.toward * along;
        let lower = off.dot(down);

        let beside = (off - down * lower).length();

        if !is_reached || beside >= self.round {
            return Washed::default();
        }

        let half = (self.round * self.round - beside * beside).sqrt();
        let met =
            ((lower + high / 2.0).min(half) - (lower - high / 2.0).max(-half)).clamp(0.0, high);

        Washed {
            share_of_the_blade: met / high,
            share_of_the_wash: (met / (2.0 * half)).min(1.0),
        }
    }
}
