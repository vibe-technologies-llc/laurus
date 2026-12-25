use bevy_ecs::{
    change_detection::{ContiguousComponentTicksRef, ContiguousRef},
    component::Component,
};

pub struct Rows<'w>(ContiguousComponentTicksRef<'w>);

impl<'w> Rows<'w> {
    pub fn changed_among<T: Component>(parts: ContiguousRef<'w, T>) -> (&'w [T], Option<Self>) {
        const { assert!(T::HAS_SUMMARY_TICK) };

        let (parts, ticks) = ContiguousRef::split(parts);

        let changed = (ticks.summary_tick_is_changed() == Some(true)).then_some(Self(ticks));

        (parts, changed)
    }

    pub fn each_of<T: Component>(parts: ContiguousRef<'w, T>) -> (&'w [T], Self) {
        const { assert!(!T::HAS_SUMMARY_TICK) };

        let (parts, ticks) = ContiguousRef::split(parts);

        (parts, Self(ticks))
    }

    pub fn changed_in_any<T: Component>(parts: ContiguousRef<'w, T>) -> Option<Self> {
        let (_, ticks) = ContiguousRef::split(parts);

        if ticks.summary_tick_is_changed() == Some(false) {
            return None;
        }

        let is_any = ticks.changed().iter().fold(false, |is_any, changed| {
            is_any | changed.is_newer_than(ticks.last_run(), ticks.this_run())
        });

        is_any.then_some(Self(ticks))
    }

    pub fn is_changed(&self, row: usize) -> bool {
        let Self(ticks) = self;

        ticks
            .changed()
            .get(row)
            .is_some_and(|changed| changed.is_newer_than(ticks.last_run(), ticks.this_run()))
    }

    pub fn is_added(&self, row: usize) -> bool {
        let Self(ticks) = self;

        ticks
            .added()
            .get(row)
            .is_some_and(|added| added.is_newer_than(ticks.last_run(), ticks.this_run()))
    }
}
