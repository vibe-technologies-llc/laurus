use std::{collections::BTreeMap, path::Path};

use super::drawn::Drawn;
use crate::{
    error::Result,
    gltf::{
        data::{Data, FLOAT, UNSIGNED_INT},
        document::{
            Accessor, Document, FILTERED_TO_THE_NEAREST, Image, Texture, TextureInfo,
            TextureInfoExtensions, TextureSampler, TextureTransform, WRAPPED_BY_HOLDING,
            WRAPPED_BY_REPEATING,
        },
        folded::Column,
        made,
    },
    library::Library,
    model::Model,
    tailored::Tailored,
    tidied::Tidied,
};

#[derive(Default)]
pub struct Told {
    pub document: Document,
    columns: BTreeMap<usize, Column>,
    drawn: Vec<Drawn>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laid {
    pub set: usize,
    pub offset: [f32; 2],
    pub scale: [f32; 2],
    pub rotation: f32,
    pub is_held: [bool; 2],
    pub is_nearest: bool,
}

impl Default for Laid {
    fn default() -> Self {
        Self {
            set: 0,
            offset: [0.0; 2],
            scale: [1.0; 2],
            rotation: 0.0,
            is_held: [false; 2],
            is_nearest: false,
        }
    }
}

impl Laid {
    fn moves(&self) -> Option<TextureTransform> {
        let as_it_comes = Self {
            set: self.set,
            is_held: self.is_held,
            is_nearest: self.is_nearest,
            ..Self::default()
        };

        (*self != as_it_comes).then_some(TextureTransform {
            offset: self.offset,
            rotation: self.rotation,
            scale: self.scale,
            tex_coord: None,
        })
    }
}

fn shape_of(components: usize) -> &'static str {
    match components {
        1 => "SCALAR",
        2 => "VEC2",
        3 => "VEC3",
        4 => "VEC4",
        _ => "MAT4",
    }
}

fn position_or_push<T: PartialEq>(all: &mut Vec<T>, one: T) -> (usize, bool) {
    match all.iter().position(|held| *held == one) {
        Some(at) => (at, false),

        None => {
            all.push(one);

            (all.len() - 1, true)
        }
    }
}

impl Told {
    fn column(&mut self, kind: u32, components: usize, count: usize, bytes: Vec<u8>) -> usize {
        let index = self.document.accessors.len();

        self.document.accessors.push(Accessor {
            buffer_view: None,
            byte_offset: 0,
            component_type: kind,
            normalized: false,
            count,
            shape: shape_of(components).to_owned(),
            sparse: None,
        });
        self.columns.insert(
            index,
            Column {
                kind,
                components,
                bytes,
            },
        );

        index
    }

    pub fn floats<const N: usize>(&mut self, values: &[[f32; N]]) -> usize {
        let bytes = values
            .as_flattened()
            .iter()
            .flat_map(|part| part.to_le_bytes())
            .collect();

        self.column(FLOAT, N, values.len(), bytes)
    }

    pub fn indices(&mut self, values: &[u32]) -> usize {
        let bytes = values.iter().flat_map(|part| part.to_le_bytes()).collect();

        self.column(UNSIGNED_INT, 1, values.len(), bytes)
    }

    fn sampler(&mut self, laid: &Laid) -> usize {
        let [across, down] = laid.is_held.map(|is_held| {
            if is_held {
                WRAPPED_BY_HOLDING
            } else {
                WRAPPED_BY_REPEATING
            }
        });
        let magnified = laid.is_nearest.then_some(FILTERED_TO_THE_NEAREST);
        let samplers = &mut self.document.samplers;

        let known = samplers.iter().position(|held| {
            [held.across, held.down] == [across, down] && held.magnified == magnified
        });

        known.unwrap_or_else(|| {
            samplers.push(TextureSampler {
                across,
                down,
                magnified,
            });

            samplers.len() - 1
        })
    }

    pub fn texture(&mut self, drawn: Drawn, laid: &Laid, scale: f32) -> TextureInfo {
        let (image, is_new) = position_or_push(&mut self.drawn, drawn);

        if is_new {
            self.document.images.push(Image::default());
        }

        let sampler = self.sampler(laid);
        let textures = &mut self.document.textures;

        let known = textures
            .iter()
            .position(|held| held.source == Some(image) && held.sampler == Some(sampler));

        TextureInfo {
            index: known.unwrap_or_else(|| {
                textures.push(Texture {
                    source: Some(image),
                    sampler: Some(sampler),
                    ..Texture::default()
                });

                textures.len() - 1
            }),
            tex_coord: laid.set,
            scale,
            extensions: TextureInfoExtensions {
                transform: laid.moves(),
            },
        }
    }

    pub fn made(self, path: &Path, says: &Tailored, library: &Library) -> Result<(Model, Tidied)> {
        let Self {
            document,
            columns,
            drawn,
        } = self;

        made(&Data::told(&document, columns, &drawn), path, says, library)
    }
}
