use bevy_ecs::world::World;
use laurus_scene::Value;
use laurus_script::{
    Call, Gives, Hook, MOST_OPERATIONS, MOST_TALLIED, Refusal, Said, Scripts, Verb,
    are_script_costs_recorded, records_script_costs, scripts_each_frame, takes_script_costs,
};

use crate::stood::{Stood, id};

const LIGHT: &str = "fn each_frame(seconds) { let total = 0; for at in 0..5 { total += at; } }";
const HEAVY: &str = "fn each_frame(seconds) { let total = 0; for at in 0..10000 { total += at; } }";
const SCALED: &str =
    "let loops = 1;\nfn each_frame(seconds) { let total = 0; for at in 0..loops { total += at; } }";

#[test]
fn nothing_is_recorded_while_nobody_asks_for_script_costs() {
    let (mut stood, _) = Stood::with(HEAVY);

    assert!(!are_script_costs_recorded());

    stood.frames(2);

    assert!(takes_script_costs().is_empty());

    records_script_costs(true);
    stood.frames(1);
    records_script_costs(false);

    assert!(!are_script_costs_recorded());
    assert!(takes_script_costs().is_empty());
}

#[test]
fn two_scripts_of_unequal_work_are_sorted_by_time_and_counted_the_same_twice() {
    let mut stood = Stood::default();

    stood.write("light.rhai", LIGHT);
    stood.write("heavy.rhai", HEAVY);
    stood.put("fast", "light.rhai", &[]);
    stood.put("slow", "heavy.rhai", &[]);

    records_script_costs(true);
    stood.frames(1);

    let first = takes_script_costs();

    stood.frames(1);

    let second = takes_script_costs();

    records_script_costs(false);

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

    records_script_costs(true);
    stood.frames(1);

    let tally = takes_script_costs();

    records_script_costs(false);

    assert_eq!(tally.hooks.len(), 1);
    assert_eq!(tally.hooks[0].calls, 3);
    assert_eq!(tally.hooks[0].worst_entity, Some(id("biggest")));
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

    records_script_costs(true);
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

    let inner_ops = takes_script_costs().hooks[0].operations;

    let mut outer_alone = Stood::default();

    outer_alone
        .world
        .resource_mut::<Scripts>()
        .also_know(NESTED);
    outer_alone.write("outer.rhai", "fn each_frame(seconds) { let a = 1 + 2; }");
    outer_alone.put("one", "outer.rhai", &[]);
    outer_alone.frames(1);

    let outer_base_ops = takes_script_costs().hooks[0].operations;

    let mut combined = Stood::default();

    combined.world.resource_mut::<Scripts>().also_know(NESTED);
    combined.write(
        "outer.rhai",
        "fn each_frame(seconds) { let a = 1 + 2; runs_inner(); }",
    );
    combined.put("one", "outer.rhai", &[]);
    combined.frames(1);

    let nested = takes_script_costs();

    records_script_costs(false);

    assert_eq!(nested.hooks.len(), 1);
    assert_eq!(nested.hooks[0].file.as_ref(), "outer.rhai");
    assert_eq!(nested.hooks[0].calls, 1);
    assert!(nested.hooks[0].operations > outer_base_ops + inner_ops - 5);
    assert!(nested.hooks[0].operations < outer_base_ops + inner_ops * 2);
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

    records_script_costs(true);
    stood.frames(1);

    let tally = takes_script_costs();

    records_script_costs(false);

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

    assert!(near.is_near_budget(), "ops = {}", near.most_operations);
    assert!(!near.ran_out(), "ops = {}", near.most_operations);
    assert!(near.share_of_budget() >= 0.5 && near.share_of_budget() < 1.0);

    assert!(over.is_near_budget());
    assert!(over.ran_out());
    assert_eq!(over.most_operations, MOST_OPERATIONS);
    assert_eq!(over.operations, MOST_OPERATIONS);
    assert!((over.share_of_budget() - 1.0).abs() < 1e-12);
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

    records_script_costs(true);
    scripts_each_frame(&mut stood.world);

    let tally = takes_script_costs();

    records_script_costs(false);

    let others = tally.others.expect("overflow into others");

    assert_eq!(tally.hooks.len(), MOST_TALLIED);
    assert_eq!(others.kinds, extra as u32);
    assert_eq!(others.calls, extra as u32);
    assert!(others.operations > 0);
    assert!(others.most_operations > 0);
}
