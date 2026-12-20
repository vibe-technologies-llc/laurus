use std::iter;

use glam::{Affine3A, Quat, Vec3};

use crate::{
    error::{Error, Part, Result},
    gltf::{data::Data, document::Instancing},
};

const PLACES: &str = "TRANSLATION";
const TURNS: &str = "ROTATION";
const SIZES: &str = "SCALE";
const MOST_PLACED_BY_INSTANCES: usize = 1 << 20;

pub struct Instancer {
    left: usize,
}

impl Default for Instancer {
    fn default() -> Self {
        Self {
            left: MOST_PLACED_BY_INSTANCES,
        }
    }
}

fn told_of_each<const N: usize>(
    data: &Data<'_>,
    accessor: Option<usize>,
) -> Result<Option<Vec<[f32; N]>>> {
    accessor
        .map(|accessor| data.finite_floats(accessor))
        .transpose()
}

impl Instancer {
    fn counted(
        &mut self,
        data: &Data<'_>,
        node: usize,
        attributes: &[usize],
        meshes: usize,
    ) -> Result<usize> {
        let counts = attributes
            .iter()
            .map(|index| {
                data.document
                    .accessors
                    .get(*index)
                    .map(|accessor| accessor.count)
                    .ok_or(Error::Missing {
                        part: Part::Accessor,
                        index: *index,
                    })
            })
            .collect::<Result<Vec<_>>>()?;
        let count = counts[0];

        if counts.iter().any(|other| *other != count) {
            return Err(Error::UnevenInstances { node });
        }

        self.left = count
            .checked_mul(meshes.max(1))
            .and_then(|placed| self.left.checked_sub(placed))
            .ok_or(Error::TooManyInstances {
                node,
                most: MOST_PLACED_BY_INSTANCES,
            })?;

        Ok(count)
    }

    pub fn instances_of(
        &mut self,
        data: &Data<'_>,
        node: usize,
        instancing: &Instancing,
        meshes: usize,
    ) -> Result<Option<Vec<Affine3A>>> {
        let named = |name| instancing.attributes.get(name).copied();
        let told = [PLACES, TURNS, SIZES].map(named);
        let [places, turns, sizes] = told;

        let attributes: Vec<usize> = told.into_iter().flatten().collect();

        if attributes.is_empty() {
            return Ok(None);
        }

        let count = self.counted(data, node, &attributes, meshes)?;

        let places = told_of_each(data, places)?.unwrap_or_default();
        let turns = told_of_each(data, turns)?.unwrap_or_default();
        let sizes = told_of_each(data, sizes)?.unwrap_or_default();

        let one_after_another = |all: Vec<[f32; 3]>, without: Vec3| {
            all.into_iter().map(Vec3::from).chain(iter::repeat(without))
        };
        let turned = turns
            .into_iter()
            .map(|turned| Quat::from_array(turned).normalize())
            .chain(iter::repeat(Quat::IDENTITY));

        let instances: Vec<Affine3A> = one_after_another(sizes, Vec3::ONE)
            .zip(turned)
            .zip(one_after_another(places, Vec3::ZERO))
            .take(count)
            .map(|((size, turned), place)| {
                Affine3A::from_scale_rotation_translation(size, turned, place)
            })
            .collect();

        if instances.iter().all(Affine3A::is_finite) {
            Ok(Some(instances))
        } else {
            Err(Error::NotFinite {
                part: Part::Node,
                index: node,
            })
        }
    }
}
