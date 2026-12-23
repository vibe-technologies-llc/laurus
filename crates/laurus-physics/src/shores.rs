use std::{
    collections::BTreeMap,
    hash::{DefaultHasher, Hash, Hasher},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use bevy_ecs::{
    entity::Entity,
    resource::Resource,
    system::{Query, Res, ResMut},
};
use glam::{DVec2, DVec3, Vec3};
use laurus_core::{
    sea::shore::{Shore, Soundings},
    span,
};
use laurus_scene::{Clock, Standing, Water};
use parking_lot::{Condvar, Mutex};

use crate::{
    groundwork::Groundwork,
    hanging::{Hanging, Whereabouts},
    physics::{Past, Physics},
    still::Stood,
    swells::Winds,
    vehicles::IsABody,
};

const STEPS_TO_SOUND_A_SHORE: u64 = 60;
const STEPS_BETWEEN_TWO_LOOKS: u64 = 30;
const HIGHEST_GROUND: f64 = 1.0e4;
const LEAST_UPRIGHT: f32 = 0.9999;

#[derive(Clone, Copy, PartialEq)]
struct Lying {
    middle: DVec3,
    half: DVec2,
}

struct Job {
    lying: Lying,
    stands: Vec<Stood>,
    is_taken: AtomicBool,
    made: Mutex<Option<Option<Arc<Shore>>>>,
    done: Condvar,
}

struct Sounding {
    due: u64,
    signed: u64,
    job: Arc<Job>,
}

#[derive(Default)]
struct Kept {
    signed: Option<u64>,
    shore: Option<Arc<Shore>>,
    sounding: Option<Sounding>,
    is_at_rest: bool,
}

#[derive(Default, Resource)]
pub struct Shores {
    of: BTreeMap<Entity, Kept>,
}

impl Lying {
    fn of(water: &Water, standing: &Standing) -> Option<Self> {
        let [right, down] = [Vec3::X * water.wide * 0.5, Vec3::Z * water.long * 0.5]
            .map(|half| (standing.turned * half).as_dvec3().abs());

        (standing.toward(Vec3::Y).y > LEAST_UPRIGHT).then(|| Self {
            middle: standing.at,
            half: DVec2::new(right.x + down.x, right.z + down.z),
        })
    }

    fn bounds(&self) -> [DVec3; 2] {
        let half = DVec3::new(self.half.x, 0.0, self.half.y);

        [
            self.middle - half - DVec3::Y * Soundings::deepest(),
            self.middle + half + DVec3::Y * HIGHEST_GROUND,
        ]
    }

    fn signed(&self, physics: &Physics) -> u64 {
        let [least, most] = self.bounds();
        let mut hasher = DefaultHasher::new();

        physics
            .still_as_it_was(least, most, Past::default())
            .hash(&mut hasher);

        self.signs(&mut hasher);
        hasher.finish()
    }

    fn signed_over(&self, stands: &[Stood]) -> u64 {
        let mut hasher = DefaultHasher::new();

        for stood in stands {
            stood.signs(&mut hasher);
        }

        self.signs(&mut hasher);
        hasher.finish()
    }

    fn signs(&self, hasher: &mut impl Hasher) {
        for part in self
            .middle
            .to_array()
            .into_iter()
            .chain(self.half.to_array())
        {
            part.to_bits().hash(hasher);
        }
    }
}

impl Job {
    fn of(lying: Lying, stands: Vec<Stood>) -> Self {
        Self {
            lying,
            stands,
            is_taken: AtomicBool::new(false),
            made: Mutex::new(None),
            done: Condvar::new(),
        }
    }

    fn sounds(&self) -> Option<Arc<Shore>> {
        let _sounds = span("sound a shore");
        let mut soundings = Soundings::over(self.lying.half)?;

        for stands in &self.stands {
            let is_ground = stands.is_ground();

            stands.each_triangle(&mut |corners| {
                soundings.meets(corners.map(|corner| corner - self.lying.middle), is_ground);
            });
        }

        soundings.shore().map(Arc::new)
    }

    fn is_taken_up(&self) {
        if self.is_taken.swap(true, Ordering::AcqRel) {
            return;
        }

        let shore = self.sounds();

        *self.made.lock() = Some(shore);
        self.done.notify_all();
    }

    fn is_made(&self) -> bool {
        self.made.lock().is_some()
    }

    fn is_sounded_beside(self: Arc<Self>) {
        rayon::spawn(move || {
            let _sounds = span("sound a shore");

            self.is_taken_up();
        });
    }

    fn taken(&self) -> Option<Arc<Shore>> {
        if !self.is_taken.swap(true, Ordering::AcqRel) {
            return self.sounds();
        }

        let mut made = self.made.lock();

        loop {
            if let Some(shore) = made.take() {
                return shore;
            }

            self.done.wait(&mut made);
        }
    }
}

impl Kept {
    fn follow(&mut self, lying: Lying, physics: &Physics, step: u64) {
        if self.is_at_rest {
            *self = Self::default();
        }

        if let Some(sounding) = self.sounding.take_if(|sounding| sounding.due <= step) {
            self.takes(sounding.signed, &sounding.job);
        }

        let is_new = self.signed.is_none();

        if self.sounding.is_some() || !(is_new || step.is_multiple_of(STEPS_BETWEEN_TWO_LOOKS)) {
            return;
        }

        let signed = lying.signed(physics);

        if self.signed == Some(signed) {
            return;
        }

        let [least, most] = lying.bounds();

        let stands = physics.still_between(least, most, Past::default());
        let job = Arc::new(Job::of(lying, stands));

        if is_new {
            if !job.stands.is_empty() {
                self.takes(signed, &job);
            }

            return;
        }

        self.sounding = Some(Sounding {
            due: step + STEPS_TO_SOUND_A_SHORE,
            signed,
            job: Arc::clone(&job),
        });

        job.is_sounded_beside();
    }

    fn follow_at_rest(&mut self, lying: Lying, stands: Vec<Stood>) {
        if let Some(sounding) = self.sounding.take_if(|sounding| sounding.job.is_made()) {
            self.takes(sounding.signed, &sounding.job);
        }

        let signed = lying.signed_over(&stands);

        if self.sounding.is_some() || stands.is_empty() || self.signed == Some(signed) {
            return;
        }

        let job = Arc::new(Job::of(lying, stands));

        if self.signed.is_none() {
            self.is_at_rest = true;
            self.takes(signed, &job);

            return;
        }

        self.sounding = Some(Sounding {
            due: 0,
            signed,
            job: Arc::clone(&job),
        });

        job.is_sounded_beside();
    }

    fn takes(&mut self, signed: u64, job: &Job) {
        self.signed = Some(signed);
        self.shore = job.taken();
    }
}

impl Shores {
    pub fn of(&self, water: Entity) -> Option<&Arc<Shore>> {
        self.of.get(&water)?.shore.as_ref()
    }

    fn follow_all(
        &mut self,
        waved: BTreeMap<Entity, Lying>,
        mut follow: impl FnMut(&mut Kept, Lying),
    ) {
        self.of.retain(|entity, _| waved.contains_key(entity));

        for (entity, lying) in waved {
            follow(self.of.entry(entity).or_default(), lying);
        }
    }
}

fn waved(
    whereabouts: &Whereabouts<'_, '_>,
    winds: &Winds<'_, '_>,
    waters: &Query<'_, '_, (Entity, &Water)>,
) -> BTreeMap<Entity, Lying> {
    waters
        .iter()
        .filter(|(_, water)| water.ripples > 0.0 && winds.blow())
        .filter_map(|(entity, water)| {
            Some((entity, Lying::of(water, &whereabouts.standing(entity))?))
        })
        .collect()
}

pub fn shores_are_sounded(
    mut shores: ResMut<'_, Shores>,
    physics: Res<'_, Physics>,
    clock: Res<'_, Clock>,
    whereabouts: Whereabouts<'_, '_>,
    winds: Winds<'_, '_>,
    waters: Query<'_, '_, (Entity, &Water)>,
) {
    shores.follow_all(waved(&whereabouts, &winds, &waters), |kept, lying| {
        kept.follow(lying, &physics, clock.steps);
    });
}

pub fn shores_are_sounded_at_rest(
    mut shores: ResMut<'_, Shores>,
    groundwork: Res<'_, Groundwork>,
    whereabouts: Whereabouts<'_, '_>,
    winds: Winds<'_, '_>,
    waters: Query<'_, '_, (Entity, &Water)>,
    bodies: Query<'_, '_, (), IsABody>,
) {
    let stays = |entity| {
        whereabouts
            .itself_or_above(entity, |one| bodies.contains(one))
            .is_none()
    };

    shores.follow_all(waved(&whereabouts, &winds, &waters), |kept, lying| {
        let [least, most] = lying.bounds();

        kept.follow_at_rest(lying, groundwork.stood_between(least, most, stays));
    });
}
