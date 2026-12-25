use std::collections::{BTreeMap, BTreeSet};

use glam::{DVec3, Vec3};
use laurus_scene::{Id, Place, Region, Standing, Value};
use toml::Table;

use super::{
    Document, StillSaid, called_after,
    calling::names_of_one_another,
    standing_in::{Placing, Texts, Unstood},
};
use crate::error::Error;

const CUTS_INTO_REGIONS: &str = "cut into regions";
const STAYS_IN_THE_SCENE: [&str; 5] = ["view", "walker", "region", "panel", "cutscene"];
const FLAT: &str = "flat";
const SIZE: &str = "size";
const WRITTEN_A_METRE: f64 = 10.0;

pub type Bounds = [DVec3; 2];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub across: f64,
    pub seen_from: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub called: String,
    pub tops: BTreeSet<Id>,
    pub middle: DVec3,
    pub reach: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cutting {
    pub pieces: Vec<Piece>,
    pub stays: BTreeSet<Id>,
}

#[derive(Debug)]
pub enum Refusal {
    Unstood(Unstood),
    Failed(Error),
}

struct Together(BTreeMap<Id, Id>);

impl From<Error> for Refusal {
    fn from(error: Error) -> Self {
        Self::Failed(error)
    }
}

impl Together {
    fn head(&self, id: &Id) -> Id {
        let mut head = id;

        while let Some(above) = self.0.get(head).filter(|above| *above != head) {
            head = above;
        }

        head.clone()
    }

    fn joins(&mut self, one: &Id, other: &Id) {
        let [one, other] = [self.head(one), self.head(other)];

        if one != other {
            self.0.insert(one, other);
        }
    }
}

pub fn around([least, most]: Bounds, [low, high]: Bounds) -> Bounds {
    [least.min(low), most.max(high)]
}

fn sized_by(part: &Table) -> Option<Vec3> {
    match Value::read(part.get(SIZE)?)? {
        Value::Three(across) => Some(DVec3::from(across).as_vec3() * 0.5),
        _ => None,
    }
}

fn tidied(at: DVec3) -> DVec3 {
    (at * WRITTEN_A_METRE).round() / WRITTEN_A_METRE
}

impl Grid {
    fn is_wider_than_a_cell(self, bounds: Bounds, axes: [usize; 2]) -> bool {
        axes.into_iter()
            .any(|axis| bounds[1][axis] - bounds[0][axis] > self.across)
    }

    fn cell_of(self, bounds: Bounds, axes: [usize; 2]) -> [i64; 2] {
        let middle = bounds[0].midpoint(bounds[1]);

        axes.map(|axis| (middle[axis] / self.across).floor() as i64)
    }
}

impl Document {
    fn top_of(&self, id: &Id) -> Id {
        let mut top = id;

        while let Some(above) = self.parent(top) {
            top = above;
        }

        top.clone()
    }

    fn piece_of(
        &self,
        called: String,
        tops: BTreeSet<Id>,
        bounds: Bounds,
        seen_from: f64,
    ) -> Piece {
        let middle = tidied(bounds[0].midpoint(bounds[1]));
        let spread = (bounds[1] - middle).max(middle - bounds[0]).length();

        Piece {
            called,
            tops,
            middle,
            reach: (seen_from + spread).ceil().clamp(1.0, 1e6) as f32,
        }
    }

    pub fn cut_by_a_grid(
        &self,
        grid: Grid,
        texts: &Texts,
        bounds_of: impl Fn(&Id) -> Option<Bounds>,
    ) -> Cutting {
        let axes = if self.scene.whole.contains_key(FLAT) {
            [0, 1]
        } else {
            [0, 2]
        };
        let tops: BTreeMap<&Id, Id> = self
            .scene
            .entities
            .keys()
            .map(|id| (id, self.top_of(id)))
            .collect();

        let mut bounds: BTreeMap<Id, Bounds> = BTreeMap::new();
        let mut stays = BTreeSet::new();

        for (id, top) in &tops {
            let written = &self.scene.entities[*id];

            if STAYS_IN_THE_SCENE
                .iter()
                .any(|part| written.parts.contains_key(*part))
            {
                stays.insert(top.clone());
            }

            if let Some(room) = bounds_of(id) {
                bounds
                    .entry(top.clone())
                    .and_modify(|held| *held = around(*held, room))
                    .or_insert(room);
            }
        }

        stays.extend(
            tops.values()
                .filter(|top| {
                    bounds
                        .get(*top)
                        .is_none_or(|bounds| grid.is_wider_than_a_cell(*bounds, axes))
                })
                .cloned(),
        );

        let names: BTreeSet<[&Id; 2]> = names_of_one_another(&self.scene, &self.registry, texts)
            .iter()
            .filter_map(|[asking, meant]| {
                let [asking, meant] = [asking, meant].map(|id| tops.get_key_value(id));

                Some([asking?.1, meant?.1])
            })
            .filter(|[asking, meant]| asking != meant)
            .collect();

        while let Some(kept) = names
            .iter()
            .find(|[asking, meant]| stays.contains(*asking) && !stays.contains(*meant))
        {
            stays.insert(kept[1].clone());
        }

        let mut together = Together(BTreeMap::new());

        for [asking, meant] in &names {
            if !stays.contains(*asking) && !stays.contains(*meant) {
                together.joins(asking, meant);
            }
        }

        let mut groups: BTreeMap<Id, (BTreeSet<Id>, Bounds)> = BTreeMap::new();

        for top in tops.values().collect::<BTreeSet<_>>() {
            if stays.contains(top) {
                continue;
            }

            let room = bounds[top];

            groups
                .entry(together.head(top))
                .and_modify(|(held, bounds)| {
                    held.insert(top.clone());
                    *bounds = around(*bounds, room);
                })
                .or_insert_with(|| (BTreeSet::from([top.clone()]), room));
        }

        let mut cells: BTreeMap<[i64; 2], (BTreeSet<Id>, Bounds)> = BTreeMap::new();

        for (tops, bounds) in groups.into_values() {
            if grid.is_wider_than_a_cell(bounds, axes) {
                stays.extend(tops);

                continue;
            }

            match cells.get_mut(&grid.cell_of(bounds, axes)) {
                Some((held, room)) => {
                    held.extend(tops);
                    *room = around(*room, bounds);
                }

                None => {
                    cells.insert(grid.cell_of(bounds, axes), (tops, bounds));
                }
            }
        }

        let first = [0, 1].map(|axis| cells.keys().map(|cell| cell[axis]).min().unwrap_or(0));
        let stem = called_after(&self.path.to_string_lossy());

        Cutting {
            pieces: cells
                .into_iter()
                .map(|([across, along], (tops, bounds))| {
                    let called =
                        format!("{stem}-{}-{}", across - first[0] + 1, along - first[1] + 1);

                    self.piece_of(called, tops, bounds, grid.seen_from)
                })
                .collect(),
            stays,
        }
    }

    pub fn cut_out(
        &self,
        of: &BTreeSet<Id>,
        seen_from: f64,
        bounds_of: impl Fn(&Id) -> Option<Bounds>,
    ) -> Cutting {
        let tops: BTreeSet<Id> = self.outermost(of).into_iter().collect();
        let bounds = self
            .with_all_below(tops.iter().cloned())
            .iter()
            .filter_map(bounds_of)
            .reduce(around);

        let (Some(first), Some(bounds)) = (tops.first(), bounds) else {
            return Cutting::default();
        };

        Cutting {
            pieces: vec![self.piece_of(
                format!("around-{}", called_after(first.as_str())),
                tops,
                bounds,
                seen_from,
            )],
            stays: BTreeSet::new(),
        }
    }

    pub fn room_of(&self, id: &Id) -> Option<Bounds> {
        let written = self.scene.entities.get(id)?;
        let stands = written.part::<Place>().map(|_| self.standing(id))?;

        let sized = written
            .parts
            .values()
            .filter_map(sized_by)
            .map(|half| {
                let spread = (stands.turned.abs() * half).as_dvec3();

                [stands.at - spread, stands.at + spread]
            })
            .reduce(around);

        Some(sized.unwrap_or([stands.at; 2]))
    }

    pub fn is_cut(
        &mut self,
        cutting: &Cutting,
        texts: &Texts,
        mut writes: impl FnMut(&Piece, &str) -> crate::error::Result<String>,
    ) -> std::result::Result<(BTreeSet<Id>, BTreeSet<StillSaid>), Refusal> {
        self.as_one(|document| {
            let mut regions = BTreeSet::new();
            let mut still_said = BTreeSet::new();

            for piece in &cutting.pieces {
                let stands = Standing {
                    at: piece.middle,
                    ..Standing::default()
                };

                let text = document.prefab_about(&piece.tops, Some(stands))?;
                let file = writes(piece, &text)?;
                let placing = Placing {
                    named: CUTS_INTO_REGIONS,
                    stands: Some(stands),
                    region: Some(Region {
                        reach: piece.reach,
                        ..Region::default()
                    }),
                };

                let (region, said) = document
                    .stands_in(&piece.tops, &file, texts, placing)?
                    .map_err(Refusal::Unstood)?;

                regions.insert(region);
                still_said.extend(said);
            }

            Ok((regions, still_said))
        })
    }
}
