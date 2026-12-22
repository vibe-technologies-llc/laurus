mod borders;
mod climb;
mod strays;
mod surface;

use glam::Vec3;
use laurus_core::{
    BYTES_OF_A_CORNER, Cluster, Grid, Group, Hierarchy, MOST_CORNERS_OF_A_CLUSTER,
    MOST_TRIANGLES_OF_A_CLUSTER, Sphere,
};
use rayon::prelude::*;

use crate::{
    clusters::{borders::that_must_stay, climb::climbed, surface::Surface},
    error::Result,
    model::{Mesh, Model},
    packed::{Reader, Writer},
};

const MADE_BY_NONE: u32 = u32::MAX;

pub(crate) trait Kept: Sized {
    fn is_of(&self, mesh: &Mesh) -> bool;
    fn write(&self, writer: &mut Writer);
    fn read(reader: &mut Reader<'_>) -> Result<Self>;
}

fn holds(sphere: &Sphere, other: &Sphere) -> bool {
    let [own, others] = [sphere, other].map(|sphere| Vec3::from(sphere.centre).as_dvec3());

    own.distance(others) + f64::from(other.radius) <= f64::from(sphere.radius)
}

fn is_a_sound_sphere(sphere: &Sphere) -> bool {
    sphere.centre.iter().all(|part| part.is_finite())
        && sphere.radius.is_finite()
        && sphere.radius >= 0.0
}

fn is_sound(group: &Group) -> bool {
    is_a_sound_sphere(&group.around)
        && group.error.is_finite()
        && group.error >= 0.0
        && group.clusters > 0
}

fn stands_above(group: &Group, below: &Group) -> bool {
    group.error >= below.error && holds(&group.around, &below.around)
}

fn adds_up(hierarchy: &Hierarchy) -> bool {
    let clusters: u64 = hierarchy
        .runs()
        .map(|(_, clusters)| u64::from(clusters))
        .sum();
    let corners: usize = hierarchy
        .clusters
        .iter()
        .map(|one| usize::from(one.corners))
        .sum();
    let triangles: usize = hierarchy
        .clusters
        .iter()
        .map(|one| usize::from(one.triangles))
        .sum();

    clusters == hierarchy.clusters.len() as u64
        && corners == hierarchy.corners.len()
        && triangles == hierarchy.triangles.len()
}

fn every_group_stands_above_what_made_its_clusters(hierarchy: &Hierarchy) -> bool {
    let mut makes_something = vec![false; hierarchy.groups.len()];

    let each_stands_above = hierarchy
        .clusters
        .iter()
        .zip(hierarchy.each_goes_into())
        .filter_map(|(cluster, goes_into)| Some((cluster.made_by? as usize, goes_into)))
        .all(|(made_by, goes_into)| {
            let Some(below) = hierarchy.groups.get(made_by) else {
                return false;
            };

            makes_something[made_by] = true;

            goes_into.is_none_or(|above| {
                (above as usize) < made_by && stands_above(&hierarchy.groups[above as usize], below)
            })
        });

    each_stands_above && makes_something.iter().all(|makes| *makes)
}

fn every_cluster_is_of(hierarchy: &Hierarchy, mesh: &Mesh) -> bool {
    let corners = mesh.corners.len() / BYTES_OF_A_CORNER;
    let mut triangles_of_the_finest = 0;

    let each_is_sound = hierarchy.each().all(|cluster| {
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

impl Kept for Hierarchy {
    fn is_of(&self, mesh: &Mesh) -> bool {
        *self == Self::default()
            || (mesh.holds.is_empty()
                && self.groups.iter().all(is_sound)
                && adds_up(self)
                && every_group_stands_above_what_made_its_clusters(self)
                && every_cluster_is_of(self, mesh))
    }

    fn write(&self, writer: &mut Writer) {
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

    fn read(reader: &mut Reader<'_>) -> Result<Self> {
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
