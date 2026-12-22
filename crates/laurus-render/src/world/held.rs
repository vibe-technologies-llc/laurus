use std::collections::BTreeMap;

use laurus_vk::Shared;

use super::{BITS_OF_THE_SLOT, MeshId, NO_TEXTURE, World, textures_of};
use crate::{aspect::Aspect, placings::Placings};

const COMES_WHOLE: u32 = 0;
const HELD_AS_WANTED: i32 = 128;
const MOST_TOLD_APART: i32 = HELD_AS_WANTED - 1;

fn told(levels_short: Option<i32>) -> u32 {
    levels_short.map_or(COMES_WHOLE, |levels| {
        (HELD_AS_WANTED + levels.clamp(-MOST_TOLD_APART, MOST_TOLD_APART)) as u32
    })
}

impl World {
    pub(crate) fn told_held(&self, shown: Option<Aspect>, placings: &Placings) -> Shared {
        let words = match shown {
            Some(Aspect::ClustersHeld) => self.clusters_held(placings),
            Some(Aspect::TexturesHeld) => self.textures_held(),
            _ => Vec::new(),
        };
        let bytes: Vec<u8> = words
            .into_iter()
            .chain([COMES_WHOLE])
            .flat_map(u32::to_ne_bytes)
            .collect();

        Shared::of(&bytes)
    }

    fn clusters_held(&self, placings: &Placings) -> Vec<u32> {
        let own: BTreeMap<u32, u32> = self.streams.stream_of_each_mesh().collect();
        let of_outfits = self
            .parcels
            .values()
            .flat_map(|contents| contents.outfits.values())
            .flat_map(|outfit| &outfit.meshes)
            .filter_map(|(mesh, worn)| Some((*worn, *own.get(mesh)?)));

        let streams: BTreeMap<u32, u32> = own
            .iter()
            .map(|(mesh, stream)| (*mesh, *stream))
            .chain(of_outfits)
            .collect();

        (0..placings.slots())
            .map(|slot| {
                let MeshId(mesh) = placings.get(slot)?.mesh;

                self.streams.levels_short_of(*streams.get(&mesh)?)
            })
            .map(told)
            .collect()
    }

    fn textures_held(&self) -> Vec<u32> {
        self.materials
            .iter()
            .map(|material| {
                let mut material = *material;

                textures_of(&mut material)
                    .into_iter()
                    .filter(|word| **word != NO_TEXTURE)
                    .filter_map(|word| self.streams.textures_short_of(*word & BITS_OF_THE_SLOT))
                    .max()
            })
            .map(told)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::told;

    #[test]
    fn what_is_held_is_told_by_the_levels_it_is_short_of() {
        assert_eq!(
            [None, Some(0), Some(3), Some(-2), Some(9000), Some(-9000)].map(told),
            [0, 128, 131, 126, 255, 1]
        );
    }
}
