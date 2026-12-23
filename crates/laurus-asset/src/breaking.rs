mod cells;
mod faces;
mod flat;
mod solid;

use std::{collections::BTreeMap, iter, result};

use glam::{DVec3, Vec3};
use laurus_core::{Beside, Besides, Sets, Through, packed_spot, packed_tint, span};
use rayon::prelude::*;

pub use self::flat::{Cutout, FlatChip};
use self::{
    cells::{Cells, Cornered, Polygon},
    faces::Section,
    solid::{Side, Solid},
};
use crate::{
    error::{Error, Result},
    model::{
        Chip, Cut, Follows, Inside, MOST_CHIPS, Material, Mesh, Model, Placing, Reflects, Surface,
        Textured, Touch,
    },
    tidied::{Rough, Spots},
};

const FEWEST_CHIPS: u32 = 2;
const LEAST_SHARE_OF_AN_EVEN_CHIP: f64 = 0.02;
const CUBIC_METRES_OF_THE_LEAST_CHIP: f64 = 1e-9;
const MOST_TIMES_IT_IS_CUT_ANEW: usize = 8;
const ROUGHNESS_OF_THE_INSIDE: f32 = 0.9;
const GREY_OF_THE_INSIDE: [f32; 4] = [0.4, 0.4, 0.4, 1.0];
const ALONG_ANYTHING: [f32; 4] = [1.0, 0.0, 0.0, 1.0];

#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum Uncut {
    #[error("joints or shapes of its own move it, and only what keeps its shape is cut")]
    IsPosed,
    #[error("no part of it is closed, and {open_edges} edges have a triangle on one side only")]
    NotClosed { open_edges: usize },
    #[error("it is {metres} metres across, more than is ever cut")]
    TooLarge { metres: f64 },
    #[error("there is no inside to it")]
    HasNoInside,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cutting {
    pieces: u32,
    seed: u32,
    through: Option<Through>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Dressed {
    material: u32,
    what_stands_beside: u32,
}

#[derive(Clone, Copy, Default)]
struct Bulk {
    cubic_metres: f64,
    moment: DVec3,
}

struct Hewn {
    outside: Vec<(usize, Polygon)>,
    inside: Vec<(DVec3, Polygon)>,
    touches: BTreeMap<usize, f64>,
    bulk: Bulk,
}

impl Cutting {
    pub fn into(pieces: u32, seed: u32) -> Self {
        Self {
            pieces: pieces.clamp(FEWEST_CHIPS, MOST_CHIPS as u32),
            seed,
            through: None,
        }
    }

    #[must_use]
    pub const fn seen_through(self, through: Option<Through>) -> Self {
        Self { through, ..self }
    }

    pub const fn pieces(self) -> u32 {
        self.pieces
    }

    pub const fn seed(self) -> u32 {
        self.seed
    }

    pub const fn through(self) -> Option<Through> {
        self.through
    }
}

impl Bulk {
    fn takes(&mut self, polygon: &Polygon, about: DVec3, times: f64) {
        for corners in fanned(polygon) {
            let [a, b, c] = corners.map(|corner| corner.at - about);

            let sixth = a.dot(b.cross(c)) / 6.0 * times;

            self.cubic_metres += sixth;
            self.moment += (a + b + c) * (sixth / 4.0);
        }
    }

    fn middle(&self, about: DVec3) -> DVec3 {
        about + self.moment / self.cubic_metres
    }
}

impl Hewn {
    const fn nothing() -> Self {
        Self {
            outside: Vec::new(),
            inside: Vec::new(),
            touches: BTreeMap::new(),
            bulk: Bulk {
                cubic_metres: 0.0,
                moment: DVec3::ZERO,
            },
        }
    }

    fn touches(&self) -> Vec<Touch> {
        self.touches
            .iter()
            .map(|(chip, square_metres)| Touch {
                chip: *chip as u32,
                square_metres: *square_metres as f32,
            })
            .collect()
    }

    fn reach(&self) -> [DVec3; 2] {
        let outside = self.outside.iter().map(|(_, polygon)| polygon);
        let inside = self.inside.iter().map(|(_, polygon)| polygon);

        outside.chain(inside).flatten().fold(
            [DVec3::INFINITY, DVec3::NEG_INFINITY],
            |[least, most], corner| [least.min(corner.at), most.max(corner.at)],
        )
    }
}

fn fanned(polygon: &Polygon) -> impl Iterator<Item = [&Cornered; 3]> {
    polygon
        .windows(2)
        .skip(1)
        .map(|pair| [&polygon[0], &pair[0], &pair[1]])
}

fn square_metres(polygon: &Polygon) -> f64 {
    fanned(polygon)
        .map(|[a, b, c]| (b.at - a.at).cross(c.at - a.at).length() / 2.0)
        .sum()
}

fn hewn_from(solid: &Solid, cells: &Cells) -> Vec<Hewn> {
    let about = solid.middle();
    let mut hewn: Vec<Hewn> = cells.sites.iter().map(|_| Hewn::nothing()).collect();

    let outside: Vec<Vec<(usize, Polygon)>> = solid
        .sides
        .par_iter()
        .map_init(
            || span("part sides"),
            |_, side| cells.parts_of(solid.places_of(side)),
        )
        .collect();

    for (number, (side, parts)) in solid.sides.iter().zip(outside).enumerate() {
        for (cell, polygon) in parts {
            let hewn = &mut hewn[cell];

            if side.is_of_a_solid {
                hewn.bulk.takes(&polygon, about, 1.0);
            }

            hewn.outside.push((number, polygon));
        }
    }

    let capped: Vec<_> = cells
        .faces()
        .into_par_iter()
        .map_init(
            || span("cap pieces"),
            |_, face| (Section::of(solid, &face).caps(&face, cells), face),
        )
        .collect();

    for (caps, face) in capped {
        let [one, other] = face.between;
        let toward = face.plane.toward;

        for cap in caps {
            let square_metres = square_metres(&cap.polygon);
            let turned: Polygon = cap.polygon.iter().rev().copied().collect();

            for (cell, beside, toward, polygon) in [
                (one, other, toward, cap.polygon),
                (other, one, -toward, turned),
            ] {
                let hewn = &mut hewn[cell];

                hewn.bulk.takes(&polygon, about, f64::from(cap.times));
                *hewn.touches.entry(beside).or_default() += square_metres;
                hewn.inside.push((toward, polygon));
            }
        }
    }

    hewn
}

fn nothing_yet(what: Beside) -> Rough {
    Rough {
        places: Vec::new(),
        normals: Some(Vec::new()),
        tangents: Some(Vec::new()),
        at: Vec::new(),
        holds: Vec::new(),
        besides: Besides {
            what,
            bytes: Vec::new(),
        },
        indices: Vec::new(),
        morphs: Vec::new(),
        spots: Spots::Exactly,
    }
}

impl Rough {
    fn takes_a_fan_of(&mut self, corners: usize) {
        let first = (self.places.len() - corners) as u32;

        self.indices.extend(
            (1..corners as u32 - 1).flat_map(|corner| [first, first + corner, first + corner + 1]),
        );
    }

    fn takes_a_corner(&mut self, at: DVec3, normal: Vec3, tangent: [f32; 4], spot: [f32; 2]) {
        self.places.push(at.as_vec3().to_array());
        self.at.push(spot);

        if let Some(normals) = &mut self.normals {
            normals.push(normal);
        }

        if let Some(tangents) = &mut self.tangents {
            tangents.push(tangent);
        }
    }

    fn takes_of_the_inside(&mut self, polygon: &Polygon, toward: DVec3, middle: DVec3) {
        let (right, down) = toward.any_orthonormal_pair();
        let normal = toward.as_vec3();
        let along = right.as_vec3().extend(1.0).to_array();

        for corner in polygon {
            let spot = [right, down].map(|axis| corner.at.dot(axis) as f32);

            self.takes_a_corner(corner.at - middle, normal, along, spot);
        }

        self.takes_a_fan_of(polygon.len());
    }

    fn takes_of_the_outside(
        &mut self,
        (model, solid): (&Model, &Solid),
        side: &Side,
        polygon: &Polygon,
        middle: DVec3,
    ) {
        let mesh = &model.meshes[model.placings[side.placing].mesh as usize];
        let worn = solid.worn_by(model, side);
        let handed = worn[0].tangent[3];

        for Cornered { at, shares } in polygon {
            let shares = shares.as_vec3().to_array();
            let blend = |of: [f32; 3]| {
                of.iter()
                    .zip(shares)
                    .map(|(part, share)| part * share)
                    .sum()
            };
            let normal = [0, 1, 2].map(|axis| blend(worn.map(|corner| corner.normal[axis])));
            let along = [0, 1, 2].map(|axis| blend(worn.map(|corner| corner.tangent[axis])));

            let [x, y, z] = along;

            let tangent = if along == [0.0; 3] {
                ALONG_ANYTHING
            } else {
                [x, y, z, handed]
            };

            self.takes_a_corner(
                *at - middle,
                Vec3::from(normal).normalize_or(Vec3::Y),
                tangent,
                [0, 1].map(|axis| blend(worn.map(|corner| corner.at[axis]))),
            );

            if mesh.besides.what.is_tinted {
                let tints = side
                    .corners_of_the_mesh
                    .map(|corner| mesh.besides.tint(corner as usize));

                self.besides.bytes.extend(packed_tint(
                    [0, 1, 2, 3].map(|part| blend(tints.map(|tint| tint[part]))),
                ));
            }

            for set in 1..=mesh.besides.what.sets {
                let spots = side
                    .corners_of_the_mesh
                    .map(|corner| mesh.besides.spot(corner as usize, set).unwrap_or_default());

                self.besides.bytes.extend(packed_spot(
                    [0, 1].map(|axis| blend(spots.map(|spot| spot[axis]))),
                ));
            }
        }

        self.takes_a_fan_of(polygon.len());
    }
}

fn material_of_most(model: &Model, solid: &Solid) -> Option<Material> {
    let mut areas: BTreeMap<u32, f64> = BTreeMap::new();

    for side in &solid.sides {
        let mesh = model.placings[side.placing].mesh as usize;
        let [a, b, c] = solid.places_of(side);

        *areas.entry(model.meshes[mesh].material).or_default() += (b - a).cross(c - a).length();
    }

    let (material, _) = areas
        .into_iter()
        .max_by(|(_, one), (_, other)| one.total_cmp(other))?;

    model.materials.get(material as usize).copied()
}

fn material_of_the_inside(outside: Material) -> Material {
    let is_seen_through = outside.transmission > 0.0;
    let [red, green, blue, _] = outside.colour.factor;
    let bare = Material {
        colour: Textured {
            factor: GREY_OF_THE_INSIDE,
            texture: None,
        },
        surface: Surface::MetalAndRoughness {
            metalness: 0.0,
            roughness: ROUGHNESS_OF_THE_INSIDE,
            texture: None,
        },
        glow: Textured {
            factor: [0.0; 3],
            texture: None,
        },
        relief: Textured {
            factor: 0.0,
            texture: None,
        },
        cut: Cut::Nothing,
        transmission: outside.transmission,
        index: outside.index,
        inside: Inside::Nothing,
        lets_through: 0.0,
        reflects: Reflects::AS_ITS_INDEX_SAYS,
        sets: Sets::THE_CORNERS_OWN,
        said_to_be: outside.said_to_be,
    };

    if !is_seen_through {
        return bare;
    }

    let surface = match outside.surface {
        Surface::MetalAndRoughness {
            metalness,
            roughness,
            ..
        } => Surface::MetalAndRoughness {
            metalness,
            roughness,
            texture: None,
        },

        Surface::SpecularAndGloss {
            specular, gloss, ..
        } => Surface::SpecularAndGloss {
            specular,
            gloss,
            texture: None,
        },
    };

    Material {
        colour: Textured {
            factor: [red, green, blue, 1.0],
            texture: None,
        },
        surface,
        inside: outside.inside,
        ..bare
    }
}

struct Shaped {
    chip: Chip,
    meshes: Vec<Mesh>,
}

fn shaped((model, solid): (&Model, &Solid), materials: &[Material], hewn: &Hewn) -> Shaped {
    let middle = hewn.bulk.middle(solid.middle()).as_vec3();
    let about = middle.as_dvec3();
    let of_the_inside = Dressed {
        material: materials.len() as u32 - 1,
        what_stands_beside: Beside::NOTHING.in_a_word(),
    };
    let mut rough: BTreeMap<Dressed, Rough> = BTreeMap::new();

    for (side, polygon) in &hewn.outside {
        let side = &solid.sides[*side];
        let mesh = &model.meshes[model.placings[side.placing].mesh as usize];
        let what = mesh.besides.what;

        let dressed = Dressed {
            material: mesh.material,
            what_stands_beside: what.in_a_word(),
        };

        rough
            .entry(dressed)
            .or_insert_with(|| nothing_yet(what))
            .takes_of_the_outside((model, solid), side, polygon, about);
    }

    for (toward, polygon) in &hewn.inside {
        rough
            .entry(of_the_inside)
            .or_insert_with(|| nothing_yet(Beside::NOTHING))
            .takes_of_the_inside(polygon, *toward, about);
    }

    let meshes: Vec<Mesh> = rough
        .into_iter()
        .filter_map(|(Dressed { material, .. }, rough)| {
            let (mesh, _) = rough.tidied(&materials[material as usize], material);

            mesh
        })
        .collect();

    Shaped {
        chip: Chip {
            middle: middle.to_array(),
            reach: hewn.reach().map(|at| at.as_vec3().to_array()),
            cubic_metres: hewn.bulk.cubic_metres as f32,
            placings: meshes.len() as u32,
            touches: hewn.touches(),
        },
        meshes,
    }
}

fn hewn_evenly(solid: &Solid, sites: Vec<DVec3>) -> result::Result<(Vec<Hewn>, Vec<DVec3>), Uncut> {
    let mut cells = Cells {
        sites,
        across: solid.across(),
    };

    for _ in 0..MOST_TIMES_IT_IS_CUT_ANEW {
        let hewn = hewn_from(solid, &cells);
        let whole: f64 = hewn.iter().map(|hewn| hewn.bulk.cubic_metres).sum();

        let least = whole / hewn.len() as f64 * LEAST_SHARE_OF_AN_EVEN_CHIP;
        let is_enough =
            |hewn: &Hewn| hewn.bulk.cubic_metres > least.max(CUBIC_METRES_OF_THE_LEAST_CHIP);

        if hewn.iter().all(is_enough) {
            return Ok((hewn, cells.sites));
        }

        let mut enough = hewn.iter().map(is_enough);

        cells.sites.retain(|_| enough.next().unwrap_or(false));

        if cells.sites.len() < FEWEST_CHIPS as usize {
            break;
        }
    }

    Err(Uncut::HasNoInside)
}

fn at(middle: [f32; 3]) -> [[f32; 4]; 3] {
    let [x, y, z] = middle;

    [[1.0, 0.0, 0.0, x], [0.0, 1.0, 0.0, y], [0.0, 0.0, 1.0, z]]
}

pub fn chipped(model: &Model, cutting: Cutting) -> Result<Model> {
    let solid = Solid::of(model).map_err(Error::Uncut)?;
    let sites = solid.sites(cutting).map_err(Error::Uncut)?;

    let (hewn, _) = hewn_evenly(&solid, sites).map_err(Error::Uncut)?;
    let outside = material_of_most(model, &solid).ok_or(Error::Uncut(Uncut::HasNoInside))?;
    let materials: Vec<Material> = model
        .materials
        .iter()
        .copied()
        .chain([material_of_the_inside(outside)])
        .collect();

    let shaped: Vec<Shaped> = hewn
        .par_iter()
        .map_init(
            || span("shape pieces"),
            |_, hewn| shaped((model, &solid), &materials, hewn),
        )
        .collect();

    let mut cut = Model {
        textures: model.textures.clone(),
        edged: model.edged.clone(),
        materials,
        slots: model.slots.clone(),
        ..Model::default()
    };

    for Shaped { chip, meshes } in shaped {
        let first = cut.meshes.len() as u32;

        cut.placings
            .extend((first..first + meshes.len() as u32).map(|mesh| Placing {
                mesh,
                rows: at(chip.middle),
                follows: Follows::Nothing,
                morphs: None,
            }));
        cut.meshes.extend(meshes);
        cut.chips.push(chip);
    }

    let mut cut = cut.in_hierarchies();

    for placing in &mut cut.placings {
        placing.rows = at([0.0; 3]);
    }

    Ok(cut)
}

impl Model {
    #[must_use]
    pub fn beside_its_chips(self, chips: Self) -> Self {
        let before = self.meshes.len() as u32;
        let of_the_chips = chips.placings.into_iter().map(|placing| Placing {
            mesh: before + placing.mesh,
            ..placing
        });

        Self {
            textures: chips.textures,
            edged: chips.edged,
            materials: chips.materials,
            meshes: iter::chain(self.meshes, chips.meshes).collect(),
            placings: iter::chain(self.placings, of_the_chips).collect(),
            chips: chips.chips,
            ..self
        }
    }
}
