use std::{
    collections::BTreeMap,
    hash::{DefaultHasher, Hash, Hasher},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use bevy_ecs::entity::Entity;
use glam::DVec3;
use parking_lot::{Condvar, Mutex};

use crate::{
    groundwork::Groundwork,
    physics::{Past, Physics},
    still::Stood,
};

const STEPS_TO_SOUND: u64 = 60;
pub(crate) const STEPS_BETWEEN_TWO_LOOKS: u64 = 30;

pub(crate) trait Lies: Clone + Send + Sync + 'static {
    type Sounded: Send + Sync + 'static;

    fn bounds(&self) -> [DVec3; 2];
    fn signs(&self, hasher: &mut DefaultHasher);
    fn sounds(&self, stands: &[Stood]) -> Option<Self::Sounded>;
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum FirstSounded {
    AtOnce,
    Beside,
}

struct Job<L: Lies> {
    lies: L,
    stands: Vec<Stood>,
    is_taken: AtomicBool,
    made: Mutex<Option<Option<Arc<L::Sounded>>>>,
    done: Condvar,
}

struct Coming<L: Lies> {
    due: u64,
    signed: u64,
    job: Arc<Job<L>>,
}

struct Kept<L: Lies> {
    signed: Option<u64>,
    sounded: Option<Arc<L::Sounded>>,
    coming: Option<Coming<L>>,
    is_at_rest: bool,
}

pub(crate) struct AllSounded<K, L: Lies> {
    of: BTreeMap<K, Kept<L>>,
}

impl<L: Lies> Job<L> {
    fn of(lies: L, stands: Vec<Stood>) -> Arc<Self> {
        let job = Arc::new(Self {
            lies,
            stands,
            is_taken: AtomicBool::new(false),
            made: Mutex::new(None),
            done: Condvar::new(),
        });
        let beside = Arc::clone(&job);

        rayon::spawn(move || beside.is_taken_up());
        job
    }

    fn sounds(&self) -> Option<Arc<L::Sounded>> {
        self.lies.sounds(&self.stands).map(Arc::new)
    }

    fn is_taken_up(&self) {
        if self.is_taken.swap(true, Ordering::AcqRel) {
            return;
        }

        let sounded = self.sounds();

        *self.made.lock() = Some(sounded);
        self.done.notify_all();
    }

    fn is_made(&self) -> bool {
        self.made.lock().is_some()
    }

    fn taken(&self) -> Option<Arc<L::Sounded>> {
        if !self.is_taken.swap(true, Ordering::AcqRel) {
            return self.sounds();
        }

        let mut made = self.made.lock();

        loop {
            if let Some(sounded) = made.take() {
                return sounded;
            }

            self.done.wait(&mut made);
        }
    }
}

impl<L: Lies> Default for Kept<L> {
    fn default() -> Self {
        Self {
            signed: None,
            sounded: None,
            coming: None,
            is_at_rest: false,
        }
    }
}

impl<L: Lies> Kept<L> {
    fn takes_what_is(&mut self, is_due: impl Fn(&Coming<L>) -> bool) {
        if let Some(coming) = self.coming.take_if(|coming| is_due(coming)) {
            self.signed = Some(coming.signed);
            self.sounded = coming.job.taken();
        }
    }

    fn looks(
        &mut self,
        lies: &L,
        physics: &Physics,
        (step, number): (u64, u64),
        first: FirstSounded,
    ) {
        if self.is_at_rest {
            *self = Self::default();
        }

        self.takes_what_is(|coming| coming.due <= step);

        let is_new = self.signed.is_none();

        let looks_again = (step + number).is_multiple_of(STEPS_BETWEEN_TWO_LOOKS);

        if self.coming.is_some() || !(is_new || looks_again) {
            return;
        }

        let [least, most] = lies.bounds();

        let signed = signed_by(lies, |hasher| {
            physics
                .still_as_it_was(least, most, Past::default())
                .hash(hasher);
        });

        if self.signed == Some(signed) {
            return;
        }

        let stands = physics.still_between(least, most, Past::default());

        if is_new && stands.is_empty() {
            return;
        }

        let due = if is_new && first == FirstSounded::AtOnce {
            step
        } else {
            step + STEPS_TO_SOUND
        };

        self.coming = Some(Coming {
            due,
            signed,
            job: Job::of(lies.clone(), stands),
        });
    }

    fn looks_at_rest(&mut self, lies: &L, stands: Vec<Stood>) {
        self.is_at_rest = true;
        self.takes_what_is(|coming| coming.job.is_made());

        let signed = signed_by(lies, |hasher| {
            for stood in &stands {
                stood.signs(hasher);
            }
        });

        if self.coming.is_some() || stands.is_empty() || self.signed == Some(signed) {
            return;
        }

        self.coming = Some(Coming {
            due: 0,
            signed,
            job: Job::of(lies.clone(), stands),
        });
    }
}

impl<K, L: Lies> Default for AllSounded<K, L> {
    fn default() -> Self {
        Self {
            of: BTreeMap::new(),
        }
    }
}

impl<K: Copy + Ord, L: Lies> AllSounded<K, L> {
    pub(crate) fn get(&self, of: &K) -> Option<&Arc<L::Sounded>> {
        self.of.get(of)?.sounded.as_ref()
    }

    pub(crate) fn knows_nothing_yet(&self) -> bool {
        self.of.values().all(|kept| kept.signed.is_none())
    }

    pub(crate) fn follow(
        &mut self,
        all: &BTreeMap<K, L>,
        physics: &Physics,
        step: u64,
        first: impl Fn(&K) -> FirstSounded,
    ) {
        self.of.retain(|of, _| all.contains_key(of));

        for ((of, lies), number) in all.iter().zip(0..) {
            self.of
                .entry(*of)
                .or_default()
                .looks(lies, physics, (step, number), first(of));
        }

        for kept in self.of.values_mut() {
            kept.takes_what_is(|coming| coming.due <= step);
        }
    }

    pub(crate) fn follow_at_rest(
        &mut self,
        all: &BTreeMap<K, L>,
        groundwork: &Groundwork,
        stays: impl Fn(Entity) -> bool,
    ) {
        self.of.retain(|of, _| all.contains_key(of));

        for (of, lies) in all {
            let [least, most] = lies.bounds();

            self.of
                .entry(*of)
                .or_default()
                .looks_at_rest(lies, groundwork.stood_between(least, most, &stays));
        }

        for kept in self.of.values_mut() {
            let is_new = kept.signed.is_none();

            kept.takes_what_is(|_| is_new);
        }
    }
}

fn signed_by<L: Lies>(lies: &L, stands: impl FnOnce(&mut DefaultHasher)) -> u64 {
    let mut hasher = DefaultHasher::new();

    stands(&mut hasher);
    lies.signs(&mut hasher);
    hasher.finish()
}
