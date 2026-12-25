pub mod broken;
pub mod dressed;
pub mod filled;
pub mod heard;
pub mod made;
pub mod paged;
mod turned;
pub mod woven;

use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
    ops::Range,
    panic,
    path::PathBuf,
    sync::{Arc, OnceLock, mpsc::Receiver},
    thread::{Builder, JoinHandle},
    time::Duration,
};

use bevy_ecs::world::{EntityRef, World as Entities};
use glam::{DVec3, Mat3, Vec3};
use laurus_asset::{
    Begun, Figure, Follows, Library, Light, Made, Model, NoSuchVariant, Pages, Rig, Wanted, files,
};
use laurus_color::{Chromaticity, Primaries};
use laurus_core::{Morph, span};
use laurus_physics::{
    Barrier, Breaks, Cast, Cloth, Cuts, Form, Forms, Innards, Piece, Shard, Soft, Solid, Weave,
};
use laurus_platform::Size;
use laurus_render::{
    Coat, ColoursIn, Cone, Cut, Exposure, Finish, Grading, Grain, Inside, Lamp, Lens, Loader,
    Material, MaterialId, MeshId, Parcel, ParcelId, Placing, Pose, Reflects, RoughnessIn, Seeping,
    Sheen, Shutter, Stillness, Texels, TextureId, Textured, View, World, bytes_of_a_hierarchy,
};
use laurus_scene::{self as scene, Dress, Moulding, Row, Standing, Strewn, folder_of_the_clips_of};
use parking_lot::Mutex;
use rayon::prelude::*;

use self::{
    broken::{
        Cut as CutInto, Cuttings, LookedThrough, broken, looked_through_as_written,
        wholes_are_looked_through,
    },
    dressed::{Dressed, MadeFor},
    filled::filled,
    heard::barrier_of,
    made::{ClipsOfAModel, FilesOfClips, HeldOver},
    paged::{EachMeshsPages, Reads, own_reach, put_down},
    turned::{Dimmer, Worn, at_its_farthest},
    woven::{unmoved, woven},
};
use crate::{
    askers::{Ask, Askers},
    cloths::{Draped, Weaves},
    error::{Error, Result},
    figures::{CutOut, LaidOut},
    finer::tails_of,
    materials::Materials,
    motion::{Mark, Motion, Posture, Rigs, at_rest},
    roots::Roots,
    shared_values::SharedNow,
    waiting::Tidings,
    watch::{Eye, Watcher},
};

const READ_AT_ONCE: usize = 16;
const RADIUS_OF_A_LAMP: f32 = 0.04;
const AS_GOOD_AS_WHITE: f32 = 0.02;
const KEPT_WHILE_NOTHING_WEARS_IT: Duration = Duration::from_secs(30);
const SHARE_TOO_LITTLE_TO_SPARE: u64 = 16;
const LETS_WHAT_WAS_SHED_GO: Duration = Duration::from_secs(1);
const STRUCTURES_TO_CORNERS: u64 = 2;
const BRINGS_A_MODEL: &str = "laurus-model";

pub const METERED: Exposure = Exposure::Metered { brighter: 0.0 };

#[derive(Clone, Debug, PartialEq)]
pub struct Named {
    pub name: String,
    pub view: View,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Guise {
    #[default]
    Whole,
    Woven,
    Soft {
        fine: u32,
    },
    Broken {
        cuts: Cuts,
        inside: [u32; 3],
    },
}

pub type Dressing<'a> = (
    (Option<&'a Cloth>, Option<&'a Soft>),
    (Option<&'a Breaks>, Option<&'a LookedThrough>),
    Option<&'a Shard>,
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Shade {
    nits: u32,
    tint: [u32; 3],
    kelvin: Option<u32>,
    guise: Guise,
}

#[derive(Clone, Debug)]
struct Need {
    asked: scene::Model,
    guise: Guise,
    is_seen: bool,
    only_moves: bool,
    casts: BTreeSet<Cast>,
    made_for: MadeFor,
}

struct Seen {
    dress: Dress,
    shade: Shade,
    reach: Option<[Vec3; 2]>,
    model: Model,
    textures: Vec<TextureId>,
    placings: Vec<Following>,
    parcel: Parcel,
    weave: Option<Arc<Weave>>,
    innards: Option<FilledOut>,
    cut: Option<CutUp>,
    made_for: MadeFor,
}

struct Brought {
    file: String,
    seen: Option<Seen>,
    moves: Option<Arc<Rig>>,
    clips: Option<ClipsOfAModel>,
    forms: Vec<(Cast, Form)>,
    heard: Option<Option<Barrier>>,
}

type CutUp = (Cuts, CutInto, Vec<Form>);
type FilledOut = (u32, Option<Arc<Innards>>);

struct Prepared {
    library: Library,
    model: Model,
    pages: Vec<Option<Arc<Pages>>>,
    reach: Option<[Vec3; 2]>,
    weave: Option<Arc<Weave>>,
    innards: Option<FilledOut>,
    cut: Option<CutUp>,
    clips: Option<ClipsOfAModel>,
    forms: Vec<(Cast, Form)>,
    heard: Option<Option<Barrier>>,
}

struct Following {
    placing: Placing,
    follows: Follows,
    morphs: Option<Range<usize>>,
    chip: Option<u32>,
    material: usize,
}

struct Shining {
    lamp: Lamp,
    joint: Option<u32>,
    dimmer: Option<Dimmer>,
}

pub struct Held {
    variants: Arc<[String]>,
    variant: String,
    shade: Shade,
    reach: Option<[Vec3; 2]>,
    model: Model,
    textures: Vec<TextureId>,
    weave: Option<Arc<Weave>>,
    innards: Option<Arc<Innards>>,
    parcel: ParcelId,
    placings: Vec<Following>,
    pivots: Vec<Arc<[Vec3]>>,
    lamps: Vec<Shining>,
    views: Vec<Named>,
    unworn: Duration,
    is_outdated: bool,
    outfits: BTreeMap<u32, Worn>,
    dressed: BTreeMap<String, Dressed>,
    made_for: MadeFor,
    wanted_for: MadeFor,
}

struct Bringer {
    library: Library,
    roots: Roots,
    eye: Eye,
    eye_on_clips: Eye,
    clips_held_over: Mutex<BTreeMap<String, HeldOver>>,
    figure_drafts: Mutex<BTreeMap<String, Arc<str>>>,
    lack_a_variant: Mutex<BTreeSet<Dress>>,
}

struct Coming {
    file: String,
    is_outdated: bool,
    thread: JoinHandle<Result<Brought>>,
}

pub struct Models {
    bringer: Arc<Bringer>,
    wanted: Wanted,
    held: BTreeMap<String, Vec<Held>>,
    missing: BTreeSet<String>,
    coming: Option<Coming>,
    rigs: Rigs,
    weaves: Weaves,
    cuttings: Cuttings,
    only_moves: BTreeSet<String>,
    since_it_shed: Duration,
    changes: u64,
    written_again: Receiver<String>,
    forms_outdated: BTreeMap<String, BTreeSet<Cast>>,
    clips: BTreeMap<String, ClipsOfAModel>,
    clips_written_again: Receiver<String>,
    clips_outdated: BTreeSet<String>,
    materials: Materials,
    unseen: BTreeSet<(Dress, Guise)>,
    draft_faults: Vec<(String, Error)>,
}

impl Guise {
    pub fn of(dressing: Dressing<'_>) -> Self {
        let broken = |cuts, inside: [f32; 3]| Self::Broken {
            cuts,
            inside: inside.map(f32::to_bits),
        };

        match dressing {
            (_, _, Some(shard)) => broken(shard.cuts(), shard.inside),
            ((Some(_), _), ..) => Self::Woven,
            ((None, Some(soft)), ..) => Self::Soft { fine: soft.fine },
            (_, (Some(breaks), through), None) => broken(
                breaks.cuts(through.map(|LookedThrough(through)| *through)),
                breaks.inside,
            ),

            (_, (None, _), None) => Self::Whole,
        }
    }

    pub fn worn_on(entity: EntityRef<'_>) -> Self {
        Self::of((
            (entity.get(), entity.get()),
            (entity.get(), entity.get()),
            entity.get(),
        ))
    }

    const fn cuts(self) -> Option<Cuts> {
        match self {
            Self::Broken { cuts, .. } => Some(cuts),
            Self::Whole | Self::Woven | Self::Soft { .. } => None,
        }
    }

    const fn is_soft(self) -> bool {
        matches!(self, Self::Soft { .. })
    }

    fn stands_for(self, asked: Self) -> bool {
        self.cuts() == asked.cuts()
            && self.is_soft() == asked.is_soft()
            && (self == Self::Woven) == (asked == Self::Woven)
    }
}

impl Need {
    fn is_met_by(&self, held: &Held) -> bool {
        held.is_dressed_as(&self.asked.variant, self.shade())
    }

    fn shade(&self) -> Shade {
        Shade::of(&self.asked, self.guise)
    }
}

impl Shade {
    pub fn of(model: &scene::Model, guise: Guise) -> Self {
        Self {
            nits: model.nits.to_bits(),
            tint: model.tint.map(f32::to_bits),
            kelvin: model.kelvin.map(f32::to_bits),
            guise,
        }
    }

    pub fn is_of(&self, model: &scene::Model) -> bool {
        *self == Self::of(model, self.guise)
    }

    fn asked_of(self, file: &str, variant: &str) -> scene::Model {
        scene::Model {
            file: file.to_owned(),
            variant: variant.to_owned(),
            nits: f32::from_bits(self.nits),
            tint: self.tint.map(f32::from_bits),
            kelvin: self.kelvin.map(f32::from_bits),
            ..scene::Model::default()
        }
    }

    fn glows(self) -> bool {
        f32::from_bits(self.nits) > 0.0
    }
}

pub fn light_of(kelvin: f32, primaries: Primaries) -> Vec3 {
    primaries
        .light_of(Chromaticity::of_a_black_body(f64::from(kelvin)))
        .map_or(Vec3::ONE, |light| {
            Vec3::from(light.map(|part| part.max(0.0) as f32))
        })
}

pub(crate) fn light_through(kelvin: f32, tint: [f32; 3]) -> Vec3 {
    let light = light_of(kelvin, Primaries::WORKING);
    let strongest = Vec3::from(tint).max_element();

    if strongest <= 0.0 {
        return Vec3::ZERO;
    }

    let hue = Vec3::from(tint) / strongest;

    if hue == Vec3::ONE {
        return light;
    }

    let passed = light * out_of_bt709(hue.to_array());

    Primaries::WORKING
        .luminance_weights()
        .map_or(passed, |weights| {
            let weights = Vec3::from(weights.map(|weight| weight as f32));

            passed * (light.dot(weights) / passed.dot(weights))
        })
}

fn out_of_bt709(colour: [f32; 3]) -> Vec3 {
    Primaries::BT709
        .to(Primaries::WORKING)
        .map_or(Vec3::from(colour), |matrix| {
            Vec3::from((matrix * colour.map(f64::from)).map(|part| part as f32))
        })
}

fn warmed(light: Vec3, kelvin: Option<f32>, primaries: Primaries) -> Vec3 {
    match kelvin {
        Some(kelvin) if is_white(light) => light_of(kelvin, primaries) * light.max_element(),
        _ => light,
    }
}

fn is_white(light: Vec3) -> bool {
    light.max_element() - light.min_element() <= light.max_element() * AS_GOOD_AS_WHITE
}

pub fn textures_of(
    loader: &mut Loader,
    library: &Library,
    model: &Model,
) -> Result<Vec<TextureId>> {
    let mut textures = Vec::with_capacity(model.textures.len());

    for names in model.textures.chunks(READ_AT_ONCE) {
        let read = names
            .par_iter()
            .map_init(
                || span("read pictures of a model"),
                |_, name| library.texture(name),
            )
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|source| Error::Asset { source })?;

        let texels: Vec<_> = read
            .iter()
            .map(|texture| Texels {
                coding: texture.coding,
                size: Size {
                    width: texture.width,
                    height: texture.height,
                },
                levels: &texture.levels,
            })
            .collect();

        textures.extend(
            loader
                .textures(&texels)
                .map_err(|source| Error::Render { source })?,
        );
    }

    Ok(with_the_edged(model, textures))
}

pub fn with_the_edged(model: &Model, mut textures: Vec<TextureId>) -> Vec<TextureId> {
    for laurus_asset::Edged { texture, sampling } in &model.edged {
        textures.push(
            textures[*texture as usize]
                .past_its_edges(sampling.edges)
                .filtered(sampling.filter),
        );
    }

    textures
}

fn tinted([red, green, blue, covers]: [f32; 4], tint: [f32; 3]) -> [f32; 4] {
    [red * tint[0], green * tint[1], blue * tint[2], covers]
}

fn material_of(
    material: &laurus_asset::Material,
    textures: &[TextureId],
    asked: &scene::Model,
) -> Material {
    let texture = |index: u32| textures.get(index as usize).copied();
    let glow = Vec3::from(material.glow.factor);
    let glow = match material.glow.texture {
        Some(_) => glow,
        None => warmed(glow, asked.kelvin, Primaries::BT709),
    };
    let hung = |held: laurus_asset::Textured<f32>| Textured {
        factor: held.factor,
        texture: held.texture.and_then(texture),
    };

    Material {
        colour: Textured {
            factor: tinted(material.colour.factor, asked.tint),
            texture: material.colour.texture.and_then(texture),
        },
        finish: match material.surface {
            laurus_asset::Surface::MetalAndRoughness {
                metalness,
                roughness,
                texture: held,
            } => Finish::MetalAndRoughness {
                metalness,
                roughness,
                texture: held.and_then(|(index, within)| {
                    let within = match within {
                        laurus_asset::RoughnessIn::Red => RoughnessIn::Red,
                        laurus_asset::RoughnessIn::Green => RoughnessIn::Green,
                    };

                    texture(index).map(|texture| (texture, within))
                }),
            },

            laurus_asset::Surface::SpecularAndGloss {
                specular,
                gloss,
                texture: held,
            } => Finish::SpecularAndGloss {
                specular: Vec3::from(specular),
                gloss,
                texture: held.and_then(texture),
            },
        },
        nits: Textured {
            factor: glow * asked.nits,
            texture: material.glow.texture.and_then(texture),
        },
        relief: Textured {
            factor: material.relief.factor,
            texture: material.relief.texture.and_then(texture),
        },
        cut: match material.cut {
            laurus_asset::Cut::Nothing => Cut::Nothing,
            laurus_asset::Cut::Below(alpha) => Cut::Below(alpha),
            laurus_asset::Cut::ByChance => Cut::ByChance,
        },
        transmission: material.transmission,
        index: material.index,
        inside: match material.inside {
            laurus_asset::Inside::Nothing => Inside::Nothing,

            laurus_asset::Inside::Filled { left, after_metres } => Inside::Filled {
                left: Vec3::from(left),
                after_metres,
            },
        },
        lets_through: material.lets_through,
        waves: 0.0,
        runs: None,
        colours_in: ColoursIn::Bt709,
        reflects: Reflects {
            strength: Textured {
                factor: material.reflects.strength.factor,
                texture: material.reflects.strength.texture.and_then(texture),
            },
            colour: Textured {
                factor: Vec3::from(material.reflects.colour.factor),
                texture: material.reflects.colour.texture.and_then(texture),
            },
        },
        sets: material.sets,
        sheen: material.sheen.map(|sheen| Sheen {
            colour: Textured {
                factor: Vec3::from(sheen.colour.factor),
                texture: sheen.colour.texture.and_then(texture),
            },
            colour_set: sheen.colour_set,
            roughness: Textured {
                factor: sheen.roughness.factor,
                texture: sheen.roughness.texture.and_then(texture),
            },
            roughness_set: sheen.roughness_set,
        }),
        seeps: material.seeps.map(|seeping| Seeping {
            metres: Textured {
                factor: Vec3::from(seeping.metres),
                texture: None,
            },
            share: Textured {
                factor: seeping.share.factor,
                texture: seeping.share.texture.and_then(texture),
            },
            share_set: seeping.share_set,
            forward: Textured {
                factor: seeping.forward,
                texture: None,
            },
            ..Seeping::default()
        }),
        coat: material.coat.map(|coat| Coat {
            strength: hung(coat.strength),
            strength_set: coat.strength_set,
            roughness: hung(coat.roughness),
            roughness_set: coat.roughness_set,
            relief: hung(coat.relief),
            relief_set: coat.relief_set,
        }),
        grain: material.grain.map(|grain| Grain {
            strength: hung(grain.strength),
            set: grain.set,
            turned: grain.turned,
        }),
        ..Material::default()
    }
}

fn laid_out(rows: [[f32; 4]; 3]) -> (Mat3, Vec3) {
    let column = |column: usize| Vec3::from(rows.map(|row| row[column]));

    (Mat3::from_cols(column(0), column(1), column(2)), column(3))
}

pub(crate) fn meshes_of(
    loader: &mut Loader,
    model: &Model,
    pages: &EachMeshsPages,
    materials: &[Material],
) -> laurus_render::Result<Vec<Vec<MeshId>>> {
    let materials = materials
        .iter()
        .map(|material| loader.material(material))
        .collect::<laurus_render::Result<Vec<MaterialId>>>()?;

    model
        .meshes
        .iter()
        .enumerate()
        .map(|(number, mesh)| {
            let pages = pages.get(number).and_then(Option::as_ref);

            put_down(loader, mesh, materials[mesh.material as usize], pages)
        })
        .collect()
}

pub fn materials_of(model: &Model, textures: &[TextureId], asked: &scene::Model) -> Vec<Material> {
    model
        .materials
        .iter()
        .map(|material| material_of(material, textures, asked))
        .collect()
}

fn placings_of(model: &Model, meshes: &[Vec<MeshId>], rests: Option<&Pose>) -> Vec<Following> {
    let poses = at_rest(&model.rig);
    let weights = model.rig.weights_at_rest();

    model
        .placings
        .iter()
        .zip(model.chip_of_each_placing())
        .flat_map(|(placing, chip)| {
            meshes[placing.mesh as usize]
                .iter()
                .map(move |clump| (placing, chip, *clump))
        })
        .zip(0..)
        .map(|((placing, chip, mesh), whose)| {
            let follows = placing.follows;
            let material = model.meshes[placing.mesh as usize].material as usize;
            let morphs = placing.morphs.map(|first| {
                let first = first as usize;

                first..first + model.meshes[placing.mesh as usize].morphs.len()
            });
            let weighs = morphs.clone().and_then(|morphs| weights.get(morphs));

            let placing = match follows {
                Follows::Skin(skin) => Placing {
                    whose,
                    mesh,
                    turned: Mat3::IDENTITY,
                    at: DVec3::ZERO,
                    pose: poses
                        .get(skin as usize)
                        .cloned()
                        .map(|pose| pose.weighed(weighs.into_iter().flatten().copied())),
                    stillness: Stillness::Moves,
                },

                Follows::Nothing | Follows::Joint(_) => {
                    let (turned, at) = laid_out(placing.rows);

                    Placing {
                        whose,
                        mesh,
                        turned,
                        at: at.as_dvec3(),
                        pose: rests.cloned().or_else(|| {
                            weighs
                                .filter(|weighs| weighs.iter().any(|weight| *weight != 0.0))
                                .map(|weighs| Pose::of([]).weighed(weighs.iter().copied()))
                        }),
                        stillness: Stillness::Moves,
                    }
                }
            };

            Following {
                placing,
                follows,
                morphs,
                chip,
                material,
            }
        })
        .collect()
}

pub(crate) fn standing_alone(model: &Model, meshes: &[Vec<MeshId>]) -> Vec<Placing> {
    placings_of(model, meshes, None)
        .into_iter()
        .map(|following| following.placing)
        .collect()
}

pub(crate) fn lamps_alone(model: &Model) -> Vec<Lamp> {
    lamps_of(model, None)
        .into_iter()
        .map(|shining| shining.lamp)
        .filter(|lamp| lamp.candela != Vec3::ZERO)
        .collect()
}

fn lamps_of(model: &Model, kelvin: Option<f32>) -> Vec<Shining> {
    model
        .lamps
        .iter()
        .enumerate()
        .filter_map(|(number, lamp)| {
            let (candela, cone) = match lamp.light {
                Light::Sun { .. } => return None,
                Light::Lamp { candela } => (candela, None),

                Light::Spot {
                    candela,
                    inner,
                    outer,
                } => (candela, Some(Cone { inner, outer })),
            };

            Some(Shining {
                lamp: Lamp {
                    at: Vec3::from(lamp.position).as_dvec3(),
                    toward: Vec3::from(lamp.toward),
                    candela: warmed(out_of_bt709(candela), kelvin, Primaries::WORKING),
                    radius: RADIUS_OF_A_LAMP,
                    cone,
                    pattern: None,
                },
                joint: lamp.joint,
                dimmer: Dimmer::of(&model.rig, number),
            })
        })
        .collect()
}

fn shape_at_rest(model: &Model, mesh: usize) -> Vec<Vec3> {
    let weights = model.rig.weights_at_rest();
    let weighs = model
        .placings
        .iter()
        .find(|placing| placing.mesh as usize == mesh)
        .and_then(|placing| weights.get(placing.morphs? as usize..));
    let mesh = &model.meshes[mesh];

    let is_weighed = weighs
        .into_iter()
        .flatten()
        .zip(&mesh.morphs)
        .any(|(weight, _)| *weight != 0.0);

    if let Some(weighs) = weighs.filter(|_| is_weighed) {
        return mesh
            .weighed(weighs)
            .into_iter()
            .map(|corner| Vec3::from(corner.position))
            .collect();
    }

    let (corners, _) = mesh.corners.as_chunks();

    corners
        .iter()
        .map(|corner| Vec3::from(mesh.grid.unpacked(corner).position))
        .collect()
}

pub fn reach_of(model: &Model, pages: &EachMeshsPages) -> Option<[Vec3; 2]> {
    let around = |one: [Vec3; 2], other: [Vec3; 2]| [one[0].min(other[0]), one[1].max(other[1])];

    let reaches: Vec<Option<[Vec3; 2]>> = (0..model.meshes.len())
        .into_par_iter()
        .map_init(
            || span("measure meshes"),
            |_, mesh| {
                own_reach(pages, mesh).or_else(|| {
                    shape_at_rest(model, mesh)
                        .into_iter()
                        .map(|place| [place; 2])
                        .reduce(around)
                })
            },
        )
        .collect();

    model
        .placings
        .iter()
        .filter_map(|placing| {
            let (turned, at) = laid_out(placing.rows);
            let [least, most] = reaches[placing.mesh as usize]?;

            (0..8)
                .map(|corner| {
                    let pick = Vec3::new(
                        (corner & 1) as f32,
                        (corner >> 1 & 1) as f32,
                        (corner >> 2 & 1) as f32,
                    );

                    [turned * (least + (most - least) * pick) + at; 2]
                })
                .reduce(around)
        })
        .reduce(around)
}

fn views_of(model: &Model) -> Vec<Named> {
    model
        .views
        .iter()
        .map(|view| Named {
            name: view.name.clone(),
            view: View {
                position: Vec3::from(view.position).as_dvec3(),
                toward: Vec3::from(view.toward),
                up: Vec3::from(view.up),
                vertical_field: view.vertical_field,
                exposure: METERED,
                white: None,
                flat: None,
                grade: Grading::NONE,
                lens: Lens::NONE,
                shutter: Shutter::NONE,
            },
        })
        .collect()
}

fn shaped(
    pose: Option<Pose>,
    morphs: Option<&Range<usize>>,
    posture: Option<&Posture>,
) -> Option<Pose> {
    let Some((morphs, posture)) = morphs.zip(posture) else {
        return pose;
    };

    let Some(weights) = posture.weights().get(morphs.clone()) else {
        return pose;
    };

    if pose.is_none() && !posture.has_ever_weighed(morphs.clone()) {
        return None;
    }

    let pose = pose.unwrap_or_else(|| Pose::of([]));

    Some(pose.weighed(weights.iter().copied()))
}

impl Held {
    fn is_to_be_brought_again(&self) -> bool {
        self.is_outdated || !self.made_for.does_for(&self.wanted_for)
    }

    fn kept_name_of(&self, wears: &str) -> &str {
        self.dressed
            .get_key_value(wears)
            .map_or("", |(kept, _)| kept.as_str())
    }

    fn is_dressed_as(&self, variant: &str, shade: Shade) -> bool {
        self.shade == shade && self.variant == variant
    }

    pub fn reach(&self, shard: Option<u32>) -> Option<[Vec3; 2]> {
        let Some(shard) = shard else {
            return self.reach;
        };
        let chip = self.model.chips.get(shard as usize)?;

        Some(
            chip.reach
                .map(|corner| Vec3::from(corner) - Vec3::from(chip.middle)),
        )
    }

    fn worn_by_one(&self, shard: Option<u32>) -> Range<usize> {
        let from = self.placings.partition_point(|one| one.chip < shard);
        let to = self.placings.partition_point(|one| one.chip <= shard);

        from..to
    }

    fn posture<'a>(&self, file: &str, posture: Option<&'a Posture>) -> Option<&'a Posture> {
        posture.filter(|posture| posture.is_of(file, &self.model.rig))
    }

    pub fn pieces(&self) -> usize {
        self.model.rig.pieces.len()
    }

    pub fn stood<'a>(
        &'a self,
        whose: u32,
        asked: &scene::Model,
        standing: &'a Standing,
        posture: Option<&'a Posture>,
        (stillness, shard, cut_out): (Stillness, Option<u32>, CutOut<'_>),
    ) -> impl Iterator<Item = Placing> + use<'a> {
        let posture = self.posture(&asked.file, posture);
        let laid = cut_out.laid(&self.model.rig, posture, standing);
        let keeps_volume = asked.keeps_volume;
        let wears = self.kept_name_of(&asked.wears);

        self.placings[self.worn_by_one(shard)].iter().map(
            move |Following {
                      placing,
                      follows,
                      morphs,
                      ..
                  }| {
                let (turned, at, pose) = match *follows {
                    Follows::Joint(joint) => {
                        let moved = posture.and_then(|posture| posture.joint(joint));
                        let (turned, at) = moved
                            .map_or((placing.turned, placing.at.as_vec3()), |moved| {
                                (moved.matrix3.into(), moved.translation.into())
                            });

                        (turned, at, placing.pose.clone())
                    }

                    Follows::Skin(skin) => {
                        let bent = posture.and_then(|posture| posture.pose(skin));
                        let pose = bent.or(placing.pose.as_ref()).cloned();
                        let pivots = self.pivots.get(skin as usize);

                        let pose = match pivots.filter(|_| keeps_volume > 0.0) {
                            Some(pivots) => {
                                pose.map(|pose| pose.keeping_volume(keeps_volume, pivots))
                            }

                            None => pose,
                        };

                        (placing.turned, placing.at.as_vec3(), pose)
                    }

                    Follows::Nothing => {
                        (placing.turned, placing.at.as_vec3(), placing.pose.clone())
                    }
                };

                let (pose, moved) = match &laid {
                    Some(LaidOut { rows, moved }) => (Some(Pose::of(rows.iter().copied())), *moved),
                    None => (pose, DVec3::ZERO),
                };

                Placing {
                    whose: u64::from(whose) << 32 | placing.whose,
                    turned: standing.turned * turned,
                    at: standing.point(at) + moved,
                    mesh: self.mesh_worn_by((whose, wears), placing.mesh),
                    pose: shaped(pose, morphs.as_ref(), posture),
                    stillness,
                }
            },
        )
    }

    pub fn hung<'a>(
        &'a self,
        whose: u32,
        asked: &scene::Model,
        draped: &'a Draped,
    ) -> Option<impl Iterator<Item = Placing> + use<'a>> {
        let hangs = self.weave.is_some()
            || self
                .innards
                .as_ref()
                .is_some_and(|innards| innards.nodes() == draped.joints);

        if !hangs {
            return None;
        }

        let wears = self.kept_name_of(&asked.wears);

        Some(self.placings.iter().map(move |following| Placing {
            whose: u64::from(whose) << 32 | following.placing.whose,
            turned: Mat3::IDENTITY,
            at: draped.at,
            mesh: self.mesh_worn_by((whose, wears), following.placing.mesh),
            pose: Some(draped.pose.clone()),
            stillness: Stillness::Moves,
        }))
    }

    pub fn lit<'a>(
        &'a self,
        asked: &scene::Model,
        standing: &'a Standing,
        posture: Option<&'a Posture>,
    ) -> impl Iterator<Item = Lamp> + use<'a> {
        let posture = self.posture(&asked.file, posture);
        let times = asked.lamps;
        let kelvin = self.shade.kelvin.map(f32::from_bits);

        self.lamps
            .iter()
            .filter(move |_| times > 0.0)
            .map(
                move |Shining {
                          lamp,
                          joint,
                          dimmer,
                      }| {
                    let moved = joint.and_then(|joint| posture?.joint(joint));
                    let (at, toward) = moved.map_or((lamp.at.as_vec3(), lamp.toward), |moved| {
                        (
                            moved.translation.into(),
                            moved
                                .transform_vector3(Vec3::NEG_Z)
                                .normalize_or(lamp.toward),
                        )
                    });

                    let candela = dimmer
                        .zip(posture)
                        .and_then(|(dimmer, posture)| dimmer.candela(posture.dials(), kelvin))
                        .unwrap_or(lamp.candela);

                    Lamp {
                        at: standing.point(at),
                        toward: standing.toward(toward),
                        candela: candela * times,
                        ..*lamp
                    }
                },
            )
            .filter(|lamp| lamp.candela != Vec3::ZERO)
    }

    pub fn seen<'a>(&'a self, standing: &'a Standing) -> impl Iterator<Item = Named> + 'a {
        self.views.iter().map(|named| Named {
            name: named.name.clone(),
            view: View {
                position: standing.point(named.view.position.as_vec3()),
                toward: standing.toward(named.view.toward),
                up: standing.toward(named.view.up),
                ..named.view
            },
        })
    }
}

fn pieces_of(model: &Model) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = model
        .meshes
        .par_iter()
        .enumerate()
        .map_init(
            || span("make solid pieces"),
            |_, (index, mesh)| {
                let one_walks_through_it =
                    model.materials[mesh.material as usize].transmission > 0.0;

                if one_walks_through_it {
                    return Piece::default();
                }

                let (triangles, _) = mesh.indices.as_chunks();

                Piece {
                    points: shape_at_rest(model, index)
                        .iter()
                        .map(Vec3::to_array)
                        .collect(),
                    triangles: triangles.to_vec(),
                    placed: Vec::new(),
                }
            },
        )
        .collect();

    for placing in &model.placings {
        let (matrix, at) = laid_out(placing.rows);
        let piece = &mut pieces[placing.mesh as usize];

        if !piece.triangles.is_empty() {
            piece.placed.push((matrix, at));
        }
    }

    pieces
}

impl Models {
    pub fn bytes_of_motions(&self) -> u64 {
        self.rigs.bytes() as u64
    }
}

fn bytes_of_meshes(model: &Model) -> u64 {
    model
        .meshes
        .iter()
        .map(|mesh| {
            let indices = size_of_val(&mesh.indices[..]);
            let morphs = mesh.morphs.iter().map(Morph::bytes).sum::<usize>();

            (mesh.corners.len() + indices + mesh.holds.len() + mesh.besides.bytes.len() + morphs)
                as u64
        })
        .sum()
}

pub fn makes_do(library: &Library, loader: &mut Loader, model: &Model, file: &str) {
    let textures: Vec<u64> = model
        .textures
        .iter()
        .map(|name| library.bytes_of_a_texture(name))
        .collect();
    let hierarchies: u64 = model
        .meshes
        .iter()
        .map(|mesh| bytes_of_a_hierarchy(&mesh.hierarchy))
        .sum();
    let beside_them = bytes_of_meshes(model) * (1 + STRUCTURES_TO_CORNERS) + hierarchies;

    let finest = loader.makes_do_with_the_room_there_is(&textures, beside_them);

    if textures.iter().any(|bytes| *bytes > finest) {
        tracing::warn!(
            model = file,
            megabytes = finest >> 20,
            "the device has no room for every texture whole; none is larger than this"
        );
    }
}

impl Bringer {
    fn dresses(&self, begun: &mut Begun, dress: Dress) {
        if dress.variant.is_empty() || self.lack_a_variant.lock().contains(&dress) {
            return;
        }

        let worn = begun.wears(&dress.variant);

        if !is_worn(&begun.model, worn, &dress) {
            self.lack_a_variant.lock().insert(dress);
        }
    }

    fn forgets_what_it_lacked(&self, file: &str) {
        self.lack_a_variant
            .lock()
            .retain(|dress| dress.file != file);
    }
}

pub fn wears(model: &mut Model, dress: &Dress) -> bool {
    if dress.variant.is_empty() {
        return true;
    }

    let worn = model.wears(&dress.variant);

    is_worn(model, worn, dress)
}

fn is_worn(
    model: &Model,
    worn: std::result::Result<(), NoSuchVariant>,
    Dress { file, variant }: &Dress,
) -> bool {
    if let Err(NoSuchVariant) = worn {
        tracing::warn!(
            file,
            variant,
            has = ?model.names_of_variants().collect::<Vec<_>>(),
            "a model has no such variant and is shown as it was made"
        );
    }

    worn.is_ok()
}

fn filled_out(model: &mut Model, file: &str, fine: u32) -> Option<Arc<Innards>> {
    match filled(model, fine) {
        Ok(innards) => {
            if innards.is_coarser_than_asked() {
                tracing::warn!(
                    file,
                    fine,
                    nodes = innards.nodes(),
                    "a soft model has fewer cells across than it asks for, as it would have too many in all"
                );
            }

            Some(Arc::new(innards))
        }

        Err(why) => {
            tracing::error!(
                error = &why as &dyn std::error::Error,
                file,
                "a model that has nothing soft in it stays stiff"
            );

            None
        }
    }
}

fn wove(model: &mut Model, file: &str) -> Option<Arc<Weave>> {
    match woven(model) {
        Ok(weave) => Some(Arc::new(weave)),

        Err(why) => {
            tracing::error!(
                error = &why as &dyn std::error::Error,
                file,
                "a model that makes no cloth hangs stiffly"
            );

            None
        }
    }
}

impl Bringer {
    fn rig_of(&self, file: &str) -> Result<Arc<Rig>> {
        let path = self.roots.found(file)?;
        let packed = self.library.of_the_pack_around(&path);
        let library = packed.as_ref().unwrap_or(&self.library);

        let cooked = laurus_asset::begun(&path, library, &|head, mesh, pages| {
            Reads::WhatMoves.pages(head, mesh, pages)
        })
        .map_err(|source| Error::Asset { source })?;

        Ok(cooked.it.model.rig)
    }

    fn clips_of(&self, model: &str, as_it_came: Arc<Rig>) -> ClipsOfAModel {
        let folders = self.roots.places_of(&folder_of_the_clips_of(model));

        self.eye_on_clips.on_what_it_links_to(model, folders);

        let there_are = FilesOfClips::beside(model, &self.roots);

        self.eye_on_clips
            .on_what_it_links_to(model, there_are.all());

        let over = self
            .clips_held_over
            .lock()
            .get(&folder_of_the_clips_of(model))
            .cloned()
            .unwrap_or_default();
        let mut clips = ClipsOfAModel::of(model, as_it_came, there_are.read());

        let others = clips.lacks(&over);

        if !others.is_empty() {
            let found = others.iter().filter_map(|file| self.roots.found(file).ok());

            self.eye_on_clips
                .on_what_it_links_to(model, there_are.all().into_iter().chain(found).collect());
        }

        for other in others {
            let rig = self.rig_of(&other).map_err(Arc::new);

            clips.knows(other, rig);
        }

        clips.lays(&over);
        clips
    }

    fn prepared(&self, need: &Need) -> Result<Prepared> {
        let Need {
            asked,
            guise,
            is_seen,
            only_moves,
            casts,
            ..
        } = need;

        self.eye.on(&asked.file);

        let file = self.roots.found(&asked.file)?;
        let draft = self
            .figure_drafts
            .lock()
            .get(&asked.file)
            .cloned()
            .filter(|_| files::pack_around(&file).is_none());

        let links = match &draft {
            Some(text) => Figure::read(text)
                .map(|figure| figure.files_beside(&file))
                .unwrap_or_default(),

            None => laurus_asset::links_of(&file).unwrap_or_default(),
        };

        self.eye.on_what_it_links_to(&asked.file, links);

        let library = self
            .library
            .of_the_pack_around(&file)
            .unwrap_or_else(|| self.library.clone());

        let dress = asked.dress();
        let across = OnceLock::new();

        let reads = match (casts.is_empty(), is_seen, guise) {
            (true, true, Guise::Whole) => Reads::WhatIsSeen {
                variant: &dress.variant,
                across: &across,
            },
            (true, false, _) => Reads::WhatMoves,
            _ => Reads::AllOfIt,
        };
        let mut begun = match &draft {
            Some(text) => laurus_asset::drafted_figure(&file, text, &library)
                .map_err(|source| Error::Asset { source })?,

            None => {
                let cooked = laurus_asset::begun(&file, &library, &|head, mesh, pages| {
                    reads.pages(head, mesh, pages)
                })
                .map_err(|source| Error::Asset { source })?;

                tracing::info!(
                    model = %file.display(),
                    cooked = cooked.made == Made::JustNow,
                    meshes = cooked.it.model.meshes.len(),
                    placings = cooked.it.model.placings.len(),
                    "brought in a model"
                );

                cooked.it
            }
        };

        let pieces = if casts.is_empty() {
            Vec::new()
        } else {
            pieces_of(&begun.model)
        };
        let forms = casts
            .iter()
            .map(|cast| (*cast, Form::cast(*cast, &pieces)))
            .collect();

        if *is_seen {
            self.dresses(&mut begun, asked.dress());
        }

        let reach = is_seen
            .then(|| reach_of(&begun.model, &begun.pages))
            .flatten();
        let Begun {
            mut model,
            mut pages,
        } = begun;

        let clips =
            (*is_seen || *only_moves).then(|| self.clips_of(&asked.file, Arc::clone(&model.rig)));

        if let Some(clips) = &clips {
            model.rig = clips.rig();
        }

        let heard = (*is_seen && *guise == Guise::Whole).then(|| barrier_of(&model));
        let weave = (*is_seen && *guise == Guise::Woven)
            .then(|| wove(&mut model, &asked.file))
            .flatten();
        let innards = match *guise {
            Guise::Soft { fine } if *is_seen => {
                Some((fine, filled_out(&mut model, &asked.file, fine)))
            }

            _ => None,
        };

        let mut cut = None;

        if *guise != Guise::Whole {
            pages.clear();
        }

        if let (true, Guise::Broken { cuts, inside }) = (*is_seen, *guise) {
            let broken = broken(
                model,
                (&asked.file, &library),
                cuts,
                inside.map(f32::from_bits),
            )?;

            model = broken.model;
            cut = Some((cuts, broken.cut, broken.forms));
        }

        Ok(Prepared {
            library,
            model,
            pages,
            reach,
            weave,
            innards,
            cut,
            clips,
            forms,
            heard,
        })
    }

    fn bring(&self, need: &Need, mut loader: Loader) -> Result<Brought> {
        let Prepared {
            library,
            mut model,
            pages,
            reach,
            weave,
            innards,
            cut,
            clips,
            forms,
            heard,
        } = self.prepared(need)?;
        let Need {
            asked,
            is_seen,
            only_moves,
            made_for,
            ..
        } = need;

        let moves = only_moves.then(|| Arc::clone(&model.rig));

        let seen = if *is_seen {
            let render = |source| Error::Render { source };

            let textures = tails_of(&mut loader, &library, &model)?;

            let at_rest = at_its_farthest(&mut model);
            let mut materials = materials_of(&model, &textures, asked);

            made_for.as_if_worn(&mut materials);

            let meshes = meshes_of(&mut loader, &model, &pages, &materials).map_err(render)?;

            model.materials = at_rest;

            let rests = weave
                .as_ref()
                .map(|weave| weave.corners())
                .or_else(|| Some(innards.as_ref()?.1.as_ref()?.nodes()))
                .map(unmoved);

            let placings = placings_of(&model, &meshes, rests.as_ref());

            model.meshes = Vec::new();
            model.alternates = Vec::new();

            Some(Seen {
                dress: asked.dress(),
                shade: need.shade(),
                reach,
                weave,
                innards,
                model,
                textures,
                placings,
                parcel: loader.parcel().map_err(render)?,
                cut,
                made_for: made_for.clone(),
            })
        } else {
            None
        };

        Ok(Brought {
            file: asked.file.clone(),
            seen,
            moves,
            clips,
            forms,
            heard,
        })
    }
}

impl Held {
    fn can_be_redressed(&self) -> bool {
        let nothing_glows = || {
            self.model
                .materials_at_their_farthest()
                .iter()
                .all(|material| material.glow.factor == [0.0; 3])
        };

        self.shade.glows() || nothing_glows()
    }

    fn redressed(&mut self, asked: &scene::Model, world: &mut World) -> laurus_render::Result<()> {
        world.redress(
            self.parcel,
            &materials_of(&self.model, &self.textures, asked),
        )?;

        self.shade = Shade::of(asked, self.shade.guise);
        self.lamps = lamps_of(&self.model, asked.kelvin);
        self.unworn = Duration::ZERO;
        self.forgets_what_was_said();

        Ok(())
    }
}

pub struct Needed(Vec<Need>);

impl Needed {
    pub fn by(written: &scene::Scene) -> Self {
        let asked = written.entities.iter().filter_map(|(id, entity)| {
            let model = entity.part::<scene::Model>()?;
            let breaks = entity.part::<Breaks>();
            let through = breaks
                .as_ref()
                .and_then(|_| looked_through_as_written(written, id))
                .map(LookedThrough);

            Some((
                model,
                Guise::of((
                    (
                        entity.part::<Cloth>().as_ref(),
                        entity.part::<Soft>().as_ref(),
                    ),
                    (breaks.as_ref(), through.as_ref()),
                    entity.part::<Shard>().as_ref(),
                )),
                entity
                    .part::<Solid>()
                    .filter(|_| entity.part::<Shard>().is_none())
                    .and_then(|solid| solid.cast()),
            ))
        });

        let moves: BTreeSet<String> = written
            .entities
            .values()
            .filter_map(|entity| Some(entity.part::<Motion>()?.clips_of))
            .filter(|file| !file.is_empty())
            .collect();
        let strewn = written.entities.values().filter_map(|entity| {
            let Strewn { model, .. } = entity.part()?;
            let cast = entity.part::<Solid>()?.cast()?;

            (!model.is_empty()).then(|| only_felt(&model, cast))
        });

        let in_rows = written.entities.values().flat_map(|entity| {
            let row = entity.part::<Row>();
            let cast = entity.part::<Solid>().as_ref().map(Solid::cast_along);

            row.into_iter().flat_map(move |row| {
                row.files()
                    .map(|file| (row.dressed_as(file), Guise::Whole, cast))
            })
        });

        let in_mouldings = written.entities.values().flat_map(|entity| {
            let moulding = entity.part::<Moulding>();
            let cast = entity.part::<Solid>().as_ref().map(Solid::cast_along);

            moulding.into_iter().flat_map(move |moulding| {
                moulding.files().map(|file| {
                    let cast = cast.filter(|_| file != moulding.model);

                    (moulding.dressed_as(file), Guise::Whole, cast)
                })
            })
        });

        Self(
            needs_of(asked.chain(in_rows).chain(in_mouldings))
                .into_iter()
                .chain(strewn)
                .chain(moves.iter().map(|file| only_moves(file)))
                .collect(),
        )
    }

    pub const fn none() -> Self {
        Self(Vec::new())
    }

    pub const fn how_many(&self) -> usize {
        self.0.len()
    }
}

fn needs_of(models: impl Iterator<Item = (scene::Model, Guise, Option<Cast>)>) -> Vec<Need> {
    let mut needs: Vec<Need> = Vec::new();

    for (asked, guise, cast) in models.filter(|(model, ..)| !model.file.is_empty()) {
        let same = needs.iter().position(|need| {
            need.asked.file == asked.file
                && need.asked.variant == asked.variant
                && need.shade() == Shade::of(&asked, guise)
        });

        let need = match same {
            Some(same) => &mut needs[same],

            None => needs.push_mut(Need {
                asked,
                guise,
                is_seen: true,
                only_moves: false,
                casts: BTreeSet::new(),
                made_for: MadeFor::default(),
            }),
        };

        need.casts.extend(cast);
    }

    needs
}

fn only_felt(file: &str, cast: Cast) -> Need {
    Need {
        asked: scene::Model {
            file: file.to_owned(),
            ..scene::Model::default()
        },
        guise: Guise::Whole,
        is_seen: false,
        only_moves: false,
        casts: BTreeSet::from([cast]),
        made_for: MadeFor::default(),
    }
}

fn only_moves(file: &str) -> Need {
    Need {
        asked: scene::Model {
            file: file.to_owned(),
            ..scene::Model::default()
        },
        guise: Guise::Whole,
        is_seen: false,
        only_moves: true,
        casts: BTreeSet::new(),
        made_for: MadeFor::default(),
    }
}

fn which_is_worn_by(held: &[Held], model: &scene::Model, guise: Guise) -> Option<usize> {
    let asked = Shade::of(model, guise);
    let is_whole = |guise: Guise| guise != Guise::Woven && !guise.is_soft();

    held.iter()
        .position(|held| held.is_dressed_as(&model.variant, asked))
        .or_else(|| {
            held.iter()
                .position(|held| held.shade.guise.stands_for(guise))
        })
        .or_else(|| {
            held.iter()
                .position(|held| is_whole(held.shade.guise) && is_whole(guise))
        })
}

impl Models {
    pub fn kept_in(library: PathBuf, roots: Roots, watcher: &Watcher, wanted: Wanted) -> Self {
        let (eye, written_again) = watcher.eye();
        let (eye_on_clips, clips_written_again) = watcher.eye();
        let materials = Materials::kept_in(library.clone(), roots.clone(), watcher, wanted.clone());

        Self {
            materials,
            bringer: Arc::new(Bringer {
                library: Library::in_folder(library).while_it_is(wanted.clone()),
                roots,
                eye,
                eye_on_clips,
                clips_held_over: Mutex::default(),
                figure_drafts: Mutex::default(),
                lack_a_variant: Mutex::default(),
            }),
            written_again,
            forms_outdated: BTreeMap::new(),
            clips: BTreeMap::new(),
            clips_written_again,
            clips_outdated: BTreeSet::new(),
            wanted,
            held: BTreeMap::new(),
            missing: BTreeSet::new(),
            coming: None,
            rigs: Rigs::default(),
            weaves: Weaves::default(),
            cuttings: Cuttings::default(),
            only_moves: BTreeSet::new(),
            since_it_shed: Duration::MAX,
            changes: 0,
            unseen: BTreeSet::new(),
            draft_faults: Vec::new(),
        }
    }

    pub fn drafts_a_figure(&mut self, file: &str, draft: Option<Arc<str>>, forms: &Forms) {
        let is_as_it_was = {
            let mut drafts = self.bringer.figure_drafts.lock();

            if drafts.get(file) == draft.as_ref() {
                true
            } else {
                match draft {
                    Some(text) => drafts.insert(file.to_owned(), text),
                    None => drafts.remove(file),
                };

                false
            }
        };

        if !is_as_it_was {
            self.is_to_be_read_again(file, forms);
        }
    }

    pub fn take_draft_faults(&mut self) -> Vec<(String, Error)> {
        mem::take(&mut self.draft_faults)
    }

    pub fn bring_all(
        &mut self,
        Needed(needs): Needed,
        forms: &mut Forms,
        world: &mut World,
        tidings: &Tidings,
    ) -> Result<()> {
        for mut need in needs {
            tidings.waits_for_room_in(world)?;

            need.casts
                .retain(|cast| !forms.has(&need.asked.file, *cast));

            let brought = self.bringer.bring(&need, world.loader())?;

            self.take_in(brought, forms, world)?;
            tidings.progress.steps_on();
        }

        Ok(())
    }

    pub fn is_bringing(&self) -> Option<&str> {
        self.coming
            .as_ref()
            .map(|coming| coming.file.as_str())
            .or_else(|| self.materials.is_bringing())
    }

    pub fn variants_in(&self, file: &str) -> Arc<[String]> {
        self.held
            .get(file)
            .and_then(|held| held.first())
            .map(|held| Arc::clone(&held.variants))
            .unwrap_or_default()
    }

    pub fn missing(&self) -> impl Iterator<Item = &String> {
        self.missing.iter().chain(self.materials.missing())
    }

    pub const fn materials(&self) -> &Materials {
        &self.materials
    }

    pub const fn materials_mut(&mut self) -> &mut Materials {
        &mut self.materials
    }

    pub fn least_bytes_of(&self, file: &str, world: &World) -> u64 {
        self.held
            .get(file)
            .into_iter()
            .flatten()
            .map(|held| world.least_bytes_of(held.parcel))
            .sum()
    }

    pub const fn changes(&self) -> u64 {
        self.changes
    }

    pub fn worn_by(&self, model: &scene::Model, guise: Guise) -> Option<&Held> {
        let held = self.held.get(&model.file)?;

        held.get(which_is_worn_by(held, model, guise)?)
    }

    fn worn_by_mut(&mut self, model: &scene::Model, guise: Guise) -> Option<&mut Held> {
        let held = self.held.get_mut(&model.file)?;
        let which = which_is_worn_by(held, model, guise)?;

        held.get_mut(which)
    }

    fn take_in(&mut self, brought: Brought, forms: &mut Forms, world: &mut World) -> Result<()> {
        self.takes_what_is_felt(&brought.file, (brought.forms, brought.heard), forms);

        let marks = brought.clips.as_ref().map(ClipsOfAModel::marks);

        if let Some(rig) = brought.moves {
            self.moves_by(&brought.file, rig);
            self.only_moves.insert(brought.file.clone());
        }

        let Some(seen) = brought.seen else {
            self.keep_clips(&brought.file, brought.clips, marks);

            return Ok(());
        };

        let parcel = world
            .take_in(seen.parcel)
            .map_err(|source| Error::Render { source })?;
        let kelvin = seen.shade.kelvin.map(f32::from_bits);
        let mut model = seen.model;

        if !model.rig.dials.is_empty() || !seen.made_for.is_nothing() {
            let asked = seen.shade.asked_of(&seen.dress.file, &seen.dress.variant);

            world
                .redress(parcel, &materials_of(&model, &seen.textures, &asked))
                .map_err(|source| Error::Render { source })?;
        }

        model.rig = self.moves_by(&brought.file, model.rig);
        self.keep_clips(&brought.file, brought.clips, marks);

        self.takes_what_it_comes_to(
            &seen.dress,
            (seen.weave.as_ref(), seen.innards.as_ref(), seen.cut),
            forms,
        );

        let held = self.held.entry(brought.file).or_default();

        for before in held.extract_if(.., |held| {
            held.is_dressed_as(&seen.dress.variant, seen.shade)
        }) {
            world.let_go(before.parcel);
        }

        self.changes += 1;
        held.push(Held {
            variants: model.names_of_variants().map(str::to_owned).collect(),
            variant: seen.dress.variant,
            shade: seen.shade,
            reach: seen.reach,
            pivots: (0..model.rig.skins.len())
                .map(|skin| model.rig.pivots(skin).into())
                .collect(),
            lamps: lamps_of(&model, kelvin),
            views: views_of(&model),
            model,
            textures: seen.textures,
            weave: seen.weave,
            innards: seen.innards.and_then(|(_, innards)| innards),
            placings: seen.placings,
            parcel,
            unworn: Duration::ZERO,
            is_outdated: false,
            outfits: BTreeMap::new(),
            dressed: BTreeMap::new(),
            wanted_for: seen.made_for.clone(),
            made_for: seen.made_for,
        });

        Ok(())
    }

    fn takes_what_is_felt(
        &mut self,
        file: &str,
        (felt, heard): (Vec<(Cast, Form)>, Option<Option<Barrier>>),
        forms: &mut Forms,
    ) {
        for (cast, form) in felt {
            if let Some(outdated) = self.forms_outdated.get_mut(file) {
                outdated.remove(&cast);
            }

            forms.keep(file.to_owned(), cast, form);
        }

        if let Some(barrier) = heard {
            forms.keep_barrier(file.to_owned(), barrier);
        }
    }

    fn takes_what_it_comes_to(
        &mut self,
        dress: &Dress,
        (weave, innards, cut): (Option<&Arc<Weave>>, Option<&FilledOut>, Option<CutUp>),
        forms: &mut Forms,
    ) {
        if let Some(weave) = weave {
            self.weaves.keep(dress.clone(), weave);
        }

        if let Some((fine, innards)) = innards {
            forms.is_filled_with(dress.clone(), *fine, innards.clone());
        }

        if let Some((cuts, cut, chips)) = cut {
            self.cuttings.keep(dress.clone(), cuts, cut);
            forms.keep_chips(dress.clone(), cuts, chips);
        }
    }

    pub fn bring_all_unseen(
        &mut self,
        Needed(needs): Needed,
        entities: &mut Entities,
    ) -> Result<()> {
        for need in needs {
            self.brings_unseen(&need, entities)?;
        }

        self.lends_what_moves(entities);

        Ok(())
    }

    fn brings_unseen(&mut self, need: &Need, entities: &mut Entities) -> Result<()> {
        let dress = need.asked.dress();

        if need.is_seen {
            self.unseen.insert((dress.clone(), need.guise));
        }

        if need.only_moves {
            self.only_moves.insert(dress.file.clone());
        }

        let Prepared {
            model,
            weave,
            innards,
            cut,
            clips,
            forms: felt,
            heard,
            ..
        } = self.bringer.prepared(need)?;
        let mut forms = entities.resource_mut::<Forms>();

        self.takes_what_is_felt(&dress.file, (felt, heard), &mut forms);
        self.takes_what_it_comes_to(&dress, (weave.as_ref(), innards.as_ref(), cut), &mut forms);

        if clips.is_some() {
            let marks = clips.as_ref().map(ClipsOfAModel::marks);

            self.moves_by(&dress.file, model.rig);
            self.keep_clips(&dress.file, clips, marks);
        }

        Ok(())
    }

    fn lacking_unseen(&self, askers: &Askers, forms: &Forms) -> Vec<Need> {
        askers
            .asks()
            .filter_map(|(ask, _)| match ask {
                Ask::Seen {
                    file,
                    variant,
                    shade,
                    cast,
                    ..
                } => {
                    let asked = shade.asked_of(file, variant);
                    let cast = cast.filter(|cast| !forms.has(file, *cast));
                    let is_seen = !self.unseen.contains(&(asked.dress(), shade.guise));

                    (is_seen || cast.is_some()).then(|| Need {
                        asked,
                        guise: shade.guise,
                        is_seen,
                        only_moves: false,
                        casts: cast.into_iter().collect(),
                        made_for: MadeFor::default(),
                    })
                }

                Ask::Felt { file, cast } => {
                    (!forms.has(file, *cast)).then(|| only_felt(file, *cast))
                }

                Ask::Moves { file } => (!self.only_moves.contains(file)).then(|| only_moves(file)),

                Ask::Wears { .. } => None,
            })
            .filter(|need| !self.missing.contains(&need.asked.file))
            .collect()
    }

    pub fn follow_with_no_picture(&mut self, entities: &mut Entities) {
        wholes_are_looked_through(entities);
        Askers::catch_up_with(entities);

        let lacking = self.lacking_unseen(entities.resource(), entities.resource());

        for need in lacking {
            if let Err(error) = self.brings_unseen(&need, entities) {
                self.leave_out_and_keep_why(need.asked.file, error);
            }
        }

        self.lends_what_moves(entities);
    }

    fn lends_what_moves(&self, entities: &mut Entities) {
        if !entities.resource::<Rigs>().is(&self.rigs) {
            entities.insert_resource(self.rigs.clone());
        }

        if !entities.resource::<Weaves>().is(&self.weaves) {
            entities.insert_resource(self.weaves.clone());
        }

        if !entities.resource::<Cuttings>().is(&self.cuttings) {
            entities.insert_resource(self.cuttings.clone());
        }
    }

    fn moves_by(&mut self, file: &str, mut rig: Arc<Rig>) -> Arc<Rig> {
        let before = self.rigs.of(file);

        self.rigs.keep(file, &mut rig);

        if let Some(before) = before
            && !Arc::ptr_eq(&before, &rig)
            && before.is_built_as(&rig)
        {
            for held in self.held.get_mut(file).into_iter().flatten() {
                if Arc::ptr_eq(&held.model.rig, &before) {
                    held.model.rig = Arc::clone(&rig);
                }
            }
        }

        rig
    }

    fn keep_clips(&mut self, file: &str, clips: Option<ClipsOfAModel>, marks: Option<Vec<Mark>>) {
        if let Some((mut clips, marks)) = clips.zip(marks) {
            if let Some(before) = self.clips.get(file) {
                clips.shares_what_came_with(before);
            }

            self.rigs.marks(file, &marks);
            self.clips.insert(file.to_owned(), clips);
        }
    }

    fn forgets_what_moves(&mut self, file: &str) {
        self.rigs.let_go(file);
        self.clips.remove(file);
        self.clips_outdated.remove(file);
    }

    pub fn clips_of(&self, file: &str) -> Option<&ClipsOfAModel> {
        self.clips.get(file)
    }

    pub fn holds_clips(&mut self, over: &BTreeMap<String, HeldOver>) {
        if over.is_empty() && self.bringer.clips_held_over.lock().is_empty() {
            return;
        }

        let nothing = HeldOver::new();
        let over_a = |file: &str| over.get(&folder_of_the_clips_of(file)).unwrap_or(&nothing);

        let changed: Vec<String> = self
            .clips
            .iter()
            .filter(|(file, clips)| !clips.are_laid_with(over_a(file)))
            .map(|(file, _)| file.clone())
            .collect();

        if changed.is_empty() && self.bringer.clips_held_over.lock().len() == over.len() {
            return;
        }

        self.bringer.clips_held_over.lock().clone_from(over);

        for file in changed {
            let Some(clips) = self.clips.get_mut(&file) else {
                continue;
            };

            clips.lays(over_a(&file));

            let waits_for_another = !clips.lacks(over_a(&file)).is_empty();
            let rig = clips.rig();
            let marks = clips.marks();

            if waits_for_another {
                self.clips_outdated.insert(file.clone());
            }

            self.moves_by(&file, rig);
            self.rigs.marks(&file, &marks);
        }
    }

    fn lacking(&mut self, askers: &Askers, forms: &Forms) -> Vec<Need> {
        self.let_go_of_moves_nothing_asks_for(askers);

        let mut seen = Vec::new();
        let mut felt = Vec::new();
        let mut moves = Vec::new();

        for (ask, since) in askers.asks() {
            match ask {
                Ask::Seen {
                    file,
                    variant,
                    shade,
                    cast,
                    ..
                } => {
                    let need = self.lacks_to_be_seen((file, variant), *shade, *cast, forms);

                    seen.extend(need.map(|need| (since, need)));
                }

                Ask::Felt { file, cast } => {
                    if self.lacks_a_form(file, *cast, forms) {
                        felt.push((since, only_felt(file, *cast)));
                    }
                }

                Ask::Wears { .. } => {}

                Ask::Moves { file } => {
                    if !self.only_moves.contains(file) {
                        moves.push((since, only_moves(file)));
                    }
                }
            }
        }

        let clips = self.clips_outdated.iter().map(|file| only_moves(file));

        [seen, felt, moves]
            .into_iter()
            .flat_map(|mut needs| {
                needs.sort_by_key(|(since, _)| *since);
                needs
            })
            .map(|(_, need)| need)
            .chain(clips)
            .collect()
    }

    fn lacks_to_be_seen(
        &mut self,
        (file, variant): (&str, &str),
        shade: Shade,
        cast: Option<Cast>,
        forms: &Forms,
    ) -> Option<Need> {
        let cast = cast.filter(|cast| self.lacks_a_form(file, *cast, forms));

        let held = self.held.get_mut(file).and_then(|held| {
            held.iter_mut()
                .find(|held| held.is_dressed_as(variant, shade))
        });
        let is_seen = held
            .as_ref()
            .is_none_or(|held| held.is_to_be_brought_again());
        let made_for = held
            .as_ref()
            .map(|held| held.wanted_for.clone())
            .unwrap_or_default();

        if let Some(held) = held {
            held.unworn = Duration::ZERO;
        }

        (is_seen || cast.is_some()).then(|| Need {
            asked: shade.asked_of(file, variant),
            guise: shade.guise,
            is_seen,
            only_moves: false,
            casts: cast.into_iter().collect(),
            made_for,
        })
    }

    fn lacks_a_form(&self, file: &str, cast: Cast, forms: &Forms) -> bool {
        let is_outdated = || {
            self.forms_outdated
                .get(file)
                .is_some_and(|outdated| outdated.contains(&cast))
        };

        !forms.has(file, cast) || is_outdated()
    }

    fn let_go_of_moves_nothing_asks_for(&mut self, askers: &Askers) {
        let no_longer_asked: Vec<String> = self
            .only_moves
            .extract_if(.., |file| !askers.ask_for_the_moves_of(file))
            .collect();

        for file in no_longer_asked {
            if !self.held.contains_key(&file) {
                self.forgets_what_moves(&file);
            }
        }
    }

    pub fn follow(&mut self, entities: &mut Entities, world: &mut World, passed: Duration) {
        self.hear_what_came(entities, world);
        self.hear_what_was_written_again(entities);
        self.hear_what_clips_were_written_again();

        for held in self.held.values_mut().flatten() {
            held.unworn += passed.max(Duration::from_nanos(1));
        }

        wholes_are_looked_through(entities);
        Askers::catch_up_with(entities);

        let mut lacking = self.lacking(entities.resource(), entities.resource());

        self.missing
            .retain(|file| lacking.iter().any(|need| need.asked.file == *file));

        lacking.retain(|need| !self.missing.contains(&need.asked.file));
        lacking.retain(|need| !self.is_met_by_another_dress(need, world));

        let shared = SharedNow::of(entities);

        self.materials
            .follow(entities.resource(), &shared, world, passed);
        self.are_dressed(entities.resource(), world);
        self.keeps_to_the_room(world, passed);
        self.let_go_of_what_nothing_wears(entities, world);

        self.lends_what_moves(entities);

        if let (None, Some(need)) = (&self.coming, lacking.into_iter().next()) {
            self.send_for(need, world);
        }
    }

    pub fn follow_until_all_is_here(&mut self, entities: &mut Entities, world: &mut World) {
        self.follow(entities, world, Duration::ZERO);

        while let Some(coming) = self.coming.take() {
            self.arrived(coming, entities, world);
            self.follow(entities, world, Duration::ZERO);
        }

        if self.materials.waits_for_what_is_coming(world) {
            self.follow_until_all_is_here(entities, world);
        }
    }

    fn is_met_by_another_dress(&mut self, need: &Need, world: &mut World) -> bool {
        if !need.is_seen || !need.casts.is_empty() {
            return false;
        }

        let Some(held) = self.held.get_mut(&need.asked.file) else {
            return false;
        };

        if let Some(held) = held.iter().find(|held| need.is_met_by(held)) {
            return !held.is_to_be_brought_again();
        }

        let Some(idle) = held.iter_mut().find(|held| {
            held.shade.guise == need.guise
                && held.variant == need.asked.variant
                && !held.unworn.is_zero()
                && !held.is_outdated
                && held.can_be_redressed()
        }) else {
            return false;
        };

        match idle.redressed(&need.asked, world) {
            Ok(()) => {
                self.changes += 1;

                true
            }

            Err(error) => {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    model = need.asked.file,
                    "a model could not be made to glow otherwise"
                );

                false
            }
        }
    }

    fn keeps_to_the_room(&mut self, world: &mut World, passed: Duration) {
        self.since_it_shed = self.since_it_shed.saturating_add(passed);

        let room = world.room();

        if self.since_it_shed < LETS_WHAT_WAS_SHED_GO
            || room.spare() > room.most / SHARE_TOO_LITTLE_TO_SPARE
        {
            return;
        }

        self.since_it_shed = Duration::ZERO;

        let mut lets_go = false;

        for held in self.held.values_mut().flatten() {
            if !held.unworn.is_zero() {
                held.unworn = KEPT_WHILE_NOTHING_WEARS_IT;
                lets_go = true;
            }
        }

        if lets_go {
            return;
        }

        let finest = world.fitting().finest(&[], 0);

        match world.closes_holes_and_sheds_textures_over(finest) {
            Ok(0) => {}

            Ok(freed) => tracing::warn!(
                freed_megabytes = freed >> 20,
                "the device is nearly full; textures were made coarser"
            ),

            Err(error) => tracing::error!(
                error = &error as &dyn std::error::Error,
                "textures could not be made coarser"
            ),
        }
    }

    fn let_go_of_what_nothing_wears(&mut self, entities: &mut Entities, world: &mut World) {
        let mut forgotten = Vec::new();

        for (file, held) in &mut self.held {
            for gone in held.extract_if(.., |held| held.unworn >= KEPT_WHILE_NOTHING_WEARS_IT) {
                world.let_go(gone.parcel);
                self.changes += 1;
                tracing::info!(file, "let go of a model nothing wears");
            }

            self.weaves.let_go_but(file, |variant| {
                held.iter()
                    .any(|held| held.variant == variant && held.weave.is_some())
            });

            self.cuttings.let_go_but(file, |variant, cuts| {
                held.iter()
                    .any(|held| held.variant == variant && held.shade.guise.cuts() == Some(cuts))
            });

            if held.is_empty() {
                forgotten.push(file.clone());
            }
        }

        for file in forgotten {
            self.held.remove(&file);

            if !self.only_moves.contains(&file) {
                self.forgets_what_moves(&file);
            }

            self.forms_outdated.remove(&file);
            entities.resource_mut::<Forms>().let_go(&file);
        }
    }

    fn send_for(&mut self, need: Need, world: &World) {
        let bringer = Arc::clone(&self.bringer);
        let loader = world.loader();
        let file = need.asked.file.clone();

        if need.is_seen || need.only_moves {
            self.clips_outdated.remove(&file);
        }

        let sent = Builder::new()
            .name(BRINGS_A_MODEL.to_owned())
            .spawn(move || {
                let _brings = span("bring a model");

                bringer.bring(&need, loader)
            })
            .map_err(|source| Error::NoThreadToReadOn { source });

        match sent {
            Ok(thread) => {
                self.coming = Some(Coming {
                    file,
                    is_outdated: false,
                    thread,
                });
            }

            Err(error) => self.leave_out(file, &error),
        }
    }

    fn hear_what_came(&mut self, entities: &mut Entities, world: &mut World) {
        if let Some(coming) = self.coming.take_if(|coming| coming.thread.is_finished()) {
            self.arrived(coming, entities, world);
        }
    }

    fn hear_what_was_written_again(&mut self, entities: &Entities) {
        while let Ok(file) = self.written_again.try_recv() {
            tracing::info!(file, "a model was written again");
            self.is_to_be_read_again(&file, entities.resource::<Forms>());
        }
    }

    fn is_to_be_read_again(&mut self, file: &str, forms: &Forms) {
        self.bringer.forgets_what_it_lacked(file);
        self.missing.remove(file);
        self.only_moves.remove(file);
        self.unseen.retain(|(dress, _)| dress.file != file);
        self.is_outdated(file, forms);

        if let Some(coming) = self.coming.as_mut().filter(|coming| coming.file == file) {
            coming.is_outdated = true;
        }
    }

    fn hear_what_clips_were_written_again(&mut self) {
        while let Ok(file) = self.clips_written_again.try_recv() {
            let is_coming = self.is_bringing() == Some(&file);

            if is_coming || self.clips.contains_key(&file) {
                tracing::info!(file, "clips made of a model were written again");
                self.clips_outdated.insert(file);
            }
        }
    }

    fn is_outdated(&mut self, file: &str, forms: &Forms) {
        let casts = forms.casts_of(file);

        for held in self.held.get_mut(file).into_iter().flatten() {
            held.is_outdated = true;
        }

        if !casts.is_empty() {
            self.forms_outdated.insert(file.to_owned(), casts);
        }
    }

    fn goes_on_as_it_was(&mut self, file: &str, error: &Error) -> bool {
        let mut goes_on = self.forms_outdated.remove(file).is_some();

        for held in self.held.get_mut(file).into_iter().flatten() {
            goes_on |= mem::take(&mut held.is_outdated);
            held.wanted_for.clone_from(&held.made_for);
        }

        if goes_on {
            tracing::error!(
                error = error as &dyn std::error::Error,
                file,
                "a model written again makes no sense and stays as it was"
            );
        }

        goes_on
    }

    fn arrived(&mut self, coming: Coming, entities: &mut Entities, world: &mut World) {
        let Coming {
            file,
            is_outdated,
            thread,
        } = coming;
        let mut forms = entities.resource_mut::<Forms>();

        let taken_in = thread
            .join()
            .unwrap_or_else(|why| panic::resume_unwind(why))
            .and_then(|brought| self.take_in(brought, &mut forms, world));

        if is_outdated {
            self.is_outdated(&file, &forms);
        }

        if let Err(error) = taken_in {
            self.leave_out_and_keep_why(file, error);
        }
    }

    fn leave_out_and_keep_why(&mut self, file: String, error: Error) {
        self.leave_out(file.clone(), &error);

        if self.bringer.figure_drafts.lock().contains_key(&file) {
            self.draft_faults.push((file, error));
        }
    }

    fn leave_out(&mut self, file: String, error: &Error) {
        if self.goes_on_as_it_was(&file, error) {
            return;
        }

        tracing::error!(
            error = error as &dyn std::error::Error,
            file,
            "a model is left out"
        );
        self.missing.insert(file);
    }
}

impl Drop for Models {
    fn drop(&mut self) {
        self.wanted.give_up();

        if let Some(coming) = self.coming.take() {
            coming.thread.join().ok();
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;
    use laurus_color::Primaries;

    use super::{light_of, light_through};

    const TEMPERATURES: [f32; 8] = [
        1000.0, 1800.0, 2000.0, 2700.0, 4000.0, 6500.0, 12_000.0, 40_000.0,
    ];
    const DEEPEST_TINTS: [[f32; 3]; 7] = [
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 1.0],
        [1.0, 0.0, 1.0],
        [0.0, 0.0, 1e-30],
    ];
    const MOST_TIMES_ITS_LUMINANCE_A_CHANNEL_REACHES: f32 = 16.0;

    fn luminance_of(light: Vec3) -> f32 {
        let weights = Primaries::WORKING.luminance_weights().expect("weights");

        light.dot(Vec3::from(weights.map(|weight| weight as f32)))
    }

    #[test]
    fn a_tint_leaves_a_lamp_its_luminance_and_never_needs_a_channel_far_past_it() {
        for kelvin in TEMPERATURES {
            let wanted = luminance_of(light_of(kelvin, Primaries::WORKING));

            for tint in DEEPEST_TINTS {
                let light = light_through(kelvin, tint);

                assert!(light.is_finite() && light.min_element() >= 0.0);
                assert!(
                    (luminance_of(light) - wanted).abs() <= wanted * 1e-5,
                    "{kelvin} {tint:?} {light}"
                );
                assert!(
                    light.max_element() <= wanted * MOST_TIMES_ITS_LUMINANCE_A_CHANNEL_REACHES,
                    "{kelvin} {tint:?} {light}"
                );
            }
        }
    }

    #[test]
    fn no_tint_and_a_grey_one_are_the_light_of_its_temperature_to_the_bit_and_black_is_none() {
        for kelvin in TEMPERATURES {
            let light = light_of(kelvin, Primaries::WORKING);

            assert_eq!(light_through(kelvin, [1.0; 3]), light);
            assert_eq!(light_through(kelvin, [0.3; 3]), light);
            assert_eq!(light_through(kelvin, [0.0; 3]), Vec3::ZERO);
        }
    }
}
