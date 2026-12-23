use std::collections::{BTreeMap, HashMap, HashSet};

use glam::{Affine3A, Mat3, Vec3};
use laurus_asset::{Cut, Follows, Material, Mesh, Model, Pages, Placing, Stuff};
use laurus_physics::{Barrier, Leaf, Sounds, Traced};
use rayon::prelude::*;

use super::laid_out;

const METRES_OFF_AT_MOST: f32 = 0.1;
const SHARE_OF_ITSELF_OFF_AT_MOST: f32 = 0.02;
const SURELY_KEPT: f32 = 0.5;
const MOST_TRIANGLES: usize = 1 << 17;
const MOST_TIMES_COARSER: usize = 16;

#[derive(Clone, Copy)]
struct Triangle {
    corners: [Vec3; 3],
    sounds: Sounds,
}

struct Hinges {
    swings_with: Vec<Option<u32>>,
    are_of_a_skeleton: Vec<bool>,
    at_rest: Vec<Affine3A>,
}

fn is_a_wall_of(material: &Material) -> Option<Sounds> {
    let sounds = match material.made_of() {
        Stuff::Stone => Sounds::Stone,
        Stuff::Wood => Sounds::Wood,
        Stuff::Glass => Sounds::Glass,
        Stuff::Cloth => Sounds::Cloth,
        Stuff::Metal => Sounds::Metal,
    };
    let is_full_of_holes = material.cut != Cut::Nothing && sounds != Sounds::Glass;
    let is_a_leaf = material.lets_through > 0.0 && sounds != Sounds::Cloth;

    (!is_full_of_holes && !is_a_leaf).then_some(sounds)
}

fn stops_a_sound_as(model: &Model, mesh: &Mesh) -> Option<Sounds> {
    is_a_wall_of(&model.materials[mesh.material as usize])
}

fn off_by_at_most(mesh: &Mesh, error: f32) -> Vec<[u32; 3]> {
    if mesh.hierarchy.is_empty() {
        return mesh.indices.as_chunks().0.to_vec();
    }

    mesh.hierarchy
        .off_by_at_most(error)
        .flat_map(|cluster| cluster.indices().collect::<Vec<_>>())
        .collect()
}

fn stretch(turned: Mat3) -> f32 {
    turned
        .x_axis
        .length()
        .max(turned.y_axis.length())
        .max(turned.z_axis.length())
}

impl Hinges {
    fn of(model: &Model) -> Self {
        Self {
            swings_with: model.rig.what_each_swings_with(),
            are_of_a_skeleton: model.rig.are_of_a_skeleton(),
            at_rest: model.rig.stands(&[]),
        }
    }

    fn is_worn_by_a_figure(&self, placing: &Placing) -> bool {
        match placing.follows {
            Follows::Nothing => false,
            Follows::Joint(joint) => self.are_of_a_skeleton[joint as usize],
            Follows::Skin(_) => true,
        }
    }

    fn swings_with(&self, placing: &Placing) -> Option<u32> {
        match placing.follows {
            Follows::Joint(joint) => self.swings_with[joint as usize],
            Follows::Nothing | Follows::Skin(_) => None,
        }
    }
}

fn placed_triangles(model: &Model, placings: &[&Placing], error: f32) -> Vec<Triangle> {
    placings
        .par_iter()
        .flat_map_iter(|placing| {
            let mesh = &model.meshes[placing.mesh as usize];
            let stops = stops_a_sound_as(model, mesh);
            let (turned, at) = laid_out(placing.rows);
            let (corners, _) = mesh.corners.as_chunks();

            let place = move |corner: u32| {
                let corner = mesh.grid.unpacked(&corners[corner as usize]);

                turned * Vec3::from(corner.position) + at
            };
            let across = 2.0 * mesh.grid.half * stretch(turned);
            let triangles = if across < Barrier::NARROWEST_HEARD || stops.is_none() {
                Vec::new()
            } else {
                off_by_at_most(mesh, error / stretch(turned).max(f32::MIN_POSITIVE))
            };

            triangles.into_iter().map(move |triangle| Triangle {
                corners: triangle.map(place),
                sounds: stops.unwrap_or_default(),
            })
        })
        .collect()
}

fn joined_within(triangles: &[Triangle], cell: f32) -> Traced {
    let mut joined = Traced::default();
    let mut cells: HashMap<[i64; 3], u32> = HashMap::new();
    let mut seen: HashSet<[u32; 3]> = HashSet::new();

    for Triangle { corners, sounds } in triangles {
        let corners = corners.map(|corner| {
            let within = (corner / cell).to_array().map(|step| step.round() as i64);

            *cells.entry(within).or_insert_with(|| {
                joined.points.push(corner);
                joined.points.len() as u32 - 1
            })
        });
        let mut sorted = corners;

        sorted.sort_unstable();

        let has_a_face = sorted[0] != sorted[1] && sorted[1] != sorted[2];

        if has_a_face && seen.insert(sorted) {
            joined.triangles.push(corners);
            joined.sounds.push(*sounds);
        }
    }

    joined
}

fn extent<'a>(triangles: impl IntoIterator<Item = &'a Triangle>) -> f32 {
    let (least, most) = triangles
        .into_iter()
        .flat_map(|triangle| &triangle.corners)
        .fold(
            (Vec3::INFINITY, Vec3::NEG_INFINITY),
            |(least, most), corner| (least.min(*corner), most.max(*corner)),
        );

    (most - least).max_element()
}

pub fn at_least_across(head: &Model) -> f32 {
    let hinges = Hinges::of(head);
    let mut middles = [Vec3::INFINITY, Vec3::NEG_INFINITY];
    let mut widest = 0.0_f32;

    for placing in &head.placings {
        let mesh = &head.meshes[placing.mesh as usize];

        if hinges.is_worn_by_a_figure(placing) || stops_a_sound_as(head, mesh).is_none() {
            continue;
        }

        let (turned, at) = laid_out(placing.rows);

        let middle = turned * Vec3::from(mesh.grid.centre) + at;
        let least = turned.row(0).length().min(turned.row(1).length());

        middles = [middles[0].min(middle), middles[1].max(middle)];
        widest = widest.max(mesh.grid.half * least.min(turned.row(2).length()));
    }

    widest.max((middles[1] - middles[0]).max_element())
}

pub fn pages_to_be_heard((head, across): (&Model, f32), mesh: usize, pages: &Pages) -> usize {
    if stops_a_sound_as(head, &head.meshes[mesh]).is_none() {
        return 1;
    }

    let error = (across * SHARE_OF_ITSELF_OFF_AT_MOST * SURELY_KEPT).min(METRES_OFF_AT_MOST);

    head.placings
        .iter()
        .filter(|placing| placing.mesh as usize == mesh)
        .map(|placing| {
            let stretch = stretch(laid_out(placing.rows).0).max(f32::MIN_POSITIVE);

            pages.count_off_by_at_most(error / stretch)
        })
        .max()
        .unwrap_or(1)
}

fn leaf_of(joint: u32, at_rest: Affine3A, mut traced: Traced) -> Option<Leaf> {
    let back = at_rest.inverse();

    if !back.is_finite() || traced.triangles.is_empty() {
        return None;
    }

    for point in &mut traced.points {
        *point = back.transform_point3(*point);
    }

    Some(Leaf {
        joint,
        at_rest,
        traced,
    })
}

pub fn barrier_of(model: &Model) -> Option<Barrier> {
    let hinges = Hinges::of(model);
    let mut swinging: BTreeMap<Option<u32>, Vec<&Placing>> = BTreeMap::new();

    for placing in &model.placings {
        if !hinges.is_worn_by_a_figure(placing) {
            swinging
                .entry(hinges.swings_with(placing))
                .or_default()
                .push(placing);
        }
    }

    let coarsest: Vec<(Option<u32>, Vec<Triangle>)> = swinging
        .iter()
        .map(|(with, placings)| (*with, placed_triangles(model, placings, f32::INFINITY)))
        .collect();

    let all = extent(coarsest.iter().flat_map(|(_, triangles)| triangles));
    let mut error = (all * SHARE_OF_ITSELF_OFF_AT_MOST).min(METRES_OFF_AT_MOST);

    if !(error.is_finite() && error > 0.0) {
        return None;
    }

    let mut leaves: Vec<(u32, f32)> = coarsest
        .iter()
        .filter(|(_, triangles)| !triangles.is_empty())
        .filter_map(|(with, triangles)| Some(((*with)?, extent(triangles))))
        .collect();

    leaves.sort_by(|(_, one), (_, other)| other.total_cmp(one));
    leaves.truncate(Barrier::MOST_LEAVES);

    let is_kept =
        |with: &Option<u32>| with.is_none_or(|joint| leaves.iter().any(|(kept, _)| *kept == joint));

    swinging.retain(|with, _| is_kept(with));

    for _ in 0..MOST_TIMES_COARSER {
        let mut joined: Vec<(Option<u32>, Traced)> = swinging
            .iter()
            .map(|(with, placings)| {
                let triangles = placed_triangles(model, placings, error);

                (*with, joined_within(&triangles, error))
            })
            .collect();

        let triangles: usize = joined.iter().map(|(_, one)| one.triangles.len()).sum();

        if triangles > MOST_TRIANGLES {
            error *= 2.0;

            continue;
        }

        let still = joined
            .extract_if(.., |(with, _)| with.is_none())
            .next()
            .map(|(_, still)| still)
            .unwrap_or_default();
        let leaves = joined
            .into_iter()
            .filter_map(|(with, traced)| {
                let joint = with?;

                leaf_of(joint, hinges.at_rest[joint as usize], traced)
            })
            .collect();

        return Barrier::of(still, leaves);
    }

    None
}

#[cfg(test)]
pub(crate) mod tests;
