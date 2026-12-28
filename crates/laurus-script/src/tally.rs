use std::{
    cell::Cell,
    cmp::Reverse,
    collections::BTreeSet,
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
    time::{Duration, Instant},
};

use laurus_scene::Id;
use parking_lot::Mutex;

use crate::{hook::Hook, tongue::MOST_OPERATIONS};

pub const MOST_TALLIED: usize = 64;
const MOST_BUFFERED: usize = MOST_TALLIED * 4;
const MOST_OVERFLOW_KEYS: usize = 4_096;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Tallying {
    #[default]
    Nothing = 0,
    Times = 1,
    Operations = 2,
}

static RECORDED: AtomicU8 = AtomicU8::new(Tallying::Nothing as u8);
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
    pub operations: Option<u64>,
    pub most_operations: Option<u64>,
    pub worst_entity: Option<Id>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OtherScripts {
    pub kinds: u32,
    pub calls: u32,
    pub nanoseconds: u64,
    pub longest_nanoseconds: u64,
    pub operations: Option<u64>,
    pub most_operations: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScriptTally {
    pub hooks: Vec<OfAHook>,
    pub others: Option<OtherScripts>,
}

struct LiveTally {
    hooks: Vec<OfAHook>,
    last: Option<usize>,
    others: Option<OtherScripts>,
    overflow_keys: BTreeSet<(Arc<str>, Hook)>,
}

pub(crate) struct ConditionGuard {
    previous: u64,
}

pub(crate) struct CallGuard<'a> {
    file: &'a Arc<str>,
    hook: Hook,
    entity: Option<Id>,
    began: Instant,
    counts_operations: bool,
    previous_operations: u64,
    is_outermost: bool,
    ran_out: bool,
    is_discarded: bool,
}

impl Tallying {
    const fn from_raw(raw: u8) -> Self {
        match raw {
            1 => Self::Times,
            2 => Self::Operations,
            _ => Self::Nothing,
        }
    }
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

fn add_optional(current: Option<u64>, added: Option<u64>) -> Option<u64> {
    match (current, added) {
        (Some(one), Some(other)) => Some(one.saturating_add(other)),
        (Some(one), None) | (None, Some(one)) => Some(one),
        (None, None) => None,
    }
}

fn max_optional(current: Option<u64>, candidate: Option<u64>) -> Option<u64> {
    match (current, candidate) {
        (Some(one), Some(other)) => Some(one.max(other)),
        (Some(one), None) | (None, Some(one)) => Some(one),
        (None, None) => None,
    }
}

impl OfAHook {
    pub const fn took(&self) -> Duration {
        Duration::from_nanos(self.nanoseconds)
    }

    pub const fn longest(&self) -> Duration {
        Duration::from_nanos(self.longest_nanoseconds)
    }

    pub fn share_of_budget(&self) -> Option<f64> {
        self.most_operations.map(share_of_budget)
    }

    pub const fn is_near_budget(&self) -> bool {
        match self.most_operations {
            Some(operations) => is_near_budget(operations),
            None => false,
        }
    }

    pub const fn ran_out(&self) -> bool {
        match self.most_operations {
            Some(operations) => ran_out_of_budget(operations),
            None => false,
        }
    }

    fn adds(&mut self, entity: Option<Id>, nanoseconds: u64, operations: Option<u64>) {
        let is_worst = self.calls == 0
            || nanoseconds > self.longest_nanoseconds
            || (nanoseconds == self.longest_nanoseconds
                && operations
                    .is_some_and(|ops| self.most_operations.is_none_or(|previous| ops > previous)));

        if is_worst && entity.is_some() {
            self.worst_entity = entity;
        }

        self.calls = self.calls.saturating_add(1);
        self.nanoseconds = self.nanoseconds.saturating_add(nanoseconds);
        self.longest_nanoseconds = self.longest_nanoseconds.max(nanoseconds);
        self.operations = add_optional(self.operations, operations);
        self.most_operations = max_optional(self.most_operations, operations);
    }
}

impl OtherScripts {
    pub const fn took(&self) -> Duration {
        Duration::from_nanos(self.nanoseconds)
    }

    pub const fn longest(&self) -> Duration {
        Duration::from_nanos(self.longest_nanoseconds)
    }

    pub fn share_of_budget(&self) -> Option<f64> {
        self.most_operations.map(share_of_budget)
    }

    pub const fn is_near_budget(&self) -> bool {
        match self.most_operations {
            Some(operations) => is_near_budget(operations),
            None => false,
        }
    }

    pub const fn ran_out(&self) -> bool {
        match self.most_operations {
            Some(operations) => ran_out_of_budget(operations),
            None => false,
        }
    }

    fn adds_one(&mut self, is_new_kind: bool, nanoseconds: u64, operations: Option<u64>) {
        if is_new_kind {
            self.kinds = self.kinds.saturating_add(1);
        }

        self.calls = self.calls.saturating_add(1);
        self.nanoseconds = self.nanoseconds.saturating_add(nanoseconds);
        self.longest_nanoseconds = self.longest_nanoseconds.max(nanoseconds);
        self.operations = add_optional(self.operations, operations);
        self.most_operations = max_optional(self.most_operations, operations);
    }

    fn takes_in(&mut self, entry: &OfAHook) {
        self.kinds = self.kinds.saturating_add(1);
        self.calls = self.calls.saturating_add(entry.calls);
        self.nanoseconds = self.nanoseconds.saturating_add(entry.nanoseconds);
        self.longest_nanoseconds = self.longest_nanoseconds.max(entry.longest_nanoseconds);
        self.operations = add_optional(self.operations, entry.operations);
        self.most_operations = max_optional(self.most_operations, entry.most_operations);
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

fn matches_hook(entry: &OfAHook, file: &Arc<str>, hook: Hook) -> bool {
    entry.hook == hook && (Arc::ptr_eq(&entry.file, file) || entry.file == *file)
}

impl LiveTally {
    const fn new() -> Self {
        Self {
            hooks: Vec::new(),
            last: None,
            others: None,
            overflow_keys: BTreeSet::new(),
        }
    }

    fn clear(&mut self) {
        self.hooks.clear();
        self.last = None;
        self.others = None;
        self.overflow_keys.clear();
    }

    fn record(
        &mut self,
        file: &Arc<str>,
        hook: Hook,
        entity: Option<Id>,
        nanoseconds: u64,
        operations: Option<u64>,
    ) {
        if let Some(index) = self.last
            && let Some(entry) = self.hooks.get_mut(index)
            && matches_hook(entry, file, hook)
        {
            entry.adds(entity, nanoseconds, operations);
            return;
        }

        if let Some(index) = self
            .hooks
            .iter()
            .position(|entry| matches_hook(entry, file, hook))
        {
            self.last = Some(index);
            self.hooks[index].adds(entity, nanoseconds, operations);
            return;
        }

        if self.hooks.len() < MOST_BUFFERED {
            let mut entry = OfAHook {
                file: Arc::clone(file),
                hook,
                calls: 0,
                nanoseconds: 0,
                longest_nanoseconds: 0,
                operations: None,
                most_operations: None,
                worst_entity: None,
            };

            entry.adds(entity, nanoseconds, operations);
            self.last = Some(self.hooks.len());
            self.hooks.push(entry);
            return;
        }

        let is_new = self.overflow_keys.len() < MOST_OVERFLOW_KEYS
            && self.overflow_keys.insert((Arc::clone(file), hook));

        self.others
            .get_or_insert_default()
            .adds_one(is_new, nanoseconds, operations);
    }

    fn take(&mut self) -> ScriptTally {
        let mut hooks = std::mem::take(&mut self.hooks);
        let mut others = self.others.take();

        self.last = None;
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

impl<'a> CallGuard<'a> {
    pub(crate) fn begin(
        file: &'a Arc<str>,
        hook: Hook,
        entity: Option<Id>,
        counts_operations: bool,
    ) -> Self {
        let depth = DEPTH.get();

        DEPTH.set(depth.saturating_add(1));

        let previous_operations = if counts_operations {
            if depth == 0 {
                NESTED_OPERATIONS.set(0);
            }

            OPERATIONS.replace(0)
        } else {
            0
        };

        Self {
            file,
            hook,
            entity,
            began: Instant::now(),
            counts_operations,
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

impl Drop for CallGuard<'_> {
    fn drop(&mut self) {
        DEPTH.set(DEPTH.get().saturating_sub(1));

        let operations = if self.counts_operations {
            let own = if self.ran_out {
                MOST_OPERATIONS
            } else {
                OPERATIONS.get()
            };

            OPERATIONS.set(self.previous_operations);

            if self.is_discarded {
                return;
            }

            if !self.is_outermost {
                NESTED_OPERATIONS.set(NESTED_OPERATIONS.get().saturating_add(own));
                return;
            }

            let nested = NESTED_OPERATIONS.replace(0);

            Some(if self.ran_out {
                MOST_OPERATIONS
            } else {
                own.saturating_add(nested)
            })
        } else {
            if self.is_discarded || !self.is_outermost {
                return;
            }

            None
        };

        let nanoseconds = u64::try_from(self.began.elapsed().as_nanos()).unwrap_or(u64::MAX);

        if script_costs_tallying() != Tallying::Nothing {
            TALLY.lock().record(
                self.file,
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
pub fn script_costs_tallying() -> Tallying {
    Tallying::from_raw(RECORDED.load(Ordering::Relaxed))
}

#[inline]
pub fn are_script_costs_recorded() -> bool {
    script_costs_tallying() != Tallying::Nothing
}

pub fn records_script_costs(tallying: Tallying) {
    if script_costs_tallying() == tallying {
        return;
    }

    TALLY.lock().clear();
    RECORDED.store(tallying as u8, Ordering::Relaxed);
}

pub fn takes_script_costs() -> ScriptTally {
    if !are_script_costs_recorded() {
        return ScriptTally::default();
    }

    TALLY.lock().take()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use laurus_scene::Id;

    use super::LiveTally;
    use crate::hook::Hook;

    fn id(name: &str) -> Id {
        Id::new(name).expect("an id")
    }

    #[test]
    fn the_worst_entity_is_the_longest_call_by_the_clock_including_ties_and_a_stall_on_a_short_one()
    {
        let file: Arc<str> = Arc::from("scaled.rhai");
        let mut normal = LiveTally::new();

        normal.record(&file, Hook::EachFrame, Some(id("small")), 100, Some(10));
        normal.record(
            &file,
            Hook::EachFrame,
            Some(id("biggest")),
            5_000,
            Some(8_000),
        );
        normal.record(&file, Hook::EachFrame, Some(id("medium")), 400, Some(100));

        let normal = normal.take();

        assert_eq!(normal.hooks.len(), 1);
        assert_eq!(normal.hooks[0].calls, 3);
        assert_eq!(normal.hooks[0].nanoseconds, 5_500);
        assert_eq!(normal.hooks[0].longest_nanoseconds, 5_000);
        assert_eq!(normal.hooks[0].operations, Some(8_110));
        assert_eq!(normal.hooks[0].most_operations, Some(8_000));
        assert_eq!(normal.hooks[0].worst_entity, Some(id("biggest")));

        let mut stalled = LiveTally::new();

        stalled.record(&file, Hook::EachFrame, Some(id("small")), 20_000, Some(10));
        stalled.record(
            &file,
            Hook::EachFrame,
            Some(id("biggest")),
            5_000,
            Some(8_000),
        );
        stalled.record(&file, Hook::EachFrame, Some(id("medium")), 400, Some(100));

        let stalled = stalled.take();

        assert_eq!(stalled.hooks.len(), 1);
        assert_eq!(stalled.hooks[0].calls, 3);
        assert_eq!(stalled.hooks[0].nanoseconds, 25_400);
        assert_eq!(stalled.hooks[0].longest_nanoseconds, 20_000);
        assert_eq!(stalled.hooks[0].operations, Some(8_110));
        assert_eq!(stalled.hooks[0].most_operations, Some(8_000));
        assert_eq!(stalled.hooks[0].worst_entity, Some(id("small")));

        let mut tied = LiveTally::new();

        tied.record(&file, Hook::EachFrame, Some(id("first")), 1_000, Some(50));
        tied.record(
            &file,
            Hook::EachFrame,
            Some(id("tied-more-ops")),
            1_000,
            Some(500),
        );
        tied.record(
            &file,
            Hook::EachFrame,
            Some(id("tied-fewer-ops")),
            1_000,
            Some(100),
        );
        tied.record(
            &file,
            Hook::EachFrame,
            Some(id("tied-same-ops")),
            1_000,
            Some(500),
        );

        let tied = tied.take();

        assert_eq!(tied.hooks.len(), 1);
        assert_eq!(tied.hooks[0].calls, 4);
        assert_eq!(tied.hooks[0].longest_nanoseconds, 1_000);
        assert_eq!(tied.hooks[0].most_operations, Some(500));
        assert_eq!(tied.hooks[0].worst_entity, Some(id("tied-more-ops")));

        let mut times_only = LiveTally::new();

        times_only.record(&file, Hook::EachFrame, Some(id("first")), 1_000, None);
        times_only.record(&file, Hook::EachFrame, Some(id("tied")), 1_000, None);
        times_only.record(&file, Hook::EachFrame, Some(id("stalled")), 2_500, None);

        let times_only = times_only.take();

        assert_eq!(times_only.hooks.len(), 1);
        assert_eq!(times_only.hooks[0].calls, 3);
        assert_eq!(times_only.hooks[0].longest_nanoseconds, 2_500);
        assert_eq!(times_only.hooks[0].operations, None);
        assert_eq!(times_only.hooks[0].most_operations, None);
        assert_eq!(times_only.hooks[0].worst_entity, Some(id("stalled")));
    }
}
