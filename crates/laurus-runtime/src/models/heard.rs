use std::collections::{HashMap, HashSet};

use glam::{Mat3, Vec3};
use laurus_asset::{Cut, Follows, Mesh, Model, Pages};
use laurus_physics::Barrier;
use rayon::prelude::*;

use super::laid_out;

const METRES_OFF_AT_MOST: f32 = 0.1;
const SHARE_OF_ITSELF_OFF_AT_MOST: f32 = 0.02;
const SURELY_KEPT: f32 = 0.5;
const MOST_TRIANGLES: usize = 1 << 17;
const MOST_TIMES_COARSER: usize = 16;

type Traced = (Vec<Vec3>, Vec<[u32; 3]>);

fn goes_on_through(model: &Model, mesh: &Mesh) -> bool {
    let material = &model.materials[mesh.material as usize];

    material.transmission > 0.0 || material.lets_through > 0.0 || material.cut != Cut::Nothing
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

fn placed_corners(model: &Model, error: f32) -> Vec<[Vec3; 3]> {
    model
        .placings
        .par_iter()
        .filter(|placing| !matches!(placing.follows, Follows::Skin(_)))
        .flat_map_iter(|placing| {
            let mesh = &model.meshes[placing.mesh as usize];
            let (turned, at) = laid_out(placing.rows);
            let (corners, _) = mesh.corners.as_chunks();

            let place = move |corner: u32| {
                let corner = mesh.grid.unpacked(&corners[corner as usize]);

                turned * Vec3::from(corner.position) + at
            };
            let across = 2.0 * mesh.grid.half * stretch(turned);
            let triangles = if across < Barrier::NARROWEST_HEARD || goes_on_through(model, mesh) {
                Vec::new()
            } else {
                off_by_at_most(mesh, error / stretch(turned).max(f32::MIN_POSITIVE))
            };

            triangles
                .into_iter()
                .map(move |triangle| triangle.map(place))
        })
        .collect()
}

fn joined_within(triangles: &[[Vec3; 3]], cell: f32) -> Traced {
    let mut points = Vec::new();
    let mut cells: HashMap<[i64; 3], u32> = HashMap::new();
    let mut seen: HashSet<[u32; 3]> = HashSet::new();
    let mut joined = Vec::new();

    for triangle in triangles {
        let corners = triangle.map(|corner| {
            let within = (corner / cell).to_array().map(|step| step.round() as i64);

            *cells.entry(within).or_insert_with(|| {
                points.push(corner);
                points.len() as u32 - 1
            })
        });
        let mut sorted = corners;

        sorted.sort_unstable();

        let has_a_face = sorted[0] != sorted[1] && sorted[1] != sorted[2];

        if has_a_face && seen.insert(sorted) {
            joined.push(corners);
        }
    }

    (points, joined)
}

fn extent(triangles: &[[Vec3; 3]]) -> f32 {
    let (least, most) = triangles.iter().flatten().fold(
        (Vec3::INFINITY, Vec3::NEG_INFINITY),
        |(least, most), corner| (least.min(*corner), most.max(*corner)),
    );

    (most - least).max_element()
}

pub fn at_least_across(head: &Model) -> f32 {
    let mut middles = [Vec3::INFINITY, Vec3::NEG_INFINITY];
    let mut widest = 0.0_f32;

    for placing in &head.placings {
        let mesh = &head.meshes[placing.mesh as usize];

        if matches!(placing.follows, Follows::Skin(_)) || goes_on_through(head, mesh) {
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
    if goes_on_through(head, &head.meshes[mesh]) {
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

pub fn barrier_of(model: &Model) -> Option<Barrier> {
    let coarsest = placed_corners(model, f32::INFINITY);
    let mut error = (extent(&coarsest) * SHARE_OF_ITSELF_OFF_AT_MOST).min(METRES_OFF_AT_MOST);

    if coarsest.is_empty() || !(error.is_finite() && error > 0.0) {
        return None;
    }

    for _ in 0..MOST_TIMES_COARSER {
        let (points, triangles) = joined_within(&placed_corners(model, error), error);

        if triangles.len() <= MOST_TRIANGLES {
            return Barrier::of(&points, triangles);
        }

        error *= 2.0;
    }

    None
}

#[cfg(test)]
mod tests;
