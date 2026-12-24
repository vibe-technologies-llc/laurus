use laurus_core::MOST_SETS_BESIDE;

use super::{Coat, Grain, Material, Textured, read_each_or_none, write_each_or_none};
use crate::{
    error::Result,
    packed::{Reader, Writer},
};

type Read = (Textured<f32>, u8);

fn write_textured(writer: &mut Writer, of: Textured<f32>, set: u8) {
    writer.floats(&[of.factor]);
    writer.maybe(of.texture.as_ref(), |writer, texture| {
        writer.number(*texture);
    });
    writer.byte(set);
}

fn read_textured(reader: &mut Reader<'_>) -> Result<Read> {
    let of = Textured {
        factor: reader.float()?,
        texture: reader.maybe(Reader::number)?,
    };

    Ok((of, reader.byte()?))
}

pub fn write_polishes(writer: &mut Writer, materials: &[Material]) {
    write_each_or_none(
        writer,
        materials,
        |material| material.coat.is_some() || material.grain.is_some(),
        |writer, material| {
            writer.maybe(material.coat.as_ref(), |writer, coat| {
                for (of, set) in coat.each() {
                    write_textured(writer, of, set);
                }
            });
            writer.maybe(material.grain.as_ref(), |writer, grain| {
                write_textured(writer, grain.strength, grain.set);
                writer.floats(&[grain.turned]);
            });
        },
    );
}

fn read_coat(reader: &mut Reader<'_>) -> Result<Coat> {
    let (strength, strength_set) = read_textured(reader)?;
    let (roughness, roughness_set) = read_textured(reader)?;
    let (relief, relief_set) = read_textured(reader)?;

    Ok(Coat {
        strength,
        strength_set,
        roughness,
        roughness_set,
        relief,
        relief_set,
    })
}

fn read_grain(reader: &mut Reader<'_>) -> Result<Grain> {
    let (strength, set) = read_textured(reader)?;

    Ok(Grain {
        strength,
        set,
        turned: reader.float()?,
    })
}

pub fn read_polishes(reader: &mut Reader<'_>, materials: &mut [Material]) -> Result<()> {
    read_each_or_none(
        reader,
        materials,
        |reader| Ok((reader.maybe(read_coat)?, reader.maybe(read_grain)?)),
        |material, (coat, grain)| {
            material.coat = coat;
            material.grain = grain;
        },
    )
}

impl Coat {
    const fn each(&self) -> [Read; 3] {
        [
            (self.strength, self.strength_set),
            (self.roughness, self.roughness_set),
            (self.relief, self.relief_set),
        ]
    }

    pub(super) fn textures(&self) -> impl Iterator<Item = u32> {
        self.each().into_iter().filter_map(|(of, _)| of.texture)
    }

    pub(super) fn is_read_by_sets_there_may_be(&self) -> bool {
        self.each().iter().all(|(_, set)| *set <= MOST_SETS_BESIDE)
    }

    pub(super) fn is_finite(&self) -> bool {
        self.each().iter().all(|(of, _)| of.factor.is_finite())
    }
}

impl Grain {
    pub(super) const fn is_read_by_a_set_there_may_be(&self) -> bool {
        self.set <= MOST_SETS_BESIDE
    }

    pub(super) const fn is_finite(&self) -> bool {
        self.strength.factor.is_finite() && self.turned.is_finite()
    }
}
