use glam::DVec3;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Steeped {
    pub lifts: f64,
    pub held: DVec3,
    pub carried: DVec3,
    pub water: Option<f64>,
    pub is_under: bool,
    pub shoved: DVec3,
}

#[derive(Clone, Copy, Debug)]
pub struct Urge {
    pub toward: DVec3,
    pub held: DVec3,
}

fn after(goes: f64, toward: f64, held: f64, seconds: f64) -> f64 {
    if held <= 0.0 {
        return goes + toward * seconds;
    }

    let settles_at = toward / held;

    settles_at + (goes - settles_at) * (-seconds * held).exp()
}

impl Steeped {
    #[must_use]
    pub fn and(&self, other: &Self) -> Self {
        Self {
            lifts: self.lifts + other.lifts,
            held: self.held + other.held,
            carried: self.carried + other.carried,
            water: [self.water, other.water]
                .into_iter()
                .flatten()
                .reduce(f64::max),
            is_under: self.is_under || other.is_under,
            shoved: self.shoved + other.shoved,
        }
    }

    pub fn flows(&self) -> DVec3 {
        let flows = self.carried / self.held;

        DVec3::select(self.held.cmpgt(DVec3::ZERO), flows, DVec3::ZERO)
    }
}

impl Urge {
    pub fn moves(&self, goes: DVec3, seconds: f64) -> DVec3 {
        let Self { toward, held } = self;

        DVec3::new(
            after(goes.x, toward.x, held.x, seconds),
            after(goes.y, toward.y, held.y, seconds),
            after(goes.z, toward.z, held.z, seconds),
        )
    }
}
