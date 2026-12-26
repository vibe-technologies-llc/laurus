use std::any::type_name;

use bevy_ecs::{
    schedule::ScheduleConfigs,
    system::{
        Adapt, IntoAdapterSystem, IntoSystem, RunSystemError, ScheduleSystem, System, SystemIn,
        SystemInput,
    },
};
use laurus_core::span;

pub struct SpanOfASystem(&'static str);

pub struct OneSystem;

pub struct Several;

pub struct AsTheyAre;

pub trait Tells<Marker> {
    type Told;

    fn told(self) -> Self::Told;
}

fn plain(name: &'static str) -> &'static str {
    let bare = name.split_once('<').map_or(name, |(bare, _)| bare);

    bare.rsplit("::")
        .find(|part| !part.starts_with('{'))
        .unwrap_or(bare)
}

pub(crate) fn system_name<Marker, S: IntoSystem<(), (), Marker>>(_: S) -> &'static str {
    plain(type_name::<S>())
}

impl<S: System> Adapt<S> for SpanOfASystem {
    type In = S::In;
    type Out = S::Out;

    fn adapt(
        &mut self,
        input: <S::In as SystemInput>::Inner<'_>,
        run_system: impl FnOnce(SystemIn<'_, S>) -> Result<S::Out, RunSystemError>,
    ) -> Result<S::Out, RunSystemError> {
        let _runs = span(self.0);

        run_system(input)
    }
}

impl<Marker, S: IntoSystem<(), (), Marker>> Tells<(OneSystem, Marker)> for S {
    type Told = IntoAdapterSystem<SpanOfASystem, S>;

    fn told(self) -> Self::Told {
        IntoAdapterSystem::new(SpanOfASystem(plain(type_name::<S>())), self)
    }
}

impl Tells<AsTheyAre> for ScheduleConfigs<ScheduleSystem> {
    type Told = Self;

    fn told(self) -> Self {
        self
    }
}

macro_rules! tells_together {
    ($(($system:ident, $marker:ident, $at:tt)),+) => {
        impl<$($system, $marker),+> Tells<(Several, $($marker,)+)> for ($($system,)+)
        where
            $($system: Tells<$marker>),+
        {
            type Told = ($($system::Told,)+);

            fn told(self) -> Self::Told {
                ($(self.$at.told(),)+)
            }
        }
    };
}

macro_rules! tells_as_many_as {
    ([$($before:tt)+]) => {
        tells_together!($($before),+);
    };
    ([$($before:tt)+] $next:tt $($rest:tt)*) => {
        tells_together!($($before),+);
        tells_as_many_as!([$($before)+ $next] $($rest)*);
    };
}

tells_as_many_as!([(A, MarkerOfA, 0)](B, MarkerOfB, 1)(C, MarkerOfC, 2)(
    D, MarkerOfD, 3
)(E, MarkerOfE, 4)(F, MarkerOfF, 5)(G, MarkerOfG, 6)(
    H, MarkerOfH, 7
)(I, MarkerOfI, 8)(J, MarkerOfJ, 9)(K, MarkerOfK, 10)(
    L, MarkerOfL, 11
)(M, MarkerOfM, 12)(N, MarkerOfN, 13));

#[cfg(test)]
mod tests {
    use bevy_ecs::{
        schedule::{IntoScheduleConfigs as _, Schedule},
        world::World,
    };
    use laurus_core::{records_spans, takes_spans};

    use super::{Tells as _, plain};

    fn first(_: &mut World) {}

    fn second() {}

    fn third() {}

    fn named() -> impl Fn() {
        || {}
    }

    #[test]
    fn a_system_is_told_by_the_name_it_is_written_under() {
        assert_eq!(plain("laurus_physics::moving::bodies_move"), "bodies_move");
        assert_eq!(plain("laurus::hearing::{{closure}}"), "hearing");
        assert_eq!(plain("laurus::fades<alloc::vec::Vec<u8>>"), "fades");
    }

    #[test]
    fn every_system_told_is_a_span_in_the_order_they_run() {
        let mut world = World::new();
        let mut schedule = Schedule::default();

        schedule.add_systems(
            ((first, second).told().chain(), third, named())
                .told()
                .chain(),
        );
        records_spans(true);
        schedule.run(&mut world);

        let mut spans: Vec<_> = takes_spans()
            .into_iter()
            .flat_map(|of| of.spans)
            .map(|span| (span.began, span.name))
            .collect();

        spans.sort_unstable();

        let names: Vec<_> = spans.into_iter().map(|(_, name)| name).collect();

        assert_eq!(names, ["first", "second", "third", "named"]);
    }
}
