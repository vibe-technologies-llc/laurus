use std::f32::consts::PI;

pub const TAPS: usize = 16;
pub const BEFORE: usize = TAPS / 2 - 1;

const PHASES: usize = 256;
const PASSED: [f32; 4] = [1.0, 0.7, 0.45, 0.25];

pub struct Kernel {
    tables: Box<[[f32; TAPS]]>,
}

fn weight(distance: f32, passed: f32) -> f32 {
    let half = TAPS as f32 / 2.0;

    if distance.abs() >= half {
        return 0.0;
    }

    let turn = PI * distance * passed;
    let sinc = if turn.abs() < 1e-6 {
        1.0
    } else {
        turn.sin() / turn
    };
    let within = PI * distance / half;

    passed * sinc * (0.42 + 0.5 * within.cos() + 0.08 * (2.0 * within).cos())
}

fn taps(phase: usize, passed: f32) -> [f32; TAPS] {
    let share = phase as f32 / PHASES as f32;
    let taps: [f32; TAPS] =
        std::array::from_fn(|tap| weight(tap as f32 - BEFORE as f32 - share, passed));
    let whole: f32 = taps.iter().sum();

    taps.map(|tap| tap / whole)
}

impl Kernel {
    pub fn new() -> Self {
        Self {
            tables: PASSED
                .into_iter()
                .flat_map(|passed| (0..=PHASES).map(move |phase| taps(phase, passed)))
                .collect(),
        }
    }

    pub fn which(step: f64) -> usize {
        PASSED
            .iter()
            .position(|passed| step * f64::from(*passed) <= 1.05)
            .unwrap_or(PASSED.len() - 1)
    }

    pub fn taps(&self, which: usize, share: f32) -> [f32; TAPS] {
        let at = share.clamp(0.0, 1.0) * PHASES as f32;
        let phase = (at as usize).min(PHASES - 1);

        let between = at - phase as f32;
        let first = which * (PHASES + 1) + phase;
        let (one, other) = (&self.tables[first], &self.tables[first + 1]);

        std::array::from_fn(|tap| one[tap] + (other[tap] - one[tap]) * between)
    }
}
