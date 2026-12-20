use std::collections::HashMap;

use glam::{Vec2, Vec3};
use laurus_core::{BYTES_OF_A_CORNER, spot_of_a_corner};

use crate::{model::Mesh, sparser::joined_by_their_triangles, tidied::place_of};

pub struct Surface {
    pub first_alike: Vec<u32>,
    pub triangles: Vec<[u32; 3]>,
    pub stands_at: Vec<u32>,
    pub places_met: usize,
    pub places: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub tints: Vec<[f32; 4]>,
    pub sets: usize,
    pub reach_of_its_piece: Vec<f32>,
    spots: Vec<Vec2>,
    steps_of_the_texture: Vec<f32>,
}

#[derive(Clone, Copy)]
struct Reach {
    least: Vec3,
    most: Vec3,
}

impl Reach {
    const OF_NOTHING: Self = Self {
        least: Vec3::INFINITY,
        most: Vec3::NEG_INFINITY,
    };

    fn takes_in(&mut self, place: Vec3) {
        self.least = self.least.min(place);
        self.most = self.most.max(place);
    }
}

impl Surface {
    pub fn of(mesh: &Mesh) -> Self {
        let (corners, _) = mesh.corners.as_chunks::<BYTES_OF_A_CORNER>();

        let mut alike = HashMap::with_capacity(corners.len());
        let mut first_alike = Vec::new();

        let becomes: Vec<u32> = corners
            .iter()
            .enumerate()
            .map(|(number, corner)| {
                let key = (corner, mesh.besides.of_corner(number));

                *alike.entry(key).or_insert_with(|| {
                    first_alike.push(number as u32);

                    first_alike.len() as u32 - 1
                })
            })
            .collect();
        let triangles = mesh
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|triangle| triangle.map(|corner| becomes[corner as usize]))
            .collect();

        let of_each = || first_alike.iter().map(|corner| *corner as usize);
        let packed = || of_each().map(|corner| &corners[corner]);

        let mut places_met = HashMap::with_capacity(first_alike.len());

        let stands_at = packed()
            .map(|corner| {
                let next = places_met.len() as u32;

                *places_met.entry(place_of(corner)).or_insert(next)
            })
            .collect();

        let sets = 1 + mesh.besides.what.sets;
        let spots = of_each()
            .flat_map(|corner| {
                let own = spot_of_a_corner(&corners[corner]);

                (0..sets).map(move |set| mesh.besides.spot(corner, set).unwrap_or(own).into())
            })
            .collect();
        let tints = of_each()
            .filter(|_| mesh.besides.what.is_tinted)
            .map(|corner| mesh.besides.tint(corner))
            .collect();

        let surface = Self {
            triangles,
            stands_at,
            places_met: places_met.len(),
            places: packed()
                .map(|corner| Vec3::from(place_of(corner).map(f32::from)))
                .collect(),
            normals: packed()
                .map(|corner| mesh.grid.unpacked(corner).normal.into())
                .collect(),
            tints,
            sets: sets.into(),
            spots,
            reach_of_its_piece: Vec::new(),
            steps_of_the_texture: Vec::new(),
            first_alike,
        };

        Self {
            steps_of_the_texture: surface.steps_its_textures_take(),
            reach_of_its_piece: surface.reach_of_each_piece(),
            ..surface
        }
    }

    pub fn spots_of(&self, corner: u32) -> &[Vec2] {
        &self.spots[corner as usize * self.sets..][..self.sets]
    }

    pub fn steps_a_texture_takes_at(&self, corner: u32) -> &[f32] {
        &self.steps_of_the_texture[corner as usize * self.sets..][..self.sets]
    }

    pub fn place_under(&self, corner: u32) -> usize {
        self.stands_at[corner as usize] as usize
    }

    fn steps_its_textures_take(&self) -> Vec<f32> {
        let mut areas = vec![[0.0; 2]; self.spots.len()];

        for triangle in &self.triangles {
            let [a, b, c] = triangle.map(|corner| self.places[corner as usize].as_dvec3());

            let area = (b - a).cross(c - a).length();

            for set in 0..self.sets {
                let [a, b, c] = triangle.map(|corner| self.spots_of(corner)[set].as_dvec2());

                let area_of_the_texture = (b - a).perp_dot(c - a).abs();

                for corner in triangle {
                    let sums = &mut areas[*corner as usize * self.sets + set];

                    sums[0] += area;
                    sums[1] += area_of_the_texture;
                }
            }
        }

        areas
            .iter()
            .map(|[area, of_the_texture]: &[f64; 2]| (area / of_the_texture).sqrt() as f32)
            .map(|steps| if steps.is_finite() { steps } else { 0.0 })
            .collect()
    }

    fn reach_of_each_piece(&self) -> Vec<f32> {
        let of_places: Vec<[u32; 3]> = self
            .triangles
            .iter()
            .map(|triangle| triangle.map(|corner| self.stands_at[corner as usize]))
            .collect();
        let mut joined = joined_by_their_triangles(self.places_met, &of_places);
        let mut reaches = vec![Reach::OF_NOTHING; self.places_met];

        for (place, at) in self.places.iter().zip(&self.stands_at) {
            reaches[joined.root(*at) as usize].takes_in(*place);
        }

        self.stands_at
            .iter()
            .map(|at| {
                let Reach { least, most } = reaches[joined.root(*at) as usize];

                least.distance(most)
            })
            .collect()
    }
}
