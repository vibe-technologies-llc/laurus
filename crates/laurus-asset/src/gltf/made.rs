use std::{
    collections::{BTreeMap, BTreeSet},
    f32::consts::TAU,
    iter,
    path::Path,
    sync::Arc,
};

use glam::{Affine3A, EulerRot, Mat4, Quat, Vec3};
use laurus_core::{Coding, Edge, Edges, Filter, Sampling, span};
use rayon::prelude::*;

use super::{
    data::Data,
    document::{
        self, AlphaMode, Document, FILTERED_TO_THE_NEAREST, INDEX_OF_GLASS, LightKind, Node,
        NodeLight, Specular, TextureExtensions, TextureInfo, TextureSampler, Volume,
        WRAPPED_BY_HOLDING, WRAPPED_BY_MIRRORING, WRAPPED_BY_REPEATING,
    },
    instanced::Instancer,
    laying::{Laying, Layings},
    moving::{Rigged, Shining},
    pointed::Moved,
    seeping::Scatters,
    shape,
    varied::{Asked, Dressed, Varied},
};
use crate::{
    error::{Error, Part, Result, Unsupported},
    library::{Cooked, Library},
    model::{
        BYTES_OF_A_NAME, Coat, Cut, Edged, Follows, Grain, Inside, Lamp, Light, Material, Mesh,
        Model, Placing, Reflects, RoughnessIn, Seeping, Sheen, Stuff, Surface, Textured, View,
    },
    rig::{name_short_enough_to_keep, rows_of},
    tailored::{Pattern, Tailored},
    texture::{Bumps, FinishTimes, Over, Role},
    tidied::{Rough, Tidied},
};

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

pub struct Placed<'a> {
    pub index: Option<usize>,
    pub node: Option<&'a Node>,
    pub under: Option<usize>,
    pub own: Affine3A,
    pub keeps_mesh: bool,
    keeps_content: bool,
    transform: Affine3A,
}

struct Tree<'a> {
    placed: Vec<Placed<'a>>,
    skin_remap: Vec<Option<usize>>,
}

struct RawNode<'a> {
    index: usize,
    node: &'a Node,
    parent: Option<usize>,
    own: Affine3A,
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
    .chain(
        material
            .extensions
            .textures_of_the_coat()
            .into_iter()
            .zip([Role::Data, Role::Data, Role::Normal])
            .map(|(texture, role)| texture.map(|texture| (texture, role))),
    )
    .chain([material
        .extensions
        .texture_of_the_grain()
        .map(|texture| (texture, Role::Data))])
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

impl Pictures {
    fn cooked(
        data: &Data<'_>,
        library: &Library,
        used_materials: Option<&BTreeSet<usize>>,
    ) -> Result<Self> {
        let asked: BTreeSet<_> = data
            .document
            .materials
            .iter()
            .enumerate()
            .filter(|(index, _)| used_materials.is_none_or(|used| used.contains(index)))
            .map(|(_, material)| images_of(data.document, material))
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
                    let bytes = data.picture(*image)?;
                    let relief = over
                        .map(|(relief, bumps)| data.picture(relief).map(|bytes| (bytes, bumps)))
                        .transpose()?;

                    let over = relief.as_ref().map(|(relief, bumps)| Over {
                        relief,
                        bumps: *bumps,
                    });
                    let Cooked { name, it, .. } =
                        library.texture_from(&bytes, *role, (over, data.tailored(*image)))?;

                    let least_alpha = match role {
                        Role::Colour | Role::CutColour { .. } => it.least_alpha(),
                        Role::Normal
                        | Role::RoughnessAndMetalness
                        | Role::Occlusion
                        | Role::Data => u8::MAX,
                    };

                    let metalness = match role {
                        Role::RoughnessAndMetalness => it.metalness(),

                        Role::Colour
                        | Role::CutColour { .. }
                        | Role::Normal
                        | Role::Occlusion
                        | Role::Data => 0.0,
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

fn coat_of(
    material: &document::Material,
    layings: &Layings,
    mut place: impl FnMut(Option<TextureInfo>, Role) -> Result<Option<u32>>,
) -> Result<Option<Coat>> {
    let asked = &material.extensions.clearcoat;
    let [strength_set, roughness_set, relief_set] = layings.sets_of_the_coat;

    if asked.gives_nothing() {
        return Ok(None);
    }

    Ok(Some(Coat {
        strength: Textured {
            factor: asked.clearcoat_factor.clamp(0.0, 1.0),
            texture: place(asked.clearcoat_texture, Role::Data)?,
        },
        strength_set,
        roughness: Textured {
            factor: asked.clearcoat_roughness_factor.clamp(0.0, 1.0),
            texture: place(asked.clearcoat_roughness_texture, Role::Data)?,
        },
        roughness_set,
        relief: Textured {
            factor: asked
                .clearcoat_normal_texture
                .map_or(1.0, |texture| texture.scale),
            texture: place(asked.clearcoat_normal_texture, Role::Normal)?,
        },
        relief_set,
    }))
}

fn grain_of(
    material: &document::Material,
    layings: &Layings,
    mut place: impl FnMut(Option<TextureInfo>, Role) -> Result<Option<u32>>,
) -> Result<Option<Grain>> {
    let asked = &material.extensions.anisotropy;

    if asked.gives_nothing() {
        return Ok(None);
    }

    Ok(Some(Grain {
        strength: Textured {
            factor: asked.anisotropy_strength.clamp(0.0, 1.0),
            texture: place(asked.anisotropy_texture, Role::Data)?,
        },
        set: layings.set_of_the_grain,
        turned: asked.anisotropy_rotation.rem_euclid(TAU),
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
        coat: coat_of(material, &layings, place)?,
        grain: grain_of(material, &layings, place)?,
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

fn least_tints(data: &Data<'_>, used_meshes: Option<&BTreeSet<usize>>) -> Result<Vec<f32>> {
    let materials = &data.document.materials;
    let mut least = vec![1.0_f32; materials.len() + 1];

    for (mesh_index, mesh) in data.document.meshes.iter().enumerate() {
        if used_meshes.is_some_and(|used| !used.contains(&mesh_index)) {
            continue;
        }

        for primitive in &mesh.primitives {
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

fn turned_by_degrees(degrees: [f64; 3]) -> Quat {
    let [x, y, z] = degrees.map(|part| (part % 360.0).to_radians() as f32);

    Quat::from_euler(EulerRot::YXZ, y, x, z)
}

fn root_of(says: &Tailored) -> Option<Affine3A> {
    let is_scaled = says.scale.is_some_and(|scale| scale != 1.0);
    let is_turned = says
        .turned
        .is_some_and(|turned| turned.iter().any(|degrees| *degrees % 360.0 != 0.0));

    if !is_scaled && !is_turned {
        return None;
    }

    let scale = says.scale.unwrap_or(1.0) as f32;
    let turn = says.turned.map(turned_by_degrees).unwrap_or(Quat::IDENTITY);

    Some(Affine3A::from_scale_rotation_translation(
        Vec3::splat(scale),
        turn,
        Vec3::ZERO,
    ))
}

fn roots_of(document: &Document) -> Result<Vec<usize>> {
    match document.scene_shown() {
        Some(scene) => Ok(scene.nodes.clone()),

        None if document.scenes.is_empty() => {
            let children: BTreeSet<usize> = document
                .nodes
                .iter()
                .flat_map(|node| node.children.iter().copied())
                .collect();

            Ok((0..document.nodes.len())
                .filter(|index| !children.contains(index))
                .collect())
        }

        None => Err(Error::Missing {
            part: Part::Scene,
            index: document.scene.unwrap_or(0),
        }),
    }
}

fn walked(document: &Document) -> Result<Vec<RawNode<'_>>> {
    let roots = roots_of(document)?;

    let mut seen = vec![false; document.nodes.len()];
    let mut raw = Vec::with_capacity(document.nodes.len());
    let mut waiting: Vec<(usize, Option<usize>)> =
        roots.into_iter().rev().map(|root| (root, None)).collect();

    while let Some((index, parent)) = waiting.pop() {
        let node = document.nodes.get(index).ok_or(Error::Missing {
            part: Part::Node,
            index,
        })?;

        if std::mem::replace(&mut seen[index], true) {
            return Err(Error::TangledNodes { node: index });
        }

        let own = transform_of(node);

        if !own.is_finite() {
            return Err(Error::NotFinite {
                part: Part::Node,
                index,
            });
        }

        let position = raw.len();

        waiting.extend(
            node.children
                .iter()
                .rev()
                .map(|child| (*child, Some(position))),
        );
        raw.push(RawNode {
            index,
            node,
            parent,
            own,
        });
    }

    Ok(raw)
}

pub fn node_names(document: &Document) -> Result<Vec<String>> {
    Ok(walked(document)?
        .into_iter()
        .filter_map(|raw| raw.node.name.as_deref())
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect())
}

fn placed<'a>(document: &'a Document, says: &Tailored) -> Result<Tree<'a>> {
    let raw = walked(document)?;
    let leaves_out: &[Pattern] = says.leaves_out.as_deref().unwrap_or(&[]);

    let (dropped, is_staying_joint, stays_for_skin, skin_remap) = if leaves_out.is_empty() {
        let len = raw.len();

        (
            vec![false; len],
            vec![false; len],
            vec![false; len],
            (0..document.skins.len()).map(Some).collect(),
        )
    } else {
        let mut dropped = vec![false; raw.len()];

        for (at, entry) in raw.iter().enumerate() {
            let matched = entry
                .node
                .name
                .as_deref()
                .is_some_and(|name| leaves_out.iter().any(|pattern| pattern.names(name)));

            dropped[at] = matched || entry.parent.is_some_and(|parent| dropped[parent]);
        }

        let mut skin_stays = vec![false; document.skins.len()];

        for (at, entry) in raw.iter().enumerate() {
            if !dropped[at]
                && entry.node.mesh.is_some()
                && let Some(skin) = entry.node.skin
                && let Some(stays) = skin_stays.get_mut(skin)
            {
                *stays = true;
            }
        }

        let positions: BTreeMap<usize, usize> = raw
            .iter()
            .enumerate()
            .map(|(at, entry)| (entry.index, at))
            .collect();
        let mut is_staying_joint = vec![false; raw.len()];

        for (skin, stays) in document.skins.iter().zip(&skin_stays) {
            if !*stays {
                continue;
            }

            for joint in &skin.joints {
                if let Some(&at) = positions.get(joint) {
                    is_staying_joint[at] = true;
                }
            }
        }

        let mut stays_for_skin = is_staying_joint.clone();

        for at in (0..raw.len()).rev() {
            if stays_for_skin[at]
                && let Some(parent) = raw[at].parent
            {
                stays_for_skin[parent] = true;
            }
        }

        let mut next_skin = 0;

        let skin_remap = skin_stays
            .into_iter()
            .map(|stays| {
                stays.then(|| {
                    let mapped = next_skin;

                    next_skin += 1;
                    mapped
                })
            })
            .collect();

        (dropped, is_staying_joint, stays_for_skin, skin_remap)
    };

    let root = root_of(says);
    let any_stays = (0..raw.len()).any(|at| !dropped[at] || stays_for_skin[at]);
    let mut placed = Vec::with_capacity(raw.len() + usize::from(root.is_some()));

    if let Some(root) = root.filter(|_| any_stays) {
        placed.push(Placed {
            index: None,
            node: None,
            under: None,
            own: root,
            keeps_mesh: false,
            keeps_content: false,
            transform: root,
        });
    }

    let top = root.filter(|_| any_stays).map(|_| 0);
    let mut remapped = vec![None; raw.len()];

    for (at, entry) in raw.iter().enumerate() {
        if dropped[at] && !stays_for_skin[at] {
            continue;
        }

        let under = entry.parent.and_then(|parent| remapped[parent]).or(top);
        let above = under.map_or(Affine3A::IDENTITY, |under| placed[under].transform);
        let transform = above * entry.own;

        if !transform.is_finite() {
            return Err(Error::NotFinite {
                part: Part::Node,
                index: entry.index,
            });
        }

        remapped[at] = Some(placed.len());
        placed.push(Placed {
            index: Some(entry.index),
            node: Some(entry.node),
            under,
            own: entry.own,
            keeps_mesh: !dropped[at],
            keeps_content: !dropped[at] || is_staying_joint[at],
            transform,
        });
    }

    Ok(Tree { placed, skin_remap })
}

fn lamp_of(
    document: &Document,
    placed: &Placed<'_>,
    joint: Option<u32>,
    moved: &Moved,
) -> Result<Option<(Lamp, Shining)>> {
    let Some(NodeLight { light: index }) =
        placed.node.and_then(|node| node.extensions.light.as_ref())
    else {
        return Ok(None);
    };
    let index = *index;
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
    let Some(node) = placed.node else {
        return Ok(None);
    };
    let Some(index) = node.camera else {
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
        name: node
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
    node_index: usize,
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
                    index: node_index,
                })
            }
        })
        .collect()
}

fn materials_used_by(
    document: &Document,
    used_meshes: &BTreeSet<usize>,
    moved: &Moved,
) -> BTreeSet<usize> {
    let mut materials: BTreeSet<usize> = moved
        .materials
        .iter()
        .map(|(material, _)| *material)
        .collect();

    for &mesh_index in used_meshes {
        let Some(mesh) = document.meshes.get(mesh_index) else {
            continue;
        };

        for primitive in &mesh.primitives {
            materials.extend(primitive.material);
            materials.extend(
                primitive
                    .extensions
                    .variants
                    .mappings
                    .iter()
                    .map(|mapping| mapping.material),
            );
        }
    }

    materials
}

pub fn made(
    data: &Data<'_>,
    path: &Path,
    says: &Tailored,
    library: &Library,
) -> Result<(Model, Tidied)> {
    let document = data.document;
    let leaves_out = says.leaves_out.as_deref().unwrap_or(&[]);

    let moved = Moved::within(document)?;
    let tree = placed(document, says)?;
    let used_meshes: Option<BTreeSet<usize>> = (!leaves_out.is_empty()).then(|| {
        tree.placed
            .iter()
            .filter(|placed| placed.keeps_mesh)
            .filter_map(|placed| placed.node?.mesh)
            .collect()
    });

    let used_materials = used_meshes
        .as_ref()
        .map(|used| materials_used_by(document, used, &moved));
    let pictures = Pictures::cooked(data, library, used_materials.as_ref())?;
    let plain = document::Material::default();

    let materials = document
        .materials
        .iter()
        .chain([&plain])
        .zip(least_tints(data, used_meshes.as_ref())?)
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

        if used_meshes
            .as_ref()
            .is_some_and(|used| !used.contains(&index))
        {
            continue;
        }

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

    let mut rigged = Rigged::of(data, &tree.placed, &tree.skin_remap)?;
    let mut instancer = Instancer::default();
    let mut shining = Vec::new();

    for (number, placed) in (0..).zip(&tree.placed) {
        let Some((node_index, node)) = placed.index.zip(placed.node) else {
            continue;
        };
        let joint = rigged.joint(number);

        if placed.keeps_mesh
            && let Some(index) = node.mesh
        {
            let mesh = document.meshes.get(index).ok_or(Error::Missing {
                part: Part::Mesh,
                index,
            })?;
            let first = first_of[index];

            let stands = match &node.extensions.instancing {
                None => None,

                Some(instancing) => {
                    instancer.instances_of(data, node_index, instancing, mesh.primitives.len())?
                }
            }
            .map_or_else(
                || {
                    Ok(vec![Stands {
                        rows: rows_of(&placed.transform),
                        joint,
                    }])
                },
                |instances| stands_of(placed, node_index, &instances, &mut rigged, joint),
            )?;

            let own: Vec<usize> = numbers[first..first + mesh.primitives.len()]
                .iter()
                .filter_map(|[mesh, _]| *mesh)
                .collect();
            let morphs = rigged.morphs_of(node_index);

            if let (Some(morphs), Some(skin)) = (
                morphs,
                node.skin
                    .and_then(|skin| tree.skin_remap.get(skin).copied().flatten()),
            ) {
                let own: Vec<&Mesh> = own.iter().map(|mesh| &model.meshes[*mesh]).collect();

                rigged.morphs_go_with_what_pulls_them(morphs, skin, &own);
            }

            for mesh in own {
                let held_by = model.meshes[mesh].joints();
                let skin = node.skin.filter(|_| held_by > 0);

                let morphs = morphs.filter(|_| !model.meshes[mesh].morphs.is_empty());
                let mesh = mesh as u32;

                if let Some(original_skin) = skin {
                    let skin = tree
                        .skin_remap
                        .get(original_skin)
                        .copied()
                        .flatten()
                        .ok_or(Error::Missing {
                            part: Part::Skin,
                            index: original_skin,
                        })?;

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

        if placed.keeps_content {
            if let Some((lamp, shines)) = lamp_of(document, placed, joint, &moved)? {
                model.lamps.push(lamp);
                shining.push(shines);
            }

            model.views.extend(view_of(document, placed)?);
        }
    }

    rigged.is_turned_by(data, &moved, &shining)?;

    if let Some(rate) = says.clips_a_second {
        rigged.rig.clips = rigged
            .rig
            .clips
            .into_iter()
            .map(|clip| clip.thinned_to(rate))
            .collect();
    }

    let has_clips = rigged.rig.clips.iter().any(|clip| {
        !clip.tracks.is_empty() || !clip.weighings.is_empty() || !clip.turnings.is_empty()
    });

    if !leaves_out.is_empty()
        && model.placings.is_empty()
        && model.lamps.is_empty()
        && model.views.is_empty()
        && !has_clips
    {
        return Err(Error::AllLeftOut {
            path: path.to_owned(),
        });
    }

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
