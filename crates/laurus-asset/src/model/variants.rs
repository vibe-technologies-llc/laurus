use std::mem;

use laurus_core::{Grid, Hierarchy};

use super::{Clump, Mesh, Model, read_besides, read_morph, write_morph};
use crate::{
    clusters::Kept,
    error::Result,
    packed::{Reader, Writer},
    rig::read_name,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Worn {
    pub mesh: u32,
    pub material: u32,
    pub instead: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Variant {
    pub name: String,
    pub worn: Vec<Worn>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoSuchVariant;

pub fn with_no_variants(mut bytes: Vec<u8>) -> Result<Vec<u8>> {
    const NO_VARIANT_IS_NAMED: u32 = 0;
    const NO_MESH_STANDS_IN: u32 = 0;

    for nothing in [NO_VARIANT_IS_NAMED, NO_MESH_STANDS_IN] {
        bytes.extend_from_slice(&nothing.to_le_bytes());
    }

    Ok(bytes)
}

fn write_variant(writer: &mut Writer, variant: &Variant) {
    writer.bytes(variant.name.as_bytes());
    writer.each(&variant.worn, |writer, worn| {
        writer.number(worn.mesh);
        writer.number(worn.material);
        writer.maybe(worn.instead.as_ref(), |writer, instead| {
            writer.number(*instead);
        });
    });
}

fn read_variant(reader: &mut Reader<'_>) -> Result<Variant> {
    Ok(Variant {
        name: read_name(reader)?,
        worn: reader.each(|reader| {
            Ok(Worn {
                mesh: reader.number()?,
                material: reader.number()?,
                instead: reader.maybe(Reader::number)?,
            })
        })?,
    })
}

fn write_alternate(writer: &mut Writer, mesh: &Mesh) {
    writer.floats(&mesh.grid.centre);
    writer.floats(&[mesh.grid.half]);
    writer.bytes(&mesh.corners);
    writer.numbers(&mesh.indices);
    writer.number(mesh.material);
    writer.bytes(&mesh.holds);
    writer.each(&mesh.clumps, |writer, clump| {
        writer.number(clump.corners);
        writer.number(clump.indices);
    });
    writer.number(mesh.besides.what.in_a_word());
    writer.bytes(&mesh.besides.bytes);
    mesh.hierarchy.write(writer);
    writer.each(&mesh.morphs, write_morph);
}

fn read_alternate(reader: &mut Reader<'_>) -> Result<Mesh> {
    Ok(Mesh {
        grid: Grid {
            centre: reader.floats()?,
            half: reader.float()?,
        },
        corners: reader.bytes()?.to_vec(),
        indices: reader.numbers()?,
        material: reader.number()?,
        holds: reader.bytes()?.to_vec(),
        clumps: reader.each(|reader| {
            Ok(Clump {
                corners: reader.number()?,
                indices: reader.number()?,
            })
        })?,
        besides: read_besides(reader)?,
        hierarchy: Hierarchy::read(reader)?,
        pages: Vec::new(),
        morphs: reader.each(read_morph)?,
    })
}

fn may_stand_in(instead: &Mesh, of: &Mesh) -> bool {
    instead.morphs.len() == of.morphs.len() && instead.joints() == of.joints()
}

impl Model {
    pub(super) fn write_variants(&self, writer: &mut Writer) {
        writer.each(&self.variants, write_variant);
        writer.each(&self.alternates, write_alternate);
    }

    pub(super) fn read_variants(&mut self, reader: &mut Reader<'_>) -> Result<()> {
        self.variants = reader.each(read_variant)?;
        self.alternates = reader.each(read_alternate)?;

        Ok(())
    }

    pub(super) fn variants_are_sound(&self) -> bool {
        self.alternates
            .iter()
            .all(|mesh| (mesh.material as usize) < self.materials.len() && mesh.is_whole())
            && self
                .variants
                .iter()
                .flat_map(|variant| &variant.worn)
                .all(|worn| {
                    let Some(mesh) = self.meshes.get(worn.mesh as usize) else {
                        return false;
                    };

                    (worn.material as usize) < self.materials.len()
                        && worn.instead.is_none_or(|instead| {
                            self.alternates
                                .get(instead as usize)
                                .is_some_and(|instead| may_stand_in(instead, mesh))
                        })
                })
    }

    pub fn names_of_variants(&self) -> impl Iterator<Item = &str> {
        self.variants.iter().map(|variant| variant.name.as_str())
    }

    pub fn wears(&mut self, name: &str) -> std::result::Result<(), NoSuchVariant> {
        let found = self
            .variants
            .iter()
            .position(|variant| variant.name == name)
            .ok_or(NoSuchVariant)?;

        let alternates = mem::take(&mut self.alternates);
        let worn = mem::take(&mut self.variants[found].worn);

        for variant in &mut self.variants {
            variant.worn.clear();
        }

        for Worn {
            mesh,
            material,
            instead,
        } in &worn
        {
            let mesh = &mut self.meshes[*mesh as usize];

            if let Some(instead) = instead {
                mesh.clone_from(&alternates[*instead as usize]);
            }

            mesh.material = *material;
        }

        Ok(())
    }
}
