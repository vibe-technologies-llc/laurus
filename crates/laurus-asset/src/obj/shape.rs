use std::{collections::BTreeMap, ops::Range};

use glam::Vec3;
use laurus_color::Transfer;
use laurus_core::span;
use rayon::prelude::*;

use super::scanned::{Corner, NONE, Says, Scanned};
use crate::{
    brought::{
        polygon::{Triangle, cut},
        smoothed::{Faces, Smoothing},
        told::Told,
        welded::{Numbered, Welded},
    },
    gltf::document::{Mesh, Node, Primitive, PrimitiveExtensions},
};

const TRIANGLES: u32 = 4;
const COUNTED_TO: f32 = 255.0;

#[derive(Clone, Debug)]
struct Run {
    material: usize,
    smoothing: Smoothing,
    faces: Range<u32>,
}

#[derive(Debug, Default)]
struct Piece {
    name: String,
    runs: Vec<Run>,
}

#[derive(Debug, Default)]
pub struct Pieces {
    pieces: Vec<Piece>,
    pub materials: Vec<String>,
}

struct Shape {
    material: usize,
    places: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    spots: Vec<[f32; 2]>,
    tints: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

struct Worked {
    normals: Vec<Vec3>,
}

fn place_of<T: Ord + Clone>(places: &mut BTreeMap<T, usize>, one: &T, next: usize) -> usize {
    *places.entry(one.clone()).or_insert(next)
}

impl Pieces {
    pub fn names(&self) -> Vec<String> {
        self.pieces
            .iter()
            .filter(|piece| !piece.name.is_empty())
            .map(|piece| piece.name.clone())
            .collect()
    }

    pub fn of(scanned: &Scanned) -> Self {
        let has_objects = scanned
            .says
            .iter()
            .any(|(_, says)| matches!(says, Says::Object(_)));
        let says_what_is_smooth = scanned
            .says
            .iter()
            .any(|(_, says)| matches!(says, Says::Smooth(_)));

        let mut pieces = Self::default();
        let mut piece_named = BTreeMap::new();
        let mut material_named = BTreeMap::new();

        let mut name = String::new();
        let mut material = String::new();
        let mut smoothing = if says_what_is_smooth {
            Smoothing::Flat
        } else {
            Smoothing::WhereItHardlyFolds
        };
        let mut from = 0;

        let faces = scanned.ends.len() as u32;
        let ends = scanned
            .says
            .iter()
            .map(|(at, says)| (*at, Some(says)))
            .chain([(faces, None)]);

        for (to, says) in ends {
            if to > from {
                let piece = place_of(&mut piece_named, &name, pieces.pieces.len());

                if piece == pieces.pieces.len() {
                    pieces.pieces.push(Piece {
                        name: name.clone(),
                        runs: Vec::new(),
                    });
                }

                let worn = place_of(&mut material_named, &material, pieces.materials.len());

                if worn == pieces.materials.len() {
                    pieces.materials.push(material.clone());
                }

                pieces.pieces[piece].runs.push(Run {
                    material: worn,
                    smoothing,
                    faces: from..to,
                });
                from = to;
            }

            match says {
                Some(Says::Object(said)) => name.clone_from(said),
                Some(Says::Group(said)) if !has_objects => name.clone_from(said),
                Some(Says::Material(said)) => material.clone_from(said),
                Some(Says::Smooth(0)) => smoothing = Smoothing::Flat,
                Some(Says::Smooth(group)) => smoothing = Smoothing::Group(*group),
                Some(Says::Group(_)) | None => {}
            }
        }

        pieces
    }

    pub fn told(self, mut scanned: Scanned, told: &mut Told, materials: &[usize]) {
        let _shapes = span("shape an OBJ");

        lit(&mut scanned.tints);

        let shapes: Vec<Vec<Shape>> = self
            .pieces
            .par_iter()
            .map(|piece| piece.shapes(&scanned))
            .collect();
        let origin = scanned.origin;

        drop(scanned);

        for (piece, shapes) in self.pieces.into_iter().zip(shapes) {
            let primitives = shapes
                .into_iter()
                .filter(|shape| !shape.indices.is_empty())
                .map(|shape| shape.told(told, materials))
                .collect::<Vec<_>>();

            if primitives.is_empty() {
                continue;
            }

            let document = &mut told.document;

            document.nodes.push(Node {
                name: (!piece.name.is_empty()).then_some(piece.name),
                mesh: Some(document.meshes.len()),
                translation: Some(origin),
                ..Node::default()
            });
            document.meshes.push(Mesh {
                primitives,
                weights: Vec::new(),
                extras: serde_json::Value::Null,
            });
        }
    }
}

fn lit(tints: &mut [[f32; 3]]) {
    let most = tints.as_flattened().iter().copied().fold(0.0, f32::max);
    let whole = if most > 1.0 { COUNTED_TO } else { 1.0 };

    tints.par_iter_mut().for_each(|tint| {
        *tint = tint
            .map(|part| Transfer::Srgb.decoded(f64::from((part / whole).clamp(0.0, 1.0))) as f32);
    });
}

impl Piece {
    fn corners<'a>(&'a self, scanned: &'a Scanned) -> impl Iterator<Item = &'a Corner> + Clone {
        self.runs
            .iter()
            .flat_map(|run| run.faces.clone())
            .flat_map(|face| scanned.face(face))
    }

    fn worked_out(&self, scanned: &Scanned) -> Option<Worked> {
        if self.corners(scanned).all(|corner| corner.normal != NONE) {
            return None;
        }

        let numbered = Numbered::over(self.corners(scanned).map(|corner| corner.place));
        let mut places = vec![Vec3::ZERO; numbered.count()];
        let mut corners = Vec::new();
        let mut ends = Vec::new();
        let mut smoothing = Vec::new();

        for run in &self.runs {
            for face in run.faces.clone() {
                for corner in scanned.face(face) {
                    let number = numbered.of(corner.place);

                    places[number as usize] = Vec3::from(scanned.places[corner.place as usize]);
                    corners.push(number);
                }

                ends.push(corners.len() as u32);
                smoothing.push(run.smoothing);
            }
        }

        let normals = Faces {
            places: &places,
            corners: &corners,
            ends: &ends,
            smoothing: &smoothing,
        }
        .normals();

        Some(Worked { normals })
    }

    fn shapes(&self, scanned: &Scanned) -> Vec<Shape> {
        let worked = self.worked_out(scanned);
        let mut by_material: BTreeMap<usize, Vec<(Range<u32>, usize)>> = BTreeMap::new();
        let mut order = Vec::new();
        let mut before = 0;

        for run in &self.runs {
            let runs = by_material.entry(run.material).or_insert_with(|| {
                order.push(run.material);

                Vec::new()
            });

            runs.push((run.faces.clone(), before));
            before += run
                .faces
                .clone()
                .map(|face| scanned.face(face).len())
                .sum::<usize>();
        }

        order
            .into_iter()
            .filter_map(|material| Some((material, by_material.remove(&material)?)))
            .collect::<Vec<_>>()
            .into_par_iter()
            .map(|(material, runs)| Shape::of(scanned, worked.as_ref(), material, &runs))
            .collect()
    }
}

impl Shape {
    fn of(
        scanned: &Scanned,
        worked: Option<&Worked>,
        material: usize,
        runs: &[(Range<u32>, usize)],
    ) -> Self {
        let all = runs
            .iter()
            .flat_map(|(faces, _)| faces.clone())
            .flat_map(|face| scanned.face(face));

        let mut welding = Welded::over(all.map(|corner| corner.place));
        let mut indices = Vec::new();
        let mut around: Vec<Vec3> = Vec::new();
        let mut welded: Vec<u32> = Vec::new();
        let mut triangles: Vec<Triangle> = Vec::new();

        for (faces, before) in runs {
            let mut at = *before;

            for face in faces.clone() {
                let corners = scanned.face(face);

                around.clear();
                welded.clear();
                triangles.clear();

                for corner in corners {
                    let normal = scanned
                        .normals
                        .get(corner.normal as usize)
                        .copied()
                        .or_else(|| Some(worked?.normals.get(at)?.to_array()))
                        .unwrap_or([0.0, 1.0, 0.0]);

                    around.push(Vec3::from(scanned.places[corner.place as usize]));
                    welded.push(welding.corner(corner.place, (*corner, normal)));
                    at += 1;
                }

                cut(&around, &mut triangles);
                indices.extend(
                    triangles
                        .iter()
                        .flatten()
                        .map(|corner| welded[*corner as usize]),
                );
            }
        }

        Self::welded(scanned, material, &welding.corners, indices)
    }

    fn told(self, told: &mut Told, materials: &[usize]) -> Primitive {
        let mut attributes = BTreeMap::from([
            ("POSITION".to_owned(), told.floats(&self.places)),
            ("NORMAL".to_owned(), told.floats(&self.normals)),
        ]);

        if !self.spots.is_empty() {
            attributes.insert("TEXCOORD_0".to_owned(), told.floats(&self.spots));
        }

        if !self.tints.is_empty() {
            attributes.insert("COLOR_0".to_owned(), told.floats(&self.tints));
        }

        Primitive {
            attributes,
            indices: Some(told.indices(&self.indices)),
            material: materials.get(self.material).copied(),
            mode: TRIANGLES,
            targets: Vec::new(),
            extensions: PrimitiveExtensions::default(),
        }
    }
}

impl Shape {
    fn welded(
        scanned: &Scanned,
        material: usize,
        corners: &[(Corner, [f32; 3])],
        indices: Vec<u32>,
    ) -> Self {
        let has_spots = corners.iter().any(|(corner, _)| corner.spot != NONE);
        let spot_of = |(corner, _): &(Corner, [f32; 3])| {
            let [across, up] = scanned
                .spots
                .get(corner.spot as usize)
                .copied()
                .unwrap_or_default();

            [across, 1.0 - up]
        };
        let tint_of = |(corner, _): &(Corner, [f32; 3])| {
            let [red, green, blue] = scanned.tints[corner.place as usize];

            [red, green, blue, 1.0]
        };

        Self {
            material,
            places: corners
                .iter()
                .map(|(corner, _)| scanned.places[corner.place as usize])
                .collect(),
            normals: corners.iter().map(|(_, normal)| *normal).collect(),
            spots: if has_spots {
                corners.iter().map(spot_of).collect()
            } else {
                Vec::new()
            },
            tints: if scanned.tints.is_empty() {
                Vec::new()
            } else {
                corners.iter().map(tint_of).collect()
            },
            indices,
        }
    }
}
