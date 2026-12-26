use std::{
    cell::Cell,
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use laurus_scene::Id;
use parking_lot::Mutex;

use crate::{hook::Hook, tongue::MOST_OPERATIONS};

pub const MOST_TALLIED: usize = 64;
const MOST_BUFFERED: usize = MOST_TALLIED * 4;
const MOST_OVERFLOW_KEYS: usize = 4_096;

static ARE_RECORDED: AtomicBool = AtomicBool::new(false);
static TALLY: Mutex<LiveTally> = Mutex::new(LiveTally::new());

thread_local! {
    static OPERATIONS: Cell<u64> = const { Cell::new(0) };
    static DEPTH: Cell<u32> = const { Cell::new(0) };
    static NESTED_OPERATIONS: Cell<u64> = const { Cell::new(0) };
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfAHook {
    pub file: Arc<str>,
    pub hook: Hook,
    pub calls: u32,
    pub nanoseconds: u64,
    pub longest_nanoseconds: u64,
    pub operations: u64,
    pub most_operations: u64,
    pub worst_entity: Option<Id>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OtherScripts {
    pub kinds: u32,
    pub calls: u32,
    pub nanoseconds: u64,
    pub longest_nanoseconds: u64,
    pub operations: u64,
    pub most_operations: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScriptTally {
    pub hooks: Vec<OfAHook>,
    pub others: Option<OtherScripts>,
}

struct LiveTally {
    hooks: BTreeMap<(Arc<str>, Hook), OfAHook>,
    others: Option<OtherScripts>,
    overflow_keys: BTreeSet<(Arc<str>, Hook)>,
}

pub(crate) struct ConditionGuard {
    previous: u64,
}

pub(crate) struct CallGuard {
    file: Arc<str>,
    hook: Hook,
    entity: Option<Id>,
    began: Instant,
    previous_operations: u64,
    is_outermost: bool,
    ran_out: bool,
    is_discarded: bool,
}

pub fn share_of_budget(operations: u64) -> f64 {
    operations.min(MOST_OPERATIONS) as f64 / MOST_OPERATIONS as f64
}

pub const fn is_near_budget(operations: u64) -> bool {
    operations.saturating_mul(2) >= MOST_OPERATIONS
}

pub const fn ran_out_of_budget(operations: u64) -> bool {
    operations >= MOST_OPERATIONS
}

impl OfAHook {
    pub const fn took(&self) -> Duration {
        Duration::from_nanos(self.nanoseconds)
    }

    pub const fn longest(&self) -> Duration {
        Duration::from_nanos(self.longest_nanoseconds)
    }

    pub fn share_of_budget(&self) -> f64 {
        share_of_budget(self.most_operations)
    }

    pub const fn is_near_budget(&self) -> bool {
        is_near_budget(self.most_operations)
    }

    pub const fn ran_out(&self) -> bool {
        ran_out_of_budget(self.most_operations)
    }

    fn adds(&mut self, entity: Option<Id>, nanoseconds: u64, operations: u64) {
        if self.calls == 0
            || nanoseconds > self.longest_nanoseconds
            || (nanoseconds == self.longest_nanoseconds && operations > self.most_operations)
        {
            self.worst_entity = entity;
        }

        self.calls = self.calls.saturating_add(1);
        self.nanoseconds = self.nanoseconds.saturating_add(nanoseconds);
        self.longest_nanoseconds = self.longest_nanoseconds.max(nanoseconds);
        self.operations = self.operations.saturating_add(operations);
        self.most_operations = self.most_operations.max(operations);
    }
}

impl OtherScripts {
    pub const fn took(&self) -> Duration {
        Duration::from_nanos(self.nanoseconds)
    }

    pub const fn longest(&self) -> Duration {
        Duration::from_nanos(self.longest_nanoseconds)
    }

    pub fn share_of_budget(&self) -> f64 {
        share_of_budget(self.most_operations)
    }

    pub const fn is_near_budget(&self) -> bool {
        is_near_budget(self.most_operations)
    }

    pub const fn ran_out(&self) -> bool {
        ran_out_of_budget(self.most_operations)
    }

    fn adds_one(&mut self, is_new_kind: bool, nanoseconds: u64, operations: u64) {
        if is_new_kind {
            self.kinds = self.kinds.saturating_add(1);
        }

        self.calls = self.calls.saturating_add(1);
        self.nanoseconds = self.nanoseconds.saturating_add(nanoseconds);
        self.longest_nanoseconds = self.longest_nanoseconds.max(nanoseconds);
        self.operations = self.operations.saturating_add(operations);
        self.most_operations = self.most_operations.max(operations);
    }

    fn takes_in(&mut self, entry: &OfAHook) {
        self.kinds = self.kinds.saturating_add(1);
        self.calls = self.calls.saturating_add(entry.calls);
        self.nanoseconds = self.nanoseconds.saturating_add(entry.nanoseconds);
        self.longest_nanoseconds = self.longest_nanoseconds.max(entry.longest_nanoseconds);
        self.operations = self.operations.saturating_add(entry.operations);
        self.most_operations = self.most_operations.max(entry.most_operations);
    }
}

impl ScriptTally {
    pub const fn is_empty(&self) -> bool {
        self.hooks.is_empty() && self.others.is_none()
    }

    pub fn costliest_among(&self, hooks: &[Hook]) -> Option<&OfAHook> {
        self.hooks
            .iter()
            .filter(|entry| hooks.contains(&entry.hook))
            .max_by(|one, other| {
                one.nanoseconds
                    .cmp(&other.nanoseconds)
                    .then_with(|| other.file.cmp(&one.file))
                    .then_with(|| other.hook.cmp(&one.hook))
            })
    }

    pub fn weight(&self) -> usize {
        self.hooks.capacity() * size_of::<OfAHook>()
            + self
                .hooks
                .iter()
                .map(|entry| {
                    entry.file.len()
                        + entry
                            .worst_entity
                            .as_ref()
                            .map_or(0, |id| id.as_str().len())
                })
                .sum::<usize>()
    }
}

impl LiveTally {
    const fn new() -> Self {
        Self {
            hooks: BTreeMap::new(),
            others: None,
            overflow_keys: BTreeSet::new(),
        }
    }

    fn clear(&mut self) {
        self.hooks.clear();
        self.others = None;
        self.overflow_keys.clear();
    }

    fn record(
        &mut self,
        file: Arc<str>,
        hook: Hook,
        entity: Option<Id>,
        nanoseconds: u64,
        operations: u64,
    ) {
        let key = (file, hook);

        if let Some(entry) = self.hooks.get_mut(&key) {
            entry.adds(entity, nanoseconds, operations);
            return;
        }

        if self.hooks.len() < MOST_BUFFERED {
            let (file, hook) = key;

            let mut entry = OfAHook {
                file: Arc::clone(&file),
                hook,
                calls: 0,
                nanoseconds: 0,
                longest_nanoseconds: 0,
                operations: 0,
                most_operations: 0,
                worst_entity: None,
            };

            entry.adds(entity, nanoseconds, operations);
            self.hooks.insert((file, hook), entry);
            return;
        }

        let is_new =
            self.overflow_keys.len() < MOST_OVERFLOW_KEYS && self.overflow_keys.insert(key);

        self.others
            .get_or_insert_default()
            .adds_one(is_new, nanoseconds, operations);
    }

    fn take(&mut self) -> ScriptTally {
        let mut hooks: Vec<OfAHook> = std::mem::take(&mut self.hooks).into_values().collect();
        let mut others = self.others.take();

        self.overflow_keys.clear();

        hooks.sort_by(|one, other| {
            Reverse(one.nanoseconds)
                .cmp(&Reverse(other.nanoseconds))
                .then_with(|| one.file.cmp(&other.file))
                .then_with(|| one.hook.cmp(&other.hook))
        });

        if hooks.len() > MOST_TALLIED {
            let overflow = hooks.split_off(MOST_TALLIED);
            let rest = others.get_or_insert_default();

            for entry in &overflow {
                rest.takes_in(entry);
            }
        }

        ScriptTally { hooks, others }
    }
}

impl ConditionGuard {
    pub(crate) fn begin() -> Self {
        Self {
            previous: OPERATIONS.replace(0),
        }
    }
}

impl Drop for ConditionGuard {
    fn drop(&mut self) {
        OPERATIONS.set(self.previous);
    }
}

impl CallGuard {
    pub(crate) fn begin(file: Arc<str>, hook: Hook, entity: Option<Id>) -> Self {
        let depth = DEPTH.get();

        DEPTH.set(depth.saturating_add(1));

        if depth == 0 {
            NESTED_OPERATIONS.set(0);
        }

        let previous_operations = OPERATIONS.replace(0);

        Self {
            file,
            hook,
            entity,
            began: Instant::now(),
            previous_operations,
            is_outermost: depth == 0,
            ran_out: false,
            is_discarded: false,
        }
    }

    pub(crate) const fn ran_out_of_budget(&mut self) {
        self.ran_out = true;
    }

    pub(crate) const fn discard(&mut self) {
        self.is_discarded = true;
    }
}

impl Drop for CallGuard {
    fn drop(&mut self) {
        let own = if self.ran_out {
            MOST_OPERATIONS
        } else {
            OPERATIONS.get()
        };

        OPERATIONS.set(self.previous_operations);
        DEPTH.set(DEPTH.get().saturating_sub(1));

        if self.is_discarded {
            return;
        }

        if !self.is_outermost {
            NESTED_OPERATIONS.set(NESTED_OPERATIONS.get().saturating_add(own));
            return;
        }

        let nested = NESTED_OPERATIONS.replace(0);
        let operations = if self.ran_out {
            MOST_OPERATIONS
        } else {
            own.saturating_add(nested)
        };
        let nanoseconds = u64::try_from(self.began.elapsed().as_nanos()).unwrap_or(u64::MAX);

        if are_script_costs_recorded() {
            TALLY.lock().record(
                Arc::clone(&self.file),
                self.hook,
                self.entity.take(),
                nanoseconds,
                operations,
            );
        }
    }
}

pub(crate) fn note_operations(count: u64) {
    OPERATIONS.set(count);
}

#[inline]
pub fn are_script_costs_recorded() -> bool {
    ARE_RECORDED.load(Ordering::Relaxed)
}

pub fn records_script_costs(is_asked: bool) {
    if are_script_costs_recorded() == is_asked {
        return;
    }

    TALLY.lock().clear();
    ARE_RECORDED.store(is_asked, Ordering::Relaxed);
}

pub fn takes_script_costs() -> ScriptTally {
    if !are_script_costs_recorded() {
        return ScriptTally::default();
    }

    TALLY.lock().take()
}
