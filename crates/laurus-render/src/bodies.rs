use std::{
    borrow::Cow,
    collections::{BTreeMap, btree_map::Entry},
    iter,
    sync::Arc,
};

use glam::{Affine3A, Mat4, Vec3, Vec4};
use laurus_core::{BYTES_OF_A_CORNER, BYTES_OF_A_HOLD, Grid, Hold};
use laurus_platform::Size;
use laurus_vk::{Bend, Bending, Bottom, Bottoms, Placed, Then, Triangles};

use crate::{
    error::Result,
    glowing::Glowing,
    morphed::{Morphed, Went},
    placings::{Edition, Placings},
    scene::{Placing, Pose},
    shaders,
    swell::{Heaving, Swelling, Tide},
    volume::{Rigid, Shared, bulges_at_most, rigids_of},
    world::{AT_A_CORNER, AT_A_WORD, Mesh, MeshId, Stock, World},
};

const CORNERS_OF_A_ROW: u32 = 1 << 16;
const SMALLEST_HALF: f32 = 1e-6;
const STEPS_OF_A_CORNER: f32 = 32767.0;
const BENDS_CORNERS: u32 = u32::MAX;
const NOT_HELD: u32 = u32::MAX;
const STEPPED_PAST: f32 = 4.0 / STEPS_OF_A_CORNER;
const BENT_BY_JOINTS: u32 = u32::MAX;
const AS_HIGH_AS_WIDE: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    pub centre: Vec3,
    pub half: Vec3,
}

pub struct Held {
    pub by: Option<Placed>,
    pub reaches: Vec<Option<Reach>>,
    pub shared: Vec<Shared>,
    pub morphed: Option<Arc<Morphed>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key {
    whose: u64,
    mesh: MeshId,
}

#[derive(Clone)]
struct Stance {
    room: usize,
    grid: Grid,
    high: f32,
    over: Reach,
    bent: Bent,
    glowing_area: f32,
}

#[derive(Clone, PartialEq)]
enum Bent {
    ByJoints(Pose),
    ByWaves(Box<Heaving>),
}

struct Body {
    rooms: [Placed; 2],
    boughs: Option<Placed>,
    bending: Bending,
    last: Option<Stance>,
}

#[derive(Default)]
pub struct Bodies {
    of: Option<(Stock, Bottoms)>,
    bodies: BTreeMap<Key, Body>,
    posed_as: Option<Edition>,
    tide: Option<Tide>,
}

#[derive(Clone, Copy)]
pub struct Cast {
    pub grid: Grid,
    pub high: f32,
    pub over: Reach,
    pub corners: u32,
    pub bottom: u64,
    pub glows: Option<BentGlow>,
}

#[derive(Clone, Copy)]
pub struct BentGlow {
    pub boughs: u32,
    pub area: f32,
}

struct Planned {
    key: Key,
    room: usize,
    over: Size,
    pushed: Vec<u8>,
    climbs: Vec<(Size, Vec<u8>)>,
}

#[derive(Default)]
pub struct Posing {
    is_still: bool,
    planned: Vec<Planned>,
    joints: Vec<u8>,
    weighed: Vec<u8>,
    rigids: Vec<u8>,
    pub swelling: Swelling,
    stood: BTreeMap<Key, Stance>,
    posed_as: Option<Edition>,
    tide: Option<Tide>,
    pub bent_anew: Vec<u32>,
    pub heaved_anew: Vec<u32>,
}

pub fn transform_of(rows: &[[f32; 4]; 3]) -> Affine3A {
    Affine3A::from_mat4(
        Mat4::from_cols(
            rows[0].into(),
            rows[1].into(),
            rows[2].into(),
            Vec4::new(0.0, 0.0, 0.0, 1.0),
        )
        .transpose(),
    )
}

pub fn reaches_of(corners: &[u8], grid: &Grid, holds: &[u8]) -> Vec<Option<Reach>> {
    let mut spans: Vec<Option<[Vec3; 2]>> = Vec::new();
    let holds = holds.as_chunks::<BYTES_OF_A_HOLD>().0;

    let holds = holds
        .iter()
        .map(Hold::unpacked)
        .chain(iter::repeat(Hold::FIRST));

    for (corner, hold) in corners.as_chunks::<BYTES_OF_A_CORNER>().0.iter().zip(holds) {
        let place = Vec3::from(grid.unpacked(corner).position);

        for (joint, _) in hold.pulls() {
            let joint = usize::from(joint);

            if spans.len() <= joint {
                spans.resize(joint + 1, None);
            }

            let [least, most] = spans[joint].unwrap_or([place; 2]);

            spans[joint] = Some([least.min(place), most.max(place)]);
        }
    }

    spans
        .into_iter()
        .map(|span| {
            span.map(|[least, most]| Reach {
                centre: (least + most) * 0.5,
                half: (most - least) * 0.5,
            })
        })
        .collect()
}

pub fn reach_over(corners: &[u8]) -> Reach {
    let mut span = [Vec3::INFINITY, Vec3::NEG_INFINITY];

    for corner in corners.as_chunks::<BYTES_OF_A_CORNER>().0 {
        let place = Vec3::from([0, 2, 4].map(|at| {
            let step = i16::from_le_bytes([corner[at], corner[at + 1]]);

            (f32::from(step) / STEPS_OF_A_CORNER).max(-1.0)
        }));

        span = [span[0].min(place), span[1].max(place)];
    }

    let [least, most] = span;

    if least.is_finite() {
        Reach {
            centre: (least + most) * 0.5,
            half: (most - least) * 0.5,
        }
    } else {
        Reach::NOWHERE
    }
}

fn went_with_each_joint(held: &Held, pose: &Pose) -> Vec<Went> {
    let mut all = vec![Went::default(); held.reaches.len()];
    let shifting = held.morphed.iter().flat_map(|morphed| &morphed.each);

    for (joint, [least, most]) in shifting
        .zip(pose.weights())
        .filter(|(_, weight)| **weight != 0.0)
        .flat_map(|(shifting, weight)| shifting.goes(*weight))
    {
        if let Some(went) = all.get_mut(joint) {
            *went = [went[0] + least, went[1] + most];
        }
    }

    all
}

pub fn grid_around(held: &Held, pose: &Pose, rigids: &[Rigid]) -> Option<(Grid, Reach)> {
    let went = went_with_each_joint(held, pose);
    let mut span: Option<[Vec3; 2]> = None;

    for ((joint, reach), [least, most]) in held.reaches.iter().enumerate().zip(&went) {
        let Some(reach) = reach else {
            continue;
        };
        let moves = transform_of(&pose.joint(joint));

        let centre = moves.transform_point3(reach.centre + (*least + *most) * 0.5);
        let half = reach.half + (*most - *least) * 0.5;
        let half = Vec3::from(
            moves.matrix3.x_axis.abs() * half.x
                + moves.matrix3.y_axis.abs() * half.y
                + moves.matrix3.z_axis.abs() * half.z,
        );
        let [least, most] = span.unwrap_or([centre; 2]);

        span = Some([least.min(centre - half), most.max(centre + half)]);
    }

    let bulges = Vec3::splat(bulges_at_most(&held.shared, rigids, &went));
    let [least, most] = span.map(|[least, most]| [least - bulges, most + bulges])?;

    let grid = Grid {
        centre: ((least + most) * 0.5).to_array(),
        half: ((most - least) * 0.5).max_element().max(SMALLEST_HALF),
    };

    let over = Reach {
        centre: Vec3::ZERO,
        half: (most - least) * 0.5 / grid.half + STEPPED_PAST,
    };

    (grid.half.is_finite() && grid.centre.iter().all(|part| part.is_finite()))
        .then_some((grid, over))
}

pub fn or_nothing<'a>(said: &'a [u8], nothing: &[u8]) -> Cow<'a, [u8]> {
    if said.is_empty() {
        Cow::Owned(nothing.to_vec())
    } else {
        Cow::Borrowed(said)
    }
}

fn word_of(placed: &Placed) -> u32 {
    (placed.offset() / 4) as u32
}

fn address_of(bottom: &Bottom) -> u64 {
    bottom.address().unwrap_or(0)
}

impl Key {
    const fn of(placing: &Placing) -> Self {
        Self {
            whose: placing.whose,
            mesh: placing.mesh,
        }
    }
}

impl Reach {
    const NOWHERE: Self = Self {
        centre: Vec3::ZERO,
        half: Vec3::ZERO,
    };
}

impl Body {
    fn of(world: &World, mesh: &Mesh) -> Result<Self> {
        let room = || world.heap.room(mesh.corners.bytes(), AT_A_CORNER);

        Ok(Self {
            rooms: [room()?, room()?],
            boughs: mesh
                .glowing
                .as_ref()
                .map(|glowing| world.heap.room(glowing.boughs.bytes(), AT_A_WORD))
                .transpose()?,
            bending: Bending::new(
                world.device(),
                &Triangles {
                    vertices: &mesh.corners,
                    bytes_a_vertex: BYTES_OF_A_CORNER as u32,
                    indices: &mesh.indices,
                    first_triangle: mesh.first_triangle,
                    triangles: mesh.count / 3,
                    is_opaque: mesh.is_opaque,
                },
            )?,
            last: None,
        })
    }

    fn cast(&self, stance: &Stance) -> Cast {
        Cast {
            grid: stance.grid,
            high: stance.high,
            over: stance.over,
            corners: word_of(&self.rooms[stance.room]),
            bottom: address_of(self.bending.bottom()),
            glows: self.boughs.as_ref().map(|boughs| BentGlow {
                boughs: word_of(boughs),
                area: stance.glowing_area,
            }),
        }
    }
}

impl Cast {
    pub fn at_rest(mesh: &Mesh) -> Self {
        Self {
            grid: mesh.grid,
            high: AS_HIGH_AS_WIDE,
            over: mesh.over,
            corners: word_of(&mesh.corners),
            bottom: address_of(&mesh.bottom),
            glows: None,
        }
    }
}

impl Posing {
    fn plans(
        &mut self,
        key: Key,
        (mesh, held): (&Mesh, &Held),
        body: &Body,
        pose: &Pose,
    ) -> Option<bool> {
        let rigids = if pose.volume_kept() > 0.0 && held.by.is_some() {
            rigids_of(pose, held.reaches.len())
        } else {
            Vec::new()
        };
        let bent = Bent::ByJoints(pose.clone());
        let still = body.last.as_ref().filter(|last| last.bent == bent);

        let (room, (grid, over)) = match (&body.last, still) {
            (_, Some(last)) => (last.room, (last.grid, last.over)),
            (Some(last), None) => (1 - last.room, grid_around(held, pose, &rigids)?),
            (None, None) => (0, grid_around(held, pose, &rigids)?),
        };

        let is_bent_anew = still.is_none();

        if is_bent_anew {
            let corners = (mesh.corners.bytes() / BYTES_OF_A_CORNER as u64) as u32;
            let weighed: Vec<shaders::Weighed> = held
                .morphed
                .iter()
                .flat_map(|morphed| morphed.each.iter().map(|shifting| (&morphed.by, shifting)))
                .zip(pose.weights())
                .filter_map(|((by, shifting), weight)| shifting.weighed(by, *weight))
                .collect();

            let bend = shaders::Bend {
                rest: four(&mesh.grid),
                bent: four(&grid),
                corners,
                from: word_of(&mesh.corners),
                holds: held.by.as_ref().map_or(NOT_HELD, word_of),
                into: word_of(&body.rooms[room]),
                first_joint: (self.joints.len() / shaders::Joint::ZEROED.bytes().len()) as u32,
                joints: held.reaches.len() as u32,
                first_weighed: (self.weighed.len() / shaders::Weighed::ZEROED.bytes().len()) as u32,
                weighed: weighed.len() as u32,
                first_rigid: (self.rigids.len() / shaders::Rigid::ZEROED.bytes().len()) as u32,
                keeps_volume: if rigids.is_empty() {
                    0.0
                } else {
                    pose.volume_kept()
                },
                indices: mesh.first_index(),
                resting_tree: mesh
                    .glowing
                    .as_ref()
                    .map_or(0, |glowing| word_of(&glowing.boughs)),
                tree: body.boughs.as_ref().map_or(0, word_of),
                levels: mesh.glowing.as_ref().map_or(0, |glowing| glowing.levels),
                climbs_from: BENDS_CORNERS,
                swell: BENT_BY_JOINTS,
            };

            self.rigids
                .extend(rigids.iter().flat_map(|rigid| rigid.written().bytes()));

            self.weighed
                .extend(weighed.iter().flat_map(shaders::Weighed::bytes));

            self.joints
                .extend((0..held.reaches.len()).flat_map(|joint| {
                    let rows = pose.joint(joint);

                    shaders::Joint {
                        moves: [0, 1, 2, 3].map(|column| [0, 1, 2].map(|row| rows[row][column])),
                    }
                    .bytes()
                }));
            self.planned.push(Planned {
                key,
                room,
                over: Size {
                    width: corners.min(CORNERS_OF_A_ROW),
                    height: corners.div_ceil(CORNERS_OF_A_ROW),
                },
                pushed: bend.bytes().to_vec(),
                climbs: mesh
                    .glowing
                    .iter()
                    .filter(|_| body.boughs.is_some())
                    .flat_map(Glowing::climbs)
                    .map(|(climbs_from, over)| {
                        let climb = shaders::Bend {
                            climbs_from,
                            ..bend
                        };

                        (over, climb.bytes().to_vec())
                    })
                    .collect(),
            });
        }

        self.stood.insert(
            key,
            Stance {
                room,
                grid,
                high: AS_HIGH_AS_WIDE,
                over,
                bent,
                glowing_area: mesh
                    .glowing
                    .as_ref()
                    .map_or(0.0, |glowing| glowing.areas.in_the(pose)),
            },
        );

        Some(is_bent_anew)
    }

    fn heaves(&mut self, key: Key, mesh: &Mesh, body: &Body, heaving: Heaving) -> bool {
        let last = body.last.as_ref().and_then(|last| match &last.bent {
            Bent::ByWaves(was) => Some((last, was)),
            Bent::ByJoints(_) => None,
        });

        if let Some((last, was)) = last
            && **was == heaving
        {
            self.stood.insert(key, last.clone());

            return false;
        }

        let room = last.map_or(0, |(last, _)| 1 - last.room);
        let before = last.map(|(last, was)| (&**was, word_of(&body.rooms[last.room])));

        let corners = (mesh.corners.bytes() / BYTES_OF_A_CORNER as u64) as u32;
        let grid = Grid {
            centre: [0.0; 3],
            half: heaving.half(),
        };

        let bend = shaders::Bend {
            rest: four(&mesh.grid),
            bent: four(&grid),
            corners,
            from: word_of(&mesh.corners),
            into: word_of(&body.rooms[room]),
            climbs_from: BENDS_CORNERS,
            swell: self.swelling.goes(&heaving, before),
            ..shaders::Bend::ZEROED
        };

        self.planned.push(Planned {
            key,
            room,
            over: Size {
                width: corners.min(CORNERS_OF_A_ROW),
                height: corners.div_ceil(CORNERS_OF_A_ROW),
            },
            pushed: bend.bytes().to_vec(),
            climbs: Vec::new(),
        });
        self.stood.insert(
            key,
            Stance {
                room,
                grid,
                high: heaving.high() / grid.half,
                over: heaving.over(),
                bent: Bent::ByWaves(Box::new(heaving)),
                glowing_area: 0.0,
            },
        );

        true
    }

    pub const fn is_empty(&self) -> bool {
        self.planned.is_empty()
    }

    pub fn joints_or_nothing(&self) -> Cow<'_, [u8]> {
        or_nothing(&self.joints, &shaders::Joint::ZEROED.bytes())
    }

    pub fn weighed_or_nothing(&self) -> Cow<'_, [u8]> {
        or_nothing(&self.weighed, &shaders::Weighed::ZEROED.bytes())
    }

    pub fn rigids_or_nothing(&self) -> Cow<'_, [u8]> {
        or_nothing(&self.rigids, &shaders::Rigid::ZEROED.bytes())
    }
}

const fn four(grid: &Grid) -> [f32; 4] {
    let [x, y, z] = grid.centre;

    [x, y, z, grid.half]
}

impl Bodies {
    pub fn posed(&mut self, world: &World, placings: &Placings, tide: Tide) -> Result<Posing> {
        let stock = world.stock();
        let same = self
            .of
            .as_ref()
            .is_some_and(|(of, _)| of.is_of_the_same_world(&stock));

        if !same {
            self.bodies.clear();
            self.posed_as = None;
            self.of = Some((stock, Bottoms::new(world.device())));
        }

        let edition = placings.edition();
        let mut posing = Posing {
            is_still: self.posed_as.as_ref() == Some(&edition)
                && (self.tide == Some(tide) || !self.heaves()),
            posed_as: Some(edition),
            tide: Some(tide),
            ..Posing::default()
        };

        if posing.is_still {
            return Ok(posing);
        }

        let mut bent_anew: BTreeMap<Key, bool> = BTreeMap::new();

        for slot in placings.posed().iter().copied() {
            let Some(placing) = placings.get(slot) else {
                continue;
            };
            let key = Key::of(placing);

            let is_bent_anew = match bent_anew.entry(key) {
                Entry::Occupied(known) => *known.get(),

                Entry::Vacant(unknown) => {
                    *unknown.insert(self.poses(world, placing, &tide, &mut posing)?)
                }
            };

            if is_bent_anew {
                let is_heaved = placing
                    .pose
                    .as_ref()
                    .is_some_and(|pose| pose.swell().is_some());

                if is_heaved {
                    posing.heaved_anew.push(slot);
                } else {
                    posing.bent_anew.push(slot);
                }
            }
        }

        Ok(posing)
    }

    fn heaves(&self) -> bool {
        self.bodies.values().any(|body| {
            body.last
                .as_ref()
                .is_some_and(|last| matches!(last.bent, Bent::ByWaves(_)))
        })
    }

    fn poses(
        &mut self,
        world: &World,
        placing: &Placing,
        tide: &Tide,
        posing: &mut Posing,
    ) -> Result<bool> {
        let mesh = world.mesh(placing.mesh)?;
        let Some(pose) = &placing.pose else {
            return Ok(false);
        };
        let key = Key::of(placing);

        if let Some(swell) = pose.swell() {
            let heaving = Heaving {
                swell: *swell,
                turned: placing.turned,
                at: placing.at,
                tide: *tide,
            };

            return Ok(posing.heaves(key, mesh, self.body(world, mesh, key)?, heaving));
        }

        let Some(held) = &mesh.held else {
            return Ok(false);
        };

        Ok(posing
            .plans(key, (mesh, held), self.body(world, mesh, key)?, pose)
            .unwrap_or(false))
    }

    fn body(&mut self, world: &World, mesh: &Mesh, key: Key) -> Result<&Body> {
        Ok(match self.bodies.entry(key) {
            Entry::Occupied(had) => had.into_mut(),

            Entry::Vacant(none) => {
                let body = Body::of(world, mesh)?;

                if let Some((_, bottoms)) = &mut self.of {
                    bottoms.hold(body.bending.bottom())?;
                }

                none.insert(body)
            }
        })
    }

    pub fn cast(&self, world: &World, placing: &Placing, posing: &Posing) -> Result<Cast> {
        let mesh = world.mesh(placing.mesh)?;

        if placing.pose.is_none() {
            return Ok(Cast::at_rest(mesh));
        }

        let key = Key::of(placing);
        let bent = self.bodies.get(&key).and_then(|body| {
            let stance = if posing.is_still {
                body.last.as_ref()
            } else {
                posing.stood.get(&key)
            };

            stance.map(|stance| body.cast(stance))
        });

        Ok(bent.unwrap_or_else(|| Cast::at_rest(mesh)))
    }

    pub fn bottoms(&self) -> Option<&Bottoms> {
        self.of.as_ref().map(|(_, bottoms)| bottoms)
    }

    pub fn bends<'a>(&'a self, posing: &Posing) -> Vec<Bend<'a>> {
        posing
            .planned
            .iter()
            .filter_map(|planned| {
                let body = self.bodies.get(&planned.key)?;

                Some(Bend {
                    of: &body.bending,
                    into: body.rooms[planned.room].clone(),
                    over: planned.over,
                    pushed: planned.pushed.clone(),
                    then: planned
                        .climbs
                        .iter()
                        .map(|(over, pushed)| Then {
                            over: *over,
                            pushed: pushed.clone(),
                        })
                        .collect(),
                })
            })
            .collect()
    }

    pub fn stood(&mut self, posing: Posing) {
        if posing.is_still {
            return;
        }

        let Self {
            of,
            bodies,
            posed_as,
            tide,
        } = self;
        let mut stood = posing.stood;

        *posed_as = posing.posed_as;
        *tide = posing.tide;
        bodies.retain(|key, body| {
            body.last = stood.remove(key);

            if body.last.is_none()
                && let Some((_, bottoms)) = of
            {
                bottoms.let_go(body.bending.bottom());
            }

            body.last.is_some()
        });
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;
    use laurus_core::{Corner, Grid, Hold};

    use super::{Held, grid_around, reach_over, reaches_of};
    use crate::scene::Pose;

    const STRAIGHT: [[f32; 4]; 3] = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ];

    #[test]
    fn a_bent_mesh_is_kept_within_the_reach_of_the_joints_that_hold_it() {
        let places = [[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 2.0, 0.0]];
        let grid = Grid::around(places).expect("a grid");

        let corners: Vec<u8> = places
            .iter()
            .flat_map(|position| {
                grid.packed(&Corner {
                    position: *position,
                    normal: [0.0, 1.0, 0.0],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    at: [0.0; 2],
                })
            })
            .collect();
        let holds: Vec<u8> = [
            [(0, 1.0), (2, 0.0)],
            [(0, 0.5), (2, 0.5)],
            [(2, 1.0), (0, 0.0)],
        ]
        .into_iter()
        .flat_map(|pulls| Hold::strongest(pulls).packed())
        .collect();
        let mut moved = STRAIGHT;

        moved[0][3] = 6.0;

        let held = Held {
            by: None,
            reaches: reaches_of(&corners, &grid, &holds),
            shared: Vec::new(),
            morphed: None,
        };
        let reaches = &held.reaches;
        let (at_rest, _) = grid_around(&held, &Pose::of([]), &[]).expect("a grid");
        let (bent, over) =
            grid_around(&held, &Pose::of([STRAIGHT, STRAIGHT, moved]), &[]).expect("a grid");

        assert_eq!(reaches.len(), 3);
        assert!(reaches[1].is_none());
        assert!((at_rest.half - 1.0).abs() < 1e-3 && (at_rest.centre[1] - 1.0).abs() < 1e-3);
        assert!((bent.half - 3.0).abs() < 1e-3 && (bent.centre[0] - 3.0).abs() < 1e-3);
        assert!((over.half.x - 1.0).abs() < 1e-3 && (over.half.y - 1.0 / 3.0).abs() < 1e-3);
        assert!(over.half.z < 1e-3);
        assert!(
            grid_around(
                &Held {
                    reaches: Vec::new(),
                    ..held
                },
                &Pose::of([]),
                &[]
            )
            .is_none()
        );
    }

    #[test]
    fn a_mesh_is_boxed_as_tightly_as_its_corners_stand() {
        let places = [[0.0, 0.0, 0.0], [8.0, 1.0, 0.0], [4.0, 2.0, 0.0]];
        let grid = Grid::around(places).expect("a grid");

        let corners: Vec<u8> = places
            .iter()
            .flat_map(|position| {
                grid.packed(&Corner {
                    position: *position,
                    normal: [0.0, 0.0, 1.0],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                    at: [0.0; 2],
                })
            })
            .collect();
        let over = reach_over(&corners);

        assert!((over.half - Vec3::new(1.0, 0.25, 0.0)).length() < 1e-3);
        assert!(over.centre.length() < 1e-3);
        assert!(reach_over(&[]).half.length() < f32::EPSILON);
    }

    #[test]
    fn a_joint_that_is_not_there_or_is_no_number_moves_nothing() {
        let mut broken = STRAIGHT;

        broken[1][2] = f32::NAN;

        let pose = Pose::of([broken]);

        assert_eq!(pose.joint(0), STRAIGHT);
        assert_eq!(pose.joint(7), STRAIGHT);
    }
}
