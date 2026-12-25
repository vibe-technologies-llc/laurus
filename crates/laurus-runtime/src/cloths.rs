mod dressing;
mod lying;

use std::{
    collections::{BTreeMap, VecDeque},
    iter::{self, successors},
    mem,
    sync::Arc,
};

use bevy_ecs::{
    component::Component,
    entity::Entity,
    hierarchy::ChildOf,
    query::{With, Without},
    resource::Resource,
    world::World,
};
use glam::{Affine3A, DAffine3, DVec3, Vec3};
use laurus_core::span;
use laurus_physics::{
    Around, Blowing, Capsule, Cloth, Hanging as How, Hung, Nearby, Past, Physics, Softened, Weave,
    go_on_together,
};
use laurus_render::Pose;
use laurus_scene::{Clock, Dress, Model, Standing, wind_that_blows};
use rayon::prelude::*;

use self::dressing::{Dressing, Said};
pub(crate) use self::lying::{number, threes, written};
pub use self::{dressing::Limb, lying::Lies};
use crate::{
    companions::where_companions_are,
    game::{MOST_STEPS_IN_A_FRAME, STEP},
    motion::{Posture, stands_now},
    particles::blows_toward,
    regions::{Afar, LooksBeside, LooksFrom, from_where_one_looks},
    shelter::Sheltered,
    stage::watched,
};

const STEPS_IT_IS_DRAPED_FOR: usize = 45;
const BREATH_OF_AIR_IT_IS_DRAPED_IN: Blowing = Blowing {
    velocity: DVec3::new(0.5, 0.0, 0.0),
    blown: DVec3::ZERO,
};
const METRES_ONE_IS_SEEN_TO_MOVE_FROM: f64 = 80.0;
const METRES_BEHIND_THE_EYES_ONE_IS_LEFT_ALONE: f64 = 15.0;
const METRES_OTHER_CLOTHS_ARE_LOOKED_FOR: f64 = 0.25;
const ANCESTORS_LOOKED_THROUGH: usize = 64;
const STEPS_ALL_THAT_HANGS_HAS_TAKEN_BY_NOW: f64 = (MOST_STEPS_IN_A_FRAME + 2) as f64;

#[derive(Clone, Debug, Default, Resource)]
pub struct Weaves(Arc<BTreeMap<Dress, Arc<Weave>>>);

#[derive(Clone, Debug, PartialEq, Component)]
#[component(summary_tick)]
pub struct Draped {
    pub at: DVec3,
    pub joints: usize,
    pub pose: Pose,
}

#[derive(Clone, Copy, Debug, Default, Resource)]
pub struct Blows(Option<Blowing>);

impl Blows {
    pub fn gone_on_from(blown: DVec3) -> Self {
        Self(Some(Blowing {
            blown,
            ..Blowing::default()
        }))
    }

    pub fn blowing(&self) -> Blowing {
        self.0.unwrap_or_default()
    }

    pub fn has_blown(&self) -> Option<DVec3> {
        self.0.map(|blowing| blowing.blown)
    }
}

#[derive(Default, Component)]
pub struct Hangs(Option<Box<Hanging>>);

struct AStep {
    number: f64,
    stands: Vec<DAffine3>,
    figure: DAffine3,
    nearby: Vec<Nearby>,
    blowing: Blowing,
}

struct Dressed {
    holders: Vec<DAffine3>,
    limbs: Vec<Capsule>,
    nearby: Vec<Nearby>,
    blowing: Blowing,
}

struct Hanging {
    dressing: Dressing,
    hung: Hung,
    steps: VecDeque<AStep>,
    drifted: VecDeque<(f64, DVec3)>,
    joints_were: Vec<Affine3A>,
    limbs_were: Vec<Capsule>,
    shown_at: f64,
    shown_with: Option<Held>,
    is_draped: bool,
    is_left_alone: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Held {
    holders: Vec<DAffine3>,
    limbs: Vec<Capsule>,
}

struct Now {
    at: f64,
    share: f32,
    joints: Vec<Affine3A>,
    held: Held,
    is_left_alone: bool,
}

type Stepping<'a> = (&'a mut Box<Hanging>, &'a Now, AStep);

pub(crate) struct Eyes {
    at: DVec3,
    toward: Option<Vec3>,
}

pub fn framed(standing: &Standing) -> DAffine3 {
    DAffine3 {
        matrix3: standing.turned.as_dmat3(),
        translation: standing.at,
    }
}

fn between(one: &Affine3A, other: &Affine3A, share: f32) -> Affine3A {
    let [(scale, turned, at), (scale_after, turned_after, at_after)] =
        [one, other].map(Affine3A::to_scale_rotation_translation);

    Affine3A::from_scale_rotation_translation(
        scale.lerp(scale_after, share),
        turned.slerp(turned_after, share),
        at.lerp(at_after, share),
    )
}

impl Weaves {
    pub fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    pub fn of(&self, dress: &Dress) -> Option<&Arc<Weave>> {
        self.0.get(dress)
    }

    pub fn keep(&mut self, dress: Dress, weave: &Arc<Weave>) {
        Arc::make_mut(&mut self.0).insert(dress, Arc::clone(weave));
    }

    pub fn let_go_but(&mut self, file: &str, is_worn: impl Fn(&str) -> bool) {
        let goes = |of: &Dress| of.file == file && !is_worn(&of.variant);

        if self.0.keys().any(goes) {
            Arc::make_mut(&mut self.0).retain(|of, _| !goes(of));
        }
    }
}

impl Hangs {
    pub fn lies(&self) -> Option<Lies> {
        self.0
            .as_ref()
            .filter(|hanging| hanging.is_draped)
            .map(|hanging| Lies(hanging.hung.how_it_hangs()))
    }

    pub fn feels_the_wind(&self) -> bool {
        self.0
            .as_ref()
            .is_some_and(|hanging| !hanging.is_left_alone)
    }

    pub fn middle_at(&self, world: &World, step: f64) -> Option<DVec3> {
        self.0.as_ref()?.middle_at(world, step)
    }
}

impl Eyes {
    pub(crate) fn all_in(world: &World) -> Vec<Self> {
        let Some(at) = from_where_one_looks(world) else {
            return Vec::new();
        };
        let toward = match world.resource::<LooksFrom>() {
            LooksFrom::Here(_) => None,

            LooksFrom::WhoIsWatched | LooksFrom::WhoIsWatchedOr(_) => watched(world)
                .filter(|view| view.flat.is_none())
                .filter(|view| {
                    view.position.distance(at) < METRES_BEHIND_THE_EYES_ONE_IS_LEFT_ALONE
                })
                .map(|view| view.toward),
        };

        let beside = world.resource::<LooksBeside>().0.iter().copied();

        iter::once(Self { at, toward })
            .chain(
                beside
                    .chain(where_companions_are(world))
                    .map(|at| Self { at, toward: None }),
            )
            .collect()
    }

    pub(crate) fn leave_alone(&self, [least, most]: [DVec3; 2], farthest: f64) -> bool {
        let middle = least.midpoint(most);
        let round = least.distance(most) * 0.5;
        let from = middle - self.at;

        let is_far = from.length() - round > farthest;
        let is_behind = self.toward.is_some_and(|toward| {
            from.dot(toward.as_dvec3()) + round < -METRES_BEHIND_THE_EYES_ONE_IS_LEFT_ALONE
        });

        is_far || is_behind
    }
}

impl Dressed {
    fn around(&self) -> Around<'_> {
        Around {
            seconds: STEP.as_secs_f64(),
            holders: &self.holders,
            limbs: &self.limbs,
            nearby: &self.nearby,
            blowing: self.blowing,
        }
    }
}

impl Hanging {
    fn anew(world: &World, dressing: Dressing, lay: Option<&How>, shown_at: f64) -> Self {
        let said = &dressing.said;
        let joints = joints_of(world, said.figure);
        let truly = |entity: Entity| framed(&stands_now(world, entity));

        let holders = dressing.holders(&dressing.stood(truly), |joint| {
            joints.get(joint).copied().unwrap_or(Affine3A::IDENTITY)
        });

        let mut hung = Hung::new(
            Arc::clone(&said.weave),
            said.wears,
            &dressing.stands(world),
            &dressing.holds,
            &holders,
        );

        let is_draped = lay.is_some_and(|lay| hung.hangs_as(lay));
        let [least, most] = hung.reach();

        Self {
            dressing,
            hung,
            steps: VecDeque::new(),
            drifted: VecDeque::from([(shown_at, least.midpoint(most))]),
            joints_were: joints,
            limbs_were: Vec::new(),
            shown_at,
            shown_with: None,
            is_draped,
            is_left_alone: false,
        }
    }

    fn drops_what_it_did_not_see(&mut self, now: &Now) {
        self.steps.clear();
        self.joints_were.clone_from(&now.joints);
        self.limbs_were.clear();
        self.shown_at = now.at;
    }

    fn begins_toward(&mut self, now: &Now) {
        if now.is_left_alone {
            self.drops_what_it_did_not_see(now);
            self.is_left_alone = true;

            return;
        }

        if mem::take(&mut self.is_left_alone) {
            self.hung.comes_along_with(&now.held.holders);
            self.drops_what_it_did_not_see(now);
        }
    }

    fn middle_at(&self, world: &World, step: f64) -> Option<DVec3> {
        if !self.hung.is_held() {
            let known_by_then = step - STEPS_ALL_THAT_HANGS_HAS_TAKEN_BY_NOW;

            return self
                .drifted
                .iter()
                .rev()
                .find(|(number, _)| *number <= known_by_then)
                .or(self.drifted.front())
                .map(|(_, at)| *at);
        }

        let truly = |entity: Entity| framed(&stands_now(world, entity));
        let holders = self.dressing.holders_at_rest(&self.dressing.stood(truly));
        let [least, most] = self.hung.may_go_as_far_as(&holders);

        Some(least.midpoint(most))
    }

    fn drifts(&mut self, number: f64) {
        if self.hung.is_held() {
            return;
        }

        let [least, most] = self.hung.reach();

        self.drifted.push_back((number, least.midpoint(most)));

        while self
            .drifted
            .get(1)
            .is_some_and(|(next, _)| *next <= number - STEPS_ALL_THAT_HANGS_HAS_TAKEN_BY_NOW)
        {
            self.drifted.pop_front();
        }
    }

    fn next_step(&self, now: &Now) -> Option<f64> {
        self.steps
            .front()
            .map(|step| step.number)
            .filter(|number| *number <= now.at)
    }

    fn has_come_to(&mut self, now: &Now) {
        if self.is_left_alone {
            return;
        }

        self.joints_were.clone_from(&now.joints);
        self.shown_at = now.at;
    }

    fn dresses_for(&mut self, step: AStep, now: &Now) -> Dressed {
        self.drifts(step.number);

        let passed = now.at - self.shown_at;
        let share = if passed > 0.0 {
            ((step.number - self.shown_at) / passed).clamp(0.0, 1.0) as f32
        } else {
            1.0
        };
        let joint = |joint: usize| {
            let is = now.joints.get(joint).copied().unwrap_or(Affine3A::IDENTITY);

            self.joints_were
                .get(joint)
                .map_or(is, |was| between(was, &is, share))
        };

        let holders = self.dressing.holders(&step.stands, joint);
        let mut limbs: Vec<Capsule> = self
            .dressing
            .limbs
            .iter()
            .map(|limb| limb.at(&step.figure, joint(limb.joint)))
            .collect();

        let around = Around {
            seconds: STEP.as_secs_f64(),
            holders: &holders,
            limbs: &[],
            nearby: &step.nearby,
            blowing: step.blowing,
        };

        if !mem::replace(&mut self.is_draped, true) && !holders.is_empty() {
            let blowing = if step.blowing.is_still() {
                BREATH_OF_AIR_IT_IS_DRAPED_IN
            } else {
                step.blowing
            };

            for _ in 0..STEPS_IT_IS_DRAPED_FOR {
                self.hung.goes_on(&Around {
                    limbs: &limbs,
                    blowing,
                    ..around
                });
            }
        }

        if limbs.len() == self.limbs_were.len() {
            for (limb, was) in limbs.iter_mut().zip(&self.limbs_were) {
                *limb = limb.since(was);
            }
        }

        self.limbs_were.clone_from(&limbs);

        Dressed {
            holders,
            limbs,
            nearby: step.nearby,
            blowing: step.blowing,
        }
    }

    fn shown(&mut self, now: &Now) -> Option<Draped> {
        let is_as_it_was = self.shown_with.as_ref() == Some(&now.held);

        if is_as_it_was && (self.hung.is_at_rest() || self.is_left_alone) {
            return None;
        }

        let [least, most] = self.hung.reach();

        let at = now
            .held
            .holders
            .first()
            .map_or_else(|| least.midpoint(most), |holder| holder.translation);
        let shown = self
            .hung
            .shown(now.share, &now.held.holders, &now.held.limbs, at);

        self.shown_with = Some(now.held.clone());

        Some(Draped {
            at,
            joints: shown.len(),
            pose: Pose::of(self.hung.bent_to(&shown)),
        })
    }
}

pub fn wind_of(world: &World) -> DVec3 {
    wind_that_blows(world).map_or(DVec3::ZERO, |wind| blows_toward(&wind))
}

pub(crate) fn it_and_all_above(world: &World, entity: Entity) -> impl Iterator<Item = Entity> {
    successors(Some(entity), |entity| {
        world.get::<ChildOf>(*entity).map(ChildOf::parent)
    })
    .take(ANCESTORS_LOOKED_THROUGH)
}

fn a_step_of(world: &World, entity: Entity, number: f64, blowing: Blowing) -> Option<AStep> {
    let hanging = world.get::<Hangs>(entity)?.0.as_ref()?;

    if hanging.is_left_alone {
        return None;
    }

    let dressing = &hanging.dressing;
    let cloth = world.get::<Cloth>(entity)?;
    let share_of_the_wind = world
        .get::<Sheltered>(entity)
        .and_then(Sheltered::share_of_the_wind)
        .unwrap_or(1.0);
    let truly = |entity: Entity| framed(&stands_now(world, entity));

    let stands = dressing.stood(truly);
    let roughly = dressing.holders(&stands, |joint| {
        let joints = &hanging.joints_were;

        joints.get(joint).copied().unwrap_or(Affine3A::IDENTITY)
    });
    let past = Past {
        one: None,
        others: &[],
        layers: &cloth.passes,
    };

    let nearby = world.resource::<Physics>().nearby(
        hanging.hung.may_go_as_far_as(&roughly),
        past,
        |owner| it_and_all_above(world, owner).any(|above| above == dressing.said.carrier),
    );

    Some(AStep {
        number,
        stands,
        figure: dressing.said.figure.map_or(DAffine3::IDENTITY, truly),
        nearby,
        blowing: if cloth.drag > 0.0 {
            Blowing {
                velocity: blowing.velocity * share_of_the_wind,
                ..blowing
            }
        } else {
            Blowing::default()
        },
    })
}

pub fn cloths_feel_a_step(world: &mut World) {
    let velocity = wind_of(world);
    let steps = world.resource::<Clock>().steps;
    let seconds = STEP.as_secs_f64();

    let blowing = world.resource::<Blows>().0.map_or_else(
        || Blowing {
            velocity,
            blown: velocity * (steps as f64 * seconds),
        },
        |before| Blowing { velocity, ..before }.goes_on(seconds),
    );

    world.resource_mut::<Blows>().0 = Some(blowing);

    let number = (steps + 1) as f64;
    let mut cloths = world.query_filtered::<Entity, (With<Hangs>, With<Cloth>, Without<Afar>)>();

    let cloths: Vec<Entity> = cloths.iter(world).collect();
    let felt: Vec<(Entity, AStep)> = cloths
        .into_iter()
        .filter_map(|entity| Some((entity, a_step_of(world, entity, number, blowing)?)))
        .collect();

    for (entity, step) in felt {
        if let Some(mut hangs) = world.get_mut::<Hangs>(entity)
            && let Some(hanging) = &mut hangs.0
        {
            hanging.steps.push_back(step);
        }
    }
}

fn hung_as_said(world: &mut World, entity: Entity, shown_at: f64) {
    let hangs = world
        .get_mut::<Hangs>(entity)
        .and_then(|mut hangs| hangs.0.take());
    let Some(said) = Said::of(world, entity) else {
        world.entity_mut(entity).remove::<(Hangs, Draped)>();

        return;
    };

    let hanging = match hangs {
        Some(mut hanging)
            if hanging.dressing.said.holds_as(&said) && world.get::<Lies>(entity).is_none() =>
        {
            hanging.hung.dresses(said.wears);
            hanging.dressing.said = said;
            hanging
        }

        before => {
            let lay = world
                .get::<Lies>(entity)
                .map(|lies| lies.0.clone())
                .or_else(|| {
                    before
                        .filter(|before| before.is_draped)
                        .map(|before| before.hung.how_it_hangs())
                });

            Box::new(Hanging::anew(
                world,
                Dressing::as_said(world, said),
                lay.as_ref(),
                shown_at,
            ))
        }
    };

    world
        .entity_mut(entity)
        .remove::<Lies>()
        .insert(Hangs(Some(hanging)));
}

fn joints_of(world: &World, figure: Option<Entity>) -> Vec<Affine3A> {
    figure
        .and_then(|figure| world.get::<Posture>(figure))
        .map(|posture| posture.stood().to_vec())
        .unwrap_or_default()
}

fn now_of(world: &World, hanging: &Hanging, eyes: &[Eyes], (at, share): (f64, f32)) -> Now {
    let shown = |entity: Entity| {
        world
            .get::<Standing>(entity)
            .map_or(DAffine3::IDENTITY, framed)
    };

    let dressing = &hanging.dressing;
    let figure = dressing.said.figure.map_or(DAffine3::IDENTITY, shown);
    let joints = joints_of(world, dressing.said.figure);
    let joint = |joint: usize| joints.get(joint).copied().unwrap_or(Affine3A::IDENTITY);

    let held = Held {
        holders: dressing.holders(&dressing.stood(shown), joint),
        limbs: dressing
            .limbs
            .iter()
            .map(|limb| limb.at(&figure, joint(limb.joint)))
            .collect(),
    };

    let reaches = hanging.hung.may_go_as_far_as(&held.holders);

    Now {
        at,
        share,
        is_left_alone: !eyes.is_empty()
            && eyes
                .iter()
                .all(|eyes| eyes.leave_alone(reaches, METRES_ONE_IS_SEEN_TO_MOVE_FROM)),
        joints,
        held,
    }
}

fn is_near([least, most]: &[DVec3; 2], [from, to]: &[DVec3; 2]) -> bool {
    let around = DVec3::splat(METRES_OTHER_CLOTHS_ARE_LOOKED_FOR);

    (*least - around).cmple(*to).all() && (*most + around).cmpge(*from).all()
}

fn ones_that_meet(hanging: &[Box<Hanging>]) -> Vec<usize> {
    let reaches: Vec<[DVec3; 2]> = hanging.iter().map(|hanging| hanging.hung.reach()).collect();
    let mut with: Vec<usize> = (0..hanging.len()).collect();

    for one in 0..hanging.len() {
        for other in 0..one {
            let is_met = [one, other]
                .iter()
                .any(|index| hanging[*index].hung.meets_cloths())
                && is_near(&reaches[one], &reaches[other]);
            let [into, from] = [with[one].min(with[other]), with[one].max(with[other])];

            if is_met && into != from {
                with.iter_mut()
                    .filter(|with| **with == from)
                    .for_each(|with| *with = into);
            }
        }
    }

    with
}

fn takes_a_step(hanging: &mut [Box<Hanging>], now: &[Now], number: f64) {
    let with = if hanging.iter().any(|hanging| hanging.hung.meets_cloths()) {
        ones_that_meet(hanging)
    } else {
        (0..hanging.len()).collect()
    };
    let mut together: BTreeMap<usize, Vec<Stepping<'_>>> = BTreeMap::new();

    for ((hanging, now), with) in hanging.iter_mut().zip(now).zip(with) {
        if let Some(step) = hanging.steps.pop_front_if(|step| step.number == number) {
            together.entry(with).or_default().push((hanging, now, step));
        }
    }

    together
        .into_values()
        .collect::<Vec<_>>()
        .into_par_iter()
        .for_each_init(
            || span("solve cloths"),
            |_, cloths| {
                let mut dressed: Vec<(&mut Hung, Dressed)> = cloths
                    .into_iter()
                    .map(|(hanging, now, step)| {
                        let dressed = hanging.dresses_for(step, now);

                        (&mut hanging.hung, dressed)
                    })
                    .collect();
                let mut cloths: Vec<(&mut Hung, Around<'_>)> = dressed
                    .iter_mut()
                    .map(|(hung, dressed)| (&mut **hung, dressed.around()))
                    .collect();

                go_on_together(&mut cloths);
            },
        );
}

pub fn cloths_hang(world: &mut World) {
    let mut unmade =
        world.query_filtered::<Entity, (With<Draped>, Without<Cloth>, Without<Softened>)>();
    let mut cloths =
        world.query_filtered::<Entity, (With<Cloth>, With<Model>, With<Standing>, Without<Afar>)>();

    for entity in unmade.iter(world).collect::<Vec<_>>() {
        world
            .entity_mut(entity)
            .remove::<(Hangs, Draped, Sheltered)>();

        if let Some(mut model) = world.get_mut::<Model>(entity) {
            bevy_ecs::change_detection::DetectChangesMut::set_changed(&mut model);
        }
    }

    let cloths: Vec<Entity> = cloths.iter(world).collect();

    if cloths.is_empty() {
        return;
    }

    let clock = world.resource::<Clock>();
    let share = clock.share_of_a_step;

    let at = clock.steps as f64 - 1.0 + f64::from(share);

    for entity in &cloths {
        hung_as_said(world, *entity, at);
    }

    let eyes = Eyes::all_in(world);
    let (cloths, mut hanging): (Vec<Entity>, Vec<Box<Hanging>>) = cloths
        .iter()
        .filter_map(|entity| Some((*entity, world.get_mut::<Hangs>(*entity)?.0.take()?)))
        .unzip();
    let now: Vec<Now> = hanging
        .iter()
        .map(|hanging| now_of(world, hanging, &eyes, (at, share)))
        .collect();

    for (hanging, now) in hanging.iter_mut().zip(&now) {
        hanging.begins_toward(now);
    }

    while let Some(number) = hanging
        .iter()
        .zip(&now)
        .filter_map(|(hanging, now)| hanging.next_step(now))
        .min_by(f64::total_cmp)
    {
        takes_a_step(&mut hanging, &now, number);
    }

    let shown: Vec<Option<Draped>> = hanging
        .par_iter_mut()
        .zip(&now)
        .map(|(hanging, now)| {
            hanging.has_come_to(now);
            hanging.shown(now)
        })
        .collect();

    for ((entity, hanging), draped) in cloths.into_iter().zip(hanging).zip(shown) {
        if let Some(mut hangs) = world.get_mut::<Hangs>(entity) {
            hangs.0 = Some(hanging);
        }

        let Some(draped) = draped else {
            continue;
        };

        match world.get_mut::<Draped>(entity) {
            Some(mut before) => *before = draped,

            None => {
                world.entity_mut(entity).insert(draped);
            }
        }
    }
}

#[cfg(test)]
mod tests;
