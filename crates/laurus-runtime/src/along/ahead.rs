use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use glam::DVec3;
use laurus_asset::{Abreast, Blockout, Draws, Knot, Library, Made};
use laurus_scene::{Block, Id, Moulding, Place, Point, Profile, Scene, Written};
use rayon::prelude::*;

use super::{
    drawn_of, moulded_of,
    stocks::{StockKey, brought},
};
use crate::{
    blocks::shaped_as,
    error::{Error, Result},
    roots::Roots,
    watch::Watcher,
};

#[derive(Debug)]
pub struct LaidAhead {
    pub called: String,
    roots: Vec<Roots>,
    knots: Vec<Knot>,
    profile: Option<Profile>,
    moulding: Option<Moulding>,
    block: Option<Blockout>,
}

#[derive(Debug, Default)]
pub struct LaidAcross {
    pub laid: Vec<LaidAhead>,
    pub left_to_play: usize,
}

pub struct CookedPart {
    pub called: String,
    pub path: PathBuf,
    pub made: Made,
    pub took: Duration,
}

struct Waiting {
    called: String,
    drawn: Arc<dyn Draws>,
    part: usize,
}

fn knots_under(scene: &Scene, whose: &Id) -> Vec<Knot> {
    let mut points: Vec<(i32, &Id, Knot)> = scene
        .entities
        .iter()
        .filter(|(_, written)| !written.is_gone && written.parent.as_ref() == Some(whose))
        .filter_map(|(id, written)| {
            let point = written.part::<Point>()?;
            let place = written.part::<Place>();

            Some((
                point.rank,
                id,
                Knot {
                    at: place
                        .as_ref()
                        .map_or(DVec3::ZERO, |place| DVec3::from(place.at)),
                    rolled: place.map_or(0.0, |place| f64::from(place.roll).to_radians()),
                },
            ))
        })
        .collect();

    points.sort_by_key(|(rank, id, _)| (*rank, *id));

    points.into_iter().map(|(.., knot)| knot).collect()
}

fn blocked(scene: &Scene, whose: &Id, block: &Block) -> Option<Blockout> {
    let below: Vec<(Block, Place)> = scene
        .entities
        .values()
        .filter(|written| !written.is_gone && written.parent.as_ref() == Some(whose))
        .filter_map(|written| {
            Some((
                written.part::<Block>()?,
                written.part::<Place>().unwrap_or_default(),
            ))
        })
        .collect();

    shaped_as(block, below.iter().map(|(block, place)| (block, place)))
}

impl LaidAcross {
    pub fn takes(&mut self, scene: &Scene, roots: &[Roots]) {
        for (id, written) in &scene.entities {
            if !written.is_gone {
                self.takes_one(scene, id, written, roots);
            }
        }
    }

    fn takes_one(&mut self, scene: &Scene, id: &Id, written: &Written, roots: &[Roots]) {
        let block = written.part::<Block>();
        let is_a_block = block.is_some();
        let profile = written.part::<Profile>().filter(|_| !is_a_block);
        let moulding = written
            .part::<Moulding>()
            .filter(|moulding| !is_a_block && !moulding.model.is_empty());

        let is_grounded = profile.as_ref().is_some_and(|profile| profile.grounded)
            || moulding.as_ref().is_some_and(|moulding| moulding.grounded);

        if is_grounded {
            self.left_to_play += 1;

            return;
        }

        let block = block.and_then(|block| blocked(scene, id, &block));

        if profile.is_none() && moulding.is_none() && block.is_none() {
            return;
        }

        self.laid.push(LaidAhead {
            called: id.to_string(),
            roots: roots.to_vec(),
            knots: knots_under(scene, id),
            profile,
            moulding,
            block,
        });
    }
}

impl LaidAhead {
    pub(super) fn drawn(&self, library: &Library) -> Result<Option<Arc<dyn Draws>>> {
        if let Some(block) = &self.block {
            return Ok(Some(Arc::new(block.clone())));
        }

        let profiled = self
            .profile
            .as_ref()
            .and_then(|profile| drawn_of(profile, &self.knots, |_| None))
            .map(Arc::new);
        let moulded = match &self.moulding {
            Some(moulding) => self.moulded(moulding, library)?.map(Arc::new),
            None => None,
        };

        Ok(match (profiled, moulded) {
            (Some(profiled), Some(moulded)) => {
                Some(Arc::new(Abreast::of(profiled, moulded)) as Arc<dyn Draws>)
            }

            (Some(profiled), None) => Some(profiled),
            (None, moulded) => moulded.map(|moulded| moulded as Arc<dyn Draws>),
        })
    }

    fn moulded(
        &self,
        moulding: &Moulding,
        library: &Library,
    ) -> Result<Option<laurus_asset::Moulded>> {
        let Some(key) = StockKey::of(moulding) else {
            return Ok(None);
        };
        let Some(roots) = self
            .roots
            .iter()
            .find(|roots| roots.found(&key.file).is_ok())
        else {
            return Err(Error::NoSuchFile {
                path: key.file.into(),
            });
        };

        let (eye, _written_again) = Watcher::default().eye();
        let stock = brought(&key, roots, library, &eye)?;

        Ok(moulded_of(moulding, &stock, &self.knots, |_| None))
    }
}

pub fn cooked(all: &[LaidAhead], library: &Library) -> Vec<(String, Result<CookedPart>)> {
    let mut waiting = Vec::new();
    let mut failed = Vec::new();
    let mut named = BTreeSet::new();

    for laid in all {
        match laid.drawn(library) {
            Ok(Some(drawn)) => {
                for (part, piece) in drawn.parts().iter().enumerate() {
                    if named.insert(piece.name) {
                        waiting.push(Waiting {
                            called: laid.called.clone(),
                            drawn: Arc::clone(&drawn),
                            part,
                        });
                    }
                }
            }

            Ok(None) => {}
            Err(error) => failed.push((laid.called.clone(), Err(error))),
        }
    }

    let made: BTreeMap<usize, (String, Result<CookedPart>)> = waiting
        .par_iter()
        .enumerate()
        .map(|(number, one)| {
            let began = Instant::now();
            let part = &one.drawn.parts()[one.part];

            let cooked = library
                .part_along(&*one.drawn, part, None)
                .map(|cooked| CookedPart {
                    called: one.called.clone(),
                    path: library.path_of_a_part_along(part),
                    made: cooked.made,
                    took: began.elapsed(),
                })
                .map_err(|source| Error::Asset { source });

            (number, (one.called.clone(), cooked))
        })
        .collect();

    failed.into_iter().chain(made.into_values()).collect()
}
