use std::collections::{BTreeMap, BTreeSet};

use super::{
    Material, MaterialId, MaterialNumber, Mesh, MeshId, ParcelId, Raster, World, brightest_of,
    casts_as, is_cut, put_at, written,
};
use crate::{
    error::{Error, Result},
    ground::Look,
    shaders,
};

pub(super) struct Outfit {
    pub materials: BTreeMap<usize, MaterialNumber>,
    pub lent_by: BTreeSet<ParcelId>,
    pub meshes: Vec<(u32, u32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lent {
    pub by: ParcelId,
    pub material: MaterialId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct OutfitId {
    parcel: ParcelId,
    number: u32,
}

#[derive(Debug)]
pub struct Fitted {
    pub id: OutfitId,
    pub instead: BTreeMap<MeshId, MeshId>,
}

const fn with_the_textures_of(
    had: &shaders::Material,
    material: shaders::Material,
) -> shaders::Material {
    shaders::Material {
        colour_texture: had.colour_texture,
        surface_texture: had.surface_texture,
        glow_texture: had.glow_texture,
        relief_texture: had.relief_texture,
        strength_texture: had.strength_texture,
        reflected_texture: had.reflected_texture,
        occlusion_texture: had.occlusion_texture,
        ..material
    }
}

impl Raster {
    fn worn_again(&self) -> Self {
        match self {
            Self::Alone => Self::Alone,
            Self::ForAll(clustered) => Self::ForAll(clustered.clone()),
            Self::ByTheFirst => Self::ByTheFirst,
        }
    }
}

impl Mesh {
    pub(super) fn worn_in(&self, material: u32, nits: f32) -> Self {
        let mut glowing = self.glowing.clone();

        if let Some(glowing) = &mut glowing {
            glowing.nits = nits;
        }

        Self {
            grid: self.grid,
            over: self.over,
            corners: self.corners.clone(),
            indices: self.indices.clone(),
            first_triangle: self.first_triangle,
            count: self.count,
            bottom: self.bottom.clone(),
            is_opaque: self.is_opaque,
            held: self.held.clone(),
            besides: self.besides.clone(),
            material,
            glowing,
            raster: self.raster.worn_again(),
            shore: self.shore,
            asks_for: self.asks_for,
            shaped_at: self.shaped_at,
        }
    }
}

impl World {
    pub fn puts_on(&mut self, parcel: ParcelId, with: &[(usize, Material)]) -> Result<Fitted> {
        let ParcelId(id) = parcel;
        let contents = self
            .parcels
            .get(&id)
            .ok_or(Error::NotOfThisWorld { index: id })?;

        let mut materials = self.materials.clone();
        let mut numbers = BTreeMap::new();
        let mut instead_of = BTreeMap::new();

        for (index, material) in with {
            let own = contents
                .materials
                .get(*index)
                .ok_or(Error::NotOfThisWorld {
                    index: *index as u32,
                })?
                .number;
            let worn = with_the_textures_of(
                &self.materials[own as usize],
                written(material, &contents.textures)?,
            );
            let numbered = self.numbers.material();

            put_at(&mut materials, numbered.number, worn, || {
                shaders::Material::ZEROED
            });
            instead_of.insert(own, (numbered.number, brightest_of(worn.glow)));
            numbers.insert(*index, numbered);
        }

        self.writes_down(materials)?;

        self.fits(parcel, &instead_of, numbers, BTreeSet::new())
    }

    pub fn puts_on_what_is_lent(
        &mut self,
        parcel: ParcelId,
        with: &[(usize, Lent)],
    ) -> Result<Fitted> {
        let ParcelId(id) = parcel;
        let mut instead_of = BTreeMap::new();

        for (index, Lent { by, material }) in with {
            let Look(own) = self.look(parcel, MaterialId(*index as u32))?;
            let Look(lent) = self.look(*by, *material)?;

            instead_of.insert(
                own,
                (lent, brightest_of(self.materials[lent as usize].glow)),
            );
        }

        let lent_by = with
            .iter()
            .map(|(_, lent)| lent.by)
            .filter(|ParcelId(by)| *by != id)
            .collect();

        self.changes += 1;

        self.fits(parcel, &instead_of, BTreeMap::new(), lent_by)
    }

    pub(super) fn takes_back_what_was_lent_by(&mut self, parcel: ParcelId) {
        let worn: Vec<(u32, u32)> = self
            .parcels
            .values()
            .flat_map(|contents| contents.outfits.values())
            .filter(|outfit| outfit.lent_by.contains(&parcel))
            .flat_map(|outfit| outfit.meshes.iter().copied())
            .collect();

        for (own, worn) in worn {
            self.meshes[worn as usize] = self.meshes[own as usize].as_deref().map(|mesh| {
                let nits = brightest_of(self.materials[mesh.material as usize].glow);

                Box::new(mesh.worn_in(mesh.material, nits))
            });
        }
    }

    fn fits(
        &mut self,
        parcel: ParcelId,
        instead_of: &BTreeMap<u32, (u32, f32)>,
        materials: BTreeMap<usize, MaterialNumber>,
        lent_by: BTreeSet<ParcelId>,
    ) -> Result<Fitted> {
        let ParcelId(id) = parcel;
        let contents = self
            .parcels
            .get(&id)
            .ok_or(Error::NotOfThisWorld { index: id })?;

        let clones: Vec<(MeshId, Mesh)> = contents
            .meshes
            .iter()
            .filter_map(|number| {
                let mesh = self.meshes[*number as usize].as_deref()?;
                let (material, nits) = instead_of.get(&mesh.material)?;

                Some((MeshId(*number), mesh.worn_in(*material, *nits)))
            })
            .collect();
        let mut instead = BTreeMap::new();

        for (own, mesh) in clones {
            let number = self.numbers.mesh();

            put_at(&mut self.meshes, number, Some(Box::new(mesh)), || None);
            instead.insert(own, MeshId(number));
        }

        let number = self.outfits;

        self.outfits += 1;

        if let Some(contents) = self.parcels.get_mut(&id) {
            contents.outfits.insert(
                number,
                Outfit {
                    materials,
                    lent_by,
                    meshes: instead
                        .iter()
                        .map(|(MeshId(own), MeshId(worn))| (*own, *worn))
                        .collect(),
                },
            );
        }

        Ok(Fitted {
            id: OutfitId { parcel, number },
            instead,
        })
    }

    pub fn alters(
        &mut self,
        OutfitId {
            parcel: ParcelId(id),
            number,
        }: OutfitId,
        with: &[(usize, Material)],
    ) -> Result<()> {
        let gone = Error::NotOfThisWorld { index: number };
        let Some(contents) = self.parcels.get(&id) else {
            return Err(gone);
        };
        let Some(outfit) = contents.outfits.get(&number) else {
            return Err(gone);
        };

        let mut changed = Vec::new();
        let mut casts_otherwise = false;
        let mut is_lit_or_cut_otherwise = false;

        for (index, material) in with {
            let numbered = outfit.materials.get(index).ok_or(Error::NotOfThisWorld {
                index: *index as u32,
            })?;
            let had = &self.materials[numbered.number as usize];
            let now = with_the_textures_of(had, written(material, &contents.textures)?);

            if *had == now {
                continue;
            }

            casts_otherwise |= casts_as(had) != casts_as(&now);
            is_lit_or_cut_otherwise |= had.glow != now.glow || is_cut(had) != is_cut(&now);
            changed.push((numbered.number, now));
        }

        let meshes = outfit.meshes.clone();

        self.rewrites(&changed)?;

        for (_, number) in meshes {
            if let Some(mesh) = &mut self.meshes[number as usize]
                && let Some(glowing) = &mut mesh.glowing
            {
                glowing.nits = brightest_of(self.materials[mesh.material as usize].glow);
            }
        }

        self.redressed += u64::from(casts_otherwise);
        self.changes += u64::from(casts_otherwise || is_lit_or_cut_otherwise);

        Ok(())
    }

    pub fn takes_off(
        &mut self,
        OutfitId {
            parcel: ParcelId(id),
            number,
        }: OutfitId,
    ) {
        let outfit = self
            .parcels
            .get_mut(&id)
            .and_then(|contents| contents.outfits.remove(&number));

        if let Some(outfit) = outfit {
            for (_, mesh) in outfit.meshes {
                self.meshes[mesh as usize] = None;
            }

            self.changes += 1;
        }
    }
}
