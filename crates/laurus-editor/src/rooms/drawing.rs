use std::slice;

use glam::{DVec2, DVec3, Vec3};
use laurus_scene::{Block, Id, Place, Written};

use super::{Climbs, Ground, LEAST_METRES, MOST_METRES, rounded, step_of, tidied};
use crate::{
    camera::Ray,
    catching::{Boxed, caught},
    document::{Among, Document, Hand},
};

pub const DRAWS: &str = "draw a block";
const LEAST_DRAWN: f64 = 0.1;
const THICK_WHERE_DRAWN_AS_A_LINE: f64 = 0.2;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Footprint,
    Height {
        pointed_from: Option<f64>,
        usual: f64,
    },
}

#[derive(Clone, Debug)]
pub struct Drawing {
    pub id: Id,
    pub climbs: Climbs,
    hand: Hand,
    metres: f64,
    ground: Ground,
    others: Vec<Boxed>,
    from: DVec2,
    to: DVec2,
    high: f64,
    phase: Phase,
    written: Option<(Place, Block)>,
}

fn facing(toward: DVec2) -> f32 {
    if toward.y.abs() < toward.x.abs() {
        toward.x.signum() as f32 * 90.0
    } else if toward.y > 0.0 {
        180.0
    } else {
        0.0
    }
}

impl Drawing {
    pub fn begun(
        document: &Document,
        (climbs, hand, metres): (Climbs, Hand, f64),
        ground: Ground,
        others: Vec<Boxed>,
        (at, snaps, reach): (DVec3, bool, f64),
    ) -> Option<Self> {
        let mut drawing = Self {
            id: document.unused(climbs.sort().name())?,
            climbs,
            hand,
            metres,
            ground,
            others,
            from: DVec2::ZERO,
            to: DVec2::ZERO,
            high: LEAST_METRES,
            phase: Phase::Footprint,
            written: None,
        };

        drawing.from = drawing.lands(at, snaps, reach);
        drawing.to = drawing.from;

        Some(drawing)
    }

    fn lands(&self, at: DVec3, snaps: bool, reach: f64) -> DVec2 {
        let caught = (!snaps)
            .then(|| caught(&[Boxed::of([at; 8])], &self.others, Vec3::Y, reach))
            .flatten();

        match caught {
            Some(caught) => self.ground.plan(at + caught.by),

            None => {
                let plan = self.ground.plan(at);

                DVec2::new(
                    rounded(plan.x, step_of(snaps, self.metres)),
                    rounded(plan.y, step_of(snaps, self.metres)),
                )
            }
        }
    }

    pub const fn ground(&self) -> &Ground {
        &self.ground
    }

    pub const fn is_raised(&self) -> bool {
        matches!(self.phase, Phase::Height { .. })
    }

    pub const fn is_there(&self) -> bool {
        self.written.is_some()
    }

    pub const fn high(&self) -> f64 {
        self.high
    }

    pub fn foot_of_its_height(&self) -> DVec3 {
        self.ground.point(self.to)
    }

    pub fn size(&self) -> Option<[f64; 3]> {
        self.written.as_ref().map(|(_, block)| block.size)
    }

    pub fn goes(&mut self, document: &mut Document, to: DVec3, (snaps, reach): (bool, f64)) {
        if self.phase == Phase::Footprint {
            self.to = self.lands(to, snaps, reach);
            self.writes(document);
        }
    }

    pub fn is_let_go(&mut self, document: &mut Document, usual: f64) -> bool {
        if self.written.is_none() {
            return false;
        }

        self.phase = Phase::Height {
            pointed_from: None,
            usual,
        };
        self.high = usual;
        self.writes(document);

        true
    }

    pub fn is_raised_by(&mut self, document: &mut Document, ray: Ray, (snaps, reach): (bool, f64)) {
        let foot = self.foot_of_its_height();
        let Phase::Height {
            pointed_from,
            usual,
        } = &mut self.phase
        else {
            return;
        };
        let Some(along) = ray.nearest_along(foot, Vec3::Y) else {
            return;
        };

        let from = *pointed_from.get_or_insert(along);
        let wanted = *usual + along - from;

        if along != from {
            self.is_raised_to(document, wanted, (snaps, reach));
        }
    }

    pub fn is_raised_to(
        &mut self,
        document: &mut Document,
        wanted: f64,
        (snaps, reach): (bool, f64),
    ) {
        let level = self.ground.from.y + wanted;
        let as_high_as_another = || {
            let mut levels: Vec<f64> = self
                .others
                .iter()
                .flat_map(|other| other.corners.map(|corner| corner.y))
                .filter(|other| (other - level).abs() <= reach)
                .collect();

            levels.sort_by(|one, other| (one - level).abs().total_cmp(&(other - level).abs()));
            levels.first().map(|other| other - self.ground.from.y)
        };
        let caught = (!snaps).then(as_high_as_another).flatten();

        self.high = caught
            .unwrap_or_else(|| rounded(wanted, step_of(snaps, self.metres)))
            .clamp(LEAST_METRES, MOST_METRES);
        self.writes(document);
    }

    fn shaped(&self) -> Option<(Place, Block)> {
        let mut least = self.from.min(self.to);
        let mut most = self.from.max(self.to);

        if (most - least).max_element() < LEAST_DRAWN {
            return None;
        }

        for axis in 0..2 {
            if most[axis] - least[axis] < LEAST_DRAWN {
                least[axis] = self.from[axis] - THICK_WHERE_DRAWN_AS_A_LINE / 2.0;
                most[axis] = self.from[axis] + THICK_WHERE_DRAWN_AS_A_LINE / 2.0;
            }
        }

        let bearing = match self.climbs {
            Climbs::Box => 0.0,
            Climbs::Ramp | Climbs::Stairs => facing(self.to - self.from),
        };
        let spans = (most - least).min(DVec2::splat(MOST_METRES));

        let [wide, deep] = if bearing.abs() == 90.0 {
            [spans.y, spans.x]
        } else {
            [spans.x, spans.y]
        };

        let place = Place {
            at: tidied(self.ground.point((least + most) / 2.0)),
            bearing: tidied_bearing(self.ground.bearing + bearing),
            ..Place::default()
        };
        let block = Block {
            sort: self.climbs.sort().name().to_owned(),
            size: tidied(DVec3::new(wide, self.high, deep)),
            ..Block::default()
        };

        Some((place, block))
    }

    fn writes(&mut self, document: &mut Document) {
        let shaped = self.shaped();

        if shaped == self.written {
            return;
        }

        let is_new = self.written.is_none();

        document.edit(DRAWS, Some(self.hand), |editing| match &shaped {
            Some((place, block)) if is_new => {
                editing.put(&self.id, Written::default().with(place).with(block));
                editing.stands_among(slice::from_ref(&self.id), None, &Among::ByItsId);
            }

            Some((place, block)) => {
                if let Some(written) = editing.entity(&self.id) {
                    written.put(place);
                    written.put(block);
                }
            }

            None => editing.take(&self.id),
        });

        self.written = shaped;
    }

    pub fn gives_up(self, document: &mut Document) {
        if self.written.is_some() {
            document.takes_back(self.hand);
        }
    }
}

fn tidied_bearing(degrees: f32) -> f32 {
    let within = (degrees + 180.0).rem_euclid(360.0) - 180.0;

    (within * 100.0).round() / 100.0 + 0.0
}
