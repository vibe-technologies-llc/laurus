use std::collections::{BTreeSet, HashSet};

use bevy_ecs::{
    entity::{Entity, EntityHashMap, EntityHashSet},
    system::EntityCommands,
};
use laurus_scene::{Between, FlatShape, Model, Place, Standing, Terrain, Tilemap};
use rapier3d_f64::prelude::{
    ActiveCollisionTypes, ActiveEvents, ActiveHooks, Collider, ColliderBuilder, ColliderHandle,
    InteractionGroups, MassProperties, Pose, RigidBody, RigidBodyBuilder, RigidBodyHandle,
    RigidBodyType, SharedShape, Vector,
};

use crate::{
    breaking::Shard,
    form::{Cast, Form, Forms, LaidForm, vector},
    hanging::{Hanging, Whereabouts},
    heavy::as_said_of_a_ball,
    kept::without_what_is_kept,
    outline::Outline,
    parts::{Body, Shape, Solid, Walker},
    physics::{
        Embodied, IS_A_PIECE, IS_A_PLATFORM, IS_CLIMBED, IS_OF_TILES, InSolids, Moving, Physics,
        cubic_metres_of, cubic_metres_within, is_a_platform, is_made_as_dense_as, legs_of_one,
        owned_by, owner, pushes_aside, solid_of, thinned_to, volume_of,
    },
    plane::Plane,
    seen::{Balance, TurnedOut, all_as_seen},
    tiled::{BlockAt, MadeOf, Paving, Tiled},
    walking::Walking,
};

const A_BALL_OF_NOTHING_ELSE: f64 = 0.25;
const KILOGRAMS_OF_NOTHING_ELSE: f64 = 1.0;

fn kind_of(body: &Body) -> RigidBodyType {
    if body.is_led() {
        RigidBodyType::KinematicPositionBased
    } else {
        RigidBodyType::Dynamic
    }
}

pub fn dressed(body: &mut RigidBody, as_written: &Body, is_in_a_plane: bool) {
    body.set_body_type(kind_of(as_written), true);
    body.set_gravity_scale(f64::from(as_written.gravity), true);
    body.set_linear_damping(f64::from(as_written.drag));
    body.set_angular_damping(f64::from(as_written.spin_drag));
    body.enable_ccd(!as_written.is_led());

    let mut locked = as_written.turns_kept();

    if is_in_a_plane {
        locked |= Plane::LOCKED_OUT_OF_THE_PICTURE;
    }

    if locked != body.locked_axes() {
        body.set_locked_axes(locked, true);
        body.enable_gyroscopic_forces(locked.is_empty());
        body.set_angvel(without_what_is_kept(body.angvel(), locked), true);
    }
}

fn middle_of(walker: &Walker) -> Vector {
    Vector::new(0.0, walker.height(walker.is_low) / 2.0, 0.0)
}

pub fn legs_of(walker: &Walker, plane: Option<Plane>) -> (SharedShape, Vector) {
    if plane.is_some_and(Plane::is_seen_from_above) {
        (walker.seen_from_above(), Vector::ZERO)
    } else {
        (walker.capsule(), middle_of(walker))
    }
}

fn capsule_of(
    (shape, middle): (SharedShape, Vector),
    of: u128,
    meets: InteractionGroups,
) -> Collider {
    ColliderBuilder::new(shape)
        .translation(middle)
        .user_data(of)
        .collision_groups(meets)
        .friction(0.0)
        .build()
}

#[derive(Clone, Copy)]
pub struct Looks<'a> {
    pub model: Option<&'a Model>,
    pub terrain: Option<&'a Terrain>,
    pub laid: Option<&'a LaidForm>,
    pub is_by_itself: bool,
    pub shard: Option<&'a Shard>,
    pub tilemap: Option<&'a Tilemap>,
    pub shape: Option<&'a FlatShape>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Serves {
    #[default]
    Solid,
    Platform,
    Ladder,
}

pub struct Fitted {
    pub at: Pose,
    pub shape: SharedShape,
    pub share: f64,
    pub serves: Serves,
    pub balance: Option<Balance>,
}

struct Told {
    of: u128,
    lets_through: bool,
    hooks: ActiveHooks,
    body: Option<RigidBodyHandle>,
    within: Pose,
}

impl Serves {
    const fn told(self) -> u128 {
        match self {
            Self::Solid => 0,
            Self::Platform => IS_A_PLATFORM,
            Self::Ladder => IS_CLIMBED,
        }
    }
}

impl Looks<'_> {
    pub fn are_of_one_in(self, files: &HashSet<String>) -> bool {
        self.model.is_some_and(|model| files.contains(&model.file))
            || self
                .terrain
                .is_some_and(|terrain| files.contains(&terrain.heights))
    }
}

impl<'a> Looks<'a> {
    pub fn tiles_felt_in_blocks(self, solid: &Solid) -> Option<&'a Tilemap> {
        let is_something_else = self
            .terrain
            .is_some_and(|terrain| !terrain.heights.is_empty())
            || self.model.is_some_and(|model| !model.file.is_empty());

        self.tilemap
            .filter(|_| solid.is_hollow() && !is_something_else)
    }
}

impl Fitted {
    fn deep_enough_for_a_plane(self) -> Self {
        let Some(cuboid) = self.shape.as_cuboid() else {
            return self;
        };
        let half = cuboid.half_extents;
        let deep = half.max_element();

        Self {
            shape: SharedShape::cuboid(half.x, half.y, deep),
            share: half.z / deep,
            ..self
        }
    }
}

pub enum Made<'a> {
    Plainly(&'a Solid),
    AsItsModel(&'a Form),
    AsItsGround {
        form: &'a Form,
        across: f64,
        rises: f64,
    },
    AsItsOutline {
        outline: Outline,
        solid: &'a Solid,
    },
    OfNothing,
}

impl<'a> Made<'a> {
    pub fn of(solid: &'a Solid, looks: Looks<'a>, forms: &'a Forms) -> Option<Self> {
        let terrain = looks.terrain.filter(|terrain| !terrain.heights.is_empty());
        let model = looks.model.filter(|model| !model.file.is_empty());

        let is_as_laid = looks.is_by_itself || (terrain.is_none() && model.is_none());

        if let Some(LaidForm(laid)) = looks.laid.filter(|_| is_as_laid) {
            return Some(laid.as_ref().map_or(Self::OfNothing, Self::AsItsModel));
        }

        let Some(cast) = solid.cast() else {
            return Some(Self::Plainly(solid));
        };

        if let Some(terrain) = terrain {
            return looks
                .laid
                .and_then(|laid| laid.0.as_ref())
                .or_else(|| forms.of(&terrain.heights, Cast::Mesh))
                .map(|form| Self::AsItsGround {
                    form,
                    across: f64::from(terrain.across),
                    rises: f64::from(terrain.rises),
                });
        }

        if let Some(model) = model {
            return looks
                .shard
                .map_or_else(
                    || forms.of(&model.file, cast),
                    |shard| forms.of_a_shard(model.dress(), shard),
                )
                .map(Self::AsItsModel);
        }

        if looks.shard.is_some() {
            return None;
        }

        let outline = match (looks.tilemap, looks.shape) {
            (Some(tilemap), _) => Outline::of_tiles(tilemap),
            (None, Some(shape)) => Outline::of_a_shape(shape),
            (None, None) => None,
        };

        Some(
            outline.map_or(Self::OfNothing, |outline| Self::AsItsOutline {
                outline,
                solid,
            }),
        )
    }

    pub(crate) fn shapes(&self, scale: f64, is_in_a_plane: bool, is_filled: bool) -> Vec<Fitted> {
        let whole = |shapes: Vec<(Pose, SharedShape)>, share: f64| {
            shapes
                .into_iter()
                .map(|(at, shape)| Fitted {
                    at,
                    shape,
                    share,
                    serves: Serves::Solid,
                    balance: None,
                })
                .collect()
        };

        match self {
            Self::Plainly(solid) => plain_shape_of(solid, scale)
                .map(|shape| Fitted {
                    at: Pose::IDENTITY,
                    shape,
                    share: 1.0,
                    serves: Serves::Solid,
                    balance: None,
                })
                .map(|fitted| {
                    if is_in_a_plane {
                        fitted.deep_enough_for_a_plane()
                    } else {
                        fitted
                    }
                })
                .into_iter()
                .collect(),

            Self::AsItsModel(form) => whole(form.scaled(scale), form.share),

            Self::AsItsGround {
                form,
                across,
                rises,
            } => whole(form.laid_out(across * scale, rises * scale), form.share),

            Self::AsItsOutline { outline, solid } => {
                outline.shapes(solid, scale, is_in_a_plane, is_filled)
            }

            Self::OfNothing => Vec::new(),
        }
    }
}

pub fn has_no_inside_to_be_loose_by(solid: &Solid, is_loose: bool) -> bool {
    is_loose && solid.shape() == Shape::Cast(Cast::Mesh)
}

pub fn plain_shape_of(solid: &Solid, scale: f64) -> Option<SharedShape> {
    let [width, height, depth] = solid.size.map(|across| across * scale / 2.0);

    match solid.shape() {
        Shape::Box => Some(SharedShape::cuboid(width, height, depth)),
        Shape::Ball => Some(SharedShape::ball(width)),
        Shape::Cylinder => Some(SharedShape::cylinder(height, width)),

        Shape::Capsule => {
            let round = width.min(height);

            Some(SharedShape::capsule_y(height - round, round))
        }

        Shape::Cast(_) => None,
    }
}

pub fn made_of(solid: &Solid, shape: SharedShape) -> ColliderBuilder {
    let told_of = if solid.lets_through {
        ActiveCollisionTypes::all()
    } else {
        ActiveCollisionTypes::default()
    };

    ColliderBuilder::new(shape)
        .friction(f64::from(solid.friction))
        .restitution(f64::from(solid.bounce))
        .density(f64::from(solid.density))
        .sensor(solid.lets_through)
        .active_collision_types(told_of)
        .active_events(if solid.lets_through {
            ActiveEvents::COLLISION_EVENTS
        } else {
            ActiveEvents::empty()
        })
}

pub struct Sorting<'a, 'w, 's> {
    pub physics: &'a mut Physics,
    pub whereabouts: &'a Whereabouts<'w, 's>,
    pub borne: EntityHashMap<(RigidBodyHandle, bool)>,
    pub to_build: EntityHashSet,
    pub to_weigh: EntityHashSet,
    pub to_keep: EntityHashSet,
    pub held_up: EntityHashSet,
}

impl Sorting<'_, '_, '_> {
    pub fn made(
        &mut self,
        entity: Entity,
        walks: bool,
        commands: &mut EntityCommands<'_>,
    ) -> RigidBodyHandle {
        let standing = self.whereabouts.standing(entity);
        let place = self
            .whereabouts
            .places
            .get(entity)
            .cloned()
            .unwrap_or_default();
        let pose = if walks {
            Pose::from_translation(vector(self.physics.felt_at(standing.at)))
        } else {
            self.physics.pose_of(&standing)
        };

        let body = self.physics.world.insert_body(
            RigidBodyBuilder::kinematic_position_based()
                .pose(pose)
                .user_data(owned_by(entity)),
        );

        commands
            .insert((
                Embodied {
                    body,
                    stood: place.clone(),
                    moved: Moving::default(),
                    lay: pose,
                },
                Between { before: place },
            ))
            .insert_if_new((Moving::default(), Place::default()));

        if walks {
            commands.insert_if_new(Walking::default());
        }

        body
    }

    fn its_own(&self, entity: Entity, body: RigidBodyHandle) -> Vec<ColliderHandle> {
        self.physics.world.bodies[body]
            .colliders()
            .iter()
            .copied()
            .filter(|solid| self.physics.owner_of(*solid) == Some(entity))
            .collect()
    }

    pub fn given_legs(&mut self, entity: Entity, body: RigidBodyHandle, walker: &Walker) {
        for old in self.its_own(entity, body) {
            self.physics.world.remove_collider(old);
        }

        let meets = self.physics.layers.of(&walker.layer, &walker.passes);
        let legs = legs_of(walker, self.physics.plane);
        let of = legs_of_one(entity, walker.lets_by);

        self.physics
            .world
            .insert_collider(capsule_of(legs, of, meets), Some(body));
    }

    pub fn given_other_legs(&mut self, entity: Entity, body: RigidBodyHandle, walker: &Walker) {
        let meets = self.physics.layers.of(&walker.layer, &walker.passes);
        let (shape, middle) = legs_of(walker, self.physics.plane);

        for legs in self.its_own(entity, body) {
            if let Some(legs) = self.physics.world.colliders.get_mut(legs) {
                legs.user_data = legs_of_one(entity, walker.lets_by);
                legs.set_shape(shape.clone());
                legs.set_translation_wrt_parent(middle);
                legs.set_collision_groups(meets);
            }
        }
    }

    pub fn is_put_where_it_stands(&mut self, entity: Entity, body: RigidBodyHandle) -> Pose {
        self.to_keep.insert(entity);

        let stands = self.physics.pose_of(&self.whereabouts.standing(entity));
        let body = &mut self.physics.world.bodies[body];

        if body.is_dynamic() {
            body.set_position(stands, true);
        }

        stands
    }

    fn bearer(&self, entity: Entity) -> Option<Entity> {
        self.whereabouts
            .itself_or_above(entity, |entity| self.borne.contains_key(&entity))
    }

    fn pose_within(&self, entity: Entity, bearer: Option<Entity>) -> (Pose, f32) {
        let standing = self.whereabouts.standing(entity);
        let pose = self.physics.pose_of(&standing);

        let within = match bearer {
            Some(bearer) if bearer == entity => Pose::IDENTITY,
            Some(bearer) => self
                .physics
                .pose_of(&self.whereabouts.standing(bearer))
                .inv_mul(&pose),
            None => pose,
        };

        (within, standing.scale())
    }

    fn tiles_within(&self, entity: Entity, bearer: Option<Entity>) -> (Pose, f32) {
        let (within, scale) = self.pose_within(entity, bearer);
        let standing = self.whereabouts.standing(entity);
        let mirrored = self
            .turned_out(&standing)
            .filter(|turned_out| turned_out.is_mirrored());

        (
            mirrored.map_or(within, |mirrored| within * mirrored.leans(&standing)),
            scale,
        )
    }

    fn turned_out(&self, standing: &Standing) -> Option<TurnedOut> {
        self.physics.plane.and_then(|_| TurnedOut::of(standing))
    }

    fn is_turned_out_as_it_was(&self, entity: Entity, held: &InSolids) -> bool {
        self.turned_out(&self.whereabouts.standing(entity)) == held.turned_out
    }

    fn lies_in_its_body_as_it_did(&self, entity: Entity, held: &InSolids) -> bool {
        self.physics.tiled.get(&entity).map_or_else(
            || self.is_turned_out_as_it_was(entity, held),
            |tiled| self.tiles_within(entity, self.bearer(entity)).0 == tiled.within,
        )
    }

    pub fn is_turned_out_below<'a>(
        &mut self,
        body: Entity,
        held: impl Fn(Entity) -> Option<&'a InSolids>,
    ) {
        if self.physics.plane.is_none() {
            return;
        }

        self.whereabouts.each_below(body, |entity| {
            let is_its_own = entity == body || !self.borne.contains_key(&entity);

            if is_its_own
                && held(entity).is_some_and(|held| !self.lies_in_its_body_as_it_did(entity, held))
            {
                self.to_build.insert(entity);
            }

            is_its_own
        });
    }

    pub fn rebuild_below(&mut self, top: Entity) {
        let Self {
            whereabouts,
            borne,
            to_build,
            ..
        } = self;

        whereabouts.each_below(top, |entity| {
            let is_its_own = entity != top && borne.contains_key(&entity);

            if !is_its_own {
                to_build.insert(entity);
            }

            !is_its_own
        });
    }

    fn placed_anew_in_blocks(&mut self, entity: Entity) {
        let Some(tiled) = self.physics.tiled.get(&entity) else {
            return;
        };

        for (part, solid) in tiled.solids() {
            let Some(solid) = self.physics.world.colliders.get_mut(solid) else {
                continue;
            };

            if tiled.made_of.body.is_some() {
                solid.set_position_wrt_parent(tiled.within * part);
            } else {
                solid.set_position(tiled.within * part);
            }
        }
    }

    pub fn placed_anew(&mut self, entity: Entity, held: &InSolids) {
        let bearer = self.bearer(entity);
        let (within, scale) = self.pose_within(entity, bearer);

        if scale != held.scale {
            self.to_build.insert(entity);

            return;
        }

        if self.physics.tiled.contains_key(&entity) {
            let (within, _) = self.tiles_within(entity, bearer);

            if let Some(tiled) = self.physics.tiled.get_mut(&entity) {
                tiled.within = within;
            }

            self.placed_anew_in_blocks(entity);
        } else if !self.is_turned_out_as_it_was(entity, held) {
            self.to_build.insert(entity);

            return;
        }

        for (part, solid) in &held.solids {
            let Some(solid) = self.physics.world.colliders.get_mut(*solid) else {
                continue;
            };

            if bearer.is_some() {
                solid.set_position_wrt_parent(within * *part);
            } else {
                solid.set_position(within * *part);
            }
        }
    }

    pub fn built(
        &mut self,
        entity: Entity,
        solid: &Solid,
        is_a_fluid: bool,
        looks: Looks<'_>,
        forms: &Forms,
    ) -> InSolids {
        let bearer = self.bearer(entity);
        let (within, scale) = self.pose_within(entity, bearer);
        let standing = self.whereabouts.standing(entity);
        let turned_out = self.turned_out(&standing);
        let body = bearer.and_then(|bearer| self.borne.get(&bearer).copied());
        let would_tumble = body.is_some_and(|(_, is_loose)| is_loose);

        if !looks.is_by_itself && has_no_inside_to_be_loose_by(solid, would_tumble) {
            tracing::warn!(
                %entity,
                "a loose body cannot be solid as a mesh; it is given no shape, a hull would do"
            );

            return InSolids {
                scale,
                turned_out,
                ..InSolids::default()
            };
        }

        if let Some(tilemap) = looks.tiles_felt_in_blocks(solid) {
            self.paved(entity, (solid, is_a_fluid), tilemap);

            return InSolids {
                scale,
                ..InSolids::default()
            };
        }

        self.to_weigh.extend(bearer);

        let Some(made) = Made::of(solid, looks, forms) else {
            self.held_up.extend(bearer);

            return InSolids {
                scale,
                turned_out,
                waits_for_its_form: true,
                ..InSolids::default()
            };
        };

        let lets_through = solid.lets_through || is_a_fluid;
        let is_in_a_plane = self.physics.plane.is_some();
        let cut_through = looks
            .shard
            .filter(|_| is_in_a_plane)
            .and_then(|shard| shard.cuts().through);

        let as_drawn = |is_in_a_plane| made.shapes(f64::from(scale), is_in_a_plane, lets_through);
        let shapes: Vec<Fitted> = match (cut_through, turned_out) {
            (Some(through), _) => {
                let leans = Plane::leaning_out_of_it(&standing, through);

                as_drawn(true)
                    .into_iter()
                    .map(|fitted| Fitted {
                        at: leans * fitted.at,
                        ..fitted
                    })
                    .collect()
            }

            (None, Some(turned_out)) => all_as_seen(
                &made,
                f64::from(scale),
                turned_out.leans(&standing),
                lets_through,
            ),

            (None, None) => as_drawn(is_in_a_plane),
        };

        if shapes.is_empty() && !looks.is_by_itself {
            tracing::warn!(%entity, "nothing to be solid as was found in what it looks like");
        }

        let (is_a_piece, hooks) = if looks.shard.is_some() {
            (IS_A_PIECE, ActiveHooks::FILTER_CONTACT_PAIRS)
        } else {
            (0, ActiveHooks::empty())
        };

        let told = Told {
            of: solid_of(entity, solid) | is_a_piece,
            lets_through,
            hooks,
            body: body.map(|(body, _)| body),
            within,
        };
        let solids = shapes
            .into_iter()
            .map(|fitted| self.collided(solid, &told, fitted))
            .collect();

        InSolids {
            solids,
            scale,
            turned_out,
            waits_for_its_form: false,
        }
    }

    fn collided(&mut self, solid: &Solid, told: &Told, fitted: Fitted) -> (Pose, ColliderHandle) {
        let Told {
            of,
            lets_through,
            hooks,
            body,
            within,
        } = *told;
        let Fitted {
            at,
            shape,
            share,
            serves,
            balance,
        } = fitted;

        let of = self
            .physics
            .told_from_its_side(of | serves.told() | thinned_to(share));
        let is_a_ladder = serves == Serves::Ladder;
        let tells = (body.is_some() || lets_through) && (!is_a_ladder || lets_through);

        let is_surfaced = owner(of).is_some_and(|entity| self.physics.says_how_it_grips(entity));
        let hooks = if is_a_platform(of) || self.physics.plane.is_some() || is_surfaced {
            hooks | ActiveHooks::MODIFY_SOLVER_CONTACTS
        } else {
            hooks
        };

        let density = f64::from(solid.density) * share;
        let made = made_of(solid, shape).density(density);

        let weighed = match balance {
            Some(balance) => {
                let properties = balance.of_what_weighs(density, cubic_metres_within(&*made.shape));

                made.mass_properties(properties)
            }

            None => made,
        };

        let built = weighed
            .position(within * at)
            .sensor(lets_through || is_a_ladder)
            .active_events(if tells {
                ActiveEvents::COLLISION_EVENTS
            } else {
                ActiveEvents::empty()
            })
            .active_collision_types(if lets_through {
                ActiveCollisionTypes::all()
            } else {
                ActiveCollisionTypes::default()
            })
            .active_hooks(hooks)
            .collision_groups(self.physics.layers.of(&solid.layer, &solid.passes))
            .user_data(of);

        (at, self.physics.world.insert_collider(built, body))
    }

    fn laid_in_blocks(&mut self, entity: Entity, blocks: &BTreeSet<BlockAt>) {
        let Some(mut tiled) = self.physics.tiled.remove(&entity) else {
            return;
        };

        let told = Told {
            of: solid_of(entity, &tiled.made_of.solid) | IS_OF_TILES,
            lets_through: tiled.made_of.lets_through(),
            hooks: ActiveHooks::empty(),
            body: tiled.made_of.body,
            within: tiled.within,
        };

        for (block, shapes) in tiled.made(blocks) {
            for (_, solid) in tiled.blocks.remove(&block).into_iter().flatten() {
                self.physics.world.remove_collider(solid);
            }

            if shapes.is_empty() {
                continue;
            }

            let solids = shapes
                .into_iter()
                .map(|fitted| self.collided(&tiled.made_of.solid, &told, fitted))
                .collect();

            tiled.blocks.insert(block, solids);
        }

        self.physics.tiled.insert(entity, tiled);
    }

    fn paved(&mut self, entity: Entity, (solid, is_a_fluid): (&Solid, bool), tilemap: &Tilemap) {
        let bearer = self.bearer(entity);
        let (within, scale) = self.tiles_within(entity, bearer);
        let body = bearer.and_then(|bearer| Some(self.borne.get(&bearer)?.0));
        let plane = self.physics.plane;

        let made_of = MadeOf::new((solid, is_a_fluid), tilemap, scale, plane, body);

        if made_of.is_a_pool_of_no_squares() && self.physics.told_of_no_pool.insert(entity) {
            tracing::warn!(
                %entity,
                grid = tilemap.grid,
                "only square tiles hold water or wind, so this map of another grid is none"
            );
        }

        let Some(paving) = Paving::of(solid, tilemap, f64::from(scale), plane.is_some()) else {
            return;
        };

        if paving.is_empty() {
            tracing::warn!(%entity, "nothing to be solid as was found in what it looks like");
        }

        let tiled = Tiled::new(
            made_of,
            within,
            paving,
            self.physics.layers.of(&solid.layer, &solid.passes),
            self.physics.numbers_a_map(),
        );
        let blocks = tiled.every_block();

        self.to_weigh.extend(bearer);
        self.physics.tiled.insert(entity, tiled);
        self.laid_in_blocks(entity, &blocks);
        self.physics.wakes_all_in_the_pool_of(entity);
    }

    pub fn painted(&mut self, entity: Entity, felt_as: (&Solid, bool), tilemap: &Tilemap) -> bool {
        let bearer = self.bearer(entity);
        let (within, scale) = self.tiles_within(entity, bearer);
        let borne = bearer.and_then(|bearer| self.borne.get(&bearer).copied());
        let would_tumble = borne.is_some_and(|(_, is_loose)| is_loose);
        let body = borne.map(|(body, _)| body);
        let plane = self.physics.plane;

        if would_tumble {
            return false;
        }

        let Some(tiled) = self.physics.tiled.get_mut(&entity) else {
            return false;
        };
        let Some(tiles) = tiled
            .made_of
            .is_still(felt_as, tilemap, scale, plane, body)
            .then(|| tilemap.tiles.grid().ok())
            .flatten()
            .filter(|tiles| tiled.paving.is_of_the_size_of(tiles))
        else {
            return false;
        };

        let Some(blocks) = tiled.painted(tiles) else {
            return false;
        };

        if tiled.within != within {
            tiled.within = within;
            self.placed_anew_in_blocks(entity);
        }

        self.laid_in_blocks(entity, &blocks);
        self.wakes_what_was_stirred(entity);

        true
    }

    fn wakes_what_was_stirred(&mut self, entity: Entity) {
        let Some(mut tiled) = self.physics.tiled.remove(&entity) else {
            return;
        };
        let stirred = tiled.takes_what_was_stirred(self.physics.stands(&tiled));

        for around in stirred {
            self.physics.wakes_what_is_loose_in(around, tiled.meets);
        }

        self.physics.tiled.insert(entity, tiled);
    }

    pub fn fills_what_it_weighs(
        &mut self,
        piece: Entity,
        body: RigidBodyHandle,
        cubic_metres: f64,
    ) {
        for solid in self.its_own(piece, body) {
            if let Some(solid) = self.physics.world.colliders.get_mut(solid) {
                pushes_aside(solid, cubic_metres);
            }
        }
    }

    pub fn weighed(&mut self, body: RigidBodyHandle, as_written: &Body) {
        self.physics.weighs_as_its_solids_do(body);
        self.weighs_its_solids(body, as_written);
        self.physics.weighs_as_said(body, as_written);
    }

    fn weighs_its_solids(&mut self, body: RigidBodyHandle, as_written: &Body) {
        let is_in_a_plane = self.physics.plane.is_some();
        let world = &mut self.physics.world;
        let Some(body) = world.bodies.get_mut(body) else {
            return;
        };

        let weighing = |colliders: &[ColliderHandle]| -> f64 {
            colliders
                .iter()
                .filter_map(|solid| world.colliders.get(*solid))
                .filter(|solid| !solid.is_sensor())
                .map(volume_of)
                .sum()
        };
        let solids = body.colliders().to_vec();

        let volume = weighing(&solids);

        if volume <= 0.0 {
            let kilograms = as_written
                .kilograms
                .map_or(KILOGRAMS_OF_NOTHING_ELSE, f64::from);
            let density =
                kilograms / (4.0 / 3.0 * std::f64::consts::PI * A_BALL_OF_NOTHING_ELSE.powi(3));

            let ball = MassProperties::from_ball(density, A_BALL_OF_NOTHING_ELSE);

            body.set_additional_mass_properties(
                as_said_of_a_ball(ball, as_written, is_in_a_plane),
                true,
            );
        } else {
            body.set_additional_mass(0.0, true);

            if let Some(kilograms) = as_written.kilograms {
                for solid in solids {
                    if let Some(solid) = world.colliders.get_mut(solid) {
                        let share = volume_of(solid) / cubic_metres_of(solid);

                        is_made_as_dense_as(solid, f64::from(kilograms) / volume * share);
                    }
                }
            }
        }
    }
}
