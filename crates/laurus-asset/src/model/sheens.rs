use laurus_core::MOST_SETS_BESIDE;

use super::{Material, Sheen, Textured, read_each_or_none, write_each_or_none};
use crate::{
    error::Result,
    packed::{Reader, Writer},
};

pub fn write_sheens(writer: &mut Writer, materials: &[Material]) {
    write_each_or_none(
        writer,
        materials,
        |material| material.sheen.is_some(),
        |writer, material| {
            writer.maybe(material.sheen.as_ref(), |writer, sheen| {
                let Sheen {
                    colour,
                    colour_set,
                    roughness,
                    roughness_set,
                } = sheen;

                writer.floats(&colour.factor);
                writer.maybe(colour.texture.as_ref(), |writer, texture| {
                    writer.number(*texture);
                });
                writer.byte(*colour_set);
                writer.floats(&[roughness.factor]);
                writer.maybe(roughness.texture.as_ref(), |writer, texture| {
                    writer.number(*texture);
                });
                writer.byte(*roughness_set);
            });
        },
    );
}

fn read_sheen(reader: &mut Reader<'_>) -> Result<Sheen> {
    Ok(Sheen {
        colour: Textured {
            factor: reader.floats()?,
            texture: reader.maybe(Reader::number)?,
        },
        colour_set: reader.byte()?,
        roughness: Textured {
            factor: reader.float()?,
            texture: reader.maybe(Reader::number)?,
        },
        roughness_set: reader.byte()?,
    })
}

pub fn read_sheens(reader: &mut Reader<'_>, materials: &mut [Material]) -> Result<()> {
    read_each_or_none(
        reader,
        materials,
        |reader| reader.maybe(read_sheen),
        |material, sheen| material.sheen = sheen,
    )
}

impl Sheen {
    pub(super) fn textures(&self) -> impl Iterator<Item = u32> {
        [self.colour.texture, self.roughness.texture]
            .into_iter()
            .flatten()
    }

    pub(super) const fn is_read_by_sets_there_may_be(&self) -> bool {
        self.colour_set <= MOST_SETS_BESIDE && self.roughness_set <= MOST_SETS_BESIDE
    }

    pub(super) fn is_finite(&self) -> bool {
        self.colour.factor.iter().all(|part| part.is_finite()) && self.roughness.factor.is_finite()
    }
}
