use std::{f64::consts::SQRT_2, sync::Arc};

use glam::{DVec2, DVec3, Vec2};
use laurus_core::Rail;

use crate::terrain::{
    Heights, Lay,
    heights::{HIGHEST, step_of},
    paged::Area,
    relief::rolling,
};

const METRES_BETWEEN_STATIONS: f64 = 1.5;
const MOST_STATIONS: usize = 16_384;
const STATIONS_OF_A_STRETCH: usize = 16;
const LEAST_WAY: f64 = 1e-6;
const BANKS_GO_ON_FOR: f64 = 1.1;
const ITS_EDGE_WANDERS: f32 = 0.3;
const METRES_OF_A_WANDERING_EDGE: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bed {
    pub wide: f64,
    pub shoulders: f64,
    pub sinks: f64,
    pub clears: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Road {
    bed: Bed,
    stations: Arc<[DVec3]>,
    stretches: Arc<[[DVec2; 2]]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Beside {
    height: f64,
    metres: f64,
}

fn flat(of: DVec3) -> DVec2 {
    DVec2::new(of.x, of.z)
}

fn eased(share: f64) -> f64 {
    let share = share.clamp(0.0, 1.0);

    share * share * (3.0 - 2.0 * share)
}

fn only_ever_falls(stations: &mut [DVec3]) {
    let mut falls_to = f64::INFINITY;

    for station in stations {
        falls_to = falls_to.min(station.y);
        station.y = falls_to;
    }
}

fn samples_between([least, most]: [DVec2; 2], lay: &Lay, heights: &Heights) -> Option<Area> {
    let half = lay.size(heights).as_dvec3() * 0.5;
    let spacing = f64::from(lay.spacing(heights));
    let lasts = [heights.wide() - 1, heights.deep() - 1].map(f64::from);

    let from = (least + DVec2::new(half.x, half.z)) / spacing;
    let to = (most + DVec2::new(half.x, half.z)) / spacing;

    let is_over = from.x <= lasts[0] && from.y <= lasts[1] && to.x >= 0.0 && to.y >= 0.0;

    is_over.then(|| Area {
        least: [from.x, from.y].map(|at| at.floor().max(0.0) as u32),
        most: [(to.x, lasts[0]), (to.y, lasts[1])].map(|(at, last)| at.ceil().min(last) as u32),
    })
}

impl Bed {
    fn is_whole(&self) -> bool {
        [self.wide, self.shoulders, self.sinks, self.clears]
            .iter()
            .all(|part| part.is_finite() && *part >= 0.0)
            && self.wide > 0.0
    }

    fn half(&self) -> f64 {
        let half = self.wide * 0.5;

        if self.sinks > 0.0 {
            half * BANKS_GO_ON_FOR
        } else {
            half
        }
    }

    fn lies_by(&self, metres: f64) -> f64 {
        let share = metres.min(self.half()) / (self.wide * 0.5);

        self.sinks * (share * share - 1.0)
    }
}

impl Road {
    pub fn through(points: &[DVec3], bed: Bed) -> Option<Self> {
        if points.len() < 2 || points.iter().any(|point| !point.is_finite()) || !bed.is_whole() {
            return None;
        }

        let rail = Rail::through(points, false);
        let metres = rail.metres();

        if !(LEAST_WAY..f64::INFINITY).contains(&metres) {
            return None;
        }

        let stretches = (metres / METRES_BETWEEN_STATIONS)
            .ceil()
            .clamp(1.0, (MOST_STATIONS - 1) as f64) as usize;
        let mut stations: Vec<DVec3> = (0..=stretches)
            .map(|station| Some(rail.at(station as f64 / stretches as f64)?.at))
            .collect::<Option<_>>()?;

        if bed.sinks > 0.0 {
            only_ever_falls(&mut stations);
        }

        let stretches = (0..stations.len() - 1)
            .step_by(STATIONS_OF_A_STRETCH)
            .map(|first| {
                let end = (first + STATIONS_OF_A_STRETCH + 1).min(stations.len());
                let places = stations[first..end].iter().copied().map(flat);

                [
                    places.clone().fold(DVec2::INFINITY, DVec2::min),
                    places.fold(DVec2::NEG_INFINITY, DVec2::max),
                ]
            })
            .collect();

        Some(Self {
            bed,
            stations: stations.into(),
            stretches,
        })
    }

    pub fn bounds(&self) -> [DVec2; 2] {
        let reach = self.bed.half() + self.bed.shoulders.max(self.bed.clears);

        let [least, most] = self.stretches.iter().fold(
            [DVec2::INFINITY, DVec2::NEG_INFINITY],
            |[least, most], [low, high]| [least.min(*low), most.max(*high)],
        );

        [least - reach, most + reach]
    }

    pub fn stations(&self) -> &[DVec3] {
        &self.stations
    }

    fn beside(&self, at: DVec2, within: f64) -> Option<Beside> {
        self.stretches
            .iter()
            .enumerate()
            .filter(|(_, [least, most])| {
                at.cmpge(*least - within).all() && at.cmple(*most + within).all()
            })
            .flat_map(|(stretch, _)| {
                let first = stretch * STATIONS_OF_A_STRETCH;
                let end = (first + STATIONS_OF_A_STRETCH + 1).min(self.stations.len());

                self.stations[first..end].windows(2)
            })
            .map(|pair| {
                let [from, to] = [pair[0], pair[1]];

                let goes = flat(to) - flat(from);
                let share = ((at - flat(from)).dot(goes)
                    / goes.length_squared().max(f64::MIN_POSITIVE))
                .clamp(0.0, 1.0);

                Beside {
                    height: from.y + (to.y - from.y) * share,
                    metres: at.distance(flat(from) + goes * share),
                }
            })
            .min_by(|one, other| one.metres.total_cmp(&other.metres))
            .filter(|beside| beside.metres <= within)
    }

    pub fn keeps_off(&self, at: Vec2) -> bool {
        self.beside(at.as_dvec2(), self.bed.half() + self.bed.clears)
            .is_some()
    }

    fn over(&self, reach: f64, lay: &Lay, heights: &Heights) -> Vec<Area> {
        self.stretches
            .iter()
            .filter_map(|[least, most]| {
                samples_between([*least - reach, *most + reach], lay, heights)
            })
            .collect()
    }

    pub(super) fn keeps_off_in(&self, lay: &Lay, heights: &Heights) -> Option<Area> {
        self.over(self.bed.half() + self.bed.clears, lay, heights)
            .into_iter()
            .reduce(Area::with)
    }

    fn laid_into(&self, heights: &Heights, lay: &Lay) -> Option<Heights> {
        let half = lay.size(heights).as_dvec3() * 0.5;
        let spacing = f64::from(lay.spacing(heights));

        let level = self.bed.half() + spacing * SQRT_2;
        let reach = level + self.bed.shoulders;

        let drawn = |x: u32, z: u32| {
            let at = DVec2::new(f64::from(x), f64::from(z)) * spacing - DVec2::new(half.x, half.z);
            let was = heights.steps_at(x, z);

            let Some(Beside { height, metres }) = self.beside(at, reach) else {
                return was as u16;
            };

            let lies = height + self.bed.lies_by(metres);
            let lies = lies / f64::from(lay.rises.max(f32::MIN_POSITIVE)) * f64::from(HIGHEST);
            let left = if metres <= level {
                1.0
            } else {
                1.0 - eased((metres - level) / self.bed.shoulders.max(f64::MIN_POSITIVE))
            };

            step_of((f64::from(was) + (lies - f64::from(was)) * left) as f32)
        };

        let over = self.over(reach, lay, heights);

        (!over.is_empty()).then(|| {
            over.into_iter()
                .fold(heights.clone(), |laid, area| laid.with(area, drawn))
        })
    }

    fn painted_into(&self, sheet: &Heights, lay: &Lay) -> Heights {
        let half = lay.size(sheet).as_dvec3() * 0.5;
        let spacing = f64::from(lay.spacing(sheet));

        let edge = self.bed.half();
        let wanders = f64::from(ITS_EDGE_WANDERS).min(edge * 0.5);

        let reach = edge + wanders + spacing;

        let drawn = |x: u32, z: u32| {
            let at = DVec2::new(f64::from(x), f64::from(z)) * spacing - DVec2::new(half.x, half.z);
            let was = sheet.steps_at(x, z);

            let Some(Beside { metres, .. }) = self.beside(at, reach) else {
                return was as u16;
            };

            let wandering = rolling((at.as_vec2() + lay.aside) / METRES_OF_A_WANDERING_EDGE);
            let edge = edge + (f64::from(wandering) * 2.0 - 1.0) * wanders;
            let share = ((edge - metres) / spacing + 0.5).clamp(0.0, 1.0) as f32;

            step_of(was.max(share * HIGHEST))
        };

        self.over(reach, lay, sheet)
            .into_iter()
            .fold(sheet.clone(), |painted, area| painted.with(area, drawn))
    }
}

impl Heights {
    #[must_use]
    pub fn crossed_by(&self, lay: &Lay, roads: &[Road]) -> Option<Self> {
        roads.iter().fold(None, |laid: Option<Self>, road| {
            let next = road.laid_into(laid.as_ref().unwrap_or(self), lay);

            next.or(laid)
        })
    }

    #[must_use]
    pub fn painted_along<'a>(&self, lay: &Lay, roads: impl IntoIterator<Item = &'a Road>) -> Self {
        roads
            .into_iter()
            .fold(self.filled_like(0.0), |sheet, road| {
                road.painted_into(&sheet, lay)
            })
    }
}
