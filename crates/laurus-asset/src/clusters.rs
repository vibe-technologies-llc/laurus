mod borders;
mod climb;
mod strays;
mod surface;

use std::iter;

use glam::Vec3;
use laurus_core::{BYTES_OF_A_CORNER, Grid};
use rayon::prelude::*;

use crate::{
    clusters::{borders::that_must_stay, climb::climbed, surface::Surface},
    error::Result,
    model::{Mesh, Model},
    packed::{Reader, Writer},
};

pub const MOST_CORNERS_OF_A_CLUSTER: usize = 128;
pub const MOST_TRIANGLES_OF_A_CLUSTER: usize = 128;

const MADE_BY_NONE: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sphere {
    pub centre: [f32; 3],
    pub radius: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Group {
    pub around: Sphere,
    pub error: f32,
    pub clusters: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cluster {
    pub made_by: Option<u32>,
    pub corners: u8,
    pub triangles: u8,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hierarchy {
    pub topmost: u32,
    pub groups: Vec<Group>,
    pub clusters: Vec<Cluster>,
    pub corners: Vec<u32>,
    pub triangles: Vec<[u8; 3]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OneCluster<'a> {
    pub corners: &'a [u32],
    pub triangles: &'a [[u8; 3]],
    pub made_by: Option<&'a Group>,
    pub goes_into: Option<&'a Group>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub from: [f32; 3],
    pub told_apart_a_metre_away: f32,
}

impl Sphere {
    fn holds(&self, other: &Self) -> bool {
        let [own, others] = [self, other].map(|sphere| Vec3::from(sphere.centre).as_dvec3());

        own.distance(others) + f64::from(other.radius) <= f64::from(self.radius)
    }

    fn is_sound(&self) -> bool {
        self.centre.iter().all(|part| part.is_finite())
            && self.radius.is_finite()
            && self.radius >= 0.0
    }
}

impl Group {
    fn is_sound(&self) -> bool {
        self.around.is_sound() && self.error.is_finite() && self.error >= 0.0 && self.clusters > 0
    }

    fn stands_above(&self, below: &Self) -> bool {
        self.error >= below.error && self.around.holds(&below.around)
    }
}

impl Seen {
    pub fn by_an_eye(from: [f32; 3], vertical_field: f32, pixels_high: f32, pixels: f32) -> Self {
        let pixels_of_a_metre = pixels_high * 0.5 / (vertical_field * 0.5).tan();

        Self {
            from,
            told_apart_a_metre_away: pixels / pixels_of_a_metre,
        }
    }

    pub fn is_served_by(&self, group: &Group) -> bool {
        let Sphere { centre, radius } = group.around;

        let away = Vec3::from(centre).distance(self.from.into()) - radius;

        group.error <= self.told_apart_a_metre_away * away.max(0.0)
    }
}

impl OneCluster<'_> {
    pub fn is_drawn(&self, seen: &Seen) -> bool {
        self.made_by.is_none_or(|group| seen.is_served_by(group))
            && self.goes_into.is_none_or(|group| !seen.is_served_by(group))
    }

    pub fn indices(&self) -> impl Iterator<Item = [u32; 3]> {
        self.triangles
            .iter()
            .map(|triangle| triangle.map(|corner| self.corners[usize::from(corner)]))
    }
}

impl Hierarchy {
    pub const fn is_empty(&self) -> bool {
        self.clusters.is_empty()
    }

    fn runs(&self) -> impl Iterator<Item = (Option<u32>, u32)> {
        let of_the_groups = (0..).zip(&self.groups);

        iter::once((None, self.topmost))
            .chain(of_the_groups.map(|(number, group)| (Some(number), group.clusters)))
    }

    fn each_goes_into(&self) -> impl Iterator<Item = Option<u32>> {
        self.runs()
            .flat_map(|(group, clusters)| iter::repeat_n(group, clusters as usize))
    }

    pub fn each(&self) -> impl Iterator<Item = OneCluster<'_>> {
        let group = |number: Option<u32>| number.map(|number| &self.groups[number as usize]);
        let mut corners = &self.corners[..];
        let mut triangles = &self.triangles[..];

        self.clusters
            .iter()
            .zip(self.each_goes_into())
            .map(move |(cluster, goes_into)| {
                let (own_corners, other_corners) = corners.split_at(cluster.corners.into());
                let (own_triangles, other_triangles) = triangles.split_at(cluster.triangles.into());

                corners = other_corners;
                triangles = other_triangles;

                OneCluster {
                    corners: own_corners,
                    triangles: own_triangles,
                    made_by: group(cluster.made_by),
                    goes_into: group(goes_into),
                }
            })
    }

    pub fn triangles_at_the_coarsest(&self) -> u64 {
        self.clusters[..self.topmost as usize]
            .iter()
            .map(|cluster| u64::from(cluster.triangles))
            .sum()
    }

    pub fn cut<'a>(&'a self, seen: &'a Seen) -> impl Iterator<Item = OneCluster<'a>> {
        self.each().filter(|cluster| cluster.is_drawn(seen))
    }

    fn adds_up(&self) -> bool {
        let clusters: u64 = self.runs().map(|(_, clusters)| u64::from(clusters)).sum();
        let corners: usize = self
            .clusters
            .iter()
            .map(|one| usize::from(one.corners))
            .sum();
        let triangles: usize = self
            .clusters
            .iter()
            .map(|one| usize::from(one.triangles))
            .sum();

        clusters == self.clusters.len() as u64
            && corners == self.corners.len()
            && triangles == self.triangles.len()
    }

    fn every_group_stands_above_what_made_its_clusters(&self) -> bool {
        let mut makes_something = vec![false; self.groups.len()];

        let each_stands_above = self
            .clusters
            .iter()
            .zip(self.each_goes_into())
            .filter_map(|(cluster, goes_into)| Some((cluster.made_by? as usize, goes_into)))
            .all(|(made_by, goes_into)| {
                let Some(below) = self.groups.get(made_by) else {
                    return false;
                };

                makes_something[made_by] = true;

                goes_into.is_none_or(|above| {
                    (above as usize) < made_by && self.groups[above as usize].stands_above(below)
                })
            });

        each_stands_above && makes_something.iter().all(|makes| *makes)
    }

    fn every_cluster_is_of(&self, mesh: &Mesh) -> bool {
        let corners = mesh.corners.len() / BYTES_OF_A_CORNER;
        let mut triangles_of_the_finest = 0;

        let each_is_sound = self.each().all(|cluster| {
            if cluster.made_by.is_none() {
                triangles_of_the_finest += cluster.triangles.len();
            }

            (1..=MOST_CORNERS_OF_A_CLUSTER).contains(&cluster.corners.len())
                && (1..=MOST_TRIANGLES_OF_A_CLUSTER).contains(&cluster.triangles.len())
                && cluster
                    .corners
                    .iter()
                    .all(|corner| (*corner as usize) < corners)
                && cluster
                    .triangles
                    .as_flattened()
                    .iter()
                    .all(|corner| usize::from(*corner) < cluster.corners.len())
        });

        each_is_sound && triangles_of_the_finest == mesh.triangles()
    }

    pub(crate) fn is_of(&self, mesh: &Mesh) -> bool {
        *self == Self::default()
            || (mesh.holds.is_empty()
                && self.groups.iter().all(Group::is_sound)
                && self.adds_up()
                && self.every_group_stands_above_what_made_its_clusters()
                && self.every_cluster_is_of(mesh))
    }

    pub(crate) fn write(&self, writer: &mut Writer) {
        writer.number(self.topmost);
        writer.each(&self.groups, |writer, group| {
            writer.floats(&group.around.centre);
            writer.floats(&[group.around.radius, group.error]);
            writer.number(group.clusters);
        });
        writer.each(&self.clusters, |writer, cluster| {
            writer.number(cluster.made_by.unwrap_or(MADE_BY_NONE));
            writer.byte(cluster.corners);
            writer.byte(cluster.triangles);
        });
        writer.numbers(&self.corners);
        writer.bytes(self.triangles.as_flattened());
    }

    pub(crate) fn read(reader: &mut Reader<'_>) -> Result<Self> {
        Ok(Self {
            topmost: reader.number()?,
            groups: reader.each(|reader| {
                Ok(Group {
                    around: Sphere {
                        centre: reader.floats()?,
                        radius: reader.float()?,
                    },
                    error: reader.float()?,
                    clusters: reader.number()?,
                })
            })?,
            clusters: reader.each(|reader| {
                Ok(Cluster {
                    made_by: Some(reader.number()?).filter(|group| *group != MADE_BY_NONE),
                    corners: reader.byte()?,
                    triangles: reader.byte()?,
                })
            })?,
            corners: reader.numbers()?,
            triangles: {
                let (triangles, rest) = reader.bytes()?.as_chunks::<3>();

                if !rest.is_empty() {
                    return Err(reader.unreadable());
                }

                triangles.to_vec()
            },
        })
    }
}

impl Model {
    pub fn in_hierarchies(self) -> Self {
        let surfaces: Vec<Option<Surface>> = self
            .meshes
            .par_iter()
            .map(|mesh| mesh.holds.is_empty().then(|| Surface::of(mesh)))
            .collect();
        let grids: Vec<Grid> = self.meshes.iter().map(|mesh| mesh.grid).collect();

        let stays = that_must_stay(&surfaces, &grids, &self.placings);

        let meshes = self
            .meshes
            .into_par_iter()
            .zip(surfaces)
            .zip(stays)
            .map(|((mesh, surface), stays)| Mesh {
                hierarchy: surface.map_or_else(Hierarchy::default, |surface| {
                    climbed(&surface, mesh.grid, &stays)
                }),
                ..mesh
            })
            .collect();

        Self { meshes, ..self }
    }
}

#[cfg(test)]
mod tests;
