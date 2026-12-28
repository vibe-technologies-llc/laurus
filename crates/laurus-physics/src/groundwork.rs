use bevy_ecs::{
    change_detection::DetectChanges,
    entity::{Entity, EntityHashMap},
    query::{Changed, Or},
    resource::Resource,
    system::{Query, Res, ResMut},
    world::World,
};
use glam::DVec3;
use laurus_scene::{Model, Standing, Strewn, Terrain};
use rapier3d_f64::{
    parry::{
        bounding_volume::{Aabb, BoundingVolume},
        partitioning::{Bvh, BvhBuildStrategy},
        query::RayIntersection,
    },
    prelude::{InteractionGroups, Pose, Ray, SharedShape},
};

use crate::{
    breaking::Shard,
    fluids::Fluid,
    form::{Forms, LaidForm, vector},
    hanging::{Hanging, Whereabouts},
    layers::Layers,
    parts::{IsSolid, Solid, SolidByItself, Walker},
    physics::{Met, pose_of, wide},
    plane::Flattened,
    sorting::{Looks, Made},
    still::Stood,
    underfoot::{faces_up_enough, is_ground_for, who_walks},
};

const LAID_AT_ONCE_PAST: usize = 2;
const FEWEST_SORTED_AT_ONCE: usize = 3;

type Looked<'a> = (
    Option<&'a Solid>,
    Option<&'a Model>,
    Option<&'a Terrain>,
    (Option<&'a LaidForm>, Option<&'a SolidByItself>),
    Option<&'a Shard>,
    Option<&'a Fluid>,
    Option<&'a Strewn>,
);
type Touched = (
    IsSolid,
    Or<(
        Changed<Solid>,
        Changed<Model>,
        Changed<Terrain>,
        Changed<LaidForm>,
        Changed<Shard>,
        Changed<Standing>,
    )>,
);

type Shapes = Vec<(Pose, SharedShape)>;

struct Laid {
    shapes: Shapes,
    within: Option<Aabb>,
    meets: InteractionGroups,
}

#[derive(Default)]
pub struct SetAside(Vec<(Aabb, Shapes)>);

pub struct StillGround {
    solids: Vec<Shapes>,
    tree: Bvh,
}

#[derive(Default, Resource)]
pub struct Groundwork {
    laid: EntityHashMap<Laid>,
    by_leaf: Vec<Option<Entity>>,
    tree: Bvh,
    layers: Layers,
    walkers: EntityHashMap<InteractionGroups>,
}

fn leaf_of(entity: Entity) -> u32 {
    entity.index_u32()
}

fn sorted(leaves: Vec<(u32, Aabb)>) -> Bvh {
    if leaves.len() >= FEWEST_SORTED_AT_ONCE {
        let leaves = leaves
            .into_iter()
            .map(|(leaf, within)| (leaf as usize, within));

        return Bvh::from_iter(BvhBuildStrategy::Binned, leaves);
    }

    let mut tree = Bvh::new();

    for (leaf, within) in leaves {
        tree.insert(within, leaf);
    }

    tree
}

fn met_first(shapes: &Shapes, ray: &Ray, farthest: f64) -> Option<RayIntersection> {
    shapes
        .iter()
        .filter_map(|(at, shape)| shape.cast_ray_and_get_normal(at, ray, farthest, true))
        .min_by(|one, other| one.time_of_impact.total_cmp(&other.time_of_impact))
}

fn height_under<'a>(
    tree: &Bvh,
    from: DVec3,
    farthest: f64,
    shapes_of: impl Fn(u32) -> Option<&'a Shapes>,
) -> Option<f64> {
    let down = Ray::new(vector(from), vector(DVec3::NEG_Y));
    let (_, fell) = tree.cast_ray(&down, farthest, |leaf, nearest| {
        Some(met_first(shapes_of(leaf)?, &down, nearest)?.time_of_impact)
    })?;

    Some(from.y - fell)
}

impl SetAside {
    pub fn sorted(self) -> StillGround {
        let (bounds, solids): (Vec<Aabb>, Vec<Shapes>) = self.0.into_iter().unzip();

        StillGround {
            tree: sorted((0..).zip(bounds).collect()),
            solids,
        }
    }
}

impl StillGround {
    pub fn height_under(&self, from: DVec3, farthest: f64) -> Option<f64> {
        height_under(&self.tree, from, farthest, |leaf| {
            self.solids.get(leaf as usize)
        })
    }
}

impl Laid {
    fn of(
        (solid, model, terrain, (laid, is_by_itself), shard, fluid, strewn): Looked<'_>,
        standing: &Standing,
        forms: &Forms,
        layers: &mut Layers,
    ) -> Self {
        let solid = Solid::said_or_not(solid);
        let looks = Looks {
            model,
            terrain,
            laid,
            is_by_itself: is_by_itself.is_some(),
            shard,
            tilemap: None,
            shape: None,
        };
        let stands = pose_of(standing);
        let is_passed = solid.lets_through || fluid.is_some() || strewn.is_some();

        let shapes: Shapes = Made::of(solid, looks, forms)
            .filter(|_| !is_passed)
            .map(|made| made.shapes(f64::from(standing.scale()), false, false))
            .into_iter()
            .flatten()
            .map(|fitted| (stands * fitted.at, fitted.shape))
            .collect();

        Self {
            within: shapes
                .iter()
                .map(|(at, shape)| shape.compute_aabb(at))
                .reduce(|one, other| one.merged(&other)),
            meets: layers.of(&solid.layer, &solid.passes),
            shapes,
        }
    }

    fn met_by(&self, ray: &Ray, farthest: f64) -> Option<RayIntersection> {
        met_first(&self.shapes, ray, farthest)
    }
}

impl Groundwork {
    fn lets_go_of(&mut self, gone: &[Entity]) {
        for entity in gone {
            self.laid.remove(entity);
            self.tree.remove(leaf_of(*entity));
            self.by_leaf[leaf_of(*entity) as usize] = None;
        }
    }

    fn takes(&mut self, entity: Entity, laid: Laid) {
        let leaf = leaf_of(entity) as usize;

        if self.by_leaf.len() <= leaf {
            self.by_leaf.resize(leaf + 1, None);
        }

        self.by_leaf[leaf] = Some(entity);
        self.laid.insert(entity, laid);
    }

    fn is_sorted_again(&mut self, changed: &[Entity]) {
        if changed.len() * LAID_AT_ONCE_PAST > self.laid.len() {
            self.tree = sorted(
                self.laid
                    .iter()
                    .filter_map(|(entity, laid)| Some((leaf_of(*entity), laid.within?)))
                    .collect(),
            );

            return;
        }

        for entity in changed {
            match self.laid.get(entity).and_then(|laid| laid.within) {
                Some(within) => self.tree.insert(within, leaf_of(*entity)),
                None => self.tree.remove(leaf_of(*entity)),
            }
        }
    }

    pub fn still_bounds(
        &self,
        least: DVec3,
        most: DVec3,
        stays: impl Fn(Entity) -> bool,
    ) -> Vec<[DVec3; 2]> {
        let region = Aabb::new(vector(least), vector(most));

        self.tree
            .intersect_aabb(&region)
            .filter_map(|leaf| *self.by_leaf.get(leaf as usize)?)
            .filter(|entity| stays(*entity))
            .filter_map(|entity| self.laid.get(&entity)?.within)
            .map(|within| [wide(within.mins), wide(within.maxs)])
            .collect()
    }

    pub fn set_aside(&self, least: DVec3, most: DVec3, stays: impl Fn(Entity) -> bool) -> SetAside {
        let region = Aabb::new(vector(least), vector(most));

        SetAside(
            self.tree
                .intersect_aabb(&region)
                .filter_map(|leaf| *self.by_leaf.get(leaf as usize)?)
                .filter(|entity| stays(*entity))
                .filter_map(|entity| {
                    let laid = self.laid.get(&entity)?;

                    Some((laid.within?, laid.shapes.clone()))
                })
                .collect(),
        )
    }

    pub(crate) fn stood_between(
        &self,
        least: DVec3,
        most: DVec3,
        stays: impl Fn(Entity) -> bool,
    ) -> Vec<Stood> {
        let region = Aabb::new(vector(least), vector(most));
        let mut leaves: Vec<u32> = self.tree.intersect_aabb(&region).collect();

        leaves.sort_unstable();
        leaves
            .into_iter()
            .filter_map(|leaf| *self.by_leaf.get(leaf as usize)?)
            .filter(|entity| stays(*entity))
            .filter_map(|entity| self.laid.get(&entity))
            .flat_map(|laid| &laid.shapes)
            .map(|(pose, shape)| Stood::solid(shape.clone(), *pose, region))
            .collect()
    }

    pub fn height_under(
        &self,
        from: DVec3,
        farthest: f64,
        counts: impl Fn(Entity) -> bool,
    ) -> Option<f64> {
        height_under(&self.tree, from, farthest, |leaf| {
            let entity = (*self.by_leaf.get(leaf as usize)?)?;

            self.laid
                .get(&entity)
                .filter(|_| counts(entity))
                .map(|laid| &laid.shapes)
        })
    }

    pub fn ground_under(
        &self,
        world: &World,
        whose: Entity,
        from: DVec3,
        farthest: f64,
    ) -> Option<Met> {
        let walker = who_walks(world, whose);
        let top = walker.unwrap_or(whose);
        let meets = walker
            .and_then(|walker| self.walkers.get(&walker))
            .copied()
            .unwrap_or_else(InteractionGroups::all);

        let down = Ray::new(vector(from), vector(DVec3::NEG_Y));
        let solid_at = |leaf: u32| {
            let entity = (*self.by_leaf.get(leaf as usize)?)?;
            let laid = self.laid.get(&entity)?;

            let is_ground = Solid::of(world, entity).is_some()
                && laid.meets.test(meets)
                && is_ground_for(world, entity, top);

            is_ground.then_some((entity, laid))
        };

        let (leaf, _) = self.tree.cast_ray(&down, farthest, |leaf, nearest| {
            let (_, laid) = solid_at(leaf)?;

            Some(laid.met_by(&down, nearest)?.time_of_impact)
        })?;
        let (entity, laid) = solid_at(leaf)?;

        faces_up_enough(entity, from, &laid.met_by(&down, farthest)?, None)
    }
}

pub fn groundwork_is_laid(
    mut groundwork: ResMut<'_, Groundwork>,
    forms: Res<'_, Forms>,
    whereabouts: Whereabouts<'_, '_>,
    flattened: Flattened<'_, '_>,
    solids: Query<'_, '_, (Entity, Looked<'_>), IsSolid>,
    touched: Query<'_, '_, Entity, Touched>,
    walkers: Query<'_, '_, (Entity, &Walker), Changed<Walker>>,
) {
    let groundwork = &mut *groundwork;

    if flattened.plane().is_some() {
        *groundwork = Groundwork::default();

        return;
    }

    for (entity, walker) in &walkers {
        let meets = groundwork.layers.of(&walker.layer, &walker.passes);

        groundwork.walkers.insert(entity, meets);
    }

    if groundwork.laid.len() > solids.iter().len() {
        let gone: Vec<Entity> = groundwork
            .laid
            .keys()
            .filter(|entity| !solids.contains(**entity))
            .copied()
            .collect();

        groundwork.lets_go_of(&gone);
    }

    let is_cast_anew =
        |solid: Option<&Solid>| forms.is_changed() && solid.and_then(Solid::cast).is_some();

    let mut changed: Vec<Entity> = touched.iter().collect();

    if forms.is_changed() || groundwork.laid.is_empty() {
        let waiting = solids
            .iter()
            .filter(|(entity, (solid, ..))| {
                !groundwork.laid.contains_key(entity) || is_cast_anew(*solid)
            })
            .map(|(entity, _)| entity);

        changed.extend(waiting);
        changed.sort_unstable();
        changed.dedup();
    }

    for entity in &changed {
        let Ok((_, looked)) = solids.get(*entity) else {
            continue;
        };

        let laid = Laid::of(
            looked,
            &whereabouts.standing(*entity),
            &forms,
            &mut groundwork.layers,
        );

        groundwork.takes(*entity, laid);
    }

    if !changed.is_empty() {
        groundwork.is_sorted_again(&changed);
    }
}

#[cfg(test)]
mod tests {
    use bevy_ecs::{
        hierarchy::ChildOf,
        schedule::{IntoScheduleConfigs, Schedule},
        world::World,
    };
    use glam::DVec3;
    use laurus_scene::{Clock, Place, Standing, Terrain, everything_stands};

    use super::{Groundwork, groundwork_is_laid};
    use crate::{Cast, Form, Forms, LaidForm, Solid, Walker};

    fn at(at: [f64; 3]) -> (Place, Standing) {
        let place = Place {
            at,
            ..Place::default()
        };

        (place, Standing::default())
    }

    fn a_slab(size: [f64; 3]) -> Solid {
        Solid {
            size,
            ..Solid::default()
        }
    }

    #[test]
    fn ground_is_met_as_the_parts_have_it_and_follows_what_is_moved_taken_out_or_let_through() {
        let mut world = World::new();
        let mut schedule = Schedule::default();

        world.init_resource::<Forms>();
        world.init_resource::<Clock>();
        world.init_resource::<Groundwork>();
        schedule.add_systems((everything_stands, groundwork_is_laid).chain());

        let walker = world.spawn((at([0.0; 3]), Walker::default())).id();
        let figure = world.spawn((at([0.0; 3]), ChildOf(walker))).id();
        let own = world
            .spawn((
                at([0.0, 0.4, 0.0]),
                a_slab([1.0, 0.1, 1.0]),
                ChildOf(walker),
            ))
            .id();
        let floor = world
            .spawn((at([0.0, -0.5, 0.0]), a_slab([100.0, 1.0, 100.0])))
            .id();
        let steps: Vec<_> = (0..64)
            .map(|step| {
                let slab = a_slab([1.0, 0.2, 1.0]);

                world
                    .spawn((at([f64::from(step) * 2.0 - 40.0, 0.0, 0.0]), slab))
                    .id()
            })
            .collect();

        let under = |world: &World, across: f64| {
            let groundwork = world.resource::<Groundwork>();

            groundwork
                .ground_under(world, figure, DVec3::new(across, 0.5, 0.0), 1.0)
                .map(|met| (met.entity, (met.at.y * 1e3).round(), met.facing.y))
        };

        schedule.run(&mut world);

        assert_eq!(under(&world, 0.0), Some((steps[20], 100.0, 1.0)));
        assert_eq!(under(&world, 1.0), Some((floor, 0.0, 1.0)));
        assert_eq!(under(&world, -60.0), None);

        world.get_mut::<Place>(steps[20]).expect("a place").at = [1.0, 0.1, 0.0];
        world.get_mut::<Solid>(steps[21]).expect("a solid").layer = "glass".to_owned();
        world.get_mut::<Walker>(walker).expect("a walker").passes = "glass".to_owned();
        world.despawn(own);
        schedule.run(&mut world);

        assert_eq!(under(&world, 0.0), Some((floor, 0.0, 1.0)));
        assert_eq!(under(&world, 1.0), Some((steps[20], 200.0, 1.0)));
        assert_eq!(under(&world, 2.0), Some((floor, 0.0, 1.0)));

        world.despawn(steps[20]);
        world.get_mut::<Solid>(floor).expect("a solid").lets_through = true;
        schedule.run(&mut world);

        assert_eq!(under(&world, 1.0), None);
    }

    #[test]
    fn ground_set_aside_is_as_high_as_in_the_world_and_stays_as_it_was_taken() {
        let mut world = World::new();
        let mut schedule = Schedule::default();

        world.init_resource::<Forms>();
        world.init_resource::<Clock>();
        world.init_resource::<Groundwork>();
        schedule.add_systems((everything_stands, groundwork_is_laid).chain());

        let slabs: Vec<_> = (0..32)
            .map(|slab| {
                let across = f64::from(slab);

                world
                    .spawn((
                        at([across, (across * 0.7).sin(), 0.0]),
                        a_slab([3.0, 0.2, 1.0]),
                    ))
                    .id()
            })
            .collect();
        let passed_over = slabs[9];

        schedule.run(&mut world);

        let least = DVec3::new(-5.0, -10.0, -5.0);
        let most = DVec3::new(20.0, 10.0, 5.0);
        let places = || (0..70).map(|step| DVec3::new(f64::from(step) * 0.25 - 1.0, 5.0, 0.1));
        let in_the_world = |world: &World| -> Vec<Option<f64>> {
            let groundwork = world.resource::<Groundwork>();

            places()
                .map(|from| groundwork.height_under(from, 20.0, |entity| entity != passed_over))
                .collect()
        };

        let before = in_the_world(&world);
        let kept = world
            .resource::<Groundwork>()
            .set_aside(least, most, |entity| entity != passed_over)
            .sorted();

        for slab in &slabs[..12] {
            world.despawn(*slab);
        }

        schedule.run(&mut world);

        let aside: Vec<Option<f64>> = places().map(|from| kept.height_under(from, 20.0)).collect();

        assert!(before.iter().flatten().count() > 60);
        assert_eq!(aside, before);
        assert_ne!(in_the_world(&world), before);
    }

    #[test]
    fn a_foot_stands_on_a_road_laid_into_a_terrain_as_soon_as_it_is_solid() {
        const HILLS: &str = "hills.png";
        const RISES: f32 = 10.0;

        let mut world = World::new();
        let mut schedule = Schedule::default();
        let mut forms = Forms::default();

        let level = |share: f64| Form::ground(5, 5, |_, _| share).expect("ground");

        forms.keep(HILLS.to_owned(), Cast::Mesh, level(0.2));
        world.insert_resource(forms);
        world.init_resource::<Clock>();
        world.init_resource::<Groundwork>();
        schedule.add_systems((everything_stands, groundwork_is_laid).chain());

        let whose = world.spawn(at([0.0; 3])).id();
        let ground = world
            .spawn((
                at([0.0; 3]),
                Solid {
                    shape: "mesh".to_owned(),
                    ..Solid::default()
                },
                Terrain {
                    heights: HILLS.to_owned(),
                    across: 100.0,
                    rises: RISES,
                    ..Terrain::default()
                },
            ))
            .id();

        let under = |world: &World| {
            world
                .resource::<Groundwork>()
                .ground_under(world, whose, DVec3::new(0.0, RISES.into(), 0.0), 20.0)
                .map(|met| (met.at.y * 1e3).round())
        };

        schedule.run(&mut world);

        let bare = under(&world).expect("the hills");

        world.entity_mut(ground).insert(LaidForm(Some(level(0.5))));
        schedule.run(&mut world);

        let on_the_road = under(&world).expect("the road");

        assert_eq!(on_the_road - bare, 3000.0);
    }
}
