use std::sync::Arc;

use laurus_core::{BYTES_OF_A_CORNER, BYTES_OF_A_HOLD, Grid, Hold};

use crate::{
    error::Result,
    packed::{Reader, Writer},
    rig::{Rig, read_name, read_rows},
    stored::{Kind, Step},
};

pub const STEPS: &[Step] = &[with_every_mesh_in_one_clump];

pub const BYTES_OF_A_NAME: usize = 32;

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
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    pub grid: Grid,
    pub corners: Vec<u8>,
    pub indices: Vec<u32>,
    pub material: u32,
    pub holds: Vec<u8>,
    pub clumps: Vec<Clump>,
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

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    pub textures: Vec<[u8; BYTES_OF_A_NAME]>,
    pub materials: Vec<Material>,
    pub meshes: Vec<Mesh>,
    pub placings: Vec<Placing>,
    pub lamps: Vec<Lamp>,
    pub views: Vec<View>,
    pub rig: Arc<Rig>,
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

fn with_every_mesh_in_one_clump(mut bytes: Vec<u8>) -> Result<Vec<u8>> {
    const NO_MESH_SAYS_ITS_CLUMPS: u32 = 0;

    bytes.extend_from_slice(&NO_MESH_SAYS_ITS_CLUMPS.to_le_bytes());

    Ok(bytes)
}

fn read_clumps(reader: &mut Reader<'_>, meshes: &mut [Mesh]) -> Result<()> {
    let clumps = reader.each(|reader| {
        reader.each(|reader| {
            Ok(Clump {
                corners: reader.number()?,
                indices: reader.number()?,
            })
        })
    })?;

    if clumps.is_empty() {
        return Ok(());
    }

    if clumps.len() != meshes.len() {
        return Err(reader.unreadable());
    }

    for (mesh, clumps) in meshes.iter_mut().zip(clumps) {
        mesh.clumps = clumps;
    }

    Ok(())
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
                indices: own,
            }
        })
    }

    fn is_whole(&self) -> bool {
        let (corners, rest) = self.corners.as_chunks::<BYTES_OF_A_CORNER>();
        let (holds, rest_of_the_holds) = self.holds.as_chunks::<BYTES_OF_A_HOLD>();

        rest.is_empty()
            && rest_of_the_holds.is_empty()
            && (holds.is_empty() || holds.len() == corners.len())
            && !self.clumps.is_empty()
            && self.clumps_are_sound()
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
        let mut writer = Writer::default();

        writer.each(&self.textures, |writer, name| writer.bytes(name));
        writer.each(&self.materials, write_material);
        writer.each(&self.meshes, |writer, mesh| {
            writer.floats(&mesh.grid.centre);
            writer.floats(&[mesh.grid.half]);
            writer.bytes(&mesh.corners);
            writer.numbers(&mesh.indices);
            writer.number(mesh.material);
            writer.bytes(&mesh.holds);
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

        writer.done()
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

    pub(crate) fn is_whole(&self) -> bool {
        let joints: Vec<usize> = self.meshes.iter().map(Mesh::joints).collect();

        self.materials.iter().all(|material| {
            material
                .textures()
                .all(|texture| (texture as usize) < self.textures.len())
        }) && self
            .meshes
            .iter()
            .all(|mesh| (mesh.material as usize) < self.materials.len() && mesh.is_whole())
            && self.placings.iter().all(|placing| {
                (placing.mesh as usize) < self.meshes.len() && self.is_followed(placing, &joints)
            })
            && self.lamps.iter().all(|lamp| {
                lamp.joint
                    .is_none_or(|joint| (joint as usize) < self.rig.joints.len())
            })
            && self.rig.is_whole()
    }

    pub fn unpacked(bytes: &[u8]) -> Result<Self> {
        let mut reader = Reader::new(Kind::Model, bytes);

        let mut model = Self {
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
                    holds: reader.bytes()?.to_vec(),
                    clumps: Vec::new(),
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
            rig: Arc::new(Rig::read(&mut reader)?),
        };

        read_clumps(&mut reader, &mut model.meshes)?;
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
    use std::sync::Arc;

    use laurus_core::{BYTES_OF_A_CORNER, BYTES_OF_A_HOLD, Corner, Grid, Hold};

    use super::{
        Clump, Cut, Follows, Inside, Lamp, Light, Material, Mesh, Model, OneClump, Placing,
        RoughnessIn, STEPS, Surface, Textured, View,
    };
    use crate::rig::{Between, Clip, Joint, Keys, Rig, Skin, Track};

    const STRAIGHT: [[f32; 4]; 3] = [
        [1.0, 0.0, 0.0, 9.0],
        [0.0, 1.0, 0.0, 8.0],
        [0.0, 0.0, 1.0, 7.0],
    ];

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
            }],
        }
    }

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
            index: 1.33,
            inside: Inside::Filled {
                left: [0.2, 0.5, 0.9],
                after_metres: 3.0,
            },
            lets_through: 0.25,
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
            }],
            placings: [Follows::Nothing, Follows::Joint(1), Follows::Skin(0)]
                .map(|follows| Placing {
                    mesh: 0,
                    rows: STRAIGHT,
                    follows,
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
    fn each_clump_comes_with_its_own_corners_and_holds_and_counts_from_the_first_of_them() {
        let model = one_of_everything();
        let mesh = &model.meshes[0];
        let clumps: Vec<OneClump<'_>> = mesh.each_clump().collect();

        assert_eq!(clumps.len(), CLUMPS.len());
        assert_eq!(clumps[0].indices, [0, 1, 2]);
        assert_eq!(clumps[1].indices, [0, 1, 2, 1, 2, 3]);
        assert_eq!(clumps[1].corners, &mesh.corners[3 * BYTES_OF_A_CORNER..]);
        assert_eq!(clumps[1].holds, &mesh.holds[3 * BYTES_OF_A_HOLD..]);
    }

    #[test]
    fn a_model_stored_before_meshes_had_clumps_comes_back_with_each_in_one() {
        let model = one_of_everything();
        let mut older = model.packed();

        let bytes_of_the_clumps = 4 + 4 + CLUMPS.len() * 8;

        older.truncate(older.len() - bytes_of_the_clumps);

        assert!(Model::unpacked(&older).is_err());

        let stepped = STEPS
            .iter()
            .try_fold(older, |bytes, step| step(bytes))
            .expect("a newer shape");
        let back = Model::unpacked(&stepped).expect("a model in one clump");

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
    fn a_model_that_names_what_it_does_not_hold_is_refused() {
        let naming_wrongly: [fn(&mut Model); 16] = [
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
            |model| model.materials[0].colour.texture = Some(2),
            |model| model.meshes[0].holds.truncate(32),
            |model| model.meshes[0].holds.clear(),
            |model| model.placings[1].follows = Follows::Joint(2),
            |model| model.placings[2].follows = Follows::Skin(1),
            |model| model.lamps[0].joint = Some(2),
            |model| Arc::make_mut(&mut model.rig).skins[0].joints.truncate(1),
        ];

        for name_wrongly in naming_wrongly {
            let mut model = one_of_everything();

            name_wrongly(&mut model);

            assert!(Model::unpacked(&model.packed()).is_err());
        }
    }
}
