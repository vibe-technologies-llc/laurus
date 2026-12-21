use std::f64::consts::FRAC_PI_2;

const SLIP_AT_THE_PEAK: f64 = 0.1;
const SLANT_AT_THE_PEAK: f64 = 0.14;
const SHAPE: f64 = 1.4;
const SLOWEST_TOLD_APART: f64 = 0.1;
const LOAD_SENSITIVITY: f64 = 0.1;
const LEAST_SHARE_OF_GRIP: f64 = 0.6;
const MOST_SHARE_OF_GRIP: f64 = 1.2;
const HALVINGS: usize = 64;
const METRES_A_SECOND_A_TYRE_SLIDES_FROM: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tyre {
    grip: f64,
    load: f64,
    falls: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheeling {
    pub spins: f64,
    pub radius: f64,
    pub inertia: f64,
    pub driven: f64,
    pub held: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Going {
    pub along: f64,
    pub across: f64,
    pub heavy_along: f64,
    pub heavy_across: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rolled {
    pub along: f64,
    pub across: f64,
    pub spins: f64,
    pub slip: f64,
}

pub fn slipping_against(speed: f64) -> f64 {
    speed.abs().max(SLOWEST_TOLD_APART)
}

pub fn curve(slip: f64) -> f64 {
    let steepness = (FRAC_PI_2 / SHAPE).tan();

    (SHAPE * (steepness * slip).atan()).sin()
}

pub fn sliding_share() -> f64 {
    curve(1.0 / SLIP_AT_THE_PEAK)
}

fn root(of: impl Fn(f64) -> f64, [mut low, mut high]: [f64; 2]) -> f64 {
    for _ in 0..HALVINGS {
        let middle = 0.5 * (low + high);

        if of(middle) > 0.0 {
            high = middle;
        } else {
            low = middle;
        }
    }

    0.5 * (low + high)
}

pub fn spun_freely(wheel: &Wheeling, seconds: f64) -> f64 {
    let spins = wheel.spins + wheel.driven * seconds / wheel.inertia;
    let held = wheel.held * seconds / wheel.inertia;

    if spins.abs() <= held {
        0.0
    } else {
        spins - held.copysign(spins)
    }
}

impl Tyre {
    pub fn under(grip: f64, load: f64, usual_load: f64) -> Self {
        let share = if usual_load > 0.0 {
            1.0 - LOAD_SENSITIVITY * (load / usual_load - 1.0)
        } else {
            1.0
        };

        Self {
            grip: grip * share.clamp(LEAST_SHARE_OF_GRIP, MOST_SHARE_OF_GRIP),
            load: load.max(0.0),
            falls: 1.0,
        }
    }

    #[must_use]
    pub fn going(self, speed: f64) -> Self {
        Self {
            falls: (speed / METRES_A_SECOND_A_TYRE_SLIDES_FROM).clamp(0.0, 1.0),
            ..self
        }
    }

    pub fn most(&self) -> f64 {
        self.grip * self.load
    }

    pub fn slip(along: f64, across: f64) -> f64 {
        (along / SLIP_AT_THE_PEAK).hypot(across / SLANT_AT_THE_PEAK)
    }

    pub fn pushes(&self, along: f64, across: f64) -> [f64; 2] {
        let [x, y] = [along / SLIP_AT_THE_PEAK, across / SLANT_AT_THE_PEAK];

        let slip = x.hypot(y);

        if slip <= f64::EPSILON {
            return [0.0; 2];
        }

        let shaped = if slip > 1.0 {
            1.0 + (curve(slip) - 1.0) * self.falls
        } else {
            curve(slip)
        };
        let pull = self.most() * shaped / slip;

        [pull * x, -pull * y]
    }

    pub fn rolls(&self, wheel: &Wheeling, going: &Going, seconds: f64) -> Rolled {
        let against = slipping_against(going.along);
        let bound = self.most() * seconds;
        let slant = going.across / against;

        let solved = |slip_after: &dyn Fn(f64) -> f64| {
            root(
                |impulse| impulse - seconds * self.pushes(slip_after(impulse) / against, slant)[0],
                [-bound, bound],
            )
        };

        let locked = solved(&|impulse| -(going.along + impulse / going.heavy_along));
        let holding =
            wheel.radius * locked / seconds - wheel.inertia * wheel.spins / seconds - wheel.driven;

        let (along, spins) = if holding.abs() <= wheel.held {
            (locked, 0.0)
        } else {
            let braked = wheel.held.copysign(holding);
            let spun = |impulse: f64| {
                wheel.spins
                    + ((wheel.driven + braked) * seconds - wheel.radius * impulse) / wheel.inertia
            };
            let along = solved(&|impulse| {
                spun(impulse) * wheel.radius - going.along - impulse / going.heavy_along
            });

            (along, spun(along))
        };

        let slip_along = (spins * wheel.radius - going.along - along / going.heavy_along) / against;
        let across = root(
            |impulse| {
                let slant = (going.across + impulse / going.heavy_across) / against;

                impulse - seconds * self.pushes(slip_along, slant)[1]
            },
            [-bound, bound],
        );
        let slant_after = (going.across + across / going.heavy_across) / against;

        Rolled {
            along,
            across,
            spins,
            slip: Self::slip(slip_along, slant_after),
        }
    }
}
