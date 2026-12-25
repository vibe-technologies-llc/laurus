mod levels;
pub mod pages;
mod polishes;
mod seepings;
mod sheens;
mod skulls;
mod slots;
mod stuff;
mod variants;

use std::{iter, sync::Arc};

use laurus_core::{
    BYTES_OF_A_CORNER, BYTES_OF_A_HOLD, Beside, Besides, Corner, Grid, Hierarchy, Hold,
    MOST_PIECES_OF_A_PIECE, MOST_SETS_BESIDE, Morph, PackedShift, Sampling, Sets, Shift,
    WORDS_OF_A_SHIFT, spot_of_a_corner,
};

pub use self::{
    levels::{BreaksInto, InLevels, read_levels, write_levels},
    polishes::{read_polishes, write_polishes},
    seepings::{read_seepings, write_seepings},
    sheens::{read_sheens, write_sheens},
    skulls::{read_skulls, write_skulls},
    slots::{read_slots, write_slots},
    stuff::Stuff,
    variants::{NoSuchVariant, Variant, Worn, with_no_variants},
};
use crate::{
    clusters::Kept,
    error::Result,
    packed::{Reader, Told, Writer},
    rig::{
        Rig, read_dial, read_morphing, read_name, read_piece, read_rows, read_weighing, write_dial,
        write_morphing, write_piece, write_weighing,
    },
    stored::Kind,
};

pub const BYTES_OF_A_NAME: usize = 32;
pub const MOST_CHIPS: usize = 128;
pub const MOST_CHIPS_IN_ALL: usize = MOST_CHIPS * (1 + MOST_PIECES_OF_A_PIECE as usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoughnessIn {
    Red,
    Green,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Surface {
    MetalAndRoughness {
        metalness: f32,
        roughness: f32,
        texture: Option<(u32, RoughnessIn)>,
    },
    SpecularAndGloss {
        specular: [f32; 3],
        gloss: f32,
        texture: Option<u32>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cut {
    Nothing,
    Below(f32),
    ByChance,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Textured<T> {
    pub factor: T,
    pub texture: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Inside {
    Nothing,
    Filled { left: [f32; 3], after_metres: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reflects {
    pub strength: Textured<f32>,
    pub colour: Textured<[f32; 3]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheen {
    pub colour: Textured<[f32; 3]>,
    pub colour_set: u8,
    pub roughness: Textured<f32>,
    pub roughness_set: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seeping {
    pub metres: [f32; 3],
    pub share: Textured<f32>,
    pub share_set: u8,
    pub forward: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coat {
    pub strength: Textured<f32>,
    pub strength_set: u8,
    pub roughness: Textured<f32>,
    pub roughness_set: u8,
    pub relief: Textured<f32>,
    pub relief_set: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grain {
    pub strength: Textured<f32>,
    pub set: u8,
    pub turned: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    pub colour: Textured<[f32; 4]>,
    pub surface: Surface,
    pub glow: Textured<[f32; 3]>,
    pub relief: Textured<f32>,
    pub cut: Cut,
    pub transmission: f32,
    pub index: f32,
    pub inside: Inside,
    pub lets_through: f32,
    pub reflects: Reflects,
    pub sets: Sets,
    pub said_to_be: Option<Stuff>,
    pub sheen: Option<Sheen>,
    pub seeps: Option<Seeping>,
    pub coat: Option<Coat>,
    pub grain: Option<Grain>,
}

impl Material {
    pub const PLAIN: Self = Self {
        colour: Textured {
            factor: [1.0; 4],
            texture: None,
        },
        surface: Surface::MetalAndRoughness {
            metalness: 0.0,
            roughness: 1.0,
            texture: None,
        },
        glow: Textured {
            factor: [0.0; 3],
            texture: None,
        },
        relief: Textured {
            factor: 1.0,
            texture: None,
        },
        cut: Cut::Nothing,
        transmission: 0.0,
        index: 1.5,
        inside: Inside::Nothing,
        lets_through: 0.0,
        reflects: Reflects::AS_ITS_INDEX_SAYS,
        sets: Sets::THE_CORNERS_OWN,
        said_to_be: None,
        sheen: None,
        seeps: None,
        coat: None,
        grain: None,
    };
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    pub grid: Grid,
    pub corners: Vec<u8>,
    pub indices: Vec<u32>,
    pub material: u32,
    pub holds: Vec<u8>,
    pub besides: Besides<Vec<u8>>,
    pub clumps: Vec<Clump>,
    pub hierarchy: Hierarchy,
    pub pages: Vec<u32>,
    pub morphs: Vec<Morph>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clump {
    pub corners: u32,
    pub indices: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OneClump<'a> {
    pub corners: &'a [u8],
    pub holds: &'a [u8],
    pub besides: Besides<&'a [u8]>,
    pub indices: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Follows {
    Nothing,
    Joint(u32),
    Skin(u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placing {
    pub mesh: u32,
    pub rows: [[f32; 4]; 3],
    pub follows: Follows,
    pub morphs: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Light {
    Sun {
        lux: [f32; 3],
    },
    Lamp {
        candela: [f32; 3],
    },
    Spot {
        candela: [f32; 3],
        inner: f32,
        outer: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub light: Light,
    pub position: [f32; 3],
    pub toward: [f32; 3],
    pub joint: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub name: String,
    pub position: [f32; 3],
    pub toward: [f32; 3],
    pub up: [f32; 3],
    pub vertical_field: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edged {
    pub texture: u32,
    pub sampling: Sampling,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    pub chip: u32,
    pub square_metres: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chip {
    pub middle: [f32; 3],
    pub reach: [[f32; 3]; 2],
    pub cubic_metres: f32,
    pub placings: u32,
    pub touches: Vec<Touch>,
    pub breaks_into: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    pub textures: Vec<[u8; BYTES_OF_A_NAME]>,
    pub edged: Vec<Edged>,
    pub materials: Vec<Material>,
    pub slots: Vec<String>,
    pub meshes: Vec<Mesh>,
    pub placings: Vec<Placing>,
    pub chips: Vec<Chip>,
    pub lamps: Vec<Lamp>,
    pub views: Vec<View>,
    pub rig: Arc<Rig>,
    pub variants: Vec<Variant>,
    pub alternates: Vec<Mesh>,
}

fn write_surface(writer: &mut Writer, surface: &Surface) {
    match surface {
        Surface::MetalAndRoughness {
            metalness,
            roughness,
            texture,
        } => {
            writer.byte(0);
            writer.floats(&[*metalness, *roughness]);
            writer.maybe(texture.as_ref(), |writer, (texture, within)| {
                writer.number(*texture);
                writer.byte(u8::from(*within == RoughnessIn::Green));
            });
        }

        Surface::SpecularAndGloss {
            specular,
            gloss,
            texture,
        } => {
            writer.byte(1);
            writer.floats(specular);
            writer.floats(&[*gloss]);
            writer.maybe(texture.as_ref(), |writer, texture| writer.number(*texture));
        }
    }
}

fn read_surface(reader: &mut Reader<'_>) -> Result<Surface> {
    match reader.byte()? {
        0 => Ok(Surface::MetalAndRoughness {
            metalness: reader.float()?,
            roughness: reader.float()?,
            texture: reader.maybe(|reader| {
                let texture = reader.number()?;

                match reader.byte()? {
                    0 => Ok((texture, RoughnessIn::Red)),
                    1 => Ok((texture, RoughnessIn::Green)),
                    _ => Err(reader.unreadable()),
                }
            })?,
        }),

        1 => Ok(Surface::SpecularAndGloss {
            specular: reader.floats()?,
            gloss: reader.float()?,
            texture: reader.maybe(Reader::number)?,
        }),

        _ => Err(reader.unreadable()),
    }
}

fn write_material(writer: &mut Writer, material: &Material) {
    writer.floats(&material.colour.factor);
    writer.maybe(material.colour.texture.as_ref(), |writer, texture| {
        writer.number(*texture);
    });
    write_surface(writer, &material.surface);
    writer.floats(&material.glow.factor);
    writer.maybe(material.glow.texture.as_ref(), |writer, texture| {
        writer.number(*texture);
    });
    writer.floats(&[material.relief.factor]);
    writer.maybe(material.relief.texture.as_ref(), |writer, texture| {
        writer.number(*texture);
    });

    match material.cut {
        Cut::Nothing => writer.byte(0),

        Cut::Below(alpha) => {
            writer.byte(1);
            writer.floats(&[alpha]);
        }

        Cut::ByChance => writer.byte(2),
    }

    writer.floats(&[material.transmission, material.index]);

    match material.inside {
        Inside::Nothing => writer.byte(0),

        Inside::Filled { left, after_metres } => {
            writer.byte(1);
            writer.floats(&left);
            writer.floats(&[after_metres]);
        }
    }

    writer.floats(&[material.lets_through]);
}

fn read_material(reader: &mut Reader<'_>) -> Result<Material> {
    Ok(Material {
        colour: Textured {
            factor: reader.floats()?,
            texture: reader.maybe(Reader::number)?,
        },
        surface: read_surface(reader)?,
        glow: Textured {
            factor: reader.floats()?,
            texture: reader.maybe(Reader::number)?,
        },
        relief: Textured {
            factor: reader.float()?,
            texture: reader.maybe(Reader::number)?,
        },
        cut: match reader.byte()? {
            0 => Cut::Nothing,
            1 => Cut::Below(reader.float()?),
            2 => Cut::ByChance,
            _ => return Err(reader.unreadable()),
        },
        transmission: reader.float()?,
        index: reader.float()?,
        inside: match reader.byte()? {
            0 => Inside::Nothing,
            1 => Inside::Filled {
                left: reader.floats()?,
                after_metres: reader.float()?,
            },
            _ => return Err(reader.unreadable()),
        },
        lets_through: reader.float()?,
        reflects: Reflects::AS_ITS_INDEX_SAYS,
        sets: Sets::THE_CORNERS_OWN,
        said_to_be: None,
        sheen: None,
        seeps: None,
        coat: None,
        grain: None,
    })
}

fn write_what_came_later(writer: &mut Writer, material: &Material) {
    let Reflects { strength, colour } = &material.reflects;

    for set in material.sets.each() {
        writer.byte(set);
    }

    writer.floats(&[strength.factor]);
    writer.maybe(strength.texture.as_ref(), |writer, texture| {
        writer.number(*texture);
    });
    writer.floats(&colour.factor);
    writer.maybe(colour.texture.as_ref(), |writer, texture| {
        writer.number(*texture);
    });
}

fn read_what_came_later(reader: &mut Reader<'_>) -> Result<(Sets, Reflects)> {
    Ok((
        Sets::of_each(reader.array()?),
        Reflects {
            strength: Textured {
                factor: reader.float()?,
                texture: reader.maybe(Reader::number)?,
            },
            colour: Textured {
                factor: reader.floats()?,
                texture: reader.maybe(Reader::number)?,
            },
        },
    ))
}

pub fn write_what_each_is_said_to_be(writer: &mut Writer, materials: &[Material]) {
    write_each_or_none(
        writer,
        materials,
        |material| material.said_to_be.is_some(),
        |writer, material| {
            writer.maybe(material.said_to_be.as_ref(), |writer, stuff| {
                writer.byte(stuff.number());
            });
        },
    );
}

pub fn read_what_each_is_said_to_be(
    reader: &mut Reader<'_>,
    materials: &mut [Material],
) -> Result<()> {
    read_each_or_none(
        reader,
        materials,
        |reader| {
            reader
                .maybe(|reader| Stuff::numbered(reader.byte()?).ok_or_else(|| reader.unreadable()))
        },
        |material, stuff| material.said_to_be = stuff,
    )
}

fn write_lamp(writer: &mut Writer, lamp: &Lamp) {
    match lamp.light {
        Light::Sun { lux } => {
            writer.byte(0);
            writer.floats(&lux);
        }

        Light::Lamp { candela } => {
            writer.byte(1);
            writer.floats(&candela);
        }

        Light::Spot {
            candela,
            inner,
            outer,
        } => {
            writer.byte(2);
            writer.floats(&candela);
            writer.floats(&[inner, outer]);
        }
    }

    writer.floats(&lamp.position);
    writer.floats(&lamp.toward);
    writer.maybe(lamp.joint.as_ref(), |writer, joint| writer.number(*joint));
}

fn read_lamp(reader: &mut Reader<'_>) -> Result<Lamp> {
    Ok(Lamp {
        light: match reader.byte()? {
            0 => Light::Sun {
                lux: reader.floats()?,
            },
            1 => Light::Lamp {
                candela: reader.floats()?,
            },
            2 => Light::Spot {
                candela: reader.floats()?,
                inner: reader.float()?,
                outer: reader.float()?,
            },
            _ => return Err(reader.unreadable()),
        },
        position: reader.floats()?,
        toward: reader.floats()?,
        joint: reader.maybe(Reader::number)?,
    })
}

fn write_chip(writer: &mut Writer, chip: &Chip) {
    writer.floats(&chip.middle);
    writer.floats(chip.reach.as_flattened());
    writer.floats(&[chip.cubic_metres]);
    writer.number(chip.placings);
    writer.each(&chip.touches, |writer, touch| {
        writer.number(touch.chip);
        writer.floats(&[touch.square_metres]);
    });
}

fn read_chip(reader: &mut Reader<'_>) -> Result<Chip> {
    Ok(Chip {
        middle: reader.floats()?,
        reach: [reader.floats()?, reader.floats()?],
        cubic_metres: reader.float()?,
        placings: reader.number()?,
        touches: reader.each(|reader| {
            Ok(Touch {
                chip: reader.number()?,
                square_metres: reader.float()?,
            })
        })?,
        breaks_into: 0,
    })
}

impl Reflects {
    pub const AS_ITS_INDEX_SAYS: Self = Self {
        strength: Textured {
            factor: 1.0,
            texture: None,
        },
        colour: Textured {
            factor: [1.0; 3],
            texture: None,
        },
    };
}

impl Material {
    fn says_what_came_later(&self) -> bool {
        self.sets != Sets::THE_CORNERS_OWN || self.reflects != Reflects::AS_ITS_INDEX_SAYS
    }

    pub fn is_finite(&self) -> bool {
        let of_the_surface = match self.surface {
            Surface::MetalAndRoughness {
                metalness,
                roughness,
                ..
            } => [metalness, roughness, 0.0, 0.0],

            Surface::SpecularAndGloss {
                specular: [r, g, b],
                gloss,
                ..
            } => [r, g, b, gloss],
        };

        self.colour
            .factor
            .iter()
            .chain(&self.glow.factor)
            .chain(&of_the_surface)
            .chain(&[self.relief.factor, self.reflects.strength.factor])
            .chain(&self.reflects.colour.factor)
            .all(|part| part.is_finite())
            && self.sheen.as_ref().is_none_or(Sheen::is_finite)
            && self.seeps.as_ref().is_none_or(Seeping::is_finite)
            && self.coat.as_ref().is_none_or(Coat::is_finite)
            && self.grain.as_ref().is_none_or(Grain::is_finite)
    }

    fn textures(&self) -> impl Iterator<Item = u32> {
        let of_the_surface = match self.surface {
            Surface::MetalAndRoughness { texture, .. } => texture.map(|(texture, _)| texture),
            Surface::SpecularAndGloss { texture, .. } => texture,
        };

        [
            self.colour.texture,
            of_the_surface,
            self.glow.texture,
            self.relief.texture,
            self.reflects.strength.texture,
            self.reflects.colour.texture,
        ]
        .into_iter()
        .flatten()
        .chain(self.sheen.iter().flat_map(Sheen::textures))
        .chain(self.seeps.and_then(|seeping| seeping.share.texture))
        .chain(self.coat.iter().flat_map(Coat::textures))
        .chain(self.grain.and_then(|grain| grain.strength.texture))
    }
}

pub fn with_every_mesh_in_one_clump(mut bytes: Vec<u8>) -> Result<Vec<u8>> {
    const NO_MESH_SAYS_ITS_CLUMPS: u32 = 0;

    bytes.extend_from_slice(&NO_MESH_SAYS_ITS_CLUMPS.to_le_bytes());

    Ok(bytes)
}

pub fn with_no_dials(mut bytes: Vec<u8>) -> Result<Vec<u8>> {
    const NO_DIAL_IS_TURNED: u32 = 0;
    const NO_CLIP_TURNS_ONE: u32 = 0;

    for nothing in [NO_DIAL_IS_TURNED, NO_CLIP_TURNS_ONE] {
        bytes.extend_from_slice(&nothing.to_le_bytes());
    }

    Ok(bytes)
}

pub fn with_no_hierarchy(mut bytes: Vec<u8>) -> Result<Vec<u8>> {
    const NO_MESH_HAS_A_HIERARCHY: u32 = 0;

    bytes.extend_from_slice(&NO_MESH_HAS_A_HIERARCHY.to_le_bytes());

    Ok(bytes)
}

pub fn with_textures_that_repeat(mut bytes: Vec<u8>) -> Result<Vec<u8>> {
    const NO_TEXTURE_HAS_OTHER_EDGES: u32 = 0;

    bytes.extend_from_slice(&NO_TEXTURE_HAS_OTHER_EDGES.to_le_bytes());

    Ok(bytes)
}

pub fn with_no_chips(mut bytes: Vec<u8>) -> Result<Vec<u8>> {
    const IT_IS_CUT_INTO_NOTHING: u32 = 0;

    bytes.extend_from_slice(&IT_IS_CUT_INTO_NOTHING.to_le_bytes());

    Ok(bytes)
}

pub fn with_nothing_beside_its_corners(mut bytes: Vec<u8>) -> Result<Vec<u8>> {
    const NO_MATERIAL_SAYS_WHAT_CAME_LATER: u32 = 0;
    const NO_MESH_SAYS_WHAT_STANDS_BESIDE: u32 = 0;

    bytes.extend_from_slice(&NO_MATERIAL_SAYS_WHAT_CAME_LATER.to_le_bytes());
    bytes.extend_from_slice(&NO_MESH_SAYS_WHAT_STANDS_BESIDE.to_le_bytes());

    Ok(bytes)
}

pub fn with_no_morphs(mut bytes: Vec<u8>) -> Result<Vec<u8>> {
    const NO_MESH_HAS_MORPHS: u32 = 0;
    const NO_MORPH_IS_NAMED: u32 = 0;
    const NO_PLACING_IS_MORPHED: u32 = 0;
    const NO_CLIP_WEIGHS_A_MORPH: u32 = 0;

    for nothing in [
        NO_MESH_HAS_MORPHS,
        NO_MORPH_IS_NAMED,
        NO_PLACING_IS_MORPHED,
        NO_CLIP_WEIGHS_A_MORPH,
    ] {
        bytes.extend_from_slice(&nothing.to_le_bytes());
    }

    Ok(bytes)
}

fn write_each_or_none<T>(
    writer: &mut Writer,
    of: &[T],
    says_anything: impl Fn(&T) -> bool,
    write: impl FnMut(&mut Writer, &T),
) {
    if of.iter().any(says_anything) {
        writer.each(of, write);
    } else {
        writer.number(0);
    }
}

fn write_morph(writer: &mut Writer, morph: &Morph) {
    writer.floats(&[morph.farthest, morph.tilts_at_most]);
    writer.indices(&morph.corners, Told::Sequence);
    writer.indices(
        morph.shifts.as_flattened(),
        Told::Attributes {
            stride: size_of::<PackedShift>() as u8,
        },
    );
}

fn read_morph(reader: &mut Reader<'_>) -> Result<Morph> {
    Ok(Morph {
        farthest: reader.float()?,
        tilts_at_most: reader.float()?,
        corners: reader.numbers()?,
        shifts: {
            let words = reader.numbers()?;
            let (shifts, rest): (&[PackedShift], _) = words.as_chunks::<WORDS_OF_A_SHIFT>();

            if !rest.is_empty() {
                return Err(reader.unreadable());
            }

            shifts.to_vec()
        },
    })
}

fn read_each_or_none<T, R>(
    reader: &mut Reader<'_>,
    of: &mut [T],
    read: impl FnMut(&mut Reader<'_>) -> Result<R>,
    into: impl Fn(&mut T, R),
) -> Result<()> {
    let read = reader.each(read)?;

    if !read.is_empty() && read.len() != of.len() {
        return Err(reader.unreadable());
    }

    for (one, read) in of.iter_mut().zip(read) {
        into(one, read);
    }

    Ok(())
}

fn read_edged(reader: &mut Reader<'_>) -> Result<Edged> {
    Ok(Edged {
        texture: reader.number()?,
        sampling: Sampling::numbered(reader.byte()?).ok_or_else(|| reader.unreadable())?,
    })
}

fn read_besides(reader: &mut Reader<'_>) -> Result<Besides<Vec<u8>>> {
    let word = reader.number()?;

    Ok(Besides {
        what: Beside::from_a_word(word).ok_or_else(|| reader.unreadable())?,
        bytes: reader.bytes()?.to_vec(),
    })
}

fn read_clumps(reader: &mut Reader<'_>, meshes: &mut [Mesh]) -> Result<()> {
    let clump = |reader: &mut Reader<'_>| {
        Ok(Clump {
            corners: reader.number()?,
            indices: reader.number()?,
        })
    };

    read_each_or_none(
        reader,
        meshes,
        |reader| reader.each(clump),
        |mesh, clumps| mesh.clumps = clumps,
    )
}

impl Mesh {
    pub fn in_one_clump(self) -> Self {
        Self {
            clumps: vec![Clump {
                corners: (self.corners.len() / BYTES_OF_A_CORNER) as u32,
                indices: self.indices.len() as u32,
            }],
            ..self
        }
    }

    fn clumps_are_sound(&self) -> bool {
        let mut indices = &self.indices[..];
        let mut first = 0_u64;

        for clump in &self.clumps {
            let Some((own, rest)) = indices.split_at_checked(clump.indices as usize) else {
                return false;
            };
            let end = first + u64::from(clump.corners);

            let is_sound = !own.is_empty()
                && own.len().is_multiple_of(3)
                && own
                    .iter()
                    .all(|index| (first..end).contains(&u64::from(*index)));

            if !is_sound {
                return false;
            }

            first = end;
            indices = rest;
        }

        indices.is_empty() && first == (self.corners.len() / BYTES_OF_A_CORNER) as u64
    }

    pub fn each_clump(&self) -> impl Iterator<Item = OneClump<'_>> {
        let mut first = 0;
        let mut indices = &self.indices[..];

        self.clumps.iter().map(move |clump| {
            let from = first as usize;
            let to = from + clump.corners as usize;
            let (own, rest) = indices.split_at(clump.indices as usize);
            let own = own.iter().map(|index| index - first).collect();

            first += clump.corners;
            indices = rest;

            OneClump {
                corners: &self.corners[from * BYTES_OF_A_CORNER..to * BYTES_OF_A_CORNER],
                holds: self
                    .holds
                    .get(from * BYTES_OF_A_HOLD..to * BYTES_OF_A_HOLD)
                    .unwrap_or_default(),
                besides: self.besides.of_corners(from..to),
                indices: own,
            }
        })
    }

    pub fn weighed(&self, weights: &[f32]) -> Vec<Corner> {
        let corners = self.corners.as_chunks::<BYTES_OF_A_CORNER>().0;
        let mut shifts = vec![Shift::default(); corners.len()];

        for (morph, weight) in self.morphs.iter().zip(weights) {
            for (corner, shift) in morph.each() {
                let shifts = &mut shifts[corner as usize];

                *shifts = shifts.and(&shift, *weight);
            }
        }

        corners
            .iter()
            .zip(shifts)
            .map(|(corner, shift)| {
                let corner = self.grid.unpacked(corner);

                if shift == Shift::default() {
                    corner
                } else {
                    shift.moves(&corner)
                }
            })
            .collect()
    }

    pub const fn deforms(&self) -> bool {
        !self.holds.is_empty() || !self.morphs.is_empty()
    }

    fn is_whole(&self) -> bool {
        let (corners, rest) = self.corners.as_chunks::<BYTES_OF_A_CORNER>();
        let (holds, rest_of_the_holds) = self.holds.as_chunks::<BYTES_OF_A_HOLD>();

        rest.is_empty()
            && rest_of_the_holds.is_empty()
            && (holds.is_empty() || holds.len() == corners.len())
            && self.besides.is_for(corners.len())
            && self.grid.is_finite()
            && corners
                .iter()
                .flat_map(spot_of_a_corner)
                .all(f32::is_finite)
            && self.besides.is_finite()
            && !self.clumps.is_empty()
            && self.clumps_are_sound()
            && self.hierarchy.is_of(self)
            && self.pages_are_sound()
            && self.morphs.iter().all(|morph| morph.is_for(corners.len()))
    }

    pub(crate) fn held_by(&self) -> Vec<Hold> {
        self.holds
            .as_chunks::<BYTES_OF_A_HOLD>()
            .0
            .iter()
            .map(Hold::unpacked)
            .collect()
    }

    pub fn joints(&self) -> usize {
        self.holds
            .as_chunks::<BYTES_OF_A_HOLD>()
            .0
            .iter()
            .flat_map(|hold| Hold::unpacked(hold).joints)
            .max()
            .map_or(0, |last| usize::from(last) + 1)
    }
}

impl Model {
    pub fn packed(&self) -> Vec<u8> {
        let mut writer = self.written();

        write_what_each_is_said_to_be(&mut writer, &self.materials);
        write_slots(&mut writer, &self.slots);
        write_levels(&mut writer, &self.chips);
        write_sheens(&mut writer, &self.materials);
        write_seepings(&mut writer, &self.materials);
        write_polishes(&mut writer, &self.materials);
        write_skulls(&mut writer, &self.rig.skulls);
        writer.each(&self.rig.pieces, write_piece);
        writer.done()
    }

    fn written(&self) -> Writer {
        let mut writer = Writer::default();

        writer.each(&self.textures, |writer, name| writer.bytes(name));
        writer.each(&self.materials, write_material);
        writer.each(&self.meshes, |writer, mesh| {
            writer.floats(&mesh.grid.centre);
            writer.floats(&[mesh.grid.half]);
            writer.stream(
                &mesh.corners,
                Told::Attributes {
                    stride: BYTES_OF_A_CORNER as u8,
                },
            );
            writer.indices(&mesh.indices, Told::Triangles);
            writer.number(mesh.material);
            writer.stream(
                &mesh.holds,
                Told::Attributes {
                    stride: BYTES_OF_A_HOLD as u8,
                },
            );
        });
        writer.each(&self.placings, |writer, placing| {
            writer.number(placing.mesh);
            writer.floats(placing.rows.as_flattened());

            match placing.follows {
                Follows::Nothing => writer.byte(0),

                Follows::Joint(joint) => {
                    writer.byte(1);
                    writer.number(joint);
                }

                Follows::Skin(skin) => {
                    writer.byte(2);
                    writer.number(skin);
                }
            }
        });
        writer.each(&self.lamps, write_lamp);
        writer.each(&self.views, |writer, view| {
            writer.bytes(view.name.as_bytes());
            writer.floats(&view.position);
            writer.floats(&view.toward);
            writer.floats(&view.up);
            writer.floats(&[view.vertical_field]);
        });
        self.rig.write(&mut writer);
        writer.each(&self.meshes, |writer, mesh| {
            writer.each(&mesh.clumps, |writer, clump| {
                writer.number(clump.corners);
                writer.number(clump.indices);
            });
        });

        if self.materials.iter().any(Material::says_what_came_later) {
            writer.each(&self.materials, write_what_came_later);
        } else {
            writer.number(0);
        }

        if self
            .meshes
            .iter()
            .any(|mesh| mesh.besides.what.is_anything())
        {
            writer.each(&self.meshes, |writer, mesh| {
                writer.number(mesh.besides.what.in_a_word());
                writer.stream(
                    &mesh.besides.bytes,
                    Told::Attributes {
                        stride: mesh.besides.what.bytes_a_corner() as u8,
                    },
                );
            });
        } else {
            writer.number(0);
        }

        if self
            .meshes
            .iter()
            .any(|mesh| mesh.hierarchy != Hierarchy::default())
        {
            writer.each(&self.meshes, |writer, mesh| mesh.hierarchy.write(writer));
        } else {
            writer.number(0);
        }

        writer.each(&self.edged, |writer, edged| {
            writer.number(edged.texture);
            writer.byte(edged.sampling.number());
        });
        write_each_or_none(
            &mut writer,
            &self.meshes,
            |mesh| !mesh.morphs.is_empty(),
            |writer, mesh| writer.each(&mesh.morphs, write_morph),
        );
        writer.each(&self.rig.morphs, write_morphing);
        write_each_or_none(
            &mut writer,
            &self.placings,
            |placing| placing.morphs.is_some(),
            |writer, placing| {
                writer.maybe(placing.morphs.as_ref(), |writer, first| {
                    writer.number(*first);
                });
            },
        );
        write_each_or_none(
            &mut writer,
            &self.rig.clips,
            |clip| !clip.weighings.is_empty(),
            |writer, clip| writer.each(&clip.weighings, write_weighing),
        );
        writer.each(&self.chips, write_chip);
        self.write_variants(&mut writer);
        writer.each(&self.rig.dials, write_dial);
        write_each_or_none(
            &mut writer,
            &self.rig.clips,
            |clip| !clip.turnings.is_empty(),
            |writer, clip| writer.each(&clip.turnings, write_weighing),
        );

        for meshes in [&self.meshes, &self.alternates] {
            write_each_or_none(
                &mut writer,
                meshes,
                |mesh| !mesh.pages.is_empty(),
                |writer, mesh| {
                    writer.each(&mesh.pages, |writer, groups| writer.number(*groups));
                },
            );
        }

        writer
    }

    fn is_followed(&self, placing: &Placing, joints: &[usize]) -> bool {
        match placing.follows {
            Follows::Nothing => true,
            Follows::Joint(joint) => (joint as usize) < self.rig.joints.len(),

            Follows::Skin(skin) => {
                let held_by = joints.get(placing.mesh as usize).copied().unwrap_or(0);

                self.rig
                    .skins
                    .get(skin as usize)
                    .is_some_and(|skin| (1..=skin.joints.len()).contains(&held_by))
            }
        }
    }

    fn is_morphed(&self, placing: &Placing) -> bool {
        let morphs = self.meshes[placing.mesh as usize].morphs.len();

        placing
            .morphs
            .is_none_or(|first| first as usize + morphs <= self.rig.morphs.len())
    }

    pub(crate) fn is_whole(&self) -> bool {
        let joints: Vec<usize> = self.meshes.iter().map(Mesh::joints).collect();
        let textures = self.textures.len() + self.edged.len();

        self.materials.iter().all(|material| {
            material
                .textures()
                .all(|texture| (texture as usize) < textures)
                && material.sets.most() <= MOST_SETS_BESIDE
                && material
                    .sheen
                    .as_ref()
                    .is_none_or(Sheen::is_read_by_sets_there_may_be)
                && material
                    .seeps
                    .as_ref()
                    .is_none_or(Seeping::is_read_by_a_set_there_may_be)
                && material
                    .coat
                    .as_ref()
                    .is_none_or(Coat::is_read_by_sets_there_may_be)
                && material
                    .grain
                    .as_ref()
                    .is_none_or(Grain::is_read_by_a_set_there_may_be)
        }) && self
            .rig
            .skulls
            .iter()
            .all(|skull| skull.is_of(self.rig.joints.len()))
            && self
                .edged
                .iter()
                .all(|edged| (edged.texture as usize) < self.textures.len())
            && self
                .meshes
                .iter()
                .all(|mesh| (mesh.material as usize) < self.materials.len() && mesh.is_whole())
            && self.placings.iter().all(|placing| {
                (placing.mesh as usize) < self.meshes.len()
                    && self.is_followed(placing, &joints)
                    && self.is_morphed(placing)
            })
            && self.lamps.iter().all(|lamp| {
                lamp.joint
                    .is_none_or(|joint| (joint as usize) < self.rig.joints.len())
            })
            && self.rig.is_whole()
            && self
                .rig
                .dials_are_whole(self.materials.len(), self.lamps.len())
            && self.slots.len() <= self.materials.len()
            && self.chips_are_sound()
            && self.variants_are_sound()
    }

    fn chips_are_sound(&self) -> bool {
        let placed: u64 = self.chips.iter().map(|chip| u64::from(chip.placings)).sum();

        placed <= self.placings.len() as u64
            && levels::levels_are_sound(&self.chips)
            && self.chips.iter().all(|chip| {
                chip.cubic_metres > 0.0
                    && chip
                        .touches
                        .iter()
                        .all(|touch| (touch.chip as usize) < self.chips.len())
            })
    }

    pub fn placed_whole(&self) -> usize {
        let of_the_chips: usize = self.chips.iter().map(|chip| chip.placings as usize).sum();

        self.placings.len() - of_the_chips
    }

    pub fn chip_of_each_placing(&self) -> impl Iterator<Item = Option<u32>> {
        let of_the_chips = (0..)
            .zip(&self.chips)
            .flat_map(|(chip, cut)| iter::repeat_n(Some(chip), cut.placings as usize));

        iter::repeat_n(None, self.placed_whole()).chain(of_the_chips)
    }

    pub fn unpacked(bytes: &[u8]) -> Result<Self> {
        let mut reader = Reader::new(Kind::Model, bytes);

        let mut model = Self::read(&mut reader)?;

        read_what_each_is_said_to_be(&mut reader, &mut model.materials)?;
        model.slots = read_slots(&mut reader)?;
        read_levels(&mut reader, &mut model.chips)?;
        read_sheens(&mut reader, &mut model.materials)?;
        read_seepings(&mut reader, &mut model.materials)?;
        read_polishes(&mut reader, &mut model.materials)?;
        Arc::make_mut(&mut model.rig).skulls = read_skulls(&mut reader)?;
        Arc::make_mut(&mut model.rig).pieces = reader.each(read_piece)?;
        reader.end()?;

        if model.is_whole() {
            Ok(model)
        } else {
            Err(reader.unreadable())
        }
    }

    fn read(reader: &mut Reader<'_>) -> Result<Self> {
        let mut model = Self {
            textures: reader.each(|reader| {
                let unreadable = reader.unreadable();

                reader.bytes()?.try_into().map_err(|_| unreadable)
            })?,
            edged: Vec::new(),
            chips: Vec::new(),
            materials: reader.each(read_material)?,
            slots: Vec::new(),
            meshes: reader.each(|reader| {
                Ok(Mesh {
                    grid: Grid {
                        centre: reader.floats()?,
                        half: reader.float()?,
                    },
                    corners: reader.bytes()?.to_vec(),
                    indices: reader.numbers()?,
                    material: reader.number()?,
                    holds: reader.bytes()?.to_vec(),
                    besides: Besides::default(),
                    clumps: Vec::new(),
                    hierarchy: Hierarchy::default(),
                    pages: Vec::new(),
                    morphs: Vec::new(),
                }
                .in_one_clump())
            })?,
            placings: reader.each(|reader| {
                Ok(Placing {
                    mesh: reader.number()?,
                    rows: read_rows(reader)?,
                    follows: match reader.byte()? {
                        0 => Follows::Nothing,
                        1 => Follows::Joint(reader.number()?),
                        2 => Follows::Skin(reader.number()?),
                        _ => return Err(reader.unreadable()),
                    },
                    morphs: None,
                })
            })?,
            lamps: reader.each(read_lamp)?,
            views: reader.each(|reader| {
                Ok(View {
                    name: read_name(reader)?,
                    position: reader.floats()?,
                    toward: reader.floats()?,
                    up: reader.floats()?,
                    vertical_field: reader.float()?,
                })
            })?,
            rig: Arc::default(),
            variants: Vec::new(),
            alternates: Vec::new(),
        };
        let mut rig = Rig::read(reader)?;

        read_clumps(reader, &mut model.meshes)?;
        read_each_or_none(
            reader,
            &mut model.materials,
            read_what_came_later,
            |material, (sets, reflects)| {
                material.sets = sets;
                material.reflects = reflects;
            },
        )?;
        read_each_or_none(reader, &mut model.meshes, read_besides, |mesh, besides| {
            mesh.besides = besides
        })?;
        read_each_or_none(
            reader,
            &mut model.meshes,
            Hierarchy::read,
            |mesh, hierarchy| mesh.hierarchy = hierarchy,
        )?;
        model.edged = reader.each(read_edged)?;
        read_each_or_none(
            reader,
            &mut model.meshes,
            |reader| reader.each(read_morph),
            |mesh, morphs| mesh.morphs = morphs,
        )?;
        rig.morphs = reader.each(read_morphing)?;
        read_each_or_none(
            reader,
            &mut model.placings,
            |reader| reader.maybe(Reader::number),
            |placing, morphs| placing.morphs = morphs,
        )?;
        read_each_or_none(
            reader,
            &mut rig.clips,
            |reader| reader.each(read_weighing),
            |clip, weighings| clip.weighings = weighings,
        )?;
        model.chips = reader.each(read_chip)?;
        model.read_variants(reader)?;
        rig.dials = reader.each(read_dial)?;
        read_each_or_none(
            reader,
            &mut rig.clips,
            |reader| reader.each(read_weighing),
            |clip, turnings| clip.turnings = turnings,
        )?;
        model.rig = Arc::new(rig);

        for meshes in [&mut model.meshes, &mut model.alternates] {
            read_each_or_none(
                reader,
                meshes,
                |reader| reader.each(Reader::number),
                |mesh, pages| mesh.pages = pages,
            )?;
        }

        Ok(model)
    }
}

#[cfg(test)]
pub mod tests {
    use std::sync::Arc;

    use laurus_core::{
        BYTES_OF_A_CORNER, BYTES_OF_A_HOLD, Beside, Besides, Corner, Edge, Edges, Filter, Grid,
        Hierarchy, Hold, MOST_SETS_BESIDE, Morph, Sampling, Sets, Shift, packed_spot, packed_tint,
    };

    use super::{
        Chip, Clump, Coat, Cut, Edged, Follows, Grain, InLevels as _, Inside, Lamp, Light,
        Material, Mesh, Model, NoSuchVariant, OneClump, Placing, Reflects, RoughnessIn, Seeping,
        Sheen, Stuff, Surface, Textured, Touch, Variant, View, Worn, with_every_mesh_in_one_clump,
        with_no_chips, with_no_dials, with_no_hierarchy, with_no_morphs, with_no_variants,
        with_nothing_beside_its_corners, with_textures_that_repeat,
    };
    use crate::{
        error::Result,
        pressed::pressed,
        rig::{
            Between, Clip, Dial, Joint, Keys, Morphing, OfALamp, OfAMaterial, PictureOfAPiece,
            Piece, Rig, Skin, Track, Turns, Weighing,
        },
    };

    const STRAIGHT: [[f32; 4]; 3] = [
        [1.0, 0.0, 0.0, 9.0],
        [0.0, 1.0, 0.0, 8.0],
        [0.0, 0.0, 1.0, 7.0],
    ];

    const WHAT_STANDS_BESIDE: Beside = Beside {
        is_tinted: true,
        sets: 2,
    };

    pub const BYTES_OF_THE_CLUMPS: usize = 4 + 4 + CLUMPS.len() * 8;
    pub const BYTES_OF_NOTHING_BESIDE: usize = 4 + 4;
    pub const BYTES_SINCE_HIERARCHIES: usize = 4 + BYTES_OF_TEXTURES_THAT_REPEAT;
    pub const BYTES_OF_TEXTURES_THAT_REPEAT: usize = 4 + BYTES_OF_NO_MORPHS;
    pub const BYTES_OF_NO_MORPHS: usize = 4 * 4 + BYTES_OF_NO_CHIPS;
    pub const BYTES_OF_NO_CHIPS: usize = 4 + BYTES_OF_NO_VARIANTS;
    pub const BYTES_OF_NO_VARIANTS: usize = 4 + 4 + BYTES_OF_NO_DIALS;
    pub const BYTES_OF_NO_DIALS: usize = 4 + 4 + BYTES_OF_NO_PAGES;
    pub const BYTES_OF_NO_PAGES: usize = 4 + 4 + BYTES_OF_NOTHING_SAID_OF_THEIR_STUFF;
    pub const BYTES_OF_NOTHING_SAID_OF_THEIR_STUFF: usize = 4 + BYTES_OF_NO_SLOTS;
    pub const BYTES_OF_NO_SLOTS: usize = 4 + BYTES_OF_NO_LEVELS;
    pub const BYTES_OF_NO_LEVELS: usize = 4 + BYTES_OF_NO_SHEEN;
    pub const BYTES_OF_NO_SHEEN: usize = 4 + BYTES_OF_NOTHING_THAT_SEEPS;
    pub const BYTES_OF_NOTHING_THAT_SEEPS: usize = 4 + BYTES_OF_NOTHING_POLISHED;
    pub const BYTES_OF_NOTHING_POLISHED: usize = 4 + BYTES_OF_NO_SKULLS;
    pub const BYTES_OF_NO_SKULLS: usize = 4 + BYTES_OF_NO_PIECES;
    pub const BYTES_OF_NO_PIECES: usize = 4;

    const CLUMPS: [Clump; 2] = [
        Clump {
            corners: 3,
            indices: 3,
        },
        Clump {
            corners: 4,
            indices: 6,
        },
    ];

    fn rig() -> Rig {
        let track = |keys| Track {
            joint: 1,
            between: Between::Straight,
            seconds: vec![0.0],
            keys,
        };

        Rig {
            joints: vec![
                Joint {
                    name: "hip".to_owned(),
                    under: None,
                    rows: STRAIGHT,
                },
                Joint {
                    name: "knee".to_owned(),
                    under: Some(0),
                    rows: STRAIGHT,
                },
            ],
            skins: vec![Skin {
                joints: vec![1, 0],
                into_the_joints: vec![STRAIGHT; 2],
            }],
            clips: vec![Clip {
                name: "walk".to_owned(),
                seconds: 1.5,
                tracks: vec![
                    track(Keys::Places(vec![[1.0; 3]])),
                    track(Keys::Turns(vec![[0.0, 0.0, 0.0, 1.0]])),
                    track(Keys::Sizes(vec![[2.0; 3]])),
                ],
                weighings: vec![Weighing {
                    morph: 1,
                    between: Between::Curved,
                    seconds: vec![0.5],
                    keys: vec![0.0, 0.75, 0.0],
                }],
                turnings: vec![Weighing {
                    morph: 1,
                    between: Between::Straight,
                    seconds: vec![0.0, 1.5],
                    keys: vec![1.0, 9.0],
                }],
                swappings: Vec::new(),
            }],
            morphs: ["frown", "smile", "wink"]
                .map(|name| Morphing {
                    name: name.to_owned(),
                    at_rest: 0.25,
                    joint: 1,
                })
                .to_vec(),
            dials: vec![
                Dial {
                    turns: Turns::Material {
                        material: 1,
                        what: OfAMaterial::Glow(2),
                    },
                    at_rest: 7.0,
                    joint: None,
                },
                Dial {
                    turns: Turns::Lamp {
                        lamp: 0,
                        what: OfALamp::Strength,
                    },
                    at_rest: 1.0,
                    joint: Some(0),
                },
            ],
            skulls: Vec::new(),
            pieces: vec![Piece {
                name: "hand".to_owned(),
                joint: 1,
                order: -3,
                pictures: vec![
                    PictureOfAPiece {
                        name: "itself".to_owned(),
                        first: 0,
                        rows: 1,
                    },
                    PictureOfAPiece {
                        name: "open".to_owned(),
                        first: 1,
                        rows: 1,
                    },
                ],
            }],
        }
    }

    fn morphs() -> Vec<Morph> {
        let shift = |by: f32| Shift {
            place: [by, 0.5, 0.0],
            normal: [0.0, by, 0.0],
            turn: 0.5,
        };

        vec![
            Morph::of(&[(1, shift(1.0)), (6, shift(-1.0))]),
            Morph::default(),
        ]
    }

    fn besides() -> Besides<Vec<u8>> {
        let bytes = (0..7_u8).map(f32::from).flat_map(|corner| {
            let spots = [[corner, 0.5], [-corner, 0.25]].map(packed_spot);

            packed_tint([corner / 8.0, 0.5, 0.25, 1.0])
                .into_iter()
                .chain(spots.into_iter().flatten())
        });

        Besides {
            what: WHAT_STANDS_BESIDE,
            bytes: bytes.collect(),
        }
    }

    fn variants() -> Vec<Variant> {
        let worn = |material, instead| {
            vec![Worn {
                mesh: 0,
                material,
                instead,
            }]
        };

        vec![
            Variant {
                name: "red".to_owned(),
                worn: worn(0, None),
            },
            Variant {
                name: "laid otherwise".to_owned(),
                worn: worn(1, Some(0)),
            },
            Variant {
                name: "as it comes".to_owned(),
                worn: Vec::new(),
            },
        ]
    }

    fn standing_in(mesh: &Mesh) -> Mesh {
        Mesh {
            besides: Besides::default(),
            ..mesh.clone()
        }
    }

    pub fn one_of_everything() -> Model {
        let grid = Grid {
            centre: [1.0, 2.0, 3.0],
            half: 4.0,
        };
        let corner = Corner {
            position: [1.0, 2.0, 3.0],
            normal: [0.0, 1.0, 0.0],
            tangent: [1.0, 0.0, 0.0, 1.0],
            at: [0.5, 0.5],
        };
        let material = |surface, cut| Material {
            colour: Textured {
                factor: [0.1, 0.2, 0.3, 0.4],
                texture: Some(1),
            },
            surface,
            glow: Textured {
                factor: [5.0, 6.0, 7.0],
                texture: Some(2),
            },
            relief: Textured {
                factor: 1.0,
                texture: Some(0),
            },
            cut,
            transmission: 0.5,
            index: 1.33,
            inside: Inside::Filled {
                left: [0.2, 0.5, 0.9],
                after_metres: 3.0,
            },
            lets_through: 0.25,
            reflects: Reflects {
                strength: Textured {
                    factor: 0.75,
                    texture: Some(0),
                },
                colour: Textured {
                    factor: [0.5, 1.0, 2.0],
                    texture: None,
                },
            },
            sets: Sets::of_each([0, 1, 0, 2, 0]),
            said_to_be: matches!(cut, Cut::Below(_)).then_some(Stuff::Cloth),
            sheen: matches!(cut, Cut::Below(_)).then_some(Sheen {
                colour: Textured {
                    factor: [0.8, 0.4, 0.2],
                    texture: Some(1),
                },
                colour_set: 1,
                roughness: Textured {
                    factor: 0.6,
                    texture: Some(2),
                },
                roughness_set: 2,
            }),
            seeps: matches!(cut, Cut::Below(_)).then_some(Seeping {
                metres: [0.03, 0.02, 0.01],
                share: Textured {
                    factor: 0.7,
                    texture: Some(1),
                },
                share_set: 2,
                forward: 0.4,
            }),
            coat: matches!(cut, Cut::Below(_)).then_some(Coat {
                strength: Textured {
                    factor: 0.9,
                    texture: Some(1),
                },
                strength_set: 1,
                roughness: Textured {
                    factor: 0.1,
                    texture: Some(2),
                },
                roughness_set: 2,
                relief: Textured {
                    factor: 0.5,
                    texture: Some(0),
                },
                relief_set: 1,
            }),
            grain: matches!(cut, Cut::Below(_)).then_some(Grain {
                strength: Textured {
                    factor: 0.8,
                    texture: Some(1),
                },
                set: 2,
                turned: 0.75,
            }),
        };

        let mesh = Mesh {
            grid,
            corners: grid.packed(&corner).repeat(7),
            indices: vec![0, 1, 2, 3, 4, 5, 4, 5, 6],
            material: 1,
            holds: Hold {
                joints: [1, 0, 0, 0],
                shares: [0.75, 0.25, 0.0, 0.0],
            }
            .packed()
            .repeat(7),
            clumps: CLUMPS.to_vec(),
            besides: besides(),
            hierarchy: Hierarchy::default(),
            pages: Vec::new(),
            morphs: morphs(),
        };

        Model {
            textures: vec![[7; 32], [8; 32]],
            edged: vec![Edged {
                texture: 1,
                sampling: Sampling {
                    edges: Edges {
                        across: Edge::Held,
                        down: Edge::Mirrored,
                    },
                    filter: Filter::Nearest,
                },
            }],
            materials: vec![
                material(
                    Surface::MetalAndRoughness {
                        metalness: 0.5,
                        roughness: 0.6,
                        texture: Some((1, RoughnessIn::Green)),
                    },
                    Cut::Below(0.5),
                ),
                material(
                    Surface::SpecularAndGloss {
                        specular: [0.04; 3],
                        gloss: 0.3,
                        texture: None,
                    },
                    Cut::ByChance,
                ),
            ],
            slots: vec!["Bark".to_owned(), String::new()],
            alternates: vec![standing_in(&mesh)],
            meshes: vec![mesh],
            placings: [Follows::Nothing, Follows::Joint(1), Follows::Skin(0)]
                .map(|follows| Placing {
                    mesh: 0,
                    rows: STRAIGHT,
                    follows,
                    morphs: (follows != Follows::Nothing).then_some(1),
                })
                .to_vec(),
            chips: [1, 0]
                .map(|breaks_into| Chip {
                    middle: [0.5; 3],
                    reach: [[0.0; 3], [1.0; 3]],
                    cubic_metres: 0.75,
                    placings: 1,
                    touches: vec![Touch {
                        chip: 0,
                        square_metres: 0.25,
                    }],
                    breaks_into,
                })
                .to_vec(),
            lamps: vec![
                Lamp {
                    light: Light::Sun { lux: [1e5; 3] },
                    position: [0.0; 3],
                    toward: [0.0, -1.0, 0.0],
                    joint: Some(1),
                },
                Lamp {
                    light: Light::Spot {
                        candela: [10.0; 3],
                        inner: 0.2,
                        outer: 0.4,
                    },
                    position: [1.0; 3],
                    toward: [0.0, -1.0, 0.0],
                    joint: None,
                },
                Lamp {
                    light: Light::Lamp { candela: [3.0; 3] },
                    position: [2.0; 3],
                    toward: [0.0, -1.0, 0.0],
                    joint: None,
                },
            ],
            views: vec![View {
                name: "Front".to_owned(),
                position: [0.0; 3],
                toward: [0.0, 0.0, -1.0],
                up: [0.0, 1.0, 0.0],
                vertical_field: 0.8,
            }],
            rig: Arc::new(rig()),
            variants: variants(),
        }
    }

    pub fn with_a_hierarchy() -> Model {
        const ACROSS: u32 = 24;

        let grid = Grid {
            centre: [5.0, 0.0, -3.0],
            half: 2.0,
        };
        let corners = (0..(ACROSS + 1) * (ACROSS + 1)).flat_map(|corner| {
            let at = [corner % (ACROSS + 1), corner / (ACROSS + 1)]
                .map(|step| step as f32 / ACROSS as f32);

            grid.packed(&Corner {
                position: [
                    at[0] * 4.0 + 3.0,
                    (at[0] * 6.0).sin() * (at[1] * 5.0).cos() * 0.5,
                    at[1] * 4.0 - 5.0,
                ],
                normal: [0.0, 1.0, 0.0],
                tangent: [1.0, 0.0, 0.0, 1.0],
                at,
            })
        });
        let indices = (0..ACROSS * ACROSS).flat_map(|square| {
            let first = square / ACROSS * (ACROSS + 1) + square % ACROSS;

            [0, ACROSS + 1, 1, 1, ACROSS + 1, ACROSS + 2].map(|corner| first + corner)
        });

        let mut model = one_of_everything();

        model.meshes.push(
            Mesh {
                grid,
                corners: corners.collect(),
                indices: indices.collect(),
                material: 0,
                holds: Vec::new(),
                besides: Besides::default(),
                clumps: Vec::new(),
                hierarchy: Hierarchy::default(),
                pages: Vec::new(),
                morphs: Vec::new(),
            }
            .in_one_clump(),
        );

        model.in_hierarchies()
    }

    fn sheen_of(model: &mut Model) -> &mut Sheen {
        model.materials[0].sheen.as_mut().expect("a sheen")
    }

    fn seeping_of(model: &mut Model) -> &mut Seeping {
        model.materials[0].seeps.as_mut().expect("what seeps")
    }

    fn coat_of(model: &mut Model) -> &mut Coat {
        model.materials[0].coat.as_mut().expect("a coat")
    }

    fn grain_of(model: &mut Model) -> &mut Grain {
        model.materials[0].grain.as_mut().expect("a grain")
    }

    pub fn before_any_was_of_pieces(mut model: Model) -> Model {
        Arc::make_mut(&mut model.rig).pieces.clear();

        model
    }

    pub fn before_any_was_polished(model: Model) -> Model {
        let mut model = before_any_was_of_pieces(model);

        for material in &mut model.materials {
            material.coat = None;
            material.grain = None;
        }

        model
    }

    pub fn before_light_seeped(model: Model) -> Model {
        let mut model = before_any_was_polished(model);

        for material in &mut model.materials {
            material.seeps = None;
        }

        model
    }

    pub fn before_any_had_a_sheen(model: Model) -> Model {
        let mut model = before_light_seeped(model);

        for material in &mut model.materials {
            material.sheen = None;
        }

        model
    }

    pub fn before_pieces_broke_further(model: Model) -> Model {
        let mut model = before_any_had_a_sheen(model);

        let of_the_whole = model.chips.of_the_whole().len();

        model.chips.truncate(of_the_whole);

        for chip in &mut model.chips {
            chip.breaks_into = 0;
        }

        model
    }

    pub fn before_slots_were_named(model: Model) -> Model {
        let mut model = before_pieces_broke_further(model);

        model.slots.clear();

        model
    }

    pub fn before_stuff_was_told(model: Model) -> Model {
        let mut model = before_slots_were_named(model);

        for material in &mut model.materials {
            material.said_to_be = None;
        }

        model
    }

    pub fn before_any_came_in_pages(model: Model) -> Model {
        let mut model = before_stuff_was_told(model);

        for mesh in model.meshes.iter_mut().chain(&mut model.alternates) {
            mesh.pages.clear();
        }

        model
    }

    pub fn pressed_before_any_came_in_pages(model: Model) -> Vec<u8> {
        let (mut whole, streams) = before_any_came_in_pages(model).written().with_its_streams();

        whole.truncate(whole.len() - (BYTES_OF_NO_PAGES - BYTES_OF_NOTHING_SAID_OF_THEIR_STUFF));

        pressed(&whole, &streams)
    }

    fn in_no_pages(mut stepped: Vec<u8>) -> Result<Model> {
        stepped.extend_from_slice(&[0; BYTES_OF_NO_PAGES]);

        Model::unpacked(&stepped)
    }

    pub fn before_any_had_dials(model: Model) -> Model {
        let mut model = before_any_came_in_pages(model);

        let rig = Arc::make_mut(&mut model.rig);

        rig.dials.clear();

        for clip in &mut rig.clips {
            clip.turnings.clear();
        }

        model
    }

    pub fn before_any_had_variants(model: Model) -> Model {
        let mut model = before_any_had_dials(model);

        model.variants.clear();
        model.alternates.clear();

        model
    }

    pub fn before_any_was_cut(model: Model) -> Model {
        let mut model = before_any_had_variants(model);

        model.chips.clear();

        model
    }

    pub fn before_meshes_had_morphs(model: Model) -> Model {
        let mut model = before_any_was_cut(model);

        let rig = Arc::make_mut(&mut model.rig);

        rig.morphs.clear();

        for clip in &mut rig.clips {
            clip.weighings.clear();
        }

        for mesh in &mut model.meshes {
            mesh.morphs.clear();
        }

        for placing in &mut model.placings {
            placing.morphs = None;
        }

        model
    }

    pub fn before_edges_were_told_apart(model: Model) -> Model {
        let mut model = before_meshes_had_morphs(model);

        model.edged.clear();

        for material in &mut model.materials {
            material.glow.texture = None;
        }

        model
    }

    pub fn before_anything_stood_beside() -> Model {
        let mut model = before_edges_were_told_apart(one_of_everything());

        for material in &mut model.materials {
            material.reflects = Reflects::AS_ITS_INDEX_SAYS;
            material.sets = Sets::THE_CORNERS_OWN;
        }

        model.meshes[0].besides = Besides::default();

        model
    }

    #[test]
    fn a_model_comes_back_as_it_was_packed() {
        let model = one_of_everything();

        assert_eq!(
            Model::unpacked(&model.packed()).expect("what was packed"),
            model
        );
    }

    #[test]
    fn a_model_with_a_hierarchy_comes_back_as_it_was_packed_and_is_refused_cut_short() {
        let model = with_a_hierarchy();
        let packed = model.packed();

        assert!(model.meshes[0].hierarchy.is_empty());
        assert!(!model.meshes[1].hierarchy.groups.is_empty());
        assert_eq!(Model::unpacked(&packed).expect("what was packed"), model);

        for length in (0..packed.len()).step_by(97) {
            assert!(Model::unpacked(&packed[..length]).is_err(), "{length}");
        }
    }

    #[test]
    fn a_model_stored_before_meshes_had_a_hierarchy_comes_back_without_one() {
        let mut model = before_edges_were_told_apart(with_a_hierarchy());

        for mesh in &mut model.meshes {
            mesh.hierarchy = Hierarchy::default();
        }

        let mut older = model.packed();

        older.truncate(older.len() - BYTES_SINCE_HIERARCHIES);

        assert!(Model::unpacked(&older).is_err());

        let stepped = with_no_hierarchy(older)
            .and_then(with_textures_that_repeat)
            .and_then(with_no_morphs)
            .and_then(with_no_chips)
            .and_then(with_no_variants)
            .and_then(with_no_dials)
            .expect("a newer shape");

        assert_eq!(in_no_pages(stepped).expect("the same model"), model);
    }

    #[test]
    fn a_model_stored_before_textures_had_edges_comes_back_with_all_of_them_repeated() {
        let model = before_edges_were_told_apart(with_a_hierarchy());
        let mut older = model.packed();

        older.truncate(older.len() - BYTES_OF_TEXTURES_THAT_REPEAT);

        assert!(Model::unpacked(&older).is_err());

        let stepped = with_textures_that_repeat(older)
            .and_then(with_no_morphs)
            .and_then(with_no_chips)
            .and_then(with_no_variants)
            .and_then(with_no_dials)
            .expect("a newer shape");

        assert_eq!(in_no_pages(stepped).expect("the same model"), model);
    }

    #[test]
    fn a_model_stored_before_meshes_had_morphs_comes_back_with_none() {
        let model = before_meshes_had_morphs(with_a_hierarchy());
        let mut older = model.packed();

        older.truncate(older.len() - BYTES_OF_NO_MORPHS);

        assert!(Model::unpacked(&older).is_err());

        let stepped = with_no_morphs(older)
            .and_then(with_no_chips)
            .and_then(with_no_variants)
            .and_then(with_no_dials)
            .expect("a newer shape");

        assert_eq!(in_no_pages(stepped).expect("the same model"), model);
    }

    #[test]
    fn a_model_stored_before_any_was_cut_comes_back_whole() {
        let model = before_any_was_cut(one_of_everything());
        let mut older = model.packed();

        older.truncate(older.len() - BYTES_OF_NO_CHIPS);

        assert!(Model::unpacked(&older).is_err());

        let stepped = with_no_chips(older)
            .and_then(with_no_variants)
            .and_then(with_no_dials)
            .expect("a newer shape");

        assert_eq!(in_no_pages(stepped).expect("the same model"), model);
    }

    #[test]
    fn a_model_stored_before_any_had_variants_comes_back_with_none() {
        let model = before_any_had_variants(one_of_everything());
        let mut older = model.packed();

        older.truncate(older.len() - BYTES_OF_NO_VARIANTS);

        assert!(Model::unpacked(&older).is_err());

        let stepped = with_no_variants(older)
            .and_then(with_no_dials)
            .expect("a newer shape");

        assert_eq!(in_no_pages(stepped).expect("the same model"), model);
    }

    #[test]
    fn a_model_stored_before_any_had_dials_comes_back_with_none() {
        let model = before_any_had_dials(one_of_everything());
        let mut older = model.packed();

        older.truncate(older.len() - BYTES_OF_NO_DIALS);

        assert!(Model::unpacked(&older).is_err());

        let stepped = with_no_dials(older).expect("a newer shape");

        assert_eq!(in_no_pages(stepped).expect("the same model"), model);
    }

    #[test]
    fn a_dial_of_what_the_model_does_not_have_is_not_read_back() {
        let whole = one_of_everything();
        let is_read = |change: &dyn Fn(&mut Rig)| {
            let mut model = whole.clone();

            change(Arc::make_mut(&mut model.rig));

            Model::unpacked(&model.packed()).is_ok()
        };

        assert!(is_read(&|_| {}));
        assert!(!is_read(&|rig| rig.dials[0].turns = Turns::Material {
            material: 99,
            what: OfAMaterial::Metalness,
        }));
        assert!(!is_read(&|rig| rig.dials[1].turns = Turns::Lamp {
            lamp: 99,
            what: OfALamp::Strength,
        }));
        assert!(!is_read(&|rig| rig.dials[1].joint = Some(99)));
        assert!(!is_read(&|rig| rig.clips[0].turnings[0].morph = 99));
        assert!(!is_read(&|rig| rig.dials.clear()));
    }

    #[test]
    fn a_model_wears_a_variant_by_its_name_and_stays_as_it_is_for_a_name_it_does_not_have() {
        let whole = one_of_everything();
        let worn = |name: &str| {
            let mut model = whole.clone();

            let found = model.wears(name);

            assert!(Model::unpacked(&model.packed()).is_ok(), "{name}");
            assert_eq!(model.alternates.is_empty(), found.is_ok());

            (found, model.meshes.remove(0))
        };
        let own = &whole.meshes[0];

        assert_eq!(
            worn("red"),
            (
                Ok(()),
                Mesh {
                    material: 0,
                    ..own.clone()
                }
            )
        );
        assert_eq!(worn("laid otherwise"), (Ok(()), standing_in(own)));
        assert_eq!(worn("as it comes"), (Ok(()), own.clone()));
        assert_eq!(worn("blue"), (Err(NoSuchVariant), own.clone()));

        let mut unchanged = whole.clone();

        unchanged.wears("blue").ok();

        assert_eq!(unchanged, whole);
    }

    #[test]
    fn a_model_with_nothing_that_came_later_says_so_in_a_number_each() {
        let model = before_anything_stood_beside();
        let packed = model.packed();

        assert_eq!(
            packed[packed.len() - BYTES_OF_NOTHING_BESIDE - BYTES_SINCE_HIERARCHIES..],
            [0; BYTES_OF_NOTHING_BESIDE + BYTES_SINCE_HIERARCHIES]
        );
        assert_eq!(Model::unpacked(&packed).expect("what was packed"), model);
    }

    #[test]
    fn each_clump_comes_with_its_own_corners_and_holds_and_counts_from_the_first_of_them() {
        let model = one_of_everything();
        let mesh = &model.meshes[0];
        let clumps: Vec<OneClump<'_>> = mesh.each_clump().collect();

        assert_eq!(clumps.len(), CLUMPS.len());
        assert_eq!(clumps[0].indices, [0, 1, 2]);
        assert_eq!(clumps[1].indices, [0, 1, 2, 1, 2, 3]);
        assert_eq!(clumps[1].corners, &mesh.corners[3 * BYTES_OF_A_CORNER..]);
        assert_eq!(clumps[1].holds, &mesh.holds[3 * BYTES_OF_A_HOLD..]);
        assert_eq!(clumps[1].besides.what, WHAT_STANDS_BESIDE);
        assert!(clumps[0].besides.is_for(3) && clumps[1].besides.is_for(4));
        assert_eq!(clumps[1].besides.spot(0, 1), Some([3.0, 0.5]));
        assert_eq!(clumps[1].besides.spot(3, 2), Some([-6.0, 0.25]));
    }

    #[test]
    fn a_model_stored_before_anything_stood_beside_its_corners_comes_back_as_it_was() {
        let model = before_anything_stood_beside();
        let mut older = model.packed();

        older.truncate(older.len() - BYTES_OF_NOTHING_BESIDE - BYTES_SINCE_HIERARCHIES);

        assert!(Model::unpacked(&older).is_err());

        let stepped = with_nothing_beside_its_corners(older)
            .and_then(with_no_hierarchy)
            .and_then(with_textures_that_repeat)
            .and_then(with_no_morphs)
            .and_then(with_no_chips)
            .and_then(with_no_variants)
            .and_then(with_no_dials)
            .expect("a newer shape");

        assert_eq!(in_no_pages(stepped).expect("the same model"), model);
    }

    #[test]
    fn a_model_stored_before_meshes_had_clumps_comes_back_with_each_in_one() {
        let model = before_anything_stood_beside();
        let mut older = model.packed();

        older.truncate(
            older.len() - BYTES_OF_THE_CLUMPS - BYTES_OF_NOTHING_BESIDE - BYTES_SINCE_HIERARCHIES,
        );

        assert!(Model::unpacked(&older).is_err());

        let stepped = with_every_mesh_in_one_clump(older)
            .and_then(with_nothing_beside_its_corners)
            .and_then(with_no_hierarchy)
            .and_then(with_textures_that_repeat)
            .and_then(with_no_morphs)
            .and_then(with_no_chips)
            .and_then(with_no_variants)
            .and_then(with_no_dials)
            .expect("a newer shape");
        let back = in_no_pages(stepped).expect("a model in one clump");

        assert_eq!(
            back.meshes[0].clumps,
            [Clump {
                corners: 7,
                indices: 9,
            }]
        );
        assert_eq!(back.meshes[0].indices, model.meshes[0].indices);
        assert_eq!(back.rig, model.rig);
    }

    #[test]
    fn a_model_cut_short_anywhere_is_refused() {
        let packed = one_of_everything().packed();

        for length in 0..packed.len() {
            assert!(Model::unpacked(&packed[..length]).is_err(), "{length}");
        }
    }

    #[test]
    fn a_name_that_is_not_utf_8_is_refused() {
        let packed = one_of_everything().packed();
        let at = packed
            .windows(4)
            .position(|bytes| bytes == b"knee")
            .expect("a joint's name");

        let mut damaged = packed;

        damaged[at] = 0xFF;

        assert!(Model::unpacked(&damaged).is_err());
    }

    #[test]
    fn a_model_whose_corners_lie_nowhere_is_refused() {
        let lying_nowhere: [fn(&mut Mesh); 3] = [
            |mesh| {
                mesh.grid = Grid {
                    centre: [f32::MAX; 3],
                    half: f32::MAX,
                };
            },
            |mesh| mesh.corners[12..16].copy_from_slice(&f32::NAN.to_le_bytes()),
            |mesh| {
                let last = mesh.besides.bytes.len() - 4;

                mesh.besides.bytes[last..].copy_from_slice(&f32::INFINITY.to_le_bytes());
            },
        ];

        for (index, wrong) in lying_nowhere.into_iter().enumerate() {
            let mut model = one_of_everything();

            wrong(&mut model.meshes[0]);

            assert!(Model::unpacked(&model.packed()).is_err(), "{index}");
        }
    }

    #[test]
    fn a_model_that_names_what_it_does_not_hold_is_refused() {
        let naming_wrongly: [fn(&mut Model); 58] = [
            |model| model.variants[0].worn[0].mesh = 1,
            |model| model.variants[0].worn[0].material = 2,
            |model| model.variants[1].worn[0].instead = Some(1),
            |model| model.alternates.clear(),
            |model| model.alternates[0].material = 2,
            |model| model.alternates[0].morphs.truncate(1),
            |model| model.alternates[0].holds.clear(),
            |model| model.chips[0].placings = 4,
            |model| model.chips[0].touches[0].chip = 2,
            |model| model.chips[0].breaks_into = 2,
            |model| model.chips.swap(0, 1),
            |model| model.chips[0].cubic_metres = 0.0,
            |model| model.meshes[0].hierarchy.topmost = 1,
            |model| model.meshes[0].indices[2] = 3,
            |model| model.meshes[0].indices[8] = 7,
            |model| model.meshes[0].clumps.clear(),
            |model| model.meshes[0].clumps.truncate(1),
            |model| model.meshes[0].clumps[0].indices = 6,
            |model| model.meshes[0].clumps[1].corners = u32::MAX,
            |model| {
                model.meshes[0].clumps.push(Clump {
                    corners: 0,
                    indices: 0,
                });
            },
            |model| model.meshes[0].material = 2,
            |model| model.placings[0].mesh = 1,
            |model| model.materials[0].colour.texture = Some(3),
            |model| model.edged[0].texture = 2,
            |model| model.edged.clear(),
            |model| model.meshes[0].holds.truncate(32),
            |model| model.meshes[0].holds.clear(),
            |model| model.placings[1].follows = Follows::Joint(2),
            |model| model.placings[2].follows = Follows::Skin(1),
            |model| model.lamps[0].joint = Some(2),
            |model| Arc::make_mut(&mut model.rig).skins[0].joints.truncate(1),
            |model| model.materials[0].reflects.strength.texture = Some(3),
            |model| model.materials[0].reflects.colour.texture = Some(3),
            |model| model.materials[0].sets.glow = MOST_SETS_BESIDE + 1,
            |model| sheen_of(model).colour.texture = Some(3),
            |model| sheen_of(model).roughness.texture = Some(3),
            |model| sheen_of(model).colour_set = MOST_SETS_BESIDE + 1,
            |model| sheen_of(model).roughness_set = MOST_SETS_BESIDE + 1,
            |model| seeping_of(model).share.texture = Some(3),
            |model| seeping_of(model).share_set = MOST_SETS_BESIDE + 1,
            |model| coat_of(model).strength.texture = Some(3),
            |model| coat_of(model).roughness.texture = Some(3),
            |model| coat_of(model).relief.texture = Some(3),
            |model| coat_of(model).strength_set = MOST_SETS_BESIDE + 1,
            |model| coat_of(model).roughness_set = MOST_SETS_BESIDE + 1,
            |model| coat_of(model).relief_set = MOST_SETS_BESIDE + 1,
            |model| grain_of(model).strength.texture = Some(3),
            |model| grain_of(model).set = MOST_SETS_BESIDE + 1,
            |model| model.meshes[0].besides.bytes.truncate(24),
            |model| model.meshes[0].besides.what.sets = MOST_SETS_BESIDE + 1,
            |model| model.meshes[0].morphs[0].corners[1] = 7,
            |model| model.meshes[0].morphs[0].corners[1] = 1,
            |model| model.meshes[0].morphs[0].shifts.truncate(1),
            |model| model.meshes[0].morphs[0].farthest = -1.0,
            |model| model.placings[1].morphs = Some(2),
            |model| Arc::make_mut(&mut model.rig).morphs.truncate(2),
            |model| Arc::make_mut(&mut model.rig).morphs[2].joint = 2,
            |model| Arc::make_mut(&mut model.rig).clips[0].weighings[0].morph = 3,
        ];

        for name_wrongly in naming_wrongly {
            let mut model = one_of_everything();

            name_wrongly(&mut model);

            assert!(Model::unpacked(&model.packed()).is_err());
        }
    }
}
