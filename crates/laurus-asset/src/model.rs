use laurus_core::Grid;

use crate::{
    error::Result,
    packed::{Reader, Writer},
    stored::{Kind, Step},
};

pub const STEPS: &[Step] = &[];

pub const BYTES_OF_A_NAME: usize = 32;

const LONGEST_NAME: usize = 1 << 12;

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
pub struct Material {
    pub colour: Textured<[f32; 4]>,
    pub surface: Surface,
    pub glow: Textured<[f32; 3]>,
    pub relief: Textured<f32>,
    pub cut: Cut,
    pub transmission: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    pub grid: Grid,
    pub corners: Vec<u8>,
    pub indices: Vec<u32>,
    pub material: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placing {
    pub mesh: u32,
    pub rows: [[f32; 4]; 3],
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
}

#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub name: String,
    pub position: [f32; 3],
    pub toward: [f32; 3],
    pub up: [f32; 3],
    pub vertical_field: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    pub textures: Vec<[u8; BYTES_OF_A_NAME]>,
    pub materials: Vec<Material>,
    pub meshes: Vec<Mesh>,
    pub placings: Vec<Placing>,
    pub lamps: Vec<Lamp>,
    pub views: Vec<View>,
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

    writer.floats(&[material.transmission]);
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
    })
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
    })
}

impl Material {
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
        ]
        .into_iter()
        .flatten()
    }
}

impl Mesh {
    fn is_whole(&self) -> bool {
        let (corners, rest) = self
            .corners
            .as_chunks::<{ laurus_core::BYTES_OF_A_CORNER }>();

        rest.is_empty()
            && !self.indices.is_empty()
            && self.indices.len().is_multiple_of(3)
            && self
                .indices
                .iter()
                .all(|index| (*index as usize) < corners.len())
    }
}

impl Model {
    pub fn packed(&self) -> Vec<u8> {
        let mut writer = Writer::default();

        writer.each(&self.textures, |writer, name| writer.bytes(name));
        writer.each(&self.materials, write_material);
        writer.each(&self.meshes, |writer, mesh| {
            writer.floats(&mesh.grid.centre);
            writer.floats(&[mesh.grid.half]);
            writer.bytes(&mesh.corners);
            writer.numbers(&mesh.indices);
            writer.number(mesh.material);
        });
        writer.each(&self.placings, |writer, placing| {
            writer.number(placing.mesh);
            writer.floats(placing.rows.as_flattened());
        });
        writer.each(&self.lamps, write_lamp);
        writer.each(&self.views, |writer, view| {
            writer.bytes(view.name.as_bytes());
            writer.floats(&view.position);
            writer.floats(&view.toward);
            writer.floats(&view.up);
            writer.floats(&[view.vertical_field]);
        });

        writer.done()
    }

    fn is_whole(&self) -> bool {
        self.materials.iter().all(|material| {
            material
                .textures()
                .all(|texture| (texture as usize) < self.textures.len())
        }) && self
            .meshes
            .iter()
            .all(|mesh| (mesh.material as usize) < self.materials.len() && mesh.is_whole())
            && self
                .placings
                .iter()
                .all(|placing| (placing.mesh as usize) < self.meshes.len())
    }

    pub fn unpacked(bytes: &[u8]) -> Result<Self> {
        let mut reader = Reader::new(Kind::Model, bytes);

        let model = Self {
            textures: reader.each(|reader| {
                let unreadable = reader.unreadable();

                reader.bytes()?.try_into().map_err(|_| unreadable)
            })?,
            materials: reader.each(read_material)?,
            meshes: reader.each(|reader| {
                Ok(Mesh {
                    grid: Grid {
                        centre: reader.floats()?,
                        half: reader.float()?,
                    },
                    corners: reader.bytes()?.to_vec(),
                    indices: reader.numbers()?,
                    material: reader.number()?,
                })
            })?,
            placings: reader.each(|reader| {
                Ok(Placing {
                    mesh: reader.number()?,
                    rows: [reader.floats()?, reader.floats()?, reader.floats()?],
                })
            })?,
            lamps: reader.each(read_lamp)?,
            views: reader.each(|reader| {
                let unreadable = reader.unreadable();
                let name = reader.bytes()?;

                if name.len() > LONGEST_NAME {
                    return Err(unreadable);
                }

                Ok(View {
                    name: String::from_utf8_lossy(name).into_owned(),
                    position: reader.floats()?,
                    toward: reader.floats()?,
                    up: reader.floats()?,
                    vertical_field: reader.float()?,
                })
            })?,
        };

        reader.end()?;

        if model.is_whole() {
            Ok(model)
        } else {
            Err(reader.unreadable())
        }
    }
}

#[cfg(test)]
mod tests {
    use laurus_core::{Corner, Grid};

    use super::{
        Cut, Lamp, Light, Material, Mesh, Model, Placing, RoughnessIn, Surface, Textured, View,
    };

    fn one_of_everything() -> Model {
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
                texture: None,
            },
            relief: Textured {
                factor: 1.0,
                texture: Some(0),
            },
            cut,
            transmission: 0.5,
        };

        Model {
            textures: vec![[7; 32], [8; 32]],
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
            meshes: vec![Mesh {
                grid,
                corners: grid.packed(&corner).repeat(3),
                indices: vec![0, 1, 2],
                material: 1,
            }],
            placings: vec![Placing {
                mesh: 0,
                rows: [
                    [1.0, 0.0, 0.0, 9.0],
                    [0.0, 1.0, 0.0, 8.0],
                    [0.0, 0.0, 1.0, 7.0],
                ],
            }],
            lamps: vec![
                Lamp {
                    light: Light::Sun { lux: [1e5; 3] },
                    position: [0.0; 3],
                    toward: [0.0, -1.0, 0.0],
                },
                Lamp {
                    light: Light::Spot {
                        candela: [10.0; 3],
                        inner: 0.2,
                        outer: 0.4,
                    },
                    position: [1.0; 3],
                    toward: [0.0, -1.0, 0.0],
                },
                Lamp {
                    light: Light::Lamp { candela: [3.0; 3] },
                    position: [2.0; 3],
                    toward: [0.0, -1.0, 0.0],
                },
            ],
            views: vec![View {
                name: "Front".to_owned(),
                position: [0.0; 3],
                toward: [0.0, 0.0, -1.0],
                up: [0.0, 1.0, 0.0],
                vertical_field: 0.8,
            }],
        }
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
    fn a_model_cut_short_anywhere_is_refused() {
        let packed = one_of_everything().packed();

        for length in 0..packed.len() {
            assert!(Model::unpacked(&packed[..length]).is_err(), "{length}");
        }
    }

    #[test]
    fn a_model_that_names_what_it_does_not_hold_is_refused() {
        let naming_wrongly: [fn(&mut Model); 4] = [
            |model| model.meshes[0].indices[2] = 3,
            |model| model.meshes[0].material = 2,
            |model| model.placings[0].mesh = 1,
            |model| model.materials[0].colour.texture = Some(2),
        ];

        for name_wrongly in naming_wrongly {
            let mut model = one_of_everything();

            name_wrongly(&mut model);

            assert!(Model::unpacked(&model.packed()).is_err());
        }
    }
}
