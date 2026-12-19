use std::mem;

use glam::Vec3;
use laurus_core::{BYTES_OF_A_CORNER, Coding, Grid};
use laurus_platform::Size;
use laurus_vk::{Bottom, Device, Heap, Load, Pixels, Placed, Texture, Triangles};

use crate::{
    error::{Error, Result},
    gpu::Gpu,
    shaders,
};

const BYTES_STAGED_AT_ONCE: u64 = 256 << 20;
const BYTES_OF_AN_INDEX: usize = 4;
const AT_A_WORD: u64 = 4;
const AT_A_CORNER: u64 = AT_A_WORD;
const ROOM_TO_SPARE: u64 = 1 << 20;

pub const NO_TEXTURE: u32 = u32::MAX;

const SPECULAR_AND_GLOSS: u32 = 1;
const ROUGHNESS_IN_GREEN: u32 = 2;
const CUT_BELOW: u32 = 4;
const CUT_BY_CHANCE: u32 = 8;
const IN_BT709: u32 = 16;
const IN_DISPLAY_P3: u32 = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TextureId(u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MaterialId(u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MeshId(u32);

#[derive(Clone, Copy, Debug)]
pub struct Texels<'a> {
    pub coding: Coding,
    pub size: Size,
    pub levels: &'a [Vec<u8>],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Textured<T> {
    pub factor: T,
    pub texture: Option<TextureId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoughnessIn {
    Red,
    Green,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Finish {
    MetalAndRoughness {
        metalness: f32,
        roughness: f32,
        texture: Option<(TextureId, RoughnessIn)>,
    },
    SpecularAndGloss {
        specular: Vec3,
        gloss: f32,
        texture: Option<TextureId>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cut {
    Nothing,
    Below(f32),
    ByChance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColoursIn {
    Working,
    Bt709,
    DisplayP3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    pub colour: Textured<[f32; 4]>,
    pub finish: Finish,
    pub nits: Textured<Vec3>,
    pub relief: Textured<f32>,
    pub cut: Cut,
    pub transmission: f32,
    pub colours_in: ColoursIn,
}

#[derive(Clone, Copy, Debug)]
pub struct Shape<'a> {
    pub grid: Grid,
    pub corners: &'a [u8],
    pub indices: &'a [u32],
    pub material: MaterialId,
}

pub(crate) struct Mesh {
    pub grid: Grid,
    pub corners: Placed,
    pub indices: Placed,
    pub count: u32,
    pub bottom: Bottom,
    pub material: u32,
    pub glowing: Option<Glowing>,
}

pub(crate) struct Glowing {
    pub nits: f32,
    pub areas: Vec<f32>,
}

pub struct World {
    pub(crate) heap: Heap,
    pub(crate) meshes: Vec<Mesh>,
    pub(crate) table: Placed,
    pub(crate) cut: Vec<bool>,
    _textures: Vec<Texture>,
}

#[must_use]
pub struct Loader {
    device: Device,
    heap: Heap,
    load: Load,
    staged: u64,
    textures: Vec<Texture>,
    materials: Vec<shaders::Material>,
    meshes: Vec<Mesh>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Room {
    pub corners: u64,
    pub indices: u64,
    pub materials: u64,
    pub meshes: u64,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            colour: Textured {
                factor: [1.0; 4],
                texture: None,
            },
            finish: Finish::MetalAndRoughness {
                metalness: 0.0,
                roughness: 1.0,
                texture: None,
            },
            nits: Textured {
                factor: Vec3::ZERO,
                texture: None,
            },
            relief: Textured {
                factor: 1.0,
                texture: None,
            },
            cut: Cut::Nothing,
            transmission: 0.0,
            colours_in: ColoursIn::Working,
        }
    }
}

impl Room {
    const fn bytes(self) -> u64 {
        self.corners * BYTES_OF_A_CORNER as u64
            + self.indices * BYTES_OF_AN_INDEX as u64
            + self.materials * size_of::<shaders::Material>() as u64
            + self.meshes * AT_A_WORD * 2
            + ROOM_TO_SPARE
    }
}

fn areas_of(shape: &Shape<'_>) -> Vec<f32> {
    let corners = shape.corners.as_chunks::<BYTES_OF_A_CORNER>().0;

    shape
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|triangle| {
            let [a, b, c] = triangle.map(|index| {
                corners.get(index as usize).map_or(Vec3::ZERO, |corner| {
                    Vec3::from(shape.grid.unpacked(corner).position)
                })
            });

            (b - a).cross(c - a).length() * 0.5
        })
        .collect()
}

fn brightest_of(colour: [f32; 3]) -> f32 {
    colour[0].max(colour[1]).max(colour[2])
}

impl Loader {
    pub fn new(gpu: &Gpu, room: Room) -> Result<Self> {
        let device = gpu.device().clone();

        Ok(Self {
            heap: Heap::new(&device, room.bytes())?,
            load: Load::new(&device),
            staged: 0,
            textures: Vec::new(),
            materials: Vec::new(),
            meshes: Vec::new(),
            device,
        })
    }

    fn staging(&mut self, bytes: u64) -> Result<()> {
        if self.staged > 0 && self.staged + bytes > BYTES_STAGED_AT_ONCE {
            mem::replace(&mut self.load, Load::new(&self.device)).finish()?;
            self.staged = 0;
        }

        self.staged += bytes;

        Ok(())
    }

    pub fn texture(&mut self, texels: &Texels<'_>) -> Result<TextureId> {
        let levels: Vec<&[u8]> = texels.levels.iter().map(Vec::as_slice).collect();

        self.staging(levels.iter().map(|level| level.len() as u64).sum())?;
        self.textures.push(self.load.texture(&Pixels {
            format: texels.coding.into(),
            size: texels.size,
            levels: &levels,
        })?);

        Ok(TextureId(self.textures.len() as u32 - 1))
    }

    fn slot(&self, texture: Option<TextureId>) -> Result<u32> {
        texture.map_or(Ok(NO_TEXTURE), |TextureId(index)| {
            self.textures
                .get(index as usize)
                .map(Texture::slot)
                .ok_or(Error::NotOfThisWorld { index })
        })
    }

    pub fn material(&mut self, material: &Material) -> Result<MaterialId> {
        let (of_the_finish, surface, gloss, surface_texture) = match material.finish {
            Finish::MetalAndRoughness {
                metalness,
                roughness,
                texture,
            } => (
                match texture {
                    Some((_, RoughnessIn::Green)) => ROUGHNESS_IN_GREEN,
                    _ => 0,
                },
                [metalness, roughness, 0.0],
                0.0,
                self.slot(texture.map(|(texture, _)| texture))?,
            ),

            Finish::SpecularAndGloss {
                specular,
                gloss,
                texture,
            } => (
                SPECULAR_AND_GLOSS,
                specular.to_array(),
                gloss,
                self.slot(texture)?,
            ),
        };
        let (of_the_cut, cut_below) = match material.cut {
            Cut::Nothing => (0, 0.0),
            Cut::Below(alpha) => (CUT_BELOW, alpha),
            Cut::ByChance => (CUT_BY_CHANCE, 0.0),
        };
        let of_the_colours = match material.colours_in {
            ColoursIn::Working => 0,
            ColoursIn::Bt709 => IN_BT709,
            ColoursIn::DisplayP3 => IN_DISPLAY_P3,
        };

        self.materials.push(shaders::Material {
            colour: material.colour.factor,
            surface,
            gloss,
            glow: material.nits.factor.to_array(),
            relief: material.relief.factor,
            cut_below,
            transmission: material.transmission,
            colour_texture: self.slot(material.colour.texture)?,
            surface_texture,
            glow_texture: self.slot(material.nits.texture)?,
            relief_texture: self.slot(material.relief.texture)?,
            flags: of_the_finish | of_the_cut | of_the_colours,
            nothing: 0,
        });

        Ok(MaterialId(self.materials.len() as u32 - 1))
    }

    pub fn mesh(&mut self, shape: &Shape<'_>) -> Result<MeshId> {
        let MaterialId(index) = shape.material;
        let material = *self
            .materials
            .get(index as usize)
            .ok_or(Error::NotOfThisWorld { index })?;
        let corners = shape.corners.len() / BYTES_OF_A_CORNER;

        if let Some(corner) = shape
            .indices
            .iter()
            .copied()
            .find(|corner| *corner as usize >= corners)
        {
            return Err(Error::NoSuchCorner { corner, corners });
        }

        let indices: Vec<u8> = shape
            .indices
            .iter()
            .flat_map(|index| index.to_ne_bytes())
            .collect();

        self.staging((shape.corners.len() + indices.len()) as u64)?;

        let corners = self.load.place(&self.heap, shape.corners, AT_A_CORNER)?;
        let indices = self.load.place(&self.heap, &indices, AT_A_WORD)?;
        let is_opaque =
            material.flags & (CUT_BELOW | CUT_BY_CHANCE) == 0 && material.transmission <= 0.0;

        let bottom = self.load.bottom(&Triangles {
            vertices: &corners,
            bytes_a_vertex: BYTES_OF_A_CORNER as u32,
            indices: &indices,
            is_opaque,
        })?;
        let nits = brightest_of(material.glow);

        self.meshes.push(Mesh {
            grid: shape.grid,
            corners,
            indices,
            count: shape.indices.len() as u32,
            bottom,
            material: index,
            glowing: (nits > 0.0).then(|| Glowing {
                nits,
                areas: areas_of(shape),
            }),
        });

        Ok(MeshId(self.meshes.len() as u32 - 1))
    }

    pub fn finish(mut self) -> Result<World> {
        let cut = self
            .materials
            .iter()
            .map(|material| material.flags & (CUT_BELOW | CUT_BY_CHANCE) != 0)
            .collect();

        if self.materials.is_empty() {
            self.materials.push(shaders::Material::ZEROED);
        }

        let table: Vec<u8> = self
            .materials
            .iter()
            .flat_map(shaders::Material::bytes)
            .collect();

        let table = self.load.table(&self.heap, &table)?;

        self.load.finish()?;

        Ok(World {
            heap: self.heap,
            meshes: self.meshes,
            table,
            cut,
            _textures: self.textures,
        })
    }
}

impl World {
    pub(crate) fn mesh(&self, MeshId(index): MeshId) -> Result<&Mesh> {
        self.meshes
            .get(index as usize)
            .ok_or(Error::NotOfThisWorld { index })
    }
}
