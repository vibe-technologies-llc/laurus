use std::{
    collections::{BTreeSet, HashMap, HashSet},
    mem,
    sync::mpsc,
};

use bevy_ecs::{
    component::Component,
    entity::{Entity, EntityHashMap, EntityHashSet},
    lifecycle::HookContext,
    resource::Resource,
    world::{DeferredWorld, World},
};
use glam::{DQuat, DVec3, Vec3};
use laurus_scene::{Place, Standing};
use rapier3d_f64::{
    parry::{
        bounding_volume::BoundingVolume,
        query::{RayCast, ShapeCastOptions},
        shape::{ConvexPolyhedron, Shape},
    },
    prelude::{
        Aabb, ActiveEvents, Ball, Capsule, Collider, ColliderHandle, ColliderSet, CollisionEvent,
        ContactPair, Cuboid, EventHandler, ImpulseJointHandle, InteractionGroups, PhysicsWorld,
        Pose, QueryFilter, QueryFilterFlags, Ray, RigidBodyBuilder, RigidBodyHandle, RigidBodySet,
        ShapeCastHit, SoftBodySet, SoftBodyTearEvent, Vector,
    },
};

use crate::{
    facets::WholeFacets,
    form::{pose, vector},
    heavy::Heavy,
    impact::{Heeded, Impact},
    layers::Layers,
    limbs::Limbs,
    lying::Lying,
    parts::Solid,
    plane::{Plane, flat, within_the_plane},
    poured::Poured,
    rocking::Stays,
    seen::TurnedOut,
    sleeping_on::Waking,
    soft::{MOST_NODES_OF_ALL_SOFT_ONES, Softened, SoftlyTouched},
    sounds::Sounds,
    surfaces::Surfaces,
    swung::Swung,
    thickets::{Line, Thickets},
    tiled::{
        Tiled,
        touched::{TilesTouched, Touching},
    },
};

pub const IS_CLIMBED: u128 = 1 << u64::BITS;
const ENTITY_BITS: u128 = u64::MAX as u128;
const SOUNDS_BEGIN_AT: u32 = u64::BITS + 1;
const SOUNDS_BITS: u128 = 0xff;
const THINNESS_BEGINS_AT: u32 = SOUNDS_BEGIN_AT + u8::BITS;
const THINNESS_BITS: u128 = u32::MAX as u128;
pub const IS_A_PLATFORM: u128 = 1 << (THINNESS_BEGINS_AT + u32::BITS);
pub const IS_OF_TILES: u128 = IS_A_PLATFORM << 1;
const ARE_LEGS: u128 = IS_OF_TILES << 1;
const LETS_BY: u128 = ARE_LEGS << 1;
pub const IS_A_PIECE: u128 = LETS_BY << 1;
pub const IS_STREWN: u128 = IS_A_PIECE << 1;
pub const IS_SOFT: u128 = IS_STREWN << 1;
pub const IS_A_SOLID: u128 = IS_SOFT << 1;
const PAST_A_CROSSING: f64 = 1e-3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Component)]
pub struct Moving {
    pub velocity: Vec3,
    pub spin: Vec3,
}

type Pieces = [ColliderHandle; 2];

#[derive(Clone, Debug, Default, PartialEq, Resource)]
pub struct Touches {
    pub began: Vec<[Entity; 2]>,
    pub impacts: Vec<Impact>,
    pub ended: Vec<[Entity; 2]>,
    pub broke: Vec<Entity>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Met {
    pub entity: Entity,
    pub at: DVec3,
    pub facing: Vec3,
    pub distance: f64,
    pub made_of: Option<Sounds>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Past<'a> {
    pub one: Option<Entity>,
    pub others: &'a [Entity],
    pub layers: &'a str,
}

struct Swept<'a> {
    shape: &'a dyn Shape,
    bearing: f64,
    across: f64,
}

#[derive(Resource)]
pub struct Physics {
    pub(crate) world: PhysicsWorld,
    pub(crate) surfaces: Surfaces,
    pub(crate) layers: Layers,
    pub(crate) thickets: Thickets,
    pub(crate) tiled: EntityHashMap<Tiled>,
    pub(crate) told_of_no_pool: EntityHashSet,
    tiles_touched: TilesTouched,
    solids_touched: HashMap<Pieces, [Entity; 2]>,
    tells_impacts: bool,
    maps_numbered: u64,
    let_go_bodies: Vec<RigidBodyHandle>,
    let_go_solids: Vec<ColliderHandle>,
    pub(crate) let_go_limbs: Vec<RigidBodyHandle>,
    ground: Option<RigidBodyHandle>,
    pub(crate) kept: HashMap<RigidBodyHandle, ImpulseJointHandle>,
    pub(crate) heavy: HashMap<RigidBodyHandle, Heavy>,
    pub(crate) swung: Vec<Swung>,
    pub(crate) plane: Option<Plane>,
    pub(crate) afloat: HashSet<RigidBodyHandle>,
    pub(crate) poured: Poured,
    pub(crate) is_laid_anew: bool,
    pub(crate) lying: Lying,
    pub(crate) staying: HashMap<RigidBodyHandle, Stays>,
    pub(crate) waking: Waking,
    pub(crate) softly: SoftlyTouched,
    are_too_many_soft: bool,
}

impl Default for Physics {
    fn default() -> Self {
        let mut world = PhysicsWorld::default();

        world.narrow_phase.set_query_dispatcher(WholeFacets);

        Self {
            world,
            surfaces: Surfaces::default(),
            layers: Layers::default(),
            thickets: Thickets::default(),
            tiled: EntityHashMap::default(),
            told_of_no_pool: EntityHashSet::default(),
            tiles_touched: TilesTouched::default(),
            solids_touched: HashMap::new(),
            tells_impacts: false,
            maps_numbered: 0,
            let_go_bodies: Vec::new(),
            let_go_solids: Vec::new(),
            let_go_limbs: Vec::new(),
            ground: None,
            kept: HashMap::new(),
            heavy: HashMap::new(),
            swung: Vec::new(),
            plane: None,
            afloat: HashSet::new(),
            poured: Poured::default(),
            is_laid_anew: false,
            lying: Lying::default(),
            staying: HashMap::new(),
            waking: Waking::default(),
            softly: SoftlyTouched::default(),
            are_too_many_soft: false,
        }
    }
}

#[derive(Component)]
#[component(on_discard = a_body_is_let_go)]
pub struct Embodied {
    pub body: RigidBodyHandle,
    pub stood: Place,
    pub moved: Moving,
    pub(crate) lay: Pose,
}

#[derive(Component)]
#[component(on_discard = solids_are_let_go)]
pub struct InSolids {
    pub solids: Vec<(Pose, ColliderHandle)>,
    pub scale: f32,
    pub turned_out: Option<TurnedOut>,
    pub waits_for_its_form: bool,
}

impl Moving {
    #[must_use]
    pub(crate) fn felt_in(self, plane: Option<Plane>) -> Self {
        if plane.is_none() {
            return self;
        }

        Self {
            velocity: flat(self.velocity),
            spin: self.spin * Vec3::Z,
        }
    }
}

impl Default for InSolids {
    fn default() -> Self {
        Self {
            solids: Vec::new(),
            scale: 1.0,
            turned_out: None,
            waits_for_its_form: false,
        }
    }
}

pub(crate) struct Heard {
    events: mpsc::Sender<Heeded>,
    seconds: f64,
    tells_impacts: bool,
}

fn a_body_is_let_go(mut world: DeferredWorld<'_>, context: HookContext) {
    let body = world
        .get::<Embodied>(context.entity)
        .map(|embodied| embodied.body);

    if let (Some(body), Some(mut physics)) = (body, world.get_resource_mut::<Physics>()) {
        physics.let_go_bodies.push(body);
    }
}

fn solids_are_let_go(mut world: DeferredWorld<'_>, context: HookContext) {
    let solids: Vec<ColliderHandle> = world
        .get::<InSolids>(context.entity)
        .into_iter()
        .flat_map(|held| held.solids.iter().map(|(_, solid)| *solid))
        .collect();

    if let Some(mut physics) = world.get_resource_mut::<Physics>() {
        physics.let_go_solids.extend(solids);

        physics.told_of_no_pool.remove(&context.entity);

        if let Some(tiled) = physics.tiled.remove(&context.entity) {
            physics
                .let_go_solids
                .extend(tiled.solids().map(|(_, solid)| solid));
        }
    }
}

fn in_order(mut pieces: Pieces) -> Pieces {
    pieces.sort_by_key(|piece| piece.into_raw_parts());
    pieces
}

pub fn owner(of: u128) -> Option<Entity> {
    u64::try_from(of & ENTITY_BITS)
        .ok()
        .and_then(Entity::try_from_bits)
}

pub fn owned_by(entity: Entity) -> u128 {
    u128::from(entity.to_bits())
}

pub fn sounding_as(entity: Entity, sounds: Sounds) -> u128 {
    owned_by(entity) | u128::from(sounds.number()) << SOUNDS_BEGIN_AT
}

pub fn solid_of(entity: Entity, solid: &Solid) -> u128 {
    sounding_as(entity, Sounds::named(&solid.sounds_like))
        | IS_A_SOLID
        | if solid.is_climbed { IS_CLIMBED } else { 0 }
        | if solid.is_a_platform {
            IS_A_PLATFORM
        } else {
            0
        }
}

pub fn stuff_of(of: u128) -> Option<Sounds> {
    let number = u8::try_from((of >> SOUNDS_BEGIN_AT) & SOUNDS_BITS).unwrap_or_default();

    (!are_legs(of)).then(|| Sounds::numbered(number))
}

pub fn thinned_to(share: f64) -> u128 {
    let thinness = (1.0 - share).min(1.0) as f32;

    u128::from(thinness.to_bits()) << THINNESS_BEGINS_AT
}

pub fn thinness_of(of: u128) -> f64 {
    let bits = (of >> THINNESS_BEGINS_AT) & THINNESS_BITS;

    f64::from(f32::from_bits(u32::try_from(bits).unwrap_or_default()))
}

pub(crate) fn cubic_metres_of_a_hull(hull: &ConvexPolyhedron) -> f64 {
    let corners = hull.points();
    let around = hull.vertices_adj_to_face();
    let from = corners.first().copied().unwrap_or_default();

    hull.faces()
        .iter()
        .flat_map(|face| {
            let begins = face.first_vertex_or_edge as usize;
            let ring = &around[begins..begins + face.num_vertices_or_edges as usize];
            let corner = |nth: usize| corners[ring[nth] as usize] - from;

            (1..ring.len().saturating_sub(1))
                .map(move |nth| corner(0).dot(corner(nth).cross(corner(nth + 1))))
        })
        .sum::<f64>()
        .abs()
        / 6.0
}

pub fn cubic_metres_within(shape: &dyn Shape) -> f64 {
    shape
        .as_convex_polyhedron()
        .map_or_else(|| shape.mass_properties(1.0).mass(), cubic_metres_of_a_hull)
}

pub fn cubic_metres_of(solid: &Collider) -> f64 {
    cubic_metres_within(solid.shape())
}

pub fn pushes_aside(solid: &mut Collider, cubic_metres: f64) {
    let share = cubic_metres / cubic_metres_of(solid);

    if share.is_finite() {
        solid.user_data =
            solid.user_data & !(THINNESS_BITS << THINNESS_BEGINS_AT) | thinned_to(share);
    }
}

pub fn volume_of(solid: &Collider) -> f64 {
    cubic_metres_of(solid) * (1.0 - thinness_of(solid.user_data))
}

pub fn is_made_as_dense_as(solid: &mut Collider, density: f64) {
    let mut weighed = solid.mass_properties();

    if weighed == solid.shape().mass_properties(solid.density()) {
        solid.set_density(density);
    } else {
        weighed.set_mass(density * cubic_metres_of(solid), true);
        solid.set_mass_properties(weighed);
    }
}

pub fn is_climbed(of: u128) -> bool {
    of & IS_CLIMBED != 0
}

pub fn is_a_platform(of: u128) -> bool {
    of & IS_A_PLATFORM != 0
}

pub fn is_a_piece(of: u128) -> bool {
    of & IS_A_PIECE != 0
}

pub fn is_strewn(of: u128) -> bool {
    of & IS_STREWN != 0
}

pub fn is_of_tiles(of: u128) -> bool {
    of & IS_OF_TILES != 0
}

pub fn legs_of_one(entity: Entity, lets_by: bool) -> u128 {
    owned_by(entity) | ARE_LEGS | if lets_by { LETS_BY } else { 0 }
}

pub fn are_legs(of: u128) -> bool {
    of & ARE_LEGS != 0
}

pub fn let_others_by(of: u128) -> bool {
    of & LETS_BY != 0
}

fn are_ground_of_one_map(one: &Collider, other: &Collider) -> bool {
    let is_ground =
        |solid: &Collider| is_of_tiles(solid.user_data) && solid.shape().as_trimesh().is_some();

    is_ground(one) && is_ground(other) && owner(one.user_data) == owner(other.user_data)
}

pub fn pose_of(standing: &Standing) -> Pose {
    let turned = standing.turned.as_dmat3() * (1.0 / f64::from(standing.scale()));

    pose(standing.at, DQuat::from_mat3(&turned).normalize())
}

pub fn wide(one: Vector) -> DVec3 {
    DVec3::from_array(one.to_array())
}

pub fn turn_of(of: Pose) -> DQuat {
    DQuat::from_array(of.rotation.to_array())
}

pub fn near(one: Vector) -> Vec3 {
    wide(one).as_vec3()
}

impl Touches {
    fn begin(&mut self, pair: [Entity; 2], impact: Impact) {
        self.began.push(pair);
        self.impacts.push(impact);
    }

    fn goes_on(&mut self, [one, other]: [Entity; 2]) -> bool {
        let began_anew = self
            .began
            .iter()
            .position(|pair| *pair == [one, other] || *pair == [other, one]);

        if let Some(anew) = began_anew {
            self.began.remove(anew);
            self.impacts.remove(anew);
        }

        began_anew.is_some()
    }

    pub(crate) fn hear(
        &mut self,
        physics: &mut Physics,
        heeded: impl Iterator<Item = Heeded>,
        is_there: impl Fn(Entity) -> bool,
    ) {
        self.began.clear();
        self.impacts.clear();
        self.ended.clear();

        let mut taken_away = Vec::new();

        let mut ends = |ended: &mut Vec<[Entity; 2]>, pair: [Entity; 2], is_taken_away: bool| {
            if is_taken_away {
                taken_away.push(pair);
            } else {
                ended.push(pair);
            }
        };

        for Heeded { event, impact } in heeded {
            let pieces = [event.collider1(), event.collider2()];

            if !event.started() {
                physics.tiles_touched.ends(pieces, event.removed());

                if let Some(pair) = physics.solids_touched.remove(&in_order(pieces)) {
                    ends(&mut self.ended, pair, event.removed());
                }

                continue;
            }

            let [Some(one), Some(other)] = pieces.map(|piece| physics.touching(piece)) else {
                continue;
            };
            let impact = physics.as_it_was_solved(impact, pieces);

            match [one, other] {
                [Touching::Solid(_, one), Touching::Solid(_, other)] => {
                    if one != other {
                        physics
                            .solids_touched
                            .insert(in_order(pieces), [one, other]);
                        self.begin([one, other], impact);
                    }
                }

                pair => physics.tiles_touched.begins(pieces, pair, impact),
            }
        }

        for turned in physics.tiles_touched.takes_what_turned() {
            let is_itself = turned.pair[0] == turned.pair[1];

            if is_itself {
                continue;
            }

            if turned.touches {
                self.begin(turned.pair, turned.impact);
            } else {
                ends(&mut self.ended, turned.pair, turned.was_taken_away);
            }
        }

        for pair in taken_away {
            if !self.goes_on(pair) && pair.into_iter().all(&is_there) {
                self.ended.push(pair);
            }
        }

        for (pair, impact) in mem::take(&mut physics.softly.began) {
            self.begin(pair, impact);
        }

        self.ended.extend(
            mem::take(&mut physics.softly.ended)
                .into_iter()
                .filter(|pair| pair.iter().copied().all(&is_there)),
        );
    }
}

impl<'a> Past<'a> {
    pub fn one(entity: Entity) -> Self {
        Self {
            one: Some(entity),
            ..Self::default()
        }
    }

    pub(crate) fn passes(self, entity: Entity) -> bool {
        self.one == Some(entity) || self.others.contains(&entity)
    }

    fn predicate(self) -> impl Fn(ColliderHandle, &Collider) -> bool + 'a {
        move |_, solid| !owner(solid.user_data).is_some_and(|entity| self.passes(entity))
    }
}

impl Heard {
    pub fn listening(physics: &Physics, seconds: f64) -> (Self, mpsc::Receiver<Heeded>) {
        let (events, heard) = mpsc::channel();
        let listens = Self {
            events,
            seconds,
            tells_impacts: physics.tells_impacts,
        };

        (listens, heard)
    }
}

impl EventHandler for Heard {
    fn handle_collision_event(
        &self,
        bodies: &RigidBodySet,
        colliders: &ColliderSet,
        event: CollisionEvent,
        pair: Option<&ContactPair>,
    ) {
        let impact = if self.tells_impacts && event.started() {
            Impact::as_they_meet(event, pair, (bodies, colliders), self.seconds)
        } else {
            Impact::default()
        };

        self.events.send(Heeded { event, impact }).ok();
    }

    fn handle_contact_force_event(
        &self,
        _: f64,
        _: &RigidBodySet,
        _: &ColliderSet,
        _: &ContactPair,
        _: f64,
    ) {
    }

    fn handle_soft_body_tear_event(&self, _: &SoftBodySet, _: &SoftBodyTearEvent) {}
}

pub fn would_meet(world: &World, entity: Entity, toward: Vec3, farthest: f64) -> Option<Met> {
    let physics = world.get_resource::<Physics>()?;
    let body = world
        .get::<Embodied>(entity)
        .and_then(|embodied| physics.world.bodies.get(embodied.body));

    let solids: Vec<ColliderHandle> = match body {
        Some(body) => body.colliders().to_vec(),
        None => physics.solids_of(entity, world.get::<InSolids>(entity)?),
    };

    physics.first_met_by(&solids, toward, farthest)
}

fn solids_held_by(world: &World, physics: &Physics, entity: Entity) -> HashSet<ColliderHandle> {
    let borne = world
        .get::<Embodied>(entity)
        .map(|embodied| embodied.body)
        .into_iter()
        .chain(world.get::<Limbs>(entity).into_iter().flat_map(Limbs::held))
        .filter_map(|body| physics.world.bodies.get(body))
        .flat_map(|body| body.colliders().iter().copied());
    let stands = world
        .get::<InSolids>(entity)
        .into_iter()
        .flat_map(|held| physics.solids_of(entity, held));

    borne
        .chain(stands)
        .filter(|solid| physics.owner_of(*solid) == Some(entity))
        .collect()
}

pub fn can_be_touched(world: &World, entity: Entity) -> bool {
    world
        .get_resource::<Physics>()
        .is_some_and(|physics| !solids_held_by(world, physics, entity).is_empty())
        || world.get::<Softened>(entity).is_some()
}

pub fn touching(world: &World, entity: Entity) -> Vec<Entity> {
    let Some(physics) = world.get_resource::<Physics>() else {
        return Vec::new();
    };

    let touched: EntityHashSet = solids_held_by(world, physics, entity)
        .into_iter()
        .flat_map(|solid| physics.touched_by(solid))
        .chain(physics.softly.touches(entity))
        .filter(|other| *other != entity && world.get_entity(*other).is_ok())
        .collect();
    let mut touched: Vec<Entity> = touched.into_iter().collect();

    touched.sort_unstable();
    touched
}

impl Physics {
    pub fn tells_impacts(&mut self, tells: bool) {
        self.tells_impacts = tells;
    }

    pub(crate) const fn are_impacts_told(&self) -> bool {
        self.tells_impacts
    }

    pub(crate) fn tells_of_too_many_soft_ones(&mut self, entity: Entity) {
        if !mem::replace(&mut self.are_too_many_soft, true) {
            tracing::warn!(
                ?entity,
                most = MOST_NODES_OF_ALL_SOFT_ONES,
                "there is more that is soft than is worked out at once, so the rest stays as it is made"
            );
        }
    }

    fn touched_by(&self, solid: ColliderHandle) -> impl Iterator<Item = Entity> {
        let narrow_phase = &self.world.narrow_phase;
        let met = narrow_phase
            .contact_pairs_with(solid)
            .filter(|pair| pair.has_any_active_contact())
            .map(|pair| [pair.collider1, pair.collider2]);
        let passed = narrow_phase
            .intersection_pairs_with(solid)
            .filter(|(.., intersect)| *intersect)
            .map(|(one, other, _)| [one, other]);

        met.chain(passed)
            .filter(|pair| self.is_told_of(*pair))
            .filter_map(move |[one, other]| self.owner_of(if one == solid { other } else { one }))
    }

    fn is_told_of(&self, pair: Pieces) -> bool {
        pair.into_iter()
            .filter_map(|solid| self.world.colliders.get(solid))
            .any(|solid| {
                solid
                    .active_events()
                    .contains(ActiveEvents::COLLISION_EVENTS)
            })
    }

    pub(crate) fn of_the_same_kind(&self) -> Self {
        let mut physics = Self {
            plane: self.plane,
            ..Self::default()
        };

        physics.world.gravity = self.world.gravity;
        physics.world.integration_parameters = self.world.integration_parameters;
        physics
    }

    pub(crate) fn pose_of(&self, standing: &Standing) -> Pose {
        Plane::pose_in(self.plane, standing)
    }

    pub(crate) fn told_from_its_side(&self, of: u128) -> u128 {
        if self.plane.is_some_and(Plane::is_seen_from_above) {
            of & !IS_A_PLATFORM
        } else {
            of
        }
    }

    pub(crate) fn felt_at(&self, at: DVec3) -> DVec3 {
        if self.plane.is_some() {
            within_the_plane(at)
        } else {
            at
        }
    }

    pub(crate) fn along(&self, toward: Vec3) -> DVec3 {
        self.felt_at(toward.as_dvec3())
    }

    fn told_at(&self, met: Met, from: DVec3) -> Met {
        if self.plane.is_some() {
            Met {
                at: met.at.with_z(from.z),
                ..met
            }
        } else {
            met
        }
    }

    pub const fn plane(&self) -> Option<Plane> {
        self.plane
    }

    pub(crate) fn is_laid_in(&mut self, plane: Option<Plane>) -> bool {
        self.is_laid_anew = self.plane != plane;

        if self.is_laid_anew {
            self.plane = plane;
            self.world.gravity = if plane.is_some_and(Plane::is_seen_from_above) {
                Vector::ZERO
            } else {
                PhysicsWorld::default().gravity
            };
        }

        self.is_laid_anew
    }

    fn met(&self, (handle, hit): (ColliderHandle, ShapeCastHit)) -> Option<Met> {
        let of = self.world.colliders.get(handle)?.user_data;
        let at = wide(hit.witness1);

        Some(Met {
            entity: owner(of)?,
            at,
            facing: near(hit.normal1),
            distance: hit.time_of_impact,
            made_of: self.stuff_at(of, at),
        })
    }

    fn first_met_by(&self, solids: &[ColliderHandle], toward: Vec3, farthest: f64) -> Option<Met> {
        let toward = self.along(toward).try_normalize()?;
        let is_another = |handle: ColliderHandle, _: &Collider| !solids.contains(&handle);
        let options = ShapeCastOptions {
            max_time_of_impact: farthest,
            stop_at_penetration: false,
            ..ShapeCastOptions::default()
        };

        solids
            .iter()
            .filter_map(|solid| self.world.colliders.get(*solid))
            .filter(|solid| !solid.is_sensor())
            .filter_map(|solid| {
                let filter = QueryFilter::new()
                    .exclude_sensors()
                    .groups(solid.collision_groups())
                    .predicate(&is_another);

                self.met(self.world.cast_shape(
                    solid.position(),
                    vector(toward),
                    solid.shape(),
                    options,
                    filter,
                )?)
            })
            .min_by(|one, other| one.distance.total_cmp(&other.distance))
    }

    pub fn sweep(
        &self,
        from: DVec3,
        toward: Vec3,
        farthest: f64,
        across: f64,
        past: Past<'_>,
    ) -> Option<Met> {
        let ball = Ball::new(across / 2.0);
        let swept = Swept {
            shape: &ball,
            bearing: 0.0,
            across,
        };

        self.sweeps(&swept, from, toward, farthest, past)
    }

    pub fn sweep_box(
        &self,
        from: DVec3,
        size: Vec3,
        bearing: f64,
        toward: Vec3,
        farthest: f64,
        past: Past<'_>,
    ) -> Option<Met> {
        let size = size.max(Vec3::ZERO).as_dvec3();
        let cuboid = Cuboid::new(vector(size / 2.0));

        let swept = Swept {
            shape: &cuboid,
            bearing,
            across: size.length(),
        };

        self.sweeps(&swept, from, toward, farthest, past)
    }

    pub fn sweep_capsule(
        &self,
        from: DVec3,
        [high, across]: [f64; 2],
        toward: Vec3,
        farthest: f64,
        past: Past<'_>,
    ) -> Option<Met> {
        let across = across.max(0.0);
        let capsule = Capsule::new_y((high - across).max(0.0) / 2.0, across / 2.0);

        let swept = Swept {
            shape: &capsule,
            bearing: 0.0,
            across: high.max(across),
        };

        self.sweeps(&swept, from, toward, farthest, past)
    }

    fn sweeps(
        &self,
        swept: &Swept<'_>,
        from: DVec3,
        toward: Vec3,
        farthest: f64,
        past: Past<'_>,
    ) -> Option<Met> {
        let toward = self.along(toward).try_normalize()?;
        let is_met = past.predicate();
        let filter = self.filter(past).predicate(&is_met);
        let pose = self.pose_of(&Standing::default().with(&Place {
            at: from.to_array(),
            bearing: swept.bearing as f32,
            ..Place::default()
        }));

        let met = self
            .world
            .cast_shape(
                &pose,
                vector(toward),
                swept.shape,
                ShapeCastOptions::with_max_time_of_impact(farthest),
                filter,
            )
            .and_then(|found| self.met(found))
            .map(|met| self.told_at(met, from));
        let line = Line {
            from,
            toward,
            farthest,
            across: swept.across,
            swept: Some((swept.shape, pose.rotation)),
        };

        self.or_what_grows(met, line, past)
    }

    pub fn room_toward(&self, from: DVec3, toward: Vec3, farthest: f64, across: f64) -> f64 {
        self.room_past(from, toward, [farthest, across], |_| false)
    }

    pub fn room_past(
        &self,
        from: DVec3,
        toward: Vec3,
        [farthest, across]: [f64; 2],
        is_past: impl Fn(Entity) -> bool,
    ) -> f64 {
        let Some(toward) = self.along(toward).try_normalize() else {
            return 0.0;
        };
        let options = ShapeCastOptions {
            max_time_of_impact: farthest,
            stop_at_penetration: false,
            ..ShapeCastOptions::default()
        };
        let is_met =
            |_: ColliderHandle, solid: &Collider| !owner(solid.user_data).is_some_and(&is_past);
        let mut filter = self.filter(Past::default()).predicate(&is_met);

        filter.flags |= QueryFilterFlags::EXCLUDE_DYNAMIC;

        self.world
            .cast_shape(
                &Pose::from_translation(vector(self.felt_at(from))),
                vector(toward),
                &Ball::new(across / 2.0),
                options,
                filter,
            )
            .map_or(farthest, |(_, hit)| hit.time_of_impact)
    }

    pub fn within(&self, at: DVec3, reach: f64, past: Past<'_>) -> Vec<(Entity, f64)> {
        let at = self.felt_at(at);
        let is_met = past.predicate();
        let filter = self.filter(past).predicate(&is_met);
        let queries = self.world.query_pipeline_with_filter(filter);
        let region = Aabb::from_half_extents(vector(at), Vector::splat(reach));

        let mut found = EntityHashMap::<f64>::default();

        for (_, solid) in queries.intersect_aabb_conservative(region) {
            let distance = solid
                .shape()
                .distance_to_point(solid.position(), vector(at), true);

            if distance <= reach
                && let Some(entity) = owner(solid.user_data)
            {
                let nearest = found.entry(entity).or_insert(distance);

                *nearest = nearest.min(distance);
            }
        }

        let groups = self.layers.past(past.layers);

        for (entity, distance) in self.thickets.within(at, reach, groups, past) {
            let nearest = found.entry(entity).or_insert(distance);

            *nearest = nearest.min(distance);
        }

        let mut found: Vec<_> = found.into_iter().collect();

        found.sort_by(|(one, near), (other, far)| near.total_cmp(far).then(one.cmp(other)));
        found
    }

    pub(crate) fn meets(&self, body: RigidBodyHandle) -> InteractionGroups {
        self.world
            .bodies
            .get(body)
            .and_then(|body| body.colliders().first())
            .and_then(|solid| self.world.colliders.get(*solid))
            .map_or_else(InteractionGroups::all, Collider::collision_groups)
    }

    pub(crate) fn filter<'a>(&self, past: Past<'_>) -> QueryFilter<'a> {
        QueryFilter::new()
            .exclude_sensors()
            .groups(self.layers.past(past.layers))
    }

    pub fn weighs_down(&self) -> f64 {
        -self.world.gravity.y
    }

    pub fn rounds_on_a_ray(
        &self,
        from: DVec3,
        toward: Vec3,
        farthest: f64,
    ) -> Option<impl Fn(DVec3, f64) -> Option<f64> + use<>> {
        let toward = self.along(toward).try_normalize()?;
        let from = self.felt_at(from);
        let is_in_a_plane = self.plane.is_some();

        Some(move |middle: DVec3, round: f64| {
            let middle = if is_in_a_plane {
                within_the_plane(middle)
            } else {
                middle
            };
            let to_middle = middle - from;

            let along = to_middle.dot(toward);
            let nearest_at = along.min(farthest).max(0.0);
            let off = (to_middle - toward * nearest_at).length_squared();

            (off <= round * round).then(|| {
                let beside = (to_middle.length_squared() - along * along).max(0.0);

                (along - (round * round - beside).max(0.0).sqrt()).max(0.0)
            })
        })
    }

    pub fn owners_near_a_ray(
        &self,
        from: DVec3,
        toward: Vec3,
        farthest: f64,
        within: f64,
    ) -> BTreeSet<Entity> {
        let Some(toward) = self.along(toward).try_normalize() else {
            return BTreeSet::new();
        };
        let ray = Ray::new(vector(self.felt_at(from)), vector(toward));
        let queries = self.world.query_pipeline_with_filter(QueryFilter::new());

        queries
            .bvh
            .leaves(|node| {
                node.aabb()
                    .loosened(within)
                    .intersects_local_ray(&ray, farthest)
            })
            .filter_map(|leaf| {
                let (solid, _) = queries.colliders.get_unknown_gen(leaf)?;

                owner(solid.user_data).filter(|_| !solid.is_sensor())
            })
            .collect()
    }

    pub fn is_met_by_rays(&self, world: &World, entity: Entity, past: Past<'_>) -> bool {
        let layers = self.layers.past(past.layers);
        let is_met = |solid: &ColliderHandle| {
            self.world.colliders.get(*solid).is_some_and(|solid| {
                solid.is_enabled() && !solid.is_sensor() && layers.test(solid.collision_groups())
            })
        };
        let walks = world.get::<Embodied>(entity).is_some_and(|embodied| {
            self.world
                .bodies
                .get(embodied.body)
                .is_some_and(|body| body.colliders().iter().any(is_met))
        });
        let stands = world
            .get::<InSolids>(entity)
            .is_some_and(|held| held.solids.iter().any(|(_, solid)| is_met(solid)));

        !past.passes(entity) && (walks || stands)
    }

    pub fn ray(&self, from: DVec3, toward: Vec3, farthest: f64, past: Past<'_>) -> Option<Met> {
        let toward = self.along(toward).try_normalize()?;
        let is_met = past.predicate();
        let filter = self.filter(past).predicate(&is_met);
        let ray = Ray::new(vector(self.felt_at(from)), vector(toward));

        let met = self
            .world
            .cast_ray_and_get_normal(&ray, farthest, true, filter)
            .and_then(|(handle, hit)| {
                let of = self.world.colliders.get(handle)?.user_data;

                let at = from + toward * hit.time_of_impact;

                Some(Met {
                    entity: owner(of)?,
                    at,
                    facing: near(hit.normal),
                    distance: hit.time_of_impact,
                    made_of: self.stuff_at(of, at),
                })
            });
        let line = Line {
            from,
            toward,
            farthest,
            across: 0.0,
            swept: None,
        };

        self.or_what_grows(met, line, past)
    }

    pub fn ray_all(&self, from: DVec3, toward: Vec3, farthest: f64, past: Past<'_>) -> Vec<Met> {
        let Some(toward) = self.along(toward).try_normalize() else {
            return Vec::new();
        };
        let is_met = past.predicate();
        let filter = self.filter(past).predicate(&is_met);
        let ray = Ray::new(vector(self.felt_at(from)), vector(toward));
        let queries = self.world.query_pipeline_with_filter(filter);
        let line = Line {
            from,
            toward,
            farthest,
            across: 0.0,
            swept: None,
        };

        let solids = queries
            .intersect_ray(ray, farthest, true)
            .filter_map(|(_, solid, hit)| {
                let at = from + toward * hit.time_of_impact;

                Some(Met {
                    entity: owner(solid.user_data)?,
                    at,
                    facing: near(hit.normal),
                    distance: hit.time_of_impact,
                    made_of: self.stuff_at(solid.user_data, at),
                })
            });
        let grown = self
            .thickets
            .each_met(line, self.layers.past(past.layers), past);

        let mut nearest = EntityHashMap::<Met>::default();

        for met in solids.chain(grown) {
            let kept = nearest.entry(met.entity).or_insert(met);

            if met.distance < kept.distance {
                *kept = met;
            }
        }

        let mut met: Vec<Met> = nearest.values().copied().collect();

        met.sort_by(|one, other| {
            one.distance
                .total_cmp(&other.distance)
                .then(one.entity.cmp(&other.entity))
        });
        met
    }

    fn or_what_grows(&self, met: Option<Met>, line: Line<'_>, past: Past<'_>) -> Option<Met> {
        let line = Line {
            farthest: met.map_or(line.farthest, |met| met.distance),
            ..line
        };

        self.thickets
            .first_met(line, self.layers.past(past.layers), past)
            .filter(|grown| met.is_none_or(|met| grown.distance < met.distance))
            .or(met)
    }

    pub(crate) fn solids_crossed(
        &self,
        from: DVec3,
        toward: Vec3,
        farthest: f64,
        past: Past<'_>,
        most: usize,
    ) -> Vec<(ColliderHandle, Met, Sounds)> {
        let Some(toward) = self.along(toward).try_normalize() else {
            return Vec::new();
        };
        let is_met = past.predicate();
        let mut crossed: Vec<(ColliderHandle, Met, Sounds)> = Vec::with_capacity(most);
        let mut gone = 0.0;

        while crossed.len() < most && gone < farthest {
            let is_new = |handle: ColliderHandle, solid: &Collider| {
                let is_known = |known: ColliderHandle| {
                    known == handle
                        || self
                            .world
                            .colliders
                            .get(known)
                            .is_some_and(|known| are_ground_of_one_map(known, solid))
                };

                is_met(handle, solid) && crossed.iter().all(|(met, ..)| !is_known(*met))
            };
            let filter = self.filter(past).predicate(&is_new);
            let start = self.felt_at(from) + toward * gone;
            let ray = Ray::new(vector(start), vector(toward));

            let Some((handle, hit)) =
                self.world
                    .cast_ray_and_get_normal(&ray, farthest - gone, true, filter)
            else {
                break;
            };
            let Some(solid) = self.world.colliders.get(handle) else {
                break;
            };
            let Some(entity) = owner(solid.user_data) else {
                break;
            };

            gone += hit.time_of_impact;

            let at = from + toward * gone;
            let made_of = self.stuff_at(solid.user_data, at);

            crossed.push((
                handle,
                Met {
                    entity,
                    at,
                    facing: near(hit.normal),
                    distance: gone,
                    made_of,
                },
                made_of.unwrap_or_default(),
            ));
            gone += PAST_A_CROSSING;
        }

        crossed
    }

    pub(crate) fn ground(&mut self) -> RigidBodyHandle {
        let Self { world, ground, .. } = self;

        *ground.get_or_insert_with(|| world.insert_body(RigidBodyBuilder::fixed()))
    }

    pub(crate) fn pull_of(&self, joint: ImpulseJointHandle, seconds: f64) -> Option<f64> {
        let joint = self.world.impulse_joints.get(joint)?;
        let turns_a_step = self.world.integration_parameters.num_solver_iterations as f64;

        let along = |axis: usize| {
            joint.impulses[axis] + joint.data.limits[axis].impulse + joint.data.motors[axis].impulse
        };
        let of_a_turn = DVec3::new(along(0), along(1), along(2));

        Some(of_a_turn.length() * turns_a_step / seconds)
    }

    pub(crate) fn owner_of(&self, solid: ColliderHandle) -> Option<Entity> {
        owner(self.world.colliders.get(solid)?.user_data)
    }

    fn touching(&self, solid: ColliderHandle) -> Option<Touching> {
        let of = self.world.colliders.get(solid)?.user_data;

        if is_of_tiles(of) {
            owner(of).map(Touching::Tiles)
        } else {
            owner(of).map(|entity| Touching::Solid(solid, entity))
        }
    }

    pub(crate) fn solids_of(&self, entity: Entity, held: &InSolids) -> Vec<ColliderHandle> {
        let tiled = self.tiled.get(&entity);

        held.solids
            .iter()
            .copied()
            .chain(tiled.into_iter().flat_map(Tiled::solids))
            .map(|(_, solid)| solid)
            .collect()
    }

    pub(crate) const fn numbers_a_map(&mut self) -> u64 {
        self.maps_numbered += 1;
        self.maps_numbered
    }

    pub(crate) fn stands(&self, tiled: &Tiled) -> Pose {
        tiled
            .made_of
            .body
            .and_then(|body| self.world.bodies.get(body))
            .map_or(tiled.within, |body| *body.position() * tiled.within)
    }

    pub(crate) fn wakes_what_is_loose_in(&mut self, around: Aabb, meets: InteractionGroups) {
        let loose = QueryFilter::only_dynamic().exclude_sensors().groups(meets);
        let mut within: Vec<RigidBodyHandle> = self
            .world
            .intersect_aabb_conservative(around, loose)
            .filter_map(|(_, solid)| solid.parent())
            .collect();

        within.sort_unstable_by_key(|body| body.into_raw_parts());
        within.dedup();

        for body in within {
            if let Some(body) = self.world.bodies.get_mut(body) {
                body.wake_up(true);
            }
        }
    }

    pub(crate) fn wakes_all_in_the_pool_of(&mut self, entity: Entity) {
        let around = self
            .pool_of(entity)
            .map(|pool| (pool.reaches(), pool.meets));

        if let Some((around, meets)) = around {
            self.wakes_what_is_loose_in(around, meets);
        }
    }

    pub(crate) fn lifts_tiles_of(&mut self, entity: Entity) {
        self.wakes_all_in_the_pool_of(entity);

        if let Some(tiled) = self.tiled.remove(&entity) {
            for (_, solid) in tiled.solids() {
                self.world.remove_collider(solid);
            }
        }
    }

    pub(crate) fn lets_go(&mut self) -> EntityHashSet {
        let mut left_without_a_body = EntityHashSet::default();

        for body in self.let_go_bodies.drain(..) {
            let carried = self
                .world
                .bodies
                .get(body)
                .into_iter()
                .flat_map(|body| body.colliders())
                .filter_map(|solid| owner(self.world.colliders.get(*solid)?.user_data));

            left_without_a_body.extend(carried);
            self.kept.remove(&body);
            self.heavy.remove(&body);
            self.world.remove_body_with_colliders(body, true);
        }

        self.lets_go_of_solids();

        left_without_a_body
    }

    pub(crate) fn lets_go_of_solids(&mut self) {
        for solid in self.let_go_solids.drain(..) {
            self.world.remove_collider(solid);
        }
    }
}

#[cfg(test)]
mod tests {
    use rapier3d_f64::prelude::ColliderBuilder;

    use super::*;

    #[test]
    fn a_hull_fills_as_much_as_rapier_says_it_does() {
        let corners = [
            [0.0, 0.0, 0.0],
            [1.3, 0.1, 0.0],
            [0.2, 0.9, 0.1],
            [0.1, 0.0, 1.1],
            [1.0, 0.8, 0.9],
            [0.6, 1.2, 0.7],
        ]
        .map(|corner| vector(DVec3::from(corner) + 40.0));
        let hull = ColliderBuilder::convex_hull(&corners)
            .expect("a hull")
            .build();

        assert!((cubic_metres_of(&hull) / hull.volume() - 1.0).abs() < 1e-9);
    }
}
