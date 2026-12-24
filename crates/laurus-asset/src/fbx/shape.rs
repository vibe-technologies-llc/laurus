use std::collections::BTreeMap;

use fbx_rs::{Mesh, Scene, SkinDeformer, SkinningMethod, VertexAttribute};
use glam::{DAffine3, DMat4, DQuat, DVec3, EulerRot, Vec3};
use laurus_color::Transfer;
use laurus_core::span;
use rayon::prelude::*;
use serde_json::json;

use super::{
    Hierarchy, STANDS_AS_ITS_PARENT_WITHIN, affine_of,
    material::{Materials, Worn},
    morphs::{Morphed, Morphs, Shifted},
    walked::Walked,
};
use crate::{
    brought::{
        smoothed::{Faces, Smoothing},
        told::Told,
        welded::Welded,
    },
    error::Result,
    gltf::document::{self, Node, Primitive, PrimitiveExtensions, Skin},
};

const TRIANGLES: u32 = 4;
const MOST_SETS: usize = 4;
const CENTIMETRES_IN_A_METRE: f64 = 100.0;
const WHITE: [f32; 4] = [1.0; 4];

#[derive(Clone, Copy, PartialEq)]
struct Corner {
    place: u32,
    normal: [f32; 3],
    spots: [[f32; 2]; MOST_SETS],
    tint: [f32; 4],
}

struct Shape {
    corners: Vec<Corner>,
    from: Vec<u32>,
    indices: Vec<u32>,
}

struct Drawing<'a> {
    mesh: &'a Mesh,
    normals: Vec<[f32; 3]>,
    begins: Vec<u32>,
}

struct Pull<'a> {
    skin: &'a SkinDeformer,
    joint_of: Vec<Option<usize>>,
    joints: Vec<usize>,
}

struct Primed<'a> {
    shape: &'a Shape,
    material: Option<usize>,
    sets: usize,
}

pub struct Shapes<'a, 'b> {
    pub scene: &'a Scene,
    pub hierarchy: &'b Hierarchy,
    pub walked: &'b Walked,
    pub materials: Materials<'a>,
    pub told: &'b mut Told,
    pub model: &'b str,
}

fn vector<const N: usize>(attribute: &VertexAttribute<N>, corner: usize) -> Option<[f32; N]> {
    attribute
        .get(corner)
        .map(|value| value.map(|part| part as f32))
}

pub fn places_of(mesh: &Mesh) -> Vec<Vec3> {
    mesh.positions()
        .values()
        .iter()
        .map(|place| Vec3::from(place.map(|part| part as f32)))
        .collect()
}

impl Shape {
    fn each<T>(&self, of: impl Fn(&Corner) -> T) -> Vec<T> {
        self.corners.iter().map(of).collect()
    }
}

impl<'a> Drawing<'a> {
    fn of(mesh: &'a Mesh, says_what_is_smooth: bool) -> Self {
        let mut before = 0;

        let begins = mesh
            .faces()
            .iter()
            .map(|face| {
                let begins = before;

                before += face.count.saturating_sub(2);

                begins
            })
            .collect();

        let is_to_be_worked_out =
            mesh.normals().is_none() || mesh.generated_normals() && !says_what_is_smooth;
        let normals = match mesh.normals() {
            Some(normals) if !is_to_be_worked_out => (0..mesh.num_corners())
                .into_par_iter()
                .map(|corner| vector(normals, corner).unwrap_or_default())
                .collect(),

            _ => worked_out(mesh),
        };

        Self {
            mesh,
            normals,
            begins,
        }
    }

    fn triangles_of(&self, face: u32) -> &'a [u32] {
        let count = self
            .mesh
            .faces()
            .get(face as usize)
            .map_or(0, |face| face.count.saturating_sub(2) as usize);
        let from = self.begins.get(face as usize).copied().unwrap_or(0) as usize;

        self.mesh
            .triangles()
            .get(from * 3..(from + count) * 3)
            .unwrap_or_default()
    }

    fn shape(&self, faces: &[u32], sets: &[&VertexAttribute<2>]) -> Shape {
        let places = self.mesh.positions().indices();
        let tints = self.mesh.color_sets().first().map(fbx_rs::ColorSet::color);

        let corners = faces
            .iter()
            .flat_map(|face| self.triangles_of(*face))
            .map(|corner| places[*corner as usize]);
        let mut welded = Welded::over(corners);
        let mut from = Vec::new();

        let indices = faces
            .iter()
            .flat_map(|face| self.triangles_of(*face))
            .map(|corner| {
                let at = *corner as usize;
                let place = places[at];
                let mut spots = [[0.0; 2]; MOST_SETS];

                for (spot, set) in spots.iter_mut().zip(sets) {
                    let [across, up] = vector(set, at).unwrap_or_default();

                    *spot = [across, 1.0 - up];
                }

                let number = welded.corner(
                    place,
                    Corner {
                        place,
                        normal: self.normals[at],
                        spots,
                        tint: tints.and_then(|tints| vector(tints, at)).map_or(WHITE, lit),
                    },
                );

                if number as usize == from.len() {
                    from.push(*corner);
                }

                number
            })
            .collect();

        Shape {
            corners: welded.corners,
            from,
            indices,
        }
    }
}

fn lit([red, green, blue, alpha]: [f32; 4]) -> [f32; 4] {
    let [red, green, blue] = [red, green, blue]
        .map(|part| Transfer::Srgb.decoded(f64::from(part.clamp(0.0, 1.0))) as f32);

    [red, green, blue, alpha]
}

fn worked_out(mesh: &Mesh) -> Vec<[f32; 3]> {
    let places = places_of(mesh);
    let of_the_corners = mesh.positions().indices();
    let faces: Vec<_> = mesh.faces().iter().filter(|face| face.count > 0).collect();

    let each = || {
        faces
            .iter()
            .flat_map(|face| face.begin as usize..(face.begin + face.count) as usize)
    };
    let corners: Vec<u32> = each().map(|corner| of_the_corners[corner]).collect();
    let ends: Vec<u32> = faces
        .iter()
        .scan(0, |all, face| {
            *all += face.count;

            Some(*all)
        })
        .collect();

    let worked = Faces {
        places: &places,
        corners: &corners,
        ends: &ends,
        smoothing: &vec![Smoothing::WhereItHardlyFolds; faces.len()],
    }
    .normals();
    let mut normals = vec![[0.0; 3]; of_the_corners.len()];

    for (corner, normal) in each().zip(worked) {
        normals[corner] = normal.to_array();
    }

    normals
}

fn sets_named<'a>(mesh: &'a Mesh, names: &[String]) -> Vec<&'a VertexAttribute<2>> {
    let sets = mesh.uv_sets();
    let Some(first) = sets.first() else {
        return Vec::new();
    };

    let named = |name: &String| {
        sets.iter()
            .find(|set| set.name() == name)
            .unwrap_or(first)
            .uv()
    };

    if names.is_empty() {
        return vec![first.uv()];
    }

    names.iter().take(MOST_SETS).map(named).collect()
}

impl<'a> Pull<'a> {
    fn of(scene: &'a Scene, mesh: &Mesh, first: usize) -> Option<Self> {
        let skin = scene
            .skin_deformers()
            .get(*mesh.skin_deformers().first()?)?;
        let mut joints = Vec::new();

        let joint_of = skin
            .clusters
            .iter()
            .map(|cluster| {
                let bone = scene.skin_clusters().get(*cluster)?.bone_node?;

                (bone >= first).then(|| {
                    joints.push(*cluster);

                    joints.len() - 1
                })
            })
            .collect();

        (!joints.is_empty()).then_some(Self {
            skin,
            joint_of,
            joints,
        })
    }

    fn on(&self, place: u32) -> [[f32; 4]; 2] {
        let own = [
            [self.joints.len() as f32, 0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0, 0.0],
        ];
        let Some(vertex) = self.skin.vertices.get(place as usize) else {
            return own;
        };

        let from = vertex.weight_begin;
        let mut pulls: Vec<(usize, f32)> = self
            .skin
            .weights
            .get(from..from + vertex.num_weights)
            .unwrap_or_default()
            .iter()
            .filter_map(|pull| {
                let joint = self.joint_of.get(pull.cluster_index).copied()??;

                Some((joint, pull.weight as f32))
            })
            .filter(|(_, share)| share.is_finite() && *share > 0.0)
            .collect();

        if pulls.is_empty() {
            return own;
        }

        pulls.sort_by(|(_, one), (_, other)| other.total_cmp(one));

        let of = |part: fn(&(usize, f32)) -> f32| {
            std::array::from_fn(|at| pulls.get(at).map_or(0.0, part))
        };

        [of(|(joint, _)| *joint as f32), of(|(_, share)| *share)]
    }
}

fn columns_of(affine: DAffine3) -> [f32; 16] {
    DMat4::from(affine).as_mat4().to_cols_array()
}

impl Shapes<'_, '_> {
    fn is_said_to_be_smooth(&self, mesh: &Mesh) -> bool {
        mesh.source_id()
            .is_some_and(|id| self.walked.says_what_is_smooth.contains(&id))
    }

    fn mesh(
        &mut self,
        mesh: &Mesh,
        materials: &[usize],
        pull: Option<&Pull<'_>>,
        morphs: &Morphs<'_>,
    ) -> Result<Option<usize>> {
        let drawing = Drawing::of(mesh, self.is_said_to_be_smooth(mesh));
        let shifted = morphs.shifted(mesh, &drawing.normals);
        let mut primitives = Vec::new();

        for part in mesh.parts() {
            let material = materials.get(part.material_slot() as usize).copied();
            let Worn { index, sets } = self.materials.told(self.told, material)?;
            let sets = sets_named(mesh, &sets);
            let shape = drawing.shape(part.face_indices(), &sets);

            if shape.indices.is_empty() {
                continue;
            }

            primitives.push(self.primitive(
                mesh,
                &Primed {
                    shape: &shape,
                    material: index,
                    sets: sets.len(),
                },
                pull,
                &shifted,
            ));
        }

        if primitives.is_empty() {
            return Ok(None);
        }

        let document = &mut self.told.document;

        document.meshes.push(document::Mesh {
            primitives,
            weights: morphs.at_rest(),
            extras: json!({ "targetNames": morphs.names() }),
        });

        Ok(Some(document.meshes.len() - 1))
    }

    fn primitive(
        &mut self,
        mesh: &Mesh,
        Primed {
            shape,
            material,
            sets,
        }: &Primed<'_>,
        pull: Option<&Pull<'_>>,
        shifted: &[Shifted],
    ) -> Primitive {
        let told = &mut *self.told;
        let places = mesh.positions().values();
        let mut attributes = BTreeMap::new();

        let mut is = |name: String, column: usize| attributes.insert(name, column);

        is(
            "POSITION".to_owned(),
            told.floats(
                &shape.each(|corner| places[corner.place as usize].map(|part| part as f32)),
            ),
        );
        is(
            "NORMAL".to_owned(),
            told.floats(&shape.each(|corner| corner.normal)),
        );

        for set in 0..*sets {
            is(
                format!("TEXCOORD_{set}"),
                told.floats(&shape.each(|corner| corner.spots[set])),
            );
        }

        if !mesh.color_sets().is_empty() {
            is(
                "COLOR_0".to_owned(),
                told.floats(&shape.each(|corner| corner.tint)),
            );
        }

        if let Some(pull) = pull {
            let pulls = shape.each(|corner| pull.on(corner.place));

            for (part, name) in ["JOINTS_0", "WEIGHTS_0"].into_iter().enumerate() {
                let column: Vec<[f32; 4]> = pulls.iter().map(|pull| pull[part]).collect();

                is(name.to_owned(), told.floats(&column));
            }
        }

        let targets = shifted
            .iter()
            .map(|shifted| {
                let places = shape.each(|corner| shifted.places[corner.place as usize].to_array());
                let normals: Vec<[f32; 3]> = shape
                    .from
                    .iter()
                    .map(|corner| shifted.normal(*corner))
                    .collect();

                BTreeMap::from([
                    ("POSITION".to_owned(), told.floats(&places)),
                    ("NORMAL".to_owned(), told.floats(&normals)),
                ])
            })
            .collect();

        Primitive {
            attributes,
            indices: Some(told.indices(&shape.indices)),
            material: *material,
            mode: TRIANGLES,
            targets,
            extensions: PrimitiveExtensions::default(),
        }
    }

    fn lies_askew(&self, node: usize, mesh: &Mesh) -> DAffine3 {
        let node = &self.scene.nodes()[node];
        let askew = node.source_id().and_then(|id| self.walked.askew.get(&id));

        let Some(askew) = askew.filter(|_| mesh.instances().len() > 1) else {
            return affine_of(node.geometry_to_node());
        };

        let metres = self.walked.centimetres_in_a_unit / CENTIMETRES_IN_A_METRE;
        let mirrored = DAffine3::from_scale(if mesh.reversed_winding() {
            DVec3::new(1.0, 1.0, -1.0)
        } else {
            DVec3::ONE
        });
        let [x, y, z] = askew.rotation.map(f64::to_radians);

        let askew = DAffine3::from_scale_rotation_translation(
            askew.scaling.into(),
            DQuat::from_euler(EulerRot::ZYX, z, y, x),
            DVec3::from(askew.translation) * metres,
        );

        mirrored * askew * mirrored
    }

    fn skin(&mut self, node: usize, within: DAffine3, pull: &Pull<'_>) -> usize {
        let clusters = pull
            .joints
            .iter()
            .map(|cluster| &self.scene.skin_clusters()[*cluster]);
        let bones = clusters
            .clone()
            .filter_map(|cluster| cluster.bone_node)
            .map(|bone| self.hierarchy.number(bone));
        let joints = bones.chain([self.hierarchy.number(node)]).collect();

        let into_the_joints: Vec<[f32; 16]> = clusters
            .map(|cluster| affine_of(&cluster.geometry_to_bone))
            .chain([within])
            .map(columns_of)
            .collect();
        let inverse_bind_matrices = Some(self.told.floats(&into_the_joints));
        let skins = &mut self.told.document.skins;

        skins.push(Skin {
            inverse_bind_matrices,
            joints,
        });

        skins.len() - 1
    }

    fn stands_on(
        &mut self,
        node: usize,
        within: DAffine3,
        mesh: usize,
        skin: Option<usize>,
    ) -> usize {
        let number = self.hierarchy.number(node);
        let nodes = &mut self.told.document.nodes;

        if within.abs_diff_eq(DAffine3::IDENTITY, STANDS_AS_ITS_PARENT_WITHIN) {
            nodes[number].mesh = Some(mesh);
            nodes[number].skin = skin;

            return number;
        }

        let below = nodes.len();

        nodes[number].children.push(below);
        nodes.push(Node {
            matrix: Some(columns_of(within)),
            mesh: Some(mesh),
            skin,
            ..Node::default()
        });

        below
    }

    fn tells_what_is_left_out(&self, mesh: &Mesh) {
        let mut left_out = Vec::new();
        let skins = mesh.skin_deformers();
        let skin = skins
            .first()
            .and_then(|skin| self.scene.skin_deformers().get(*skin));

        if skins.len() > 1 {
            left_out.push("all but the first of its skins");
        }

        if skin.is_some_and(|skin| {
            matches!(
                skin.skinning_method,
                SkinningMethod::DualQuaternion | SkinningMethod::BlendedDqLinear
            )
        }) {
            left_out.push("how its skin keeps its girth as it twists");
        }

        if mesh.color_sets().len() > 1 {
            left_out.push("all but the first of its colours");
        }

        if !left_out.is_empty() {
            tracing::warn!(
                model = self.model,
                mesh = mesh.name(),
                ?left_out,
                "a mesh says what is not shown"
            );
        }
    }

    pub fn told(mut self) -> Result<Vec<Morphed>> {
        let _shapes = span("shape an FBX");

        let scene = self.scene;
        let mut made: BTreeMap<(usize, &[usize]), Option<usize>> = BTreeMap::new();
        let mut morphed = Vec::new();
        let mut hidden = 0;

        for (number, node) in scene.nodes().iter().enumerate().skip(self.hierarchy.first) {
            let Some((index, mesh)) = node
                .mesh()
                .and_then(|index| Some((index, scene.meshes().get(index)?)))
            else {
                continue;
            };

            if self.hierarchy.is_hidden[number] {
                hidden += 1;

                continue;
            }

            let materials = if node.materials().is_empty() {
                mesh.materials()
            } else {
                node.materials()
            };
            let pull = Pull::of(scene, mesh, self.hierarchy.first);
            let morphs = Morphs::of(scene, mesh);

            let shaped = match made.get(&(index, materials)) {
                Some(shaped) => *shaped,

                None => {
                    self.tells_what_is_left_out(mesh);

                    let shaped = self.mesh(mesh, materials, pull.as_ref(), &morphs)?;

                    made.insert((index, materials), shaped);

                    shaped
                }
            };
            let Some(shaped) = shaped else {
                continue;
            };

            let within = self.lies_askew(number, mesh);
            let skin = pull.map(|pull| self.skin(number, within, &pull));

            let stands = self.stands_on(number, within, shaped, skin);

            if !morphs.of.is_empty() {
                morphed.push(Morphed {
                    node: stands,
                    steps: morphs.of,
                });
            }
        }

        if hidden > 0 {
            tracing::info!(
                model = self.model,
                hidden,
                "meshes that are hidden are left out"
            );
        }

        Ok(morphed)
    }
}
