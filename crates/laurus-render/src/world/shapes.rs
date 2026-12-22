use std::{collections::BTreeMap, iter, mem, sync::Arc};

use glam::{DVec3, Mat3, Vec3};
use laurus_core::{
    BYTES_OF_A_CORNER, BYTES_OF_A_HOLD, Beside, Besides, Grid, Group, Hierarchy, Stage, span,
};
use laurus_vk::Triangles;

use super::{
    AT_A_CORNER, AT_A_WORD, Loader, MaterialId, Mesh, MeshId, Part, Raster, Shape, World,
    brightest_of, cover_all, is_cut, is_waved, of_the_corners, of_the_holds, runs,
};
use crate::{
    bodies::{Held, reach_over, reaches_of},
    clustered::{self, Clustered, bytes_of_clusters},
    error::{Error, Result},
    eye::Basis,
    morphed::{self, Morphed},
    placings::Placings,
    scene::Placing,
    shaders,
    streaming::Wanting,
    swell::NO_SHORE,
    volume::shared_by_pairs,
};

const BYTES_OF_A_TRIANGLE: u64 = 12;
const BYTES_OF_A_TRACED_TRIANGLE: u64 = 64;
const AS_NEAR_AS_ONE_LOOKS: f32 = 1.0;
const PLACINGS_LOOKED_AT_IN_A_TURN: u32 = 1024;
const TURNS_UNTIL_ALL_ARE_LOOKED_AT: u32 = 32;

#[derive(Clone, Debug)]
pub struct Shaped {
    pub stages: u32,
    pub grid: Grid,
    pub corners: Vec<u8>,
    pub indices: Vec<u32>,
    pub besides: Besides<Vec<u8>>,
    pub parts: Vec<Part>,
    pub hierarchy: Hierarchy,
}

pub trait StoredShape: Send + Sync {
    fn begun_with(&self, stages: u32) -> Option<Shaped>;
}

#[derive(Clone)]
pub struct StreamedShape<'a> {
    pub begun: Shape<'a>,
    pub parts: &'a [Part],
    pub hierarchy: &'a Hierarchy,
    pub parts_of_the_whole: usize,
    pub stages: Vec<Stage>,
    pub from: Arc<dyn StoredShape>,
}

#[derive(Clone, Copy)]
pub(crate) struct Dress {
    number: u32,
    is_opaque: bool,
    nits: f32,
    shore: u32,
    is_waved: bool,
}

#[derive(Clone)]
pub(crate) struct ShapeSource {
    pub meshes: Vec<u32>,
    pub stages: Arc<[Stage]>,
    pub beside: Beside,
    pub dress: Dress,
    pub from: Arc<dyn StoredShape>,
}

pub(crate) struct Watching<'a> {
    pub basis: &'a Basis,
    pub eye: DVec3,
    pub a_metre_away: f32,
}

impl Shaped {
    const fn shape(&self) -> Shape<'_> {
        Shape {
            grid: self.grid,
            corners: self.corners.as_slice(),
            indices: self.indices.as_slice(),
            material: MaterialId(0),
            holds: &[],
            besides: Besides {
                what: self.besides.what,
                bytes: self.besides.bytes.as_slice(),
            },
            morphs: &[],
        }
    }
}

impl Dress {
    pub fn of(number: u32, material: &shaders::Material) -> Self {
        let is_waved = is_waved(material);

        Self {
            number,
            is_opaque: !is_cut(material) && material.transmission <= 0.0,
            nits: brightest_of(material.glow),
            shore: if is_waved && !runs(material) {
                material.ground
            } else {
                NO_SHORE
            },
            is_waved,
        }
    }

    fn may_be_streamed(&self) -> bool {
        self.nits <= 0.0 && !self.is_waved
    }
}

impl ShapeSource {
    pub fn bytes_with(&self) -> Vec<u64> {
        let of_a_corner = (BYTES_OF_A_CORNER + self.beside.bytes_a_corner()) as u64;

        self.stages
            .iter()
            .rev()
            .map(|stage| {
                u64::from(stage.corners) * of_a_corner
                    + u64::from(stage.covers) * (BYTES_OF_A_TRIANGLE + BYTES_OF_A_TRACED_TRIANGLE)
                    + bytes_of_clusters(stage)
            })
            .collect()
    }

    pub fn errors(&self) -> Vec<f32> {
        let brought_after = self
            .stages
            .iter()
            .skip(1)
            .map(|stage| stage.brings.as_ref().map_or(0.0, |brings| brings.error));
        let mut errors: Vec<f32> = brought_after.chain([0.0]).collect();

        errors.reverse();
        errors
    }

    pub fn level_with(&self, stages: u32) -> u32 {
        (self.stages.len() as u32).saturating_sub(stages)
    }

    pub fn stages_at(&self, level: u32) -> u32 {
        (self.stages.len() as u32).saturating_sub(level).max(1)
    }
}

impl Mesh {
    fn emptied(&self) -> Self {
        Self {
            count: 0,
            asks_for: None,
            raster: match self.raster {
                Raster::Alone => Raster::Alone,
                Raster::ForAll(_) | Raster::ByTheFirst => Raster::ByTheFirst,
            },
            ..self.worn_in(self.material, 0.0)
        }
    }

    fn own_bytes(&self) -> u64 {
        self.bottom.bytes()
            + if self.first_triangle == 0 && self.count > 0 {
                self.shared_bytes()
            } else {
                0
            }
    }

    fn shared_bytes(&self) -> u64 {
        self.corners.bytes()
            + self.indices.bytes()
            + self.besides.as_ref().map_or(0, |placed| placed.bytes())
            + self
                .clustered()
                .map_or(0, |clustered| clustered.placed.bytes())
    }
}

pub(crate) fn bytes_of<'a>(meshes: impl IntoIterator<Item = &'a Mesh>) -> u64 {
    meshes
        .into_iter()
        .filter(|mesh| mesh.count > 0)
        .map(Mesh::own_bytes)
        .sum()
}

pub(crate) fn as_many_as(mut meshes: Vec<Mesh>, parts: usize) -> Vec<Mesh> {
    let emptied: Vec<Mesh> = meshes
        .first()
        .into_iter()
        .flat_map(|first| iter::repeat_with(|| first.emptied()))
        .take(parts.saturating_sub(meshes.len()))
        .collect();

    meshes.extend(emptied);
    meshes
}

impl Loader {
    fn dress_of(&self, MaterialId(index): MaterialId) -> Result<Dress> {
        self.materials
            .get(index as usize)
            .map(|(numbered, material)| Dress::of(numbered.number, material))
            .ok_or(Error::NotOfThisWorld { index })
    }

    fn numbers(&mut self, meshes: Vec<Mesh>) -> Vec<u32> {
        meshes
            .into_iter()
            .map(|mesh| {
                let number = self.numbers.mesh();

                self.meshes.push((number, mesh));

                number
            })
            .collect()
    }

    pub fn meshes(
        &mut self,
        shape: &Shape<'_>,
        parts: &[Part],
        hierarchy: &Hierarchy,
    ) -> Result<Vec<MeshId>> {
        let dress = self.dress_of(shape.material)?;
        let meshes = self.laid(shape, parts, hierarchy, dress)?;

        Ok(self.numbers(meshes).into_iter().map(MeshId).collect())
    }

    pub fn streamed_meshes(&mut self, streamed: &StreamedShape<'_>) -> Result<Vec<MeshId>> {
        let StreamedShape {
            begun,
            parts,
            hierarchy,
            parts_of_the_whole,
            ref stages,
            ref from,
        } = *streamed;

        let dress = self.dress_of(begun.material)?;
        let is_streamed = dress.may_be_streamed() && !hierarchy.is_empty() && stages.len() > 1;
        let whole = if is_streamed {
            None
        } else {
            from.begun_with(stages.len() as u32)
        };

        let meshes = match &whole {
            Some(whole) => self.laid(&whole.shape(), &whole.parts, &whole.hierarchy, dress)?,
            None => self.laid(&begun, parts, hierarchy, dress)?,
        };
        let numbers = self.numbers(as_many_as(meshes, parts_of_the_whole));

        if is_streamed {
            self.shapes.push(ShapeSource {
                meshes: numbers.clone(),
                stages: stages.clone().into(),
                beside: begun.besides.what,
                dress,
                from: Arc::clone(from),
            });
        }

        Ok(numbers.into_iter().map(MeshId).collect())
    }

    pub(crate) fn begun_with(
        &mut self,
        shaped: &Shaped,
        source: &ShapeSource,
    ) -> Result<Vec<Mesh>> {
        let meshes = self.laid(
            &shaped.shape(),
            &shaped.parts,
            &shaped.hierarchy,
            source.dress,
        )?;

        Ok(as_many_as(meshes, source.meshes.len()))
    }

    fn laid(
        &mut self,
        shape: &Shape<'_>,
        parts: &[Part],
        hierarchy: &Hierarchy,
        dress: Dress,
    ) -> Result<Vec<Mesh>> {
        let Dress {
            number,
            is_opaque,
            nits,
            shore,
            ..
        } = dress;
        let corners = shape.corners.len() / BYTES_OF_A_CORNER;

        if let Some(corner) = shape
            .indices
            .iter()
            .chain(&hierarchy.corners)
            .copied()
            .find(|corner| *corner as usize >= corners)
        {
            return Err(Error::NoSuchCorner { corner, corners });
        }

        let holds = shape.holds.len() / BYTES_OF_A_HOLD;

        if !shape.holds.is_empty() && holds != corners {
            return Err(Error::NotHeldEverywhere { holds, corners });
        }

        let what = shape.besides.what;

        if !shape.besides.is_for(corners) {
            return Err(Error::NotBesideEveryCorner {
                bytes: shape.besides.bytes.len(),
                wanted: corners * what.bytes_a_corner(),
            });
        }

        if let Some(morph) = shape.morphs.iter().position(|morph| !morph.is_for(corners)) {
            return Err(Error::MorphOfAnotherMesh { morph, corners });
        }

        if !cover_all(parts, shape) {
            return Err(Error::PartsAreNotTheWhole {
                parts: parts.len(),
                corners,
                indices: shape.indices.len(),
            });
        }

        let is_cut_through = !hierarchy.is_empty() && !shape.deforms() && nits <= 0.0;
        let written = is_cut_through.then(|| {
            clustered::written(
                hierarchy,
                &shape.grid,
                shape.corners,
                (shape.indices.len() / 3) as u32,
            )
        });

        let besides: Vec<u8> = what
            .in_a_word()
            .to_ne_bytes()
            .into_iter()
            .chain(shape.besides.bytes.iter().copied())
            .collect();
        let of_the_clusters = written.iter().flat_map(|written| &written.indices);
        let indices: Vec<u8> = shape
            .indices
            .iter()
            .chain(of_the_clusters)
            .flat_map(|index| index.to_ne_bytes())
            .collect();
        let words = written.as_ref().map_or(0, |written| written.words.len());
        let morphed::Written {
            words: shifts,
            each: shifting,
        } = morphed::Written::of(shape.morphs, shape.holds);
        let shifts: Vec<u8> = shifts.iter().flat_map(|word| word.to_ne_bytes()).collect();

        self.staging(
            (shape.corners.len()
                + indices.len()
                + shape.holds.len()
                + besides.len()
                + words
                + shifts.len()) as u64,
        )?;

        let corners = self.load.place(&self.heap, shape.corners, AT_A_CORNER)?;
        let indices = self.load.place(&self.heap, &indices, AT_A_WORD)?;

        let besides = if what.is_anything() {
            Some(self.load.place(&self.heap, &besides, AT_A_WORD)?)
        } else {
            None
        };
        let holds = if shape.holds.is_empty() {
            None
        } else {
            Some(self.load.place(&self.heap, shape.holds, AT_A_WORD)?)
        };
        let morphed = if shifts.is_empty() {
            None
        } else {
            Some(Arc::new(Morphed {
                by: self.load.place(&self.heap, &shifts, AT_A_WORD)?,
                each: shifting,
            }))
        };
        let clustered = match written {
            Some(written) => Some(Clustered {
                placed: self.load.place(&self.heap, &written.words, AT_A_WORD)?,
                indices: shape.indices.len() as u32,
                pages: written.pages,
                clusters: written.clusters,
            }),
            None => None,
        };
        let mut raster = clustered.map_or(Raster::Alone, Raster::ForAll);
        let mut meshes = Vec::with_capacity(parts.len());
        let mut first_corner = 0;
        let mut first_index = 0;

        for part in parts {
            let own_corners = of_the_corners(shape.corners, first_corner, part.corners);
            let own_indices = &shape.indices[first_index..first_index + part.indices as usize];
            let own_holds = of_the_holds(shape.holds, first_corner, part.corners);
            let first_triangle = (first_index / 3) as u32;

            let bottom = self.load.bottom(&Triangles {
                vertices: &corners,
                bytes_a_vertex: BYTES_OF_A_CORNER as u32,
                indices: &indices,
                first_triangle,
                triangles: part.indices / 3,
                is_opaque,
            })?;
            let held = shape.deforms().then(|| Held {
                by: holds.clone(),
                reaches: reaches_of(own_corners, &shape.grid, own_holds),
                shared: shared_by_pairs(own_corners, &shape.grid, own_holds),
                morphed: morphed.clone(),
            });
            let glowing = if nits > 0.0 {
                let own = Shape {
                    indices: own_indices,
                    ..*shape
                };

                Some(self.glowing(&own, nits)?)
            } else {
                None
            };
            let of_the_next = match raster {
                Raster::Alone => Raster::Alone,
                Raster::ForAll(_) | Raster::ByTheFirst => Raster::ByTheFirst,
            };

            meshes.push(Mesh {
                grid: shape.grid,
                over: reach_over(own_corners),
                corners: corners.clone(),
                indices: indices.clone(),
                first_triangle,
                count: part.indices,
                bottom,
                is_opaque,
                held,
                besides: besides.clone(),
                material: number,
                shore,
                glowing,
                raster: mem::replace(&mut raster, of_the_next),
                asks_for: None,
                shaped_at: 0,
            });

            first_corner += part.corners as usize;
            first_index += part.indices as usize;
        }

        Ok(meshes)
    }
}

fn most_stretched_by(turned: &Mat3) -> f32 {
    let squared = turned.transpose() * *turned;

    [squared.x_axis, squared.y_axis, squared.z_axis]
        .into_iter()
        .map(|column| column.abs().element_sum())
        .fold(0.0, f32::max)
        .sqrt()
}

impl Watching<'_> {
    fn away(&self, placing: &Placing, centre: Vec3) -> Vec3 {
        (placing.at + (placing.turned * centre).as_dvec3() - self.eye).as_vec3()
    }

    fn may_be_off_by(&self, placing: &Placing, stretch: f32, group: &Group) -> f32 {
        let away = self.away(placing, group.around.centre.into()).length();

        self.a_metre_away * (away - group.around.radius * stretch).max(0.0) / stretch
    }

    fn wants(&self, placing: &Placing, stages: &[Stage]) -> (u32, f32) {
        let stretch = most_stretched_by(&placing.turned);
        let no_nearer = self.a_metre_away * AS_NEAR_AS_ONE_LOOKS / stretch;

        stages
            .iter()
            .enumerate()
            .rev()
            .find_map(|(before, stage)| {
                let brings = stage.brings.as_ref()?;
                let off_by = self.may_be_off_by(placing, stretch, brings);

                (brings.error > off_by).then_some((before as u32 + 1, off_by.max(no_nearer)))
            })
            .unwrap_or((1, f32::INFINITY))
    }

    fn may_see(&self, placing: &Placing, mesh: &Mesh) -> bool {
        let half = mesh.grid.half;
        let centre = Vec3::from(mesh.grid.centre) + mesh.over.centre * half;
        let radius = (mesh.over.half * half).length() * most_stretched_by(&placing.turned);

        self.may_see_a_ball(self.away(placing, centre), radius)
    }

    fn may_see_a_ball(&self, away: Vec3, radius: f32) -> bool {
        let Basis {
            forward,
            right,
            down,
            tangents,
        } = *self.basis;

        let ahead = away.dot(forward);
        let is_within = |across: Vec3, tangent: f32| {
            away.dot(across).abs() - ahead * tangent <= radius * (1.0 + tangent * tangent).sqrt()
        };

        ahead >= -radius && is_within(right, tangents.x) && is_within(down, tangents.y)
    }
}

impl World {
    pub(crate) fn asks_for_shapes(
        &self,
        placings: &Placings,
        watching: &Watching<'_>,
        (next, asks_for_all): (&mut u32, bool),
    ) {
        let slots = placings.slots();

        if slots == 0 || !self.streams.are_any_shapes() {
            return;
        }

        let _asks = span("ask for shapes");
        let looks = if asks_for_all {
            slots
        } else {
            (slots / TURNS_UNTIL_ALL_ARE_LOOKED_AT)
                .max(PLACINGS_LOOKED_AT_IN_A_TURN)
                .min(slots)
        };
        let first = *next % slots;

        let wanted = (first..slots).chain(0..first).take(looks as usize);
        let wanted = wanted.filter_map(|slot| {
            let placing = placings.get(slot)?;
            let mesh = self.mesh(placing.mesh).ok()?;
            let stream = mesh.asks_for?;
            let shape = self.streams.shape(stream)?;

            let (stages, may_be_off_by) = watching.wants(placing, &shape.stages);

            Some(Wanting {
                stream,
                level: shape.level_with(stages),
                may_be_off_by,
                is_seen: watching.may_see(placing, mesh),
            })
        });

        self.streams.hears_of_shapes(wanted);
        *next = (first + looks) % slots;
    }

    pub(crate) const fn reshaped(&self) -> u64 {
        self.reshaped
    }

    pub(crate) fn is_reshaped_since(&self, MeshId(number): MeshId, since: u64) -> bool {
        self.meshes
            .get(number as usize)
            .and_then(Option::as_deref)
            .is_some_and(|mesh| mesh.shaped_at > since)
    }

    pub(crate) fn slots_reshaped_since(
        &self,
        placings: &Placings,
        since: u64,
    ) -> impl Iterator<Item = u32> {
        placings
            .all()
            .filter(move |_| self.reshaped > since)
            .filter(move |(_, placing)| self.is_reshaped_since(placing.mesh, since))
            .map(|(slot, _)| slot)
    }

    pub(crate) fn reshapes(&mut self, stream: u32, meshes: Vec<Mesh>) -> Result<()> {
        let Some((parcel, numbers)) = self
            .streams
            .shape_of_a_parcel(stream)
            .map(|(parcel, shape)| (parcel, shape.meshes.clone()))
        else {
            return Ok(());
        };

        for mesh in &meshes {
            self.bottoms.hold(&mesh.bottom)?;
        }

        self.reshaped += 1;

        let worn: BTreeMap<u32, Vec<u32>> = self
            .parcels
            .get(&parcel)
            .into_iter()
            .flat_map(|contents| contents.outfits.values())
            .flat_map(|outfit| &outfit.meshes)
            .fold(BTreeMap::new(), |mut worn, (own, instead)| {
                worn.entry(*own).or_default().push(*instead);
                worn
            });

        let mut had = Vec::with_capacity(numbers.len());

        for (number, mut mesh) in numbers.iter().copied().zip(meshes) {
            mesh.asks_for = (numbers.first() == Some(&number)).then_some(stream);
            mesh.shaped_at = self.reshaped;

            for instead in worn.get(&number).into_iter().flatten() {
                if let Some(worn) = &mut self.meshes[*instead as usize] {
                    **worn = mesh.worn_in(worn.material, 0.0);
                }
            }

            had.extend(self.meshes[number as usize].replace(Box::new(mesh)));
        }

        for mesh in had {
            self.bottoms.let_go(&mesh.bottom);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests;
