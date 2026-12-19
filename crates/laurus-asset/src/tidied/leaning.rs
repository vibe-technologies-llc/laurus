use std::collections::HashMap;

use bevy_mikktspace::{Geometry, TangentSpace, generate_tangents};
use glam::Vec3;

const MOST_ROUND_ONE_PLACE: usize = 1024;

struct Spread<'a> {
    places: &'a [[f32; 3]],
    normals: &'a [Vec3],
    at: &'a [[f32; 2]],
    tangents: Vec<[f32; 4]>,
}

impl Geometry for Spread<'_> {
    fn num_faces(&self) -> usize {
        self.tangents.len() / 3
    }

    fn num_vertices_of_face(&self, _: usize) -> usize {
        3
    }

    fn position(&self, face: usize, corner: usize) -> [f32; 3] {
        self.places[face * 3 + corner]
    }

    fn normal(&self, face: usize, corner: usize) -> [f32; 3] {
        self.normals[face * 3 + corner].to_array()
    }

    fn tex_coord(&self, face: usize, corner: usize) -> [f32; 2] {
        self.at[face * 3 + corner]
    }

    fn set_tangent(&mut self, space: Option<TangentSpace>, face: usize, corner: usize) {
        let Some([x, y, z, handed_down_the_picture]) = space.map(|space| space.tangent_encoded())
        else {
            return;
        };

        if Vec3::new(x, y, z).is_normalized() {
            self.tangents[face * 3 + corner] = [x, y, z, -handed_down_the_picture];
        }
    }
}

pub fn flat_normals(places: &[[f32; 3]]) -> Vec<Vec3> {
    places
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|triangle| {
            let [a, b, c] = triangle.map(Vec3::from);

            [(b - a).cross(c - a).normalize_or(Vec3::Y); 3]
        })
        .collect()
}

fn most_round_one_place(places: &[[f32; 3]]) -> usize {
    let mut round: HashMap<[u32; 3], usize> = HashMap::new();

    for place in places {
        *round.entry(place.map(f32::to_bits)).or_default() += 1;
    }

    round.into_values().max().unwrap_or(0)
}

pub fn tangents(places: &[[f32; 3]], normals: &[Vec3], at: &[[f32; 2]]) -> Vec<[f32; 4]> {
    let corners_at_once = if most_round_one_place(places) > MOST_ROUND_ONE_PLACE {
        MOST_ROUND_ONE_PLACE * 3
    } else {
        places.len().max(3)
    };

    places
        .chunks(corners_at_once)
        .zip(normals.chunks(corners_at_once))
        .zip(at.chunks(corners_at_once))
        .flat_map(|((places, normals), at)| {
            let mut spread = Spread {
                places,
                normals,
                at,
                tangents: normals
                    .iter()
                    .map(|normal| normal.any_orthonormal_vector().extend(1.0).to_array())
                    .collect(),
            };

            if let Err(error) = generate_tangents(&mut spread) {
                tracing::warn!(
                    ?error,
                    "a mesh was given no tangents that follow its picture"
                );
            }

            spread.tangents
        })
        .collect()
}
