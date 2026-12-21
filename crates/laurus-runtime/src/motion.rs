mod footing;
mod parts;
mod posture;

use std::{
    collections::{BTreeMap, BTreeSet},
    iter::successors,
    mem,
    sync::Arc,
    time::Duration,
};

use bevy_ecs::{
    change_detection::{DetectChangesMut, Mut},
    entity::{Entity, EntityHashMap, EntityHashSet},
    hierarchy::ChildOf,
    query::{Has, Or, With, Without},
    resource::Resource,
    world::World,
};
use glam::{Affine3A, DVec3, Mat3, Quat, Vec3};
use laurus_asset::{Gone, Pairing, Rig};
use laurus_physics::{KEPT_FROM_WHAT_IS_MET, Walker, Walking, ground_under, who_walks};
use laurus_render::Pose;
use laurus_scene::{Between, Clock, Id, Known, Model, Place, Standing, truly_standing};
use laurus_script::{Call, Gives, Refusal, Said, Takes, Verb};
use rayon::prelude::*;

use self::{
    footing::{Carriage, Tread, Under, smooth},
    posture::{Bend, LaidOver, Passing, Trodden},
};
pub use self::{
    parts::{Foot, Gait, Gaze, Grip, Mark, Motion, Over, Reach},
    posture::Posture,
};
use crate::{
    regions::{Afar, from_where_one_looks},
    verbs::tells_it_and_all_above,
};

const METRES_FEET_ARE_SEEN_FROM: f64 = 40.0;
const METRES_FEET_GO_ON_AS_THEIR_CLIP_OVER: f64 = 10.0;

pub const VERBS: &[Verb] = &[
    Verb {
        name: "clips",
        takes: &[("entity", Takes::Entity)],
        gives: Gives::OrNothing(&Gives::List(&Gives::Text)),
        refuses: &[],
        says: "The names of the clips the entity's model carries, or () where its model has none.",
        example: "let clips = clips(find(\"guard\"));\n\nif clips != () {\n    print(clips);\n}",
        does: |world, call| {
            Ok(rig_of(world, call)?.map_or(Said::Nothing, |rig| {
                Said::List(
                    rig.clips
                        .iter()
                        .map(|clip| Said::Text(clip.name.clone()))
                        .collect(),
                )
            }))
        },
    },
    Verb {
        name: "lasts",
        takes: &[("entity", Takes::Entity), ("clip", Takes::Text)],
        gives: Gives::OrNothing(&Gives::Number),
        refuses: &[],
        says: "How many seconds a clip of the entity's model lasts, or () where it has no such clip.",
        example: "let seconds = lasts(find(\"guard\"), \"walk\");",
        does: |world, call| {
            let clip = call.text(1)?;
            let lasts = rig_of(world, call)?
                .and_then(|rig| rig.clip_named(clip).map(|clip| rig.clips[clip].seconds));

            Ok(lasts.map_or(Said::Nothing, |seconds| Said::Number(f64::from(seconds))))
        },
    },
];

#[derive(Clone, Debug, Default, PartialEq, Resource)]
pub struct HeldAt(pub Option<(Entity, f32)>);

#[derive(Clone, Debug, Default, Resource)]
pub struct Rigs(Arc<BTreeMap<String, Arc<Rig>>>);

fn rig_of(world: &World, call: &Call<'_>) -> Result<Option<Arc<Rig>>, Refusal> {
    let entity = call.entity(0)?;

    Ok(world
        .get::<Model>(entity)
        .and_then(|model| world.resource::<Rigs>().of(&model.file)))
}

impl Rigs {
    pub fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    pub fn of(&self, file: &str) -> Option<Arc<Rig>> {
        self.0.get(file).cloned()
    }

    pub fn keep(&mut self, file: &str, rig: &mut Arc<Rig>) {
        match self.0.get(file) {
            Some(held) if **held == **rig => *rig = Arc::clone(held),
            _ if rig.is_empty() => self.let_go(file),

            _ => {
                Arc::make_mut(&mut self.0).insert(file.to_owned(), Arc::clone(rig));
            }
        }
    }

    pub fn let_go(&mut self, file: &str) {
        if self.0.contains_key(file) {
            Arc::make_mut(&mut self.0).remove(file);
        }
    }
}

pub fn at_rest(rig: &Rig) -> Vec<Pose> {
    let stands = rig.stands(&[]);

    (0..rig.skins.len())
        .map(|skin| Pose::of(rig.bends(skin, &stands)))
        .collect()
}

struct Clothes {
    own: Arc<Rig>,
    theirs: Arc<Rig>,
    pairing: Pairing,
    worn: Arc<Rig>,
    taken: BTreeSet<usize>,
}

#[derive(Default, Resource)]
pub struct Worn(BTreeMap<(String, String), Clothes>);

impl Clothes {
    fn between(own: (&str, &Arc<Rig>), theirs: (&str, &Arc<Rig>)) -> Self {
        let pairing = own.1.paired_with(theirs.1);

        for unpaired in &pairing.unpaired {
            tracing::warn!(
                model = own.0,
                clips_of = theirs.0,
                "a joint keeps still in the clips of another model: {unpaired}"
            );
        }

        Self {
            own: Arc::clone(own.1),
            theirs: Arc::clone(theirs.1),
            worn: Arc::new(own.1.to_wear(theirs.1)),
            pairing,
            taken: BTreeSet::new(),
        }
    }

    fn are_between(&self, own: &Arc<Rig>, theirs: &Arc<Rig>) -> bool {
        Arc::ptr_eq(&self.own, own) && Arc::ptr_eq(&self.theirs, theirs)
    }
}

impl Worn {
    fn clips(
        &mut self,
        own: (&str, &Arc<Rig>),
        theirs: (&str, &Arc<Rig>),
        wanted: impl Iterator<Item = String>,
    ) -> Arc<Rig> {
        let clothes = self
            .0
            .entry((own.0.to_owned(), theirs.0.to_owned()))
            .or_insert_with(|| Clothes::between(own, theirs));

        if !clothes.are_between(own.1, theirs.1) {
            *clothes = Clothes::between(own, theirs);
        }

        for name in wanted {
            if let Some(clip) = theirs.1.clip_named(&name)
                && clothes.taken.insert(clip)
                && let Some(whole) = own.1.worn(theirs.1, &clothes.pairing, clip)
            {
                Arc::make_mut(&mut clothes.worn).clips[clip] = whole;
            }
        }

        Arc::clone(&clothes.worn)
    }
}

fn gaits_below(world: &mut World) -> EntityHashMap<Vec<Gait>> {
    let mut held = world.query::<(&Gait, &ChildOf)>();
    let mut gaits = EntityHashMap::<Vec<Gait>>::default();

    for (gait, above) in held.iter(world) {
        gaits.entry(above.parent()).or_default().push(gait.clone());
    }

    gaits
}

type Moving<'a> = (
    Entity,
    &'a mut Posture,
    Option<&'a mut Motion>,
    Option<&'a ChildOf>,
    Has<Over>,
);

pub fn a_posture_is_lacking(world: &mut World) -> bool {
    let mut without = world.query_filtered::<&Model, Without<Posture>>();
    let rigs = world.resource::<Rigs>();

    without
        .iter(world)
        .any(|model| rigs.0.contains_key(&model.file))
}

fn postures_are_there(world: &mut World, rigs: &Rigs) {
    let mut showing = world.query::<(Entity, &Model, Option<&Posture>)>();
    let mut laid_over = world
        .query_filtered::<(Entity, &ChildOf, Option<&Posture>), (With<Over>, Without<Model>)>();
    let mut no_longer =
        world.query_filtered::<Entity, (With<Posture>, Without<Model>, Without<Over>)>();

    let is_lacking = |file: &str, posture: Option<&Posture>| {
        let rig = rigs.of(file)?;
        let is_there = posture.is_some_and(|posture| posture.is_of(file, &rig));

        (!is_there).then(|| Posture::of(file, &rig))
    };

    let mut lacking: Vec<(Entity, Posture)> = showing
        .iter(world)
        .filter_map(|(entity, model, posture)| Some((entity, is_lacking(&model.file, posture)?)))
        .collect();

    lacking.extend(
        laid_over
            .iter(world)
            .filter_map(|(entity, above, posture)| {
                let model = world.get::<Model>(above.parent())?;

                Some((entity, is_lacking(&model.file, posture)?))
            }),
    );

    let no_longer: Vec<Entity> = no_longer.iter(world).collect();

    for (entity, posture) in lacking {
        world.entity_mut(entity).insert(posture);
    }

    for entity in no_longer {
        world.entity_mut(entity).remove::<Posture>();
    }
}

fn clips_are_taken_from_others(
    world: &mut World,
    rigs: &Rigs,
    gaits: &EntityHashMap<Vec<Gait>>,
) -> EntityHashSet {
    let mut asking = world.query::<(Entity, &Motion, &mut Posture, Option<&ChildOf>, Has<Over>)>();
    let mut wait = EntityHashSet::default();

    world.resource_scope(|world, mut worn: Mut<'_, Worn>| {
        for (entity, motion, mut posture, above, is_over) in asking.iter_mut(world) {
            let posture = posture.bypass_change_detection();

            if motion.clips_of.is_empty() || motion.clips_of == posture.own().0 {
                posture.plays_its_own_clips();

                continue;
            }

            let Some(theirs) = rigs.of(&motion.clips_of) else {
                wait.insert(entity);

                continue;
            };
            let gaits = gaits
                .get(&whose_gaits(entity, above, is_over))
                .into_iter()
                .flatten()
                .filter(|gait| gait.of == motion.clip)
                .map(|gait| gait.clip.clone());
            let wanted = gaits.chain([motion.clip.clone()]);

            let (file, own) = posture.own();

            let clips = worn.clips((file, own), (&motion.clips_of, &theirs), wanted);

            posture.plays_clips_of(&clips);
        }
    });

    wait
}

fn whose_gaits(entity: Entity, above: Option<&ChildOf>, is_over: bool) -> Entity {
    above.filter(|_| is_over).map_or(entity, ChildOf::parent)
}

fn what_is_laid_over(world: &mut World) -> EntityHashMap<Vec<LaidOver>> {
    let mut held = world.query::<(Entity, &Over, &Posture, &ChildOf, Option<&Id>)>();

    let mut all: Vec<_> = held.iter(world).collect();

    all.sort_by(|(one_of, one, _, _, one_id), (of, other, _, _, id)| {
        one.rank
            .cmp(&other.rank)
            .then_with(|| one_id.cmp(id))
            .then_with(|| one_of.cmp(of))
    });

    let mut laid = EntityHashMap::<Vec<LaidOver>>::default();

    for (_, over, posture, above, _) in all {
        let joint = posture.rig().joint_named(&over.joint);

        if joint.is_some() || over.joint.is_empty() {
            laid.entry(above.parent()).or_default().push(LaidOver {
                playing: posture.playing(),
                joint,
                adds: over.adds,
                share: over.share,
            });
        }
    }

    laid
}

fn stands_now(world: &World, entity: Entity) -> Standing {
    truly_standing(
        entity,
        |entity| world.get::<Place>(entity).cloned(),
        |entity| world.get::<ChildOf>(entity).map(ChildOf::parent),
    )
}

fn what_bends(world: &mut World, passing: Passing) -> EntityHashMap<Vec<Bend>> {
    let mut held = world.query_filtered::<(
        Entity,
        &ChildOf,
        Option<&Id>,
        Option<&Gaze>,
        Option<&Reach>,
    ), Or<(With<Gaze>, With<Reach>)>>();

    let mut all: Vec<_> = held.iter(world).collect();

    all.sort_by(|(one, _, one_id, ..), (other, _, id, ..)| {
        one_id.cmp(id).then_with(|| one.cmp(other))
    });

    let eases_by = |over: f32| match passing {
        Passing::By(passed) if over > 0.0 => 1.0 - (-passed.as_secs_f32() / over).exp(),
        _ => 1.0,
    };
    let mut bends = EntityHashMap::<Vec<Bend>>::default();

    for (entity, above, id, gaze, reach) in all {
        let model = above.parent();
        let Some(posture) = world.get::<Posture>(model) else {
            continue;
        };

        let stands = stands_now(world, model);
        let back = stands.turned.inverse();

        let target = |named: &str| {
            let known = world.resource::<Known>();

            let target = if named.is_empty() {
                Some(entity)
            } else {
                Id::new(named).and_then(|named| known.found_from(id, &named))
            };
            let target = stands_now(world, target?);
            let at = back * (target.at - stands.at).as_vec3();

            at.is_finite().then(|| {
                let turned =
                    Quat::from_mat3(&(back * target.turned * (stands.scale() / target.scale())));

                (at, turned.normalize())
            })
        };
        let of_this = bends.entry(model).or_default();

        if let Some(gaze) = gaze
            && let Some(joint) = posture.rig().joint_named(&gaze.joint)
            && let Some((at, _)) = target(&gaze.at)
        {
            of_this.push(Bend::Sees {
                by: entity,
                joint,
                ahead: DVec3::from(gaze.ahead).as_vec3(),
                at,
                most: gaze.most.to_radians(),
                share: gaze.share,
                eases_by: eases_by(gaze.eases_over),
            });
        }

        if let Some(reach) = reach
            && let Some(joint) = posture.rig().joint_named(&reach.joint)
            && let Some((at, turned)) = target(&reach.at)
        {
            of_this.push(Bend::Reaches {
                joint,
                at,
                turned: reach.turns.then_some(turned),
                share: reach.share,
            });
        }
    }

    bends
}

fn shown_now(world: &World, entity: Entity) -> Standing {
    let share = world.resource::<Clock>().share_of_a_step;
    let chain: Vec<Entity> = successors(Some(entity), |entity| {
        world.get::<ChildOf>(*entity).map(ChildOf::parent)
    })
    .collect();

    chain
        .into_iter()
        .rev()
        .fold(Standing::default(), |under, entity| {
            world.get::<Place>(entity).map_or(under, |place| {
                under.with_what_is_shown(place, world.get::<Between>(entity), share)
            })
        })
}

fn ground_as_it_is_shown(
    world: &World,
    whose: Entity,
    from: DVec3,
    farthest: f64,
) -> Option<Under> {
    let met = ground_under(world, whose, from, farthest)?;

    let truly = stands_now(world, met.entity);
    let shown = shown_now(world, met.entity);

    if truly == shown {
        return Some(Under {
            on: met.entity,
            at: met.at,
            facing: met.facing,
        });
    }

    let scale = truly.scale();
    let back = truly.turned.transpose() * (1.0 / (scale * scale));
    let within = back.as_dmat3() * (met.at - truly.at);

    Some(Under {
        on: met.entity,
        at: shown.at + shown.turned.as_dmat3() * within,
        facing: shown.toward(back * met.facing),
    })
}

fn feet_below(world: &mut World) -> EntityHashMap<Vec<(Entity, Foot)>> {
    let mut held = world.query::<(Entity, &Foot, &ChildOf, Option<&Id>)>();

    let mut all: Vec<_> = held.iter(world).collect();

    all.sort_by(|(one, .., one_id), (other, .., id)| one_id.cmp(id).then_with(|| one.cmp(other)));

    let mut feet = EntityHashMap::<Vec<(Entity, Foot)>>::default();

    for (entity, foot, above, _) in all {
        feet.entry(above.parent())
            .or_default()
            .push((entity, foot.clone()));
    }

    feet
}

fn how_near(world: &World, at: DVec3) -> f32 {
    from_where_one_looks(world).map_or(1.0, |from| {
        let past = from.distance(at) - METRES_FEET_ARE_SEEN_FROM;

        1.0 - smooth((past / METRES_FEET_GO_ON_AS_THEIR_CLIP_OVER) as f32)
    })
}

fn carriage_of(world: &World, entity: Entity, hips: Option<usize>, passed: Duration) -> Carriage {
    let stands = shown_now(world, entity);
    let walker = who_walks(world, entity);

    let level_is_at = walker.map_or(0.0, |walker| {
        shown_now(world, walker).at.y - KEPT_FROM_WHAT_IS_MET - stands.at.y
    });
    let is_on_foot = walker.is_none_or(|walker| {
        world
            .get::<Walking>(walker)
            .is_some_and(|walking| walking.stands)
    });

    Carriage {
        stands,
        hips,
        level_is_at: level_is_at as f32,
        is_on_foot,
        nearness: how_near(world, stands.at),
        passed: passed.as_secs_f32(),
    }
}

fn joint_said(rig: &Rig, name: &str) -> Option<usize> {
    (!name.is_empty()).then(|| rig.joint_named(name)).flatten()
}

fn treads_of(rig: &Rig, feet: &[(Entity, Foot)], scale: f32) -> (Vec<Tread>, Option<usize>) {
    let treads: Vec<Tread> = feet
        .iter()
        .filter_map(|(entity, foot)| {
            let joint = joint_said(rig, &foot.joint)?;
            let height = foot
                .height
                .map_or_else(|| rig.height_at_rest(joint), |height| Some(height / scale))?;

            Some(Tread {
                by: *entity,
                joint,
                height,
                lifted_by: foot.lifted_by,
                farthest: foot.farthest,
                most: foot.most.to_radians(),
                share: foot.share,
                eases_over: foot.eases_over,
            })
        })
        .collect();

    let named = feet
        .iter()
        .find_map(|(_, foot)| joint_said(rig, &foot.hips));
    let hips = named.or_else(|| {
        let joints: Vec<usize> = treads.iter().map(|tread| tread.joint).collect();

        rig.what_legs_hang_from(&joints)
    });

    (treads, hips)
}

fn feet_tread(
    world: &mut World,
    over: &EntityHashMap<Vec<LaidOver>>,
    passed: Duration,
) -> EntityHashMap<Trodden> {
    let feet = feet_below(world);

    if feet.is_empty() {
        return EntityHashMap::default();
    }

    let mut standing = world.query_filtered::<(Entity, &Posture), (With<Model>, Without<Afar>)>();

    let clips: Vec<(Entity, Vec<Affine3A>)> = standing
        .iter(world)
        .filter(|(entity, _)| feet.contains_key(entity))
        .collect::<Vec<_>>()
        .into_par_iter()
        .map(|(entity, posture)| {
            let over = over.get(&entity).map_or(&[][..], Vec::as_slice);

            (entity, posture.as_the_clips_have_it(over))
        })
        .collect();

    clips
        .into_iter()
        .filter_map(|(entity, clip)| {
            let scale = stands_now(world, entity).scale();
            let mut posture = world.get_mut::<Posture>(entity)?;

            let mut footing = mem::take(&mut posture.bypass_change_detection().footing);
            let (treads, hips) = treads_of(posture.rig(), &feet[&entity], scale);

            let treading = footing.steps(
                &carriage_of(world, entity, hips, passed),
                &treads,
                &clip,
                |from, farthest| ground_as_it_is_shown(world, entity, from, farthest),
                |on| world.get_entity(on).is_ok().then(|| shown_now(world, on)),
            );

            world
                .get_mut::<Posture>(entity)?
                .bypass_change_detection()
                .footing = footing;

            Some((entity, Trodden { clip, treading }))
        })
        .collect()
}

fn turned_about_the_upright(place: &Place, by: f32) -> Place {
    if place.pitch == 0.0 && place.roll == 0.0 {
        Place {
            bearing: (place.bearing - by.to_degrees() + 180.0).rem_euclid(360.0) - 180.0,
            ..place.clone()
        }
    } else {
        place
            .clone()
            .turned_to(place.turned() * Mat3::from_rotation_y(by))
    }
}

fn is_turned(world: &mut World, entity: Entity, by: f32) {
    if by == 0.0 {
        return;
    }

    if let Some(mut place) = world.get_mut::<Place>(entity) {
        *place = turned_about_the_upright(&place, by);
    }

    if world.get::<Walker>(entity).is_some()
        && let Some(mut between) = world.get_mut::<Between>(entity)
    {
        between.before = turned_about_the_upright(&between.before, by);
    }
}

fn is_carried(world: &mut World, entity: Entity, went: Gone, passed: Duration) {
    if world.get::<Walker>(entity).is_some() {
        if passed.is_zero() {
            return;
        }

        let wanted = stands_now(world, entity).turned * went.along / passed.as_secs_f32();

        if let Some(mut walking) = world.get_mut::<Walking>(entity) {
            walking.wanted = wanted;
        }
    } else if went.along != Vec3::ZERO
        && let Some(mut place) = world.get_mut::<Place>(entity)
    {
        let by = (place.turned() * went.along * place.scale).as_dvec3();

        place.at = (DVec3::from(place.at) + by).to_array();
    }

    is_turned(world, entity, went.turned);
}

fn move_on(world: &mut World, passed: Option<Duration>) {
    let rigs = world.resource::<Rigs>().clone();

    if rigs.0.is_empty() {
        return;
    }

    postures_are_there(world, &rigs);

    let gaits = gaits_below(world);
    let wait = clips_are_taken_from_others(world, &rigs, &gaits);
    let held = world.resource::<HeldAt>().0;
    let mut moving = world.query::<Moving<'_>>();

    let went: Vec<(Entity, Gone)> = moving
        .iter_mut(world)
        .collect::<Vec<_>>()
        .into_par_iter()
        .filter(|(entity, ..)| !wait.contains(entity))
        .filter_map(|(entity, mut posture, motion, above, is_over)| {
            let passing = passed.map_or_else(
                || Passing::Still {
                    at: held
                        .filter(|(of, _)| *of == entity)
                        .map(|(_, seconds)| seconds),
                },
                Passing::By,
            );
            let gaits = gaits
                .get(&whose_gaits(entity, above, is_over))
                .map_or(&[][..], Vec::as_slice);
            let carries = motion
                .as_ref()
                .is_some_and(|motion| !is_over && !motion.carries.is_empty());

            let went = posture
                .bypass_change_detection()
                .follows(motion, passing, gaits);

            carries.then_some((entity, went))
        })
        .collect();

    if let Some(passed) = passed {
        for (entity, went) in went {
            is_carried(world, entity, went, passed);
        }
    }

    let mut over = what_is_laid_over(world);
    let passing = passed.map_or(Passing::Still { at: None }, Passing::By);
    let mut trodden = passed.map_or_else(EntityHashMap::default, |passed| {
        feet_tread(world, &over, passed)
    });
    let bends = what_bends(world, passing);
    let mut standing = world.query_filtered::<(Entity, &mut Posture), With<Model>>();

    standing
        .iter_mut(world)
        .map(|(entity, posture)| {
            let over = over.remove(&entity).unwrap_or_default();

            (entity, posture, over, trodden.remove(&entity))
        })
        .collect::<Vec<_>>()
        .into_par_iter()
        .for_each(|(entity, mut posture, over, trodden)| {
            let bends = bends.get(&entity).map_or(&[][..], Vec::as_slice);

            if posture
                .bypass_change_detection()
                .stands(over, trodden, bends)
            {
                posture.set_changed();
            }
        });

    what_is_gripped_follows(world);
}

fn marks_are_told(world: &mut World) {
    let mut marks = world.query::<(Entity, &Mark, &ChildOf)>();

    let mut come_by: Vec<(f32, Entity, String)> = marks
        .iter(world)
        .filter_map(|(entity, mark, above)| {
            let posture = world.get::<Posture>(above.parent())?;
            let passage = posture.passage.as_ref()?;

            let is_come_by = (mark.clip.is_empty() || mark.clip == passage.clip)
                && passage.comes_by(mark.seconds);

            is_come_by.then(|| (mark.seconds, entity, mark.tells.clone()))
        })
        .collect();

    come_by.sort_by(|(one, of_one, _), (other, of_other, _)| {
        one.total_cmp(other).then_with(|| of_one.cmp(of_other))
    });

    for (_, mark, tells) in come_by {
        tells_it_and_all_above(world, mark, &tells);
    }
}

fn what_is_gripped_follows(world: &mut World) {
    let mut gripping = world.query::<(Entity, &Grip, &ChildOf, Option<&Place>)>();

    let moved: Vec<(Entity, Place)> = gripping
        .iter(world)
        .filter_map(|(entity, grip, above, place)| {
            let posture = world.get::<Posture>(above.parent())?;
            let stands = place_at(posture.joint_named(&grip.joint)?);

            (place != Some(&stands)).then_some((entity, stands))
        })
        .collect();

    for (entity, stands) in moved {
        world.entity_mut(entity).insert(stands);
    }
}

fn place_at(stands: &Affine3A) -> Place {
    let (size, turned, at) = stands.to_scale_rotation_translation();
    let scale = size.abs().element_sum() / 3.0;

    Place {
        at: at.as_dvec3().to_array(),
        scale: if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        },
        ..Place::default()
    }
    .turned_to(Mat3::from_quat(turned))
}

pub fn motions_go_on(world: &mut World) {
    let passed = world.resource::<Clock>().passed;

    move_on(world, Some(passed));
    marks_are_told(world);
}

pub fn motions_hold_still(world: &mut World) {
    move_on(world, None);
}

#[cfg(test)]
mod tests;
