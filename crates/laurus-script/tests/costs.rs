use bevy_ecs::world::World;
use laurus_scene::Value;
use laurus_script::{
    Call, Gives, Hook, MOST_OPERATIONS, MOST_TALLIED, Refusal, Said, Scripts, Tallying, Verb,
    are_script_costs_recorded, records_script_costs, script_costs_tallying, scripts_each_frame,
    takes_script_costs,
};

use crate::stood::{Stood, id};

const LIGHT: &str = "fn each_frame(seconds) { let total = 0; for at in 0..5 { total += at; } }";
const HEAVY: &str = "fn each_frame(seconds) { let total = 0; for at in 0..40000 { total += at; } }";
const SCALED: &str =
    "let loops = 1;\nfn each_frame(seconds) { let total = 0; for at in 0..loops { total += at; } }";

#[test]
fn nothing_is_recorded_while_nobody_asks_for_script_costs() {
    let (mut stood, _) = Stood::with(HEAVY);

    assert!(!are_script_costs_recorded());
    assert_eq!(script_costs_tallying(), Tallying::Nothing);

    stood.frames(2);

    assert!(takes_script_costs().is_empty());

    records_script_costs(Tallying::Operations);
    stood.frames(1);
    records_script_costs(Tallying::Nothing);

    assert!(!are_script_costs_recorded());
    assert!(takes_script_costs().is_empty());
}

#[test]
fn timing_only_depth_records_times_without_operations() {
    let mut stood = Stood::default();

    stood.write("light.rhai", LIGHT);
    stood.write("heavy.rhai", HEAVY);
    stood.put("fast", "light.rhai", &[]);
    stood.put("slow", "heavy.rhai", &[]);

    stood.frames(1);
    records_script_costs(Tallying::Times);
    stood.frames(1);

    let tally = takes_script_costs();

    records_script_costs(Tallying::Nothing);

    assert_eq!(tally.hooks.len(), 2);
    assert_eq!(tally.hooks[0].file.as_ref(), "heavy.rhai");
    assert_eq!(tally.hooks[0].hook, Hook::EachFrame);
    assert_eq!(tally.hooks[0].calls, 1);
    assert!(tally.hooks[0].nanoseconds > tally.hooks[1].nanoseconds);
    assert_eq!(tally.hooks[0].operations, None);
    assert_eq!(tally.hooks[0].most_operations, None);
    assert_eq!(tally.hooks[0].share_of_budget(), None);
    assert!(!tally.hooks[0].is_near_budget());
    assert!(!tally.hooks[0].ran_out());
    assert_eq!(tally.hooks[1].operations, None);
    assert_eq!(tally.hooks[1].most_operations, None);
}

#[test]
fn two_scripts_of_unequal_work_are_sorted_by_time_and_counted_the_same_twice() {
    let mut stood = Stood::default();

    stood.write("light.rhai", LIGHT);
    stood.write("heavy.rhai", HEAVY);
    stood.put("fast", "light.rhai", &[]);
    stood.put("slow", "heavy.rhai", &[]);

    stood.frames(1);
    records_script_costs(Tallying::Operations);
    stood.frames(1);

    let first = takes_script_costs();

    stood.frames(1);

    let second = takes_script_costs();

    records_script_costs(Tallying::Nothing);

    assert_eq!(first.hooks.len(), 2);
    assert_eq!(first.hooks[0].file.as_ref(), "heavy.rhai");
    assert_eq!(first.hooks[0].hook, Hook::EachFrame);
    assert_eq!(first.hooks[0].calls, 1);
    assert_eq!(first.hooks[0].worst_entity, Some(id("slow")));
    assert_eq!(first.hooks[1].file.as_ref(), "light.rhai");
    assert_eq!(first.hooks[1].worst_entity, Some(id("fast")));
    assert!(first.hooks[0].nanoseconds > first.hooks[1].nanoseconds);
    assert!(first.hooks[0].operations > first.hooks[1].operations);
    assert_eq!(first.hooks[0].operations, second.hooks[0].operations);
    assert_eq!(first.hooks[1].operations, second.hooks[1].operations);
    assert_eq!(
        first.hooks[0].most_operations,
        second.hooks[0].most_operations
    );
    assert!(first.others.is_none());
}

#[test]
fn multiple_entities_running_one_script_are_summed_with_the_worst_entity_named() {
    let mut stood = Stood::default();

    stood.write("scaled.rhai", SCALED);
    stood.put("small", "scaled.rhai", &[("loops", Value::Number(10.0))]);
    stood.put(
        "biggest",
        "scaled.rhai",
        &[("loops", Value::Number(8000.0))],
    );
    stood.put("medium", "scaled.rhai", &[("loops", Value::Number(100.0))]);

    records_script_costs(Tallying::Operations);
    stood.frames(1);

    let tally = takes_script_costs();

    records_script_costs(Tallying::Nothing);

    let entities = [id("small"), id("biggest"), id("medium")];

    assert_eq!(tally.hooks.len(), 1);
    assert_eq!(tally.hooks[0].calls, 3);
    assert!(
        tally.hooks[0]
            .worst_entity
            .as_ref()
            .is_some_and(|worst| entities.contains(worst))
    );
    assert!(tally.hooks[0].operations > tally.hooks[0].most_operations);
    assert!(tally.hooks[0].nanoseconds >= tally.hooks[0].longest_nanoseconds);
}

#[test]
fn a_nested_script_call_is_counted_in_its_caller_and_not_twice() {
    let mut stood = Stood::default();

    stood.write(
        "helps.rhai",
        "fn work() { let total = 0; for at in 0..200 { total += at; } total }",
    );
    stood.write(
        "caller.rhai",
        "use \"helps.rhai\";\nfn told(what, with_it) { work(); }\nfn each_frame(seconds) { work(); told(\"x\", ()); }",
    );
    stood.put("outer", "caller.rhai", &[]);

    records_script_costs(Tallying::Operations);
    stood.frames(1);

    let from_rhai = takes_script_costs();

    assert_eq!(from_rhai.hooks.len(), 1);
    assert_eq!(from_rhai.hooks[0].file.as_ref(), "caller.rhai");
    assert_eq!(from_rhai.hooks[0].hook, Hook::EachFrame);
    assert_eq!(from_rhai.hooks[0].calls, 1);

    fn runs_inner(_: &mut World, _: &Call<'_>) -> Result<Said, Refusal> {
        let (mut inner, _) =
            Stood::with("fn each_frame(seconds) { let n = 0; for i in 0..100 { n += i; } }");

        inner.frames(1);

        Ok(Said::Nothing)
    }

    const NESTED: &[Verb] = &[Verb {
        name: "runs_inner",
        takes: &[],
        gives: Gives::Nothing,
        refuses: &[],
        says: "Runs an inner script world.",
        example: "runs_inner();",
        does: runs_inner,
    }];

    let (mut inner_alone, _) =
        Stood::with("fn each_frame(seconds) { let n = 0; for i in 0..100 { n += i; } }");

    inner_alone.frames(1);

    let inner_ops = takes_script_costs().hooks[0]
        .operations
        .expect("operations");

    let mut outer_alone = Stood::default();

    outer_alone
        .world
        .resource_mut::<Scripts>()
        .also_know(NESTED);
    outer_alone.write("outer.rhai", "fn each_frame(seconds) { let a = 1 + 2; }");
    outer_alone.put("one", "outer.rhai", &[]);
    outer_alone.frames(1);

    let outer_base_ops = takes_script_costs().hooks[0]
        .operations
        .expect("operations");

    let mut combined = Stood::default();

    combined.world.resource_mut::<Scripts>().also_know(NESTED);
    combined.write(
        "outer.rhai",
        "fn each_frame(seconds) { let a = 1 + 2; runs_inner(); }",
    );
    combined.put("one", "outer.rhai", &[]);
    combined.frames(1);

    let nested = takes_script_costs();

    records_script_costs(Tallying::Nothing);

    let nested_ops = nested.hooks[0].operations.expect("operations");

    assert_eq!(nested.hooks.len(), 1);
    assert_eq!(nested.hooks[0].file.as_ref(), "outer.rhai");
    assert_eq!(nested.hooks[0].calls, 1);
    assert!(nested_ops > outer_base_ops + inner_ops - 5);
    assert!(nested_ops < outer_base_ops + inner_ops * 2);
}

#[test]
fn a_call_near_its_budget_and_one_over_its_budget_are_both_told() {
    let mut stood = Stood::default();

    stood.write(
        "near.rhai",
        "fn each_frame(seconds) { let total = 0; for at in 0..55000 { total += at; } }",
    );
    stood.write(
        "over.rhai",
        "fn each_frame(seconds) { let total = 0; loop { total += 1; } }",
    );
    stood.write("quiet.rhai", LIGHT);
    stood.put("near-one", "near.rhai", &[]);
    stood.put("over-one", "over.rhai", &[]);
    stood.put("quiet-one", "quiet.rhai", &[]);

    records_script_costs(Tallying::Operations);
    stood.frames(1);

    let tally = takes_script_costs();

    records_script_costs(Tallying::Nothing);

    let find = |file: &str| {
        tally
            .hooks
            .iter()
            .find(|entry| entry.file.as_ref() == file)
            .expect("tallied")
    };

    let near = find("near.rhai");
    let over = find("over.rhai");
    let quiet = find("quiet.rhai");

    assert!(near.is_near_budget(), "ops = {:?}", near.most_operations);
    assert!(!near.ran_out(), "ops = {:?}", near.most_operations);
    assert!(
        near.share_of_budget()
            .is_some_and(|share| (0.5..1.0).contains(&share))
    );

    assert!(over.is_near_budget());
    assert!(over.ran_out());
    assert_eq!(over.most_operations, Some(MOST_OPERATIONS));
    assert_eq!(over.operations, Some(MOST_OPERATIONS));
    assert!(
        over.share_of_budget()
            .is_some_and(|share| (share - 1.0).abs() < 1e-12)
    );
    assert_eq!(over.worst_entity, Some(id("over-one")));

    assert!(!quiet.is_near_budget());
    assert!(!quiet.ran_out());
}

#[test]
fn past_the_bound_on_kinds_the_rest_are_summed_as_others_and_counted() {
    let mut stood = Stood::default();
    let extra = 5;

    for number in 0..MOST_TALLIED + extra {
        let file = format!("s{number:03}.rhai");
        let entity = format!("e{number:03}");

        stood.write(&file, LIGHT);
        stood.put(&entity, &file, &[]);
    }

    stood.frames(1);

    records_script_costs(Tallying::Operations);
    scripts_each_frame(&mut stood.world);

    let tally = takes_script_costs();

    records_script_costs(Tallying::Nothing);

    let others = tally.others.expect("overflow into others");

    assert_eq!(tally.hooks.len(), MOST_TALLIED);
    assert_eq!(others.kinds, extra as u32);
    assert_eq!(others.calls, extra as u32);
    assert!(others.operations.is_some_and(|ops| ops > 0));
    assert!(others.most_operations.is_some_and(|ops| ops > 0));
}

#[test]
#[ignore = "it measures what recording script costs adds to running them"]
fn what_recording_script_costs_adds_to_a_frame() {
    use std::{
        hint::black_box,
        time::{Duration, Instant},
    };

    const ROUNDS: usize = 31;
    const HUNDRED_THOUSAND: &str =
        "fn each_frame(seconds) { let total = 0; for at in 0..33330 { total += at; } }";
    const TWENTY: &str =
        "fn each_frame(seconds) { let total = 0; for at in 0..5 { total += at; } }";

    let median = |stood: &mut Stood| -> Duration {
        let mut times = Vec::with_capacity(ROUNDS);

        for _ in 0..5 {
            scripts_each_frame(&mut stood.world);
            black_box(takes_script_costs());
        }

        for _ in 0..ROUNDS {
            let began = Instant::now();

            scripts_each_frame(&mut stood.world);
            black_box(takes_script_costs());
            times.push(began.elapsed());
        }

        times.sort_unstable();
        times[ROUNDS / 2]
    };

    let mut one_heavy = Stood::default();

    one_heavy.write("heavy.rhai", HUNDRED_THOUSAND);
    one_heavy.put("one", "heavy.rhai", &[]);
    one_heavy.frames(1);

    let mut thousand_small = Stood::default();

    thousand_small.write("small.rhai", TWENTY);

    for index in 0..1_000 {
        thousand_small.put(&format!("e{index}"), "small.rhai", &[]);
    }

    thousand_small.frames(1);

    records_script_costs(Tallying::Nothing);

    let heavy_off = median(&mut one_heavy);
    let small_off = median(&mut thousand_small);

    records_script_costs(Tallying::Times);

    let heavy_times = median(&mut one_heavy);
    let small_times = median(&mut thousand_small);

    records_script_costs(Tallying::Operations);

    scripts_each_frame(&mut one_heavy.world);

    let heavy_ops = takes_script_costs().hooks[0].most_operations.expect("ops");

    scripts_each_frame(&mut thousand_small.world);

    let small_ops = takes_script_costs().hooks[0].most_operations.expect("ops");

    let heavy_ops_time = median(&mut one_heavy);
    let small_ops_time = median(&mut thousand_small);

    records_script_costs(Tallying::Nothing);

    let pct = |off: Duration, on: Duration| {
        (on.as_secs_f64() - off.as_secs_f64()) / off.as_secs_f64() * 100.0
    };

    println!(
        "1 hook ({heavy_ops} ops): off {heavy_off:?}, times {heavy_times:?} ({:+.1}%), operations {heavy_ops_time:?} ({:+.1}%)",
        pct(heavy_off, heavy_times),
        pct(heavy_off, heavy_ops_time)
    );
    println!(
        "1000 hooks ({small_ops} ops each): off {small_off:?}, times {small_times:?} ({:+.1}%), operations {small_ops_time:?} ({:+.1}%)",
        pct(small_off, small_times),
        pct(small_off, small_ops_time)
    );
}
