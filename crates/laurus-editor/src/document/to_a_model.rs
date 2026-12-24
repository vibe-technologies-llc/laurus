use std::collections::{BTreeMap, BTreeSet};

use glam::DVec3;
use laurus_asset::{BlockInAModel, Blockout, blocks_as_one_glb};
use laurus_runtime::block_shaped_as;
use laurus_scene::{Block, Id, Model, Part, Place, Static, Wears};

use super::{Document, called_after};
use crate::rooms::{Drawn, wall_of};

const MAKES_A_MODEL: &str = "make a model of blocks";
const SOLID: &str = "solid";
const BODY: &str = "body";
const SHAPE: &str = "shape";
const SIZE: &str = "size";
const MESH: &str = "mesh";
const HULL: &str = "hull";

#[derive(Clone, Debug, PartialEq)]
pub struct Taken {
    pub into: Id,
    blocks: Vec<Drawn>,
    openings: BTreeSet<Id>,
}

struct Slots {
    by_material: BTreeMap<String, String>,
}

impl Slots {
    fn of(blocks: &[Drawn]) -> Self {
        let mut by_material: BTreeMap<String, String> = BTreeMap::new();

        for drawn in blocks {
            let material = &drawn.block.material;

            if material.is_empty() || by_material.contains_key(material) {
                continue;
            }

            let called = called_after(material);
            let is_free = |name: &String| !by_material.values().any(|taken| taken == name);

            let slot = (1..)
                .map(|turn| match turn {
                    1 => called.clone(),
                    _ => format!("{called}-{turn}"),
                })
                .find(is_free)
                .unwrap_or(called.clone());

            by_material.insert(material.clone(), slot);
        }

        Self { by_material }
    }

    fn worn(&self) -> Wears {
        self.by_material
            .iter()
            .fold(Wears::default(), |wears, (material, slot)| {
                wears.with(Some(slot), material)
            })
    }
}

impl Taken {
    pub fn blocks(&self) -> usize {
        self.blocks.len()
    }

    fn takes(&self, id: &Id) -> bool {
        self.openings.contains(id) || self.blocks.iter().any(|drawn| drawn.id == *id)
    }
}

impl Document {
    pub fn blocks_among(&self, chosen: &BTreeSet<Id>, foremost: Option<&Id>) -> Option<Taken> {
        let has_a_body = |id: &Id| {
            self.scene
                .entities
                .get(id)
                .is_some_and(|written| written.parts.contains_key(BODY))
        };
        let openings_as_their_walls = |id: Id| wall_of(self, &id).map_or(id, |wall| wall.id);
        let among: BTreeSet<Id> = self
            .with_all_below(chosen.iter().cloned())
            .into_iter()
            .map(openings_as_their_walls)
            .collect();
        let mut blocks: Vec<Drawn> = among
            .iter()
            .filter_map(|id| Drawn::of(self, id))
            .filter(|drawn| !drawn.is_an_opening())
            .collect();

        let foremost = foremost.cloned().map(openings_as_their_walls);
        let into = blocks
            .iter()
            .map(|drawn| &drawn.id)
            .find(|id| foremost.as_ref() == Some(*id))
            .or_else(|| {
                let still = blocks
                    .iter()
                    .map(|drawn| &drawn.id)
                    .find(|id| !has_a_body(id));

                still.or(blocks.first().map(|drawn| &drawn.id))
            })?
            .clone();

        blocks.retain(|drawn| drawn.id == into || !has_a_body(&into) && !has_a_body(&drawn.id));

        let openings = self
            .scene
            .entities
            .iter()
            .filter(|(_, written)| {
                written
                    .parent
                    .as_ref()
                    .is_some_and(|parent| blocks.iter().any(|drawn| drawn.id == *parent))
            })
            .filter_map(|(id, _)| Drawn::of(self, id))
            .filter(Drawn::is_an_opening)
            .map(|drawn| drawn.id)
            .collect();

        Some(Taken {
            into,
            blocks,
            openings,
        })
    }

    fn shape_of(&self, drawn: &Drawn) -> Option<Blockout> {
        let openings: Vec<(Block, Place)> = self
            .scene
            .entities
            .values()
            .filter(|written| written.parent.as_ref() == Some(&drawn.id))
            .filter_map(|written| Some((written.part()?, written.part()?)))
            .collect();

        block_shaped_as(
            &drawn.block,
            openings.iter().map(|(block, place)| (block, place)),
        )
    }

    pub fn as_a_model(&self, taken: &Taken) -> Vec<u8> {
        let slots = Slots::of(&taken.blocks);
        let from = self.standing(&taken.into);
        let shaped: Vec<(&Drawn, Blockout)> = taken
            .blocks
            .iter()
            .filter_map(|drawn| Some((drawn, self.shape_of(drawn)?)))
            .collect();

        let blocks: Vec<BlockInAModel<'_>> = shaped
            .iter()
            .map(|(drawn, shape)| {
                let place = from.place_of(&drawn.standing);

                BlockInAModel {
                    shape,
                    at: DVec3::from(place.at),
                    turned: place.turned() * place.scale,
                    slot: slots
                        .by_material
                        .get(&drawn.block.material)
                        .map(String::as_str),
                }
            })
            .collect();

        blocks_as_one_glb(taken.into.as_str(), &blocks)
    }

    fn still_holds(&self, taken: &Taken) -> BTreeSet<Id> {
        let of_a_block = [Place::NAME, Block::NAME, SOLID, Static::NAME];
        let mut kept = BTreeSet::new();

        for (id, written) in &self.scene.entities {
            let is_only_a_block = taken.takes(id)
                && *id != taken.into
                && written
                    .parts
                    .keys()
                    .all(|part| of_a_block.contains(&&**part));

            if is_only_a_block {
                continue;
            }

            let mut next = Some(id);

            while let Some(id) = next.filter(|id| kept.insert((*id).clone())) {
                next = self.parent(id);
            }
        }

        kept
    }

    pub fn is_a_model_instead(&mut self, taken: &Taken, file: &str) {
        let kept = self.still_holds(taken);
        let model = Model {
            file: file.to_owned(),
            wears: Slots::of(&taken.blocks).worn().written(),
            ..Model::default()
        };
        let absorbed = taken
            .blocks
            .iter()
            .map(|drawn| &drawn.id)
            .chain(&taken.openings)
            .filter(|id| **id != taken.into);

        self.edit(MAKES_A_MODEL, None, |editing| {
            for id in absorbed {
                if !kept.contains(id) {
                    editing.take(id);
                } else if let Some(written) = editing.entity(id) {
                    for part in [Block::NAME, SOLID, Static::NAME] {
                        written.parts.remove(part);
                    }
                }
            }

            if let Some(written) = editing.entity(&taken.into) {
                let shape = if written.parts.contains_key(BODY) {
                    HULL
                } else {
                    MESH
                };

                written.parts.remove(Block::NAME);
                written.put(&model);

                let solid = written.parts.entry(SOLID.to_owned()).or_default();

                solid.remove(SIZE);
                solid.insert(SHAPE.to_owned(), shape.into());
            }
        });
    }
}
