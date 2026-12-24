pub mod data;
pub mod document;
pub mod folded;
mod instanced;
mod laying;
mod moving;
mod pointed;
mod seeping;
mod shape;
pub mod squeezed;
mod varied;

use std::{
    collections::{BTreeMap, BTreeSet},
    fs, iter,
    path::{Path, PathBuf},
    sync::Arc,
    time::UNIX_EPOCH,
};

use glam::{Affine3A, Mat4, Quat, Vec3};
use laurus_core::{Coding, Edge, Edges, Filter, Sampling, span};
use rayon::prelude::*;

use self::{
    data::{Data, Source, json_of},
    document::{
        AlphaMode, Document, FILTERED_TO_THE_NEAREST, INDEX_OF_GLASS, LightKind, Node, NodeLight,
        Specular, TextureExtensions, TextureInfo, TextureSampler, Volume, WRAPPED_BY_HOLDING,
        WRAPPED_BY_MIRRORING, WRAPPED_BY_REPEATING,
    },
    instanced::Instancer,
    laying::{Laying, Layings},
    moving::{Rigged, Shining},
    pointed::Moved,
    seeping::Scatters,
    varied::{Asked, Dressed, Varied},
};
use crate::{
    error::{Error, Part, Result, Unsupported},
    files,
    folder::{Folder, INLINE},
    library::{Cooked, Library},
    model::{
        BYTES_OF_A_NAME, Cut, Edged, Follows, Inside, Lamp, Light, Material, Mesh, Model, Placing,
        Reflects, RoughnessIn, Seeping, Sheen, Stuff, Surface, Textured, View,
        pages::{Begun, HowFar},
    },
    plain::Plain,
    rig::{name_short_enough_to_keep, rows_of},
    texture::{Bumps, FinishTimes, Over, Role},
    tidied::{Rough, Tidied},
};

const READ_EXTENSIONS: [&str; 22] = [
    "EXT_mesh_gpu_instancing",
    "EXT_meshopt_compression",
    "EXT_texture_webp",
    "KHR_animation_pointer",
    "KHR_draco_mesh_compression",
    "KHR_lights_punctual",
    "KHR_materials_diffuse_transmission",
    "KHR_materials_emissive_strength",
    "KHR_materials_ior",
    "KHR_materials_pbrSpecularGlossiness",
    "KHR_materials_sheen",
    "KHR_materials_specular",
    "KHR_materials_transmission",
    "KHR_materials_unlit",
    "KHR_materials_variants",
    "KHR_materials_volume",
    "KHR_materials_volume_scatter",
    "KHR_mesh_quantization",
    "KHR_meshopt_compression",
    "KHR_texture_basisu",
    "KHR_texture_transform",
    "MSFT_texture_dds",
];
const LEAST_INDEX: f32 = 1.0;
const MOST_INDEX: f32 = 4.0;
const LEAST_FIELD: f32 = 0.01;
const MOST_FIELD: f32 = 3.0;
const WITHOUT_END: f32 = 0.0;
const MOST_TIMES_REFLECTED: f32 = 1e4;
const SURELY_ABOVE_WHERE_IT_IS_CUT: f32 = 1.0 / 512.0;

struct Kept {
    place: u32,
    coding: Coding,
    least_alpha: u8,
    metalness: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct OfAnImage {
    image: usize,
    role: Role,
    over: Option<(usize, Bumps)>,
}

struct Pictures {
    names: Vec<[u8; BYTES_OF_A_NAME]>,
    edged: Vec<Edged>,
    kept: BTreeMap<(OfAnImage, Sampling), Kept>,
}

struct Stands {
    rows: [[f32; 4]; 3],
    joint: Option<u32>,
}

struct Placed<'a> {
    index: usize,
    node: &'a Node,
    under: Option<usize>,
    own: Affine3A,
    transform: Affine3A,
}

fn cut_below(alpha: f32) -> u8 {
    (alpha.clamp(0.0, 1.0) * 255.0).ceil().max(1.0) as u8
}

fn colour_role(material: &document::Material) -> Role {
    match material.alpha_mode {
        AlphaMode::Opaque | AlphaMode::Blend => Role::Colour,

        AlphaMode::Mask => Role::CutColour {
            below: cut_below(material.alpha_cutoff),
        },
    }
}

fn surface_of(material: &document::Material) -> Option<(TextureInfo, Role, FinishTimes)> {
    let metal = &material.pbr_metallic_roughness;

    match &material.extensions.specular_glossiness {
        Some(gloss) => gloss.specular_glossiness_texture.map(|texture| {
            (
                texture,
                Role::Colour,
                FinishTimes::Gloss(gloss.glossiness_factor),
            )
        }),

        None => metal.metallic_roughness_texture.map(|texture| {
            (
                texture,
                Role::RoughnessAndMetalness,
                FinishTimes::Roughness(metal.roughness_factor),
            )
        }),
    }
}

fn images_beside_the_surface(
    material: &document::Material,
) -> impl Iterator<Item = (TextureInfo, Role)> {
    let colour = match &material.extensions.specular_glossiness {
        Some(gloss) => gloss.diffuse_texture,
        None => material.pbr_metallic_roughness.base_color_texture,
    };

    [
        colour.map(|texture| (texture, colour_role(material))),
        material
            .emissive_texture
            .map(|texture| (texture, Role::Colour)),
        material
            .normal_texture
            .map(|texture| (texture, Role::Normal)),
        material
            .extensions
            .specular
            .specular_texture
            .map(|texture| (texture, Role::Colour)),
        material
            .extensions
            .specular
            .specular_color_texture
            .map(|texture| (texture, Role::Colour)),
    ]
    .into_iter()
    .chain(
        material
            .extensions
            .textures_of_the_sheen()
            .map(|texture| texture.map(|texture| (texture, Role::Colour))),
    )
    .chain([Scatters::of(&material.extensions)
        .and_then(|seeps| seeps.texture_of_the_share)
        .map(|texture| (texture, Role::Colour))])
    .flatten()
}

fn image_of(document: &Document, texture: TextureInfo) -> Result<usize> {
    let held = document.textures.get(texture.index).ok_or(Error::Missing {
        part: Part::Texture,
        index: texture.index,
    })?;

    let TextureExtensions { dds, ktx2, webp } = &held.extensions;

    [dds, ktx2, webp]
        .into_iter()
        .flatten()
        .find_map(|other| other.source)
        .or(held.source)
        .ok_or(Error::Missing {
            part: Part::Image,
            index: texture.index,
        })
}

fn edge_of(wrapped: u32) -> Result<Edge> {
    match wrapped {
        WRAPPED_BY_REPEATING => Ok(Edge::Repeated),
        WRAPPED_BY_HOLDING => Ok(Edge::Held),
        WRAPPED_BY_MIRRORING => Ok(Edge::Mirrored),
        other => Err(Error::Unsupported(Unsupported::Wrap(other))),
    }
}

const fn filter_of(magnified: Option<u32>) -> Filter {
    match magnified {
        Some(FILTERED_TO_THE_NEAREST) => Filter::Nearest,
        _ => Filter::Smooth,
    }
}

fn sampling_of(document: &Document, texture: TextureInfo) -> Result<Sampling> {
    let Some(index) = document
        .textures
        .get(texture.index)
        .and_then(|held| held.sampler)
    else {
        return Ok(Sampling::SMOOTH_AND_REPEATED);
    };
    let TextureSampler {
        across,
        down,
        magnified,
    } = document.samplers.get(index).ok_or(Error::Missing {
        part: Part::TextureSampler,
        index,
    })?;

    Ok(Sampling {
        edges: Edges {
            across: edge_of(*across)?,
            down: edge_of(*down)?,
        },
        filter: filter_of(*magnified),
    })
}

fn drawn_as(
    document: &Document,
    texture: TextureInfo,
    role: Role,
) -> Result<(OfAnImage, Sampling)> {
    let of = OfAnImage {
        image: image_of(document, texture)?,
        role,
        over: None,
    };

    Ok((of, sampling_of(document, texture)?))
}

fn surface_drawn_as(
    document: &Document,
    material: &document::Material,
) -> Result<Option<(OfAnImage, Sampling)>> {
    let Some((texture, role, times)) = surface_of(material) else {
        return Ok(None);
    };

    let (of, sampling) = drawn_as(document, texture, role)?;

    let over = match material.normal_texture {
        Some(relief)
            if Laying::of(&relief) == Laying::of(&texture)
                && sampling_of(document, relief)? == sampling =>
        {
            Bumps::that_stand_out(relief.scale, times)
                .map(|bumps| image_of(document, relief).map(|image| (image, bumps)))
                .transpose()?
        }

        _ => None,
    };

    Ok(Some((OfAnImage { over, ..of }, sampling)))
}

fn images_of(
    document: &Document,
    material: &document::Material,
) -> Result<Vec<(OfAnImage, Sampling)>> {
    images_beside_the_surface(material)
        .map(|(texture, role)| drawn_as(document, texture, role))
        .chain(surface_drawn_as(document, material).transpose())
        .collect()
}

fn bytes_of_image(data: &Data<'_>, folder: &Folder, index: usize) -> Result<Vec<u8>> {
    let missing = || Error::Missing {
        part: Part::Image,
        index,
    };
    let image = data.document.images.get(index).ok_or_else(missing)?;

    match (&image.uri, image.buffer_view) {
        (Some(link), _) => folder.fetched(link),
        (None, Some(view)) => data.view(view).map(|(bytes, _)| bytes.to_vec()),
        (None, None) => Err(missing()),
    }
}

impl Pictures {
    fn cooked(data: &Data<'_>, folder: &Folder, library: &Library) -> Result<Self> {
        let asked: BTreeSet<_> = data
            .document
            .materials
            .iter()
            .map(|material| images_of(data.document, material))
            .collect::<Result<Vec<_>>>()?
            .into_iter()
            .flatten()
            .collect();

        let wanted: BTreeSet<OfAnImage> = asked.iter().map(|(of, _)| *of).collect();

        let wanted: Vec<_> = wanted.into_iter().collect();
        let cooked = wanted
            .par_iter()
            .with_max_len(1)
            .map_init(
                || span("cook a picture"),
                |_, OfAnImage { image, role, over }| {
                    let bytes = bytes_of_image(data, folder, *image)?;
                    let relief = over
                        .map(|(relief, bumps)| {
                            bytes_of_image(data, folder, relief).map(|bytes| (bytes, bumps))
                        })
                        .transpose()?;

                    let over = relief.as_ref().map(|(relief, bumps)| Over {
                        relief,
                        bumps: *bumps,
                    });
                    let Cooked { name, it, .. } = library.texture_from(&bytes, *role, over)?;

                    let least_alpha = match role {
                        Role::Colour | Role::CutColour { .. } => it.least_alpha(),
                        Role::Normal | Role::RoughnessAndMetalness | Role::Occlusion => u8::MAX,
                    };

                    let metalness = match role {
                        Role::RoughnessAndMetalness => it.metalness(),

                        Role::Colour | Role::CutColour { .. } | Role::Normal | Role::Occlusion => {
                            0.0
                        }
                    };

                    Ok((name, it.coding, least_alpha, metalness))
                },
            )
            .collect::<Result<Vec<_>>>()?;

        let mut names = Vec::new();
        let mut places = BTreeMap::new();

        let cooked: BTreeMap<_, _> = wanted
            .into_iter()
            .zip(cooked)
            .map(|(asked, (name, coding, least_alpha, metalness))| {
                let place = *places.entry(name).or_insert_with(|| {
                    names.push(name);

                    names.len() as u32 - 1
                });

                (asked, (place, coding, least_alpha, metalness))
            })
            .collect();

        let mut edged = Vec::new();
        let mut kept = BTreeMap::new();

        for (of, sampling) in asked {
            let (texture, coding, least_alpha, metalness) = cooked[&of];

            let place = if sampling == Sampling::SMOOTH_AND_REPEATED {
                texture
            } else {
                let asked = Edged { texture, sampling };

                let at = edged.iter().position(|held| *held == asked);
                let at = at.unwrap_or_else(|| {
                    edged.push(asked);

                    edged.len() - 1
                });

                (names.len() + at) as u32
            };

            kept.insert(
                (of, sampling),
                Kept {
                    place,
                    coding,
                    least_alpha,
                    metalness,
                },
            );
        }

        Ok(Self { names, edged, kept })
    }

    fn of(
        &self,
        document: &Document,
        texture: Option<TextureInfo>,
        role: Role,
    ) -> Result<Option<&Kept>> {
        let Some(texture) = texture else {
            return Ok(None);
        };

        Ok(self.kept.get(&drawn_as(document, texture, role)?))
    }

    fn of_the_surface(
        &self,
        document: &Document,
        material: &document::Material,
    ) -> Result<Option<&Kept>> {
        let drawn = surface_drawn_as(document, material)?;

        Ok(drawn.and_then(|drawn| self.kept.get(&drawn)))
    }
}

fn cut_of(mode: AlphaMode, cutoff: f32, least_alpha: f32) -> Cut {
    let cutoff = cutoff.clamp(0.0, 1.0);

    match mode {
        AlphaMode::Opaque => Cut::Nothing,
        AlphaMode::Mask if least_alpha >= cutoff + SURELY_ABOVE_WHERE_IT_IS_CUT => Cut::Nothing,
        AlphaMode::Mask => Cut::Below(cutoff),
        AlphaMode::Blend if least_alpha >= 1.0 => Cut::Nothing,
        AlphaMode::Blend => Cut::ByChance,
    }
}

fn index_of(asked: f32) -> f32 {
    if (LEAST_INDEX..=MOST_INDEX).contains(&asked) {
        asked
    } else if asked > MOST_INDEX || asked == WITHOUT_END {
        MOST_INDEX
    } else {
        INDEX_OF_GLASS
    }
}

fn reflected_by(index: f32) -> f32 {
    if index == WITHOUT_END || index.is_infinite() {
        return 1.0;
    }

    let root = (index - 1.0) / (index + 1.0);

    root * root
}

fn reflects_of(
    material: &document::Material,
    mut place: impl FnMut(Option<TextureInfo>) -> Result<Option<u32>>,
) -> Result<Reflects> {
    let Specular {
        specular_factor,
        specular_texture,
        specular_color_factor,
        specular_color_texture,
    } = &material.extensions.specular;

    let asked = material.extensions.bending.ior;
    let index = index_of(asked);

    let past_the_most = if index == MOST_INDEX {
        reflected_by(asked) / reflected_by(index)
    } else {
        1.0
    };

    Ok(Reflects {
        strength: Textured {
            factor: specular_factor.clamp(0.0, 1.0),
            texture: place(*specular_texture)?,
        },
        colour: Textured {
            factor: specular_color_factor
                .map(|part| (part * past_the_most).clamp(0.0, MOST_TIMES_REFLECTED)),
            texture: place(*specular_color_texture)?,
        },
    })
}

fn sheen_of(
    material: &document::Material,
    layings: &Layings,
    mut place: impl FnMut(Option<TextureInfo>) -> Result<Option<u32>>,
) -> Result<Option<Sheen>> {
    let asked = &material.extensions.sheen;
    let colour = asked.sheen_color_factor.map(|part| part.clamp(0.0, 1.0));
    let [colour_set, roughness_set] = layings.sets_of_the_sheen;

    if asked.gives_nothing() {
        return Ok(None);
    }

    Ok(Some(Sheen {
        colour: Textured {
            factor: colour,
            texture: place(asked.sheen_color_texture)?,
        },
        colour_set,
        roughness: Textured {
            factor: asked.sheen_roughness_factor.clamp(0.0, 1.0),
            texture: place(asked.sheen_roughness_texture)?,
        },
        roughness_set,
    }))
}

fn inside_of(volume: &Volume) -> Inside {
    let after_metres = volume.attenuation_distance;

    if volume.thickness_factor <= 0.0 {
        return Inside::Nothing;
    }

    if !after_metres.is_finite() || after_metres <= 0.0 {
        return Inside::Filled {
            left: [1.0; 3],
            after_metres: 1.0,
        };
    }

    Inside::Filled {
        left: volume.attenuation_color.map(|part| part.clamp(0.0, 1.0)),
        after_metres,
    }
}

fn said_to_be(
    document: &Document,
    pictures: &Pictures,
    material: &document::Material,
) -> Result<Option<Stuff>> {
    if let Some(named) = material.name.as_deref().and_then(Stuff::named_in) {
        return Ok(Some(named));
    }

    if material.extensions.specular_glossiness.is_some() {
        return Ok(None);
    }

    let metal = &material.pbr_metallic_roughness;
    let texture = pictures.of_the_surface(document, material)?;

    Ok(texture.and_then(|kept| Stuff::metal_by(metal.metallic_factor, kept.metalness)))
}

fn material_of(
    document: &Document,
    pictures: &Pictures,
    material: &document::Material,
    least_tint: f32,
    may_be_cut: bool,
) -> Result<Material> {
    let place = |texture, role| {
        pictures
            .of(document, texture, role)
            .map(|kept| kept.map(|kept| kept.place))
    };
    let role = colour_role(material);
    let surface = pictures.of_the_surface(document, material)?;

    let (colour, surface) = match &material.extensions.specular_glossiness {
        Some(gloss) => (
            Textured {
                factor: gloss.diffuse_factor,
                texture: place(gloss.diffuse_texture, role)?,
            },
            Surface::SpecularAndGloss {
                specular: gloss.specular_factor,
                gloss: gloss.glossiness_factor,
                texture: surface.map(|kept| kept.place),
            },
        ),

        None => {
            let metal = &material.pbr_metallic_roughness;
            let texture = surface.map(|kept| {
                let within = match kept.coding {
                    Coding::TwoChannelBlocks => RoughnessIn::Red,
                    _ => RoughnessIn::Green,
                };

                (kept.place, within)
            });

            (
                Textured {
                    factor: metal.base_color_factor,
                    texture: place(metal.base_color_texture, role)?,
                },
                Surface::MetalAndRoughness {
                    metalness: metal.metallic_factor,
                    roughness: metal.roughness_factor,
                    texture,
                },
            )
        }
    };
    let scatters = Scatters::of(&material.extensions);

    let colour = Textured {
        factor: scatters
            .as_ref()
            .filter(|_| colour.texture.is_none())
            .map_or(colour.factor, |seeps| seeps.colours(colour.factor)),
        ..colour
    };
    let strength = material.extensions.emissive_strength.emissive_strength;
    let colour_texture = match &material.extensions.specular_glossiness {
        Some(gloss) => gloss.diffuse_texture,
        None => material.pbr_metallic_roughness.base_color_texture,
    };
    let layings = Layings::of(material);
    let least_alpha = pictures
        .of(document, colour_texture, role)?
        .map_or(u8::MAX, |kept| kept.least_alpha);

    Ok(Material {
        colour,
        surface,
        glow: Textured {
            factor: material.emissive_factor.map(|part| part * strength),
            texture: place(material.emissive_texture, Role::Colour)?,
        },
        relief: Textured {
            factor: material.normal_texture.map_or(1.0, |texture| texture.scale),
            texture: place(material.normal_texture, Role::Normal)?,
        },
        cut: cut_of(
            material.alpha_mode,
            material.alpha_cutoff,
            if may_be_cut {
                0.0
            } else {
                f32::from(least_alpha) / 255.0 * colour.factor[3] * least_tint
            },
        ),
        transmission: material
            .extensions
            .transmission
            .transmission_factor
            .clamp(0.0, 1.0),
        index: index_of(material.extensions.bending.ior),
        inside: inside_of(&material.extensions.volume),
        lets_through: if scatters.is_some() {
            0.0
        } else {
            material
                .extensions
                .diffuse_transmission
                .diffuse_transmission_factor
                .clamp(0.0, 1.0)
        },
        reflects: reflects_of(material, |texture| place(texture, Role::Colour))?,
        sets: layings.sets,
        said_to_be: said_to_be(document, pictures, material)?,
        sheen: sheen_of(material, &layings, |texture| place(texture, Role::Colour))?,
        seeps: scatters
            .map(|seeps| {
                Ok(Seeping {
                    metres: seeps.metres,
                    share: Textured {
                        factor: seeps.share,
                        texture: place(seeps.texture_of_the_share, Role::Colour)?,
                    },
                    share_set: layings.set_of_what_seeps,
                    forward: seeps.forward,
                })
            })
            .transpose()?,
    })
}

fn slots_of(document: &Document) -> Vec<String> {
    let on_one_line = |name: &str| {
        let name: String = name
            .chars()
            .map(|letter| if letter.is_control() { ' ' } else { letter })
            .collect();

        name_short_enough_to_keep(name.trim())
    };
    let unnamed = iter::once(String::new());

    document
        .materials
        .iter()
        .map(|material| {
            material
                .name
                .as_deref()
                .map(on_one_line)
                .unwrap_or_default()
        })
        .chain(unnamed)
        .collect()
}

fn least_tints(data: &Data<'_>) -> Result<Vec<f32>> {
    let materials = &data.document.materials;
    let mut least = vec![1.0_f32; materials.len() + 1];

    for primitive in data
        .document
        .meshes
        .iter()
        .flat_map(|mesh| &mesh.primitives)
    {
        let worn_in_variants = primitive
            .extensions
            .variants
            .mappings
            .iter()
            .map(|mapping| mapping.material);

        for index in primitive.material.into_iter().chain(worn_in_variants) {
            if let Some(material) = materials.get(index)
                && material.alpha_mode != AlphaMode::Opaque
            {
                least[index] = least[index].min(shape::least_alpha_of(data, primitive)?);
            }
        }
    }

    Ok(least)
}

fn transform_of(node: &Node) -> Affine3A {
    node.matrix.map_or_else(
        || {
            Affine3A::from_scale_rotation_translation(
                node.scale.map_or(Vec3::ONE, Vec3::from),
                node.rotation.map_or(Quat::IDENTITY, |turned| {
                    Quat::from_array(turned).normalize()
                }),
                node.translation.map_or(Vec3::ZERO, Vec3::from),
            )
        },
        |columns| Affine3A::from_mat4(Mat4::from_cols_array(&columns)),
    )
}

fn placed(document: &Document) -> Result<Vec<Placed<'_>>> {
    let roots = match document.scene_shown() {
        Some(scene) => scene.nodes.clone(),

        None if document.scenes.is_empty() => {
            let children: BTreeSet<usize> = document
                .nodes
                .iter()
                .flat_map(|node| node.children.iter().copied())
                .collect();

            (0..document.nodes.len())
                .filter(|index| !children.contains(index))
                .collect()
        }

        None => {
            return Err(Error::Missing {
                part: Part::Scene,
                index: document.scene.unwrap_or(0),
            });
        }
    };

    let mut seen = vec![false; document.nodes.len()];
    let mut placed = Vec::with_capacity(document.nodes.len());
    let mut waiting: Vec<(usize, Option<usize>, Affine3A)> = roots
        .into_iter()
        .rev()
        .map(|root| (root, None, Affine3A::IDENTITY))
        .collect();

    while let Some((index, under, above)) = waiting.pop() {
        let node = document.nodes.get(index).ok_or(Error::Missing {
            part: Part::Node,
            index,
        })?;

        if std::mem::replace(&mut seen[index], true) {
            return Err(Error::TangledNodes { node: index });
        }

        let own = transform_of(node);
        let transform = above * own;

        if !transform.is_finite() {
            return Err(Error::NotFinite {
                part: Part::Node,
                index,
            });
        }

        waiting.extend(
            node.children
                .iter()
                .rev()
                .map(|child| (*child, Some(placed.len()), transform)),
        );
        placed.push(Placed {
            index,
            node,
            under,
            own,
            transform,
        });
    }

    Ok(placed)
}

fn lamp_of(
    document: &Document,
    placed: &Placed<'_>,
    joint: Option<u32>,
    moved: &Moved,
) -> Result<Option<(Lamp, Shining)>> {
    let Some(NodeLight { light: index }) = placed.node.extensions.light else {
        return Ok(None);
    };
    let light = document
        .extensions
        .lights
        .lights
        .get(index)
        .ok_or(Error::Missing {
            part: Part::Light,
            index,
        })?;
    let angles = [light.spot.inner_cone_angle, light.spot.outer_cone_angle];

    if !angles.iter().all(|angle| angle.is_finite()) {
        return Err(Error::NotFinite {
            part: Part::Light,
            index,
        });
    }

    let strength = light.color.map(|part| part * light.intensity);

    let gives_nothing = strength.iter().all(|part| *part <= 0.0) && !moved.lights.contains(&index);

    if strength.iter().any(|part| !part.is_finite()) || gives_nothing {
        return Ok(None);
    }

    let lamp = Lamp {
        light: match light.kind {
            LightKind::Directional => Light::Sun { lux: strength },
            LightKind::Point => Light::Lamp { candela: strength },

            LightKind::Spot => Light::Spot {
                candela: strength,
                inner: light.spot.inner_cone_angle,
                outer: light.spot.outer_cone_angle,
            },
        },
        position: placed.transform.translation.into(),
        toward: placed
            .transform
            .transform_vector3(Vec3::NEG_Z)
            .normalize_or(Vec3::NEG_Y)
            .into(),
        joint,
    };

    Ok(Some((
        lamp,
        Shining {
            light: index,
            joint,
        },
    )))
}

fn view_of(document: &Document, placed: &Placed<'_>) -> Result<Option<View>> {
    let Some(index) = placed.node.camera else {
        return Ok(None);
    };
    let camera = document.cameras.get(index).ok_or(Error::Missing {
        part: Part::Camera,
        index,
    })?;
    let Some(perspective) = &camera.perspective else {
        return Ok(None);
    };
    let turned = |along: Vec3| {
        placed
            .transform
            .transform_vector3(along)
            .normalize_or(along)
            .into()
    };

    Ok(Some(View {
        name: placed
            .node
            .name
            .as_ref()
            .or(camera.name.as_ref())
            .map_or_else(String::new, |name| name_short_enough_to_keep(name)),
        position: placed.transform.translation.into(),
        toward: turned(Vec3::NEG_Z),
        up: turned(Vec3::Y),
        vertical_field: perspective.yfov.clamp(LEAST_FIELD, MOST_FIELD),
    }))
}

fn stands_of(
    placed: &Placed<'_>,
    instances: &[Affine3A],
    rigged: &mut Rigged,
    joint: Option<u32>,
) -> Result<Vec<Stands>> {
    instances
        .iter()
        .map(|own| {
            let stands = placed.transform * *own;

            if stands.is_finite() {
                Ok(Stands {
                    rows: rows_of(&stands),
                    joint: rigged.joins(joint, own),
                })
            } else {
                Err(Error::NotFinite {
                    part: Part::Node,
                    index: placed.index,
                })
            }
        })
        .collect()
}

fn made(
    document: &Document,
    folder: &Folder,
    data: &Data<'_>,
    library: &Library,
) -> Result<(Model, Tidied)> {
    let moved = Moved::within(document)?;
    let pictures = Pictures::cooked(data, folder, library)?;
    let plain = document::Material::default();

    let materials = document
        .materials
        .iter()
        .chain([&plain])
        .zip(least_tints(data)?)
        .enumerate()
        .map(|(index, (material, least_tint))| {
            let may_be_cut = moved.may_be_cut(index);
            let made = material_of(document, &pictures, material, least_tint, may_be_cut);

            made.and_then(|material| {
                material
                    .is_finite()
                    .then_some(material)
                    .ok_or(Error::NotFinite {
                        part: Part::Material,
                        index,
                    })
            })
        })
        .collect::<Result<Vec<_>>>()?;

    let layings: Vec<Layings> = document
        .materials
        .iter()
        .chain([&plain])
        .map(Layings::of)
        .collect();
    let alpha_modes: Vec<AlphaMode> = document
        .materials
        .iter()
        .chain([&plain])
        .map(|material| material.alpha_mode)
        .collect();

    let dressed = Dressed {
        materials: &materials,
        layings: &layings,
        alpha_modes: &alpha_modes,
    };

    let mut first_of = Vec::with_capacity(document.meshes.len());
    let mut asked = Vec::new();

    for (index, mesh) in document.meshes.iter().enumerate() {
        first_of.push(asked.len());

        if mesh
            .primitives
            .iter()
            .any(|primitive| primitive.targets.len() != mesh.morphs())
        {
            return Err(Error::UnevenMesh { mesh: index });
        }

        for primitive in &mesh.primitives {
            let material = primitive.material.unwrap_or(document.materials.len());

            if material >= materials.len() {
                return Err(Error::Missing {
                    part: Part::Material,
                    index: material,
                });
            }

            asked.push(Asked {
                mesh: index,
                primitive,
                material: material as u32,
                stands_in: false,
            });
        }
    }

    let mut varied = Varied::default();

    for base in 0..asked.len() {
        varied.asks(document, &dressed, base, &mut asked)?;
    }

    let found_solid = document
        .materials
        .iter()
        .zip(&materials)
        .filter(|(written, made)| {
            written.alpha_mode != AlphaMode::Opaque && made.cut == Cut::Nothing
        })
        .count() as u64;

    let tidied = asked
        .par_iter()
        .map_init(
            || span("tidy meshes"),
            |_, asked| {
                let Asked {
                    mesh,
                    primitive,
                    material,
                    ..
                } = asked;

                let rough = Rough {
                    spots: document.spots_of(*mesh),
                    ..shape::rough_of(data, *mesh, primitive, &dressed.dressing(*material))?
                };

                Ok(rough.tidied(&materials[*material as usize], *material))
            },
        )
        .collect::<Result<Vec<_>>>()?;

    let report = Tidied {
        found_solid,
        ..tidied.iter().map(|(_, report)| *report).sum()
    };

    let mut meshes = Vec::with_capacity(tidied.len());
    let mut alternates = Vec::new();

    let numbers: Vec<[Option<usize>; 2]> = tidied
        .into_iter()
        .zip(&asked)
        .map(|((mesh, _), asked)| {
            let Some(mesh) = mesh else {
                return [None; 2];
            };

            if asked.stands_in {
                alternates.push(mesh);

                [None, Some(alternates.len() - 1)]
            } else {
                meshes.push(mesh);

                [Some(meshes.len() - 1), None]
            }
        })
        .collect();
    let variants = varied.variants(document, &numbers);

    let mut model = Model {
        textures: pictures.names,
        edged: pictures.edged,
        materials,
        slots: slots_of(document),
        meshes,
        variants,
        alternates,
        ..Model::default()
    };

    let placed = placed(document)?;
    let mut rigged = Rigged::of(data, &placed)?;
    let mut instancer = Instancer::default();
    let mut shining = Vec::new();

    for (number, placed) in (0..).zip(&placed) {
        let joint = rigged.joint(number);

        if let Some(index) = placed.node.mesh {
            let mesh = document.meshes.get(index).ok_or(Error::Missing {
                part: Part::Mesh,
                index,
            })?;
            let first = first_of[index];

            let stands = match &placed.node.extensions.instancing {
                None => None,

                Some(instancing) => {
                    instancer.instances_of(data, placed.index, instancing, mesh.primitives.len())?
                }
            }
            .map_or_else(
                || {
                    Ok(vec![Stands {
                        rows: rows_of(&placed.transform),
                        joint,
                    }])
                },
                |instances| stands_of(placed, &instances, &mut rigged, joint),
            )?;

            let own: Vec<usize> = numbers[first..first + mesh.primitives.len()]
                .iter()
                .filter_map(|[mesh, _]| *mesh)
                .collect();
            let morphs = rigged.morphs_of(placed.index);

            if let (Some(morphs), Some(skin)) = (morphs, placed.node.skin) {
                let own: Vec<&Mesh> = own.iter().map(|mesh| &model.meshes[*mesh]).collect();

                rigged.morphs_go_with_what_pulls_them(morphs, skin, &own);
            }

            for mesh in own {
                let held_by = model.meshes[mesh].joints();
                let skin = placed.node.skin.filter(|_| held_by > 0);

                let morphs = morphs.filter(|_| !model.meshes[mesh].morphs.is_empty());
                let mesh = mesh as u32;

                if let Some(skin) = skin {
                    rigged.holds(index, skin, held_by)?;
                    model.placings.push(Placing {
                        mesh,
                        rows: rigged.rows_at_rest(skin),
                        follows: Follows::Skin(skin as u32),
                        morphs,
                    });

                    continue;
                }

                model
                    .placings
                    .extend(stands.iter().map(|Stands { rows, joint }| Placing {
                        mesh,
                        rows: *rows,
                        follows: joint.map_or(Follows::Nothing, Follows::Joint),
                        morphs,
                    }));
            }
        }

        if let Some((lamp, shines)) = lamp_of(document, placed, joint, &moved)? {
            model.lamps.push(lamp);
            shining.push(shines);
        }

        model.views.extend(view_of(document, placed)?);
    }

    rigged.is_turned_by(data, &moved, &shining)?;
    model.rig = Arc::new(rigged.rig);

    let model = model.in_hierarchies();
    let every_mesh = model.meshes.iter().chain(&model.alternates);
    let report = every_mesh.fold(report, |report, mesh| Tidied {
        clusters: report.clusters + mesh.hierarchy.clusters.len() as u64,
        at_the_coarsest: report.at_the_coarsest + mesh.hierarchy.triangles_at_the_coarsest(),
        ..report
    });

    Ok((model, report))
}

fn stamp_of(folder: &Folder, link: &str) -> Vec<u8> {
    let mut stamp = link.as_bytes().to_vec();

    if let Some(held) = folder
        .inside(link)
        .ok()
        .and_then(|path| fs::metadata(path).ok())
    {
        let changed = held
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |since| since.as_nanos());

        stamp.extend_from_slice(&held.len().to_le_bytes());
        stamp.extend_from_slice(&changed.to_le_bytes());
    }

    stamp
}

fn document_in(json: &[u8], path: &Path) -> Result<Document> {
    serde_json::from_slice(json).map_err(|source| Error::NotGltf {
        path: path.to_owned(),
        source: Box::new(source),
    })
}

fn links_in(document: &Document) -> impl Iterator<Item = &str> {
    let of_buffers = document
        .buffers
        .iter()
        .filter_map(|buffer| buffer.uri.as_deref());
    let of_images = document
        .images
        .iter()
        .filter_map(|image| image.uri.as_deref());

    of_buffers
        .chain(of_images)
        .filter(|link| !link.starts_with(INLINE))
}

pub fn links_of(path: &Path) -> Result<Vec<PathBuf>> {
    let folder = Folder::holding(path);
    let document = document_in(&json_of(path)?, path)?;

    links_in(&document)
        .map(|link| folder.inside(link))
        .collect()
}

struct Sourced {
    folder: Folder,
    json: Vec<u8>,
    inside: Vec<u8>,
    document: Document,
    stamps: Vec<Vec<u8>>,
}

impl Sourced {
    fn read(path: &Path) -> Result<Self> {
        Self::of(path, Source::read(path)?)
    }

    fn of(path: &Path, source: Source) -> Result<Self> {
        let folder = Folder::holding(path);
        let document = document_in(&source.json, path)?;

        let stamps = links_in(&document)
            .map(|link| stamp_of(&folder, link))
            .collect();

        Ok(Self {
            folder,
            json: source.json,
            inside: source.inside.unwrap_or_default(),
            document,
            stamps,
        })
    }

    fn parts(&self) -> Vec<&[u8]> {
        [&self.json[..], &self.inside[..]]
            .into_iter()
            .chain(self.stamps.iter().map(|stamp| &stamp[..]))
            .collect()
    }
}

fn tells_what_is_not_moved(document: &Document, path: &Path) -> Result<()> {
    let Moved { passed_over, .. } = Moved::within(document)?;

    if !passed_over.is_empty() {
        tracing::warn!(
            model = %path.display(),
            pointers = ?passed_over,
            "clips of the model move what stays as it is"
        );
    }

    Ok(())
}

pub fn name_of_a_model(path: &Path) -> Result<[u8; BYTES_OF_A_NAME]> {
    if files::pack_around(path).is_some() {
        return Ok(Library::name_of_a_packed_model(path));
    }

    Ok(Library::name_of_a_model_from(&Sourced::read(path)?.parts()))
}

fn whole(cooked: Cooked<Begun>) -> Cooked<Model> {
    let Cooked {
        name,
        made,
        tidied,
        it,
    } = cooked;

    Cooked {
        name,
        made,
        tidied,
        it: it.model,
    }
}

pub fn imported(path: &Path, library: &Library) -> Result<Cooked<Model>> {
    as_far_as(path, library, None).map(whole)
}

pub fn plain_cooked(plain: Plain, library: &Library) -> Result<Cooked<Model>> {
    let path = Path::new(plain.name());
    let sourced = Sourced::of(path, Source::of(plain.as_glb())?)?;

    cooked_from(sourced, path, library, None).map(whole)
}

pub fn begun(path: &Path, library: &Library, how_far: HowFar<'_>) -> Result<Cooked<Begun>> {
    as_far_as(path, library, Some(how_far))
}

fn as_far_as(path: &Path, library: &Library, how_far: Option<HowFar<'_>>) -> Result<Cooked<Begun>> {
    if files::pack_around(path).is_some() {
        return library.model_packed_at(path, how_far);
    }

    cooked_from(Sourced::read(path)?, path, library, how_far)
}

fn cooked_from(
    mut sourced: Sourced,
    path: &Path,
    library: &Library,
    how_far: Option<HowFar<'_>>,
) -> Result<Cooked<Begun>> {
    if let Some(name) = sourced
        .document
        .extensions_required
        .iter()
        .find(|name| !READ_EXTENSIONS.contains(&name.as_str()))
    {
        return Err(Error::NeedsExtension { name: name.clone() });
    }

    for material in &mut sourced.document.materials {
        material.is_lit_though_it_asks_not_to_be();
    }

    let Sourced {
        folder,
        inside,
        document,
        ..
    } = &sourced;

    let cooked = library.model_from(&sourced.parts(), how_far, || {
        let inside = (!inside.is_empty()).then(|| inside.clone());
        let data = Data::fetched(document, folder, inside)?;

        made(document, folder, &data, library)
    })?;

    if let Some(tidied) = &cooked.tidied {
        tidied.is_told_of(path);
        tells_what_is_not_moved(document, path)?;
    }

    Ok(cooked)
}
