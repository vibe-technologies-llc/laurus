use glam::DVec3;

use crate::{shaders, stood::Ball};

const MOST_OVER_A_CROWD: usize = 128;
const FARTHEST_SEEN: f64 = 100.0;
const REACHES_PAST_ITS_EDGE: f32 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trod {
    pub from: DVec3,
    pub to: DVec3,
    pub radius: f32,
    pub risen: [f32; 2],
}

pub(crate) struct Treading<'a> {
    trod: &'a [Trod],
    from: DVec3,
    around: Option<Ball>,
}

#[derive(Default)]
pub(crate) struct Treads {
    written: Vec<shaders::Trod>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Listed {
    pub first: u32,
    pub count: u32,
}

impl Trod {
    pub(crate) fn ball(&self) -> Ball {
        Ball {
            centre: (self.from + self.to) * 0.5,
            radius: (self.from.distance(self.to) * 0.5) as f32
                + self.radius * REACHES_PAST_ITS_EDGE,
        }
    }

    fn written(&self, from: DVec3) -> shaders::Trod {
        let [one, other] = [self.from, self.to].map(|at| (at - from).as_vec3().to_array());

        shaders::Trod {
            from: one,
            radius: self.radius,
            to: other,
            risen: self.risen,
        }
    }
}

pub(crate) fn those_near(trod: &[Trod], eye: DVec3) -> Vec<Trod> {
    trod.iter()
        .filter(|trod| trod.from.distance_squared(eye) < FARTHEST_SEEN * FARTHEST_SEEN)
        .copied()
        .collect()
}

fn around_all(trod: &[Trod]) -> Option<Ball> {
    let least = trod
        .iter()
        .map(|one| one.from.min(one.to))
        .reduce(DVec3::min)?;
    let most = trod
        .iter()
        .map(|one| one.from.max(one.to))
        .reduce(DVec3::max)?;
    let widest = trod.iter().map(|one| one.radius).fold(0.0, f32::max);

    Some(Ball {
        centre: (least + most) * 0.5,
        radius: (least.distance(most) * 0.5) as f32 + widest * REACHES_PAST_ITS_EDGE,
    })
}

impl<'a> Treading<'a> {
    pub fn seen_from(trod: &'a [Trod], from: DVec3) -> Self {
        Self {
            trod,
            from,
            around: around_all(trod),
        }
    }

    pub fn is_over(&self, crowd: &Ball) -> bool {
        self.around.is_some_and(|around| around.meets(crowd))
            && self.trod.iter().any(|trod| trod.ball().meets(crowd))
    }
}

impl Treads {
    pub fn over(&mut self, crowd: &Ball, treading: &Treading<'_>) -> Listed {
        if !treading.is_over(crowd) {
            return Listed::default();
        }

        let mut over: Vec<&Trod> = treading
            .trod
            .iter()
            .filter(|trod| trod.ball().meets(crowd))
            .collect();

        if over.len() > MOST_OVER_A_CROWD {
            over.sort_by(|one, other| one.risen[1].total_cmp(&other.risen[1]));
            over.truncate(MOST_OVER_A_CROWD);
        }

        let first = self.written.len() as u32;

        self.written
            .extend(over.iter().map(|trod| trod.written(treading.from)));

        Listed {
            first,
            count: over.len() as u32,
        }
    }

    pub fn bytes(&self) -> Vec<u8> {
        if self.written.is_empty() {
            return shaders::Trod::ZEROED.bytes().to_vec();
        }

        self.written.iter().flat_map(shaders::Trod::bytes).collect()
    }
}
