use laurus_core::MOST_SETS_BESIDE;

use super::{Material, Seeping, Textured, read_each_or_none, write_each_or_none};
use crate::{
    error::Result,
    packed::{Reader, Writer},
};

pub fn write_seepings(writer: &mut Writer, materials: &[Material]) {
    write_each_or_none(
        writer,
        materials,
        |material| material.seeps.is_some(),
        |writer, material| {
            writer.maybe(material.seeps.as_ref(), |writer, seeping| {
                let Seeping {
                    metres,
                    share,
                    share_set,
                    forward,
                } = seeping;

                writer.floats(metres);
                writer.floats(&[share.factor]);
                writer.maybe(share.texture.as_ref(), |writer, texture| {
                    writer.number(*texture);
                });
                writer.byte(*share_set);
                writer.floats(&[*forward]);
            });
        },
    );
}

fn read_seeping(reader: &mut Reader<'_>) -> Result<Seeping> {
    Ok(Seeping {
        metres: reader.floats()?,
        share: Textured {
            factor: reader.float()?,
            texture: reader.maybe(Reader::number)?,
        },
        share_set: reader.byte()?,
        forward: reader.float()?,
    })
}

pub fn read_seepings(reader: &mut Reader<'_>, materials: &mut [Material]) -> Result<()> {
    read_each_or_none(
        reader,
        materials,
        |reader| reader.maybe(read_seeping),
        |material, seeps| material.seeps = seeps,
    )
}

impl Seeping {
    pub(super) const fn is_read_by_a_set_there_may_be(&self) -> bool {
        self.share_set <= MOST_SETS_BESIDE
    }

    pub(super) fn is_finite(&self) -> bool {
        self.metres
            .iter()
            .chain(&[self.share.factor, self.forward])
            .all(|part| part.is_finite())
    }
}
