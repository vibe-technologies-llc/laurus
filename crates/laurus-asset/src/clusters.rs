mod borders;
mod climb;
mod pages;
mod strays;
mod surface;

use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
};

use glam::Vec3;
use laurus_core::{
    BYTES_OF_A_CORNER, Cluster, Grid, Group, Hierarchy, MOST_CORNERS_OF_A_CLUSTER,
    MOST_TRIANGLES_OF_A_CLUSTER, Sphere, span,
};
use rayon::prelude::*;

use crate::{
    clusters::{
        borders::{open_places_of, that_must_stay},
        climb::climbed,
        pages::laid_in_pages,
        surface::Surface,
    },
    error::Result,
    model::{Mesh, Model, Placing},
    packed::{Reader, Told, Writer},
};

const MADE_BY_NONE: u32 = u32::MAX;

pub(crate) use self::climb::sphere_about;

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

pub(crate) fn adds_up(hierarchy: &Hierarchy) -> bool {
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

pub(crate) fn write_cluster(writer: &mut Writer, cluster: &Cluster) {
    writer.number(cluster.made_by.unwrap_or(MADE_BY_NONE));
    writer.byte(cluster.corners);
    writer.byte(cluster.triangles);
}

pub(crate) fn read_cluster(reader: &mut Reader<'_>) -> Result<Cluster> {
    Ok(Cluster {
        made_by: Some(reader.number()?).filter(|group| *group != MADE_BY_NONE),
        corners: reader.byte()?,
        triangles: reader.byte()?,
    })
}

pub(crate) fn names_its_own_corners(hierarchy: &Hierarchy) -> bool {
    let mut triangles = &hierarchy.triangles[..];

    hierarchy.clusters.iter().all(|cluster| {
        triangles
            .split_off(..usize::from(cluster.triangles))
            .is_some_and(|own| {
                own.as_flattened()
                    .iter()
                    .all(|corner| *corner < cluster.corners)
            })
    })
}

impl Kept for Hierarchy {
    fn is_of(&self, mesh: &Mesh) -> bool {
        *self == Self::default()
            || (!mesh.deforms()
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
        writer.each(&self.clusters, write_cluster);
        writer.indices(&self.corners, Told::Sequence);
        writer.stream(
            self.triangles.as_flattened(),
            Told::Clusters {
                each: each_cluster_s(&self.clusters),
            },
        );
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
            clusters: reader.each(read_cluster)?,
            corners: reader.numbers()?,
            triangles: reader.triplets()?,
        })
    }
}

pub(crate) fn each_cluster_s(clusters: &[Cluster]) -> Vec<[u8; 2]> {
    clusters
        .iter()
        .map(|cluster| [cluster.corners, cluster.triangles])
        .collect()
}

fn hierarchies_of(
    meshes: &[&Mesh],
    placings: &[Placing],
    is_wanted: impl Fn(usize) -> bool + Sync,
) -> Vec<Hierarchy> {
    let surfaces: Vec<Option<Surface>> = meshes
        .par_iter()
        .map(|mesh| (!mesh.deforms()).then(|| Surface::of(mesh)))
        .collect();
    let grids: Vec<Grid> = meshes.iter().map(|mesh| mesh.grid).collect();

    let stays = that_must_stay(&surfaces, &grids, placings);

    surfaces
        .into_par_iter()
        .zip(stays)
        .zip(grids)
        .enumerate()
        .map_init(
            || span("cut a mesh into clusters"),
            |_, (number, ((surface, stays), grid))| {
                surface
                    .filter(|_| is_wanted(number))
                    .map_or_else(Hierarchy::default, |surface| {
                        climbed(&surface, grid, &stays)
                    })
            },
        )
        .collect()
}

fn hierarchy_that_keeps_its_borders(mesh: &Mesh) -> Hierarchy {
    if mesh.deforms() {
        return Hierarchy::default();
    }

    let _cuts = span("cut a mesh into clusters");

    let surface = Surface::of(mesh);
    let mut stays = vec![false; surface.places_met];

    for place in open_places_of(&surface) {
        stays[place as usize] = true;
    }

    climbed(&surface, mesh.grid, &stays)
}

impl Mesh {
    fn is_drawn_by(&mut self, hierarchy: &Hierarchy) {
        (self.hierarchy, self.pages) = laid_in_pages(hierarchy);
    }
}

impl Model {
    fn each_alternate_once(&self) -> Vec<BTreeMap<usize, usize>> {
        let mut stand_in: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();

        for worn in self.variants.iter().flat_map(|variant| &variant.worn) {
            if let Some(instead) = worn.instead {
                stand_in
                    .entry(worn.mesh as usize)
                    .or_default()
                    .insert(instead as usize);
            }
        }

        let most = stand_in.values().map(BTreeSet::len).max().unwrap_or(0);

        (0..most)
            .map(|nth| {
                stand_in
                    .iter()
                    .filter_map(|(mesh, instead)| Some((*mesh, *instead.iter().nth(nth)?)))
                    .collect()
            })
            .collect()
    }

    pub(crate) fn in_hierarchies_that_keep_their_borders(mut self) -> Self {
        for mesh in &mut self.meshes {
            let hierarchy = hierarchy_that_keeps_its_borders(mesh);

            mesh.is_drawn_by(&hierarchy);
        }

        self
    }

    pub fn in_hierarchies(mut self) -> Self {
        let meshes: Vec<&Mesh> = self.meshes.iter().collect();
        let own = hierarchies_of(&meshes, &self.placings, |_| true);

        let mut of_the_alternates = Vec::new();

        for stand_in in self.each_alternate_once() {
            let mut dressed = meshes.clone();

            for (mesh, instead) in &stand_in {
                dressed[*mesh] = &self.alternates[*instead];
            }

            let mut climbed = hierarchies_of(&dressed, &self.placings, |mesh| {
                stand_in.contains_key(&mesh)
            });

            of_the_alternates.extend(
                stand_in
                    .into_iter()
                    .map(|(mesh, instead)| (instead, mem::take(&mut climbed[mesh]))),
            );
        }

        for (mesh, hierarchy) in self.meshes.iter_mut().zip(own) {
            mesh.is_drawn_by(&hierarchy);
        }

        for (instead, hierarchy) in of_the_alternates {
            self.alternates[instead].is_drawn_by(&hierarchy);
        }

        self
    }
}

#[cfg(test)]
pub mod tests;
