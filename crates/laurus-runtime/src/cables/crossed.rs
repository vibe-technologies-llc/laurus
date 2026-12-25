use bevy_ecs::{
    entity::Entity,
    query::{With, Without},
    resource::Resource,
    world::World,
};
use glam::DVec3;
use laurus_physics::{Around, Blowing, HeldByHands, Hung, Nearby};
use laurus_scene::{Clock, Id, Standing};
use rayon::prelude::*;

use super::{
    Cable,
    slung::{
        AStep, STEPS_IT_IS_DRAPED_FOR, Slung, Strand, are_solved, begin_toward_what_is_shown,
        slung_as_said,
    },
};
use crate::{
    cloths::{Aloft, Dressed, Together, any_meets_cloths, go_on_where_they_meet},
    game::STEP,
    regions::Afar,
};

pub(super) const MOST_SPANS_THAT_MEET_OTHERS: usize = 256;
const SOLVES_CABLES: &str = "solve cables";

#[derive(Resource)]
pub(super) struct TooManyMeet;

struct Due<'a> {
    strand: &'a mut Strand,
    step: AStep,
    held: Option<HeldByHands>,
    is_new: bool,
    meets_others: bool,
}

const LIES_STILL: Around<'static> = Around {
    seconds: STEP.as_secs_f64(),
    holders: &[],
    limbs: &[],
    nearby: &[],
    blowing: Blowing {
        velocity: DVec3::ZERO,
        blown: DVec3::ZERO,
    },
};

fn any_meets_others(world: &mut World) -> bool {
    let mut cables = world.query_filtered::<&Cable, (With<Standing>, Without<Afar>)>();

    cables
        .iter(world)
        .any(|cable| cable.meets_solids && cable.meets_cables)
}

fn ones_that_go_together(world: &mut World) -> Vec<Entity> {
    let all_do = any_meets_others(world);

    let mut going: Vec<(Option<Id>, Entity)> = are_solved(world)
        .into_iter()
        .filter(|entity| {
            all_do
                || world
                    .get::<Cable>(*entity)
                    .is_some_and(|cable| cable.meets_solids && cable.meets_itself)
        })
        .map(|entity| (world.get::<Id>(entity).cloned(), entity))
        .collect();

    going.sort();
    going.into_iter().map(|(_, entity)| entity).collect()
}

fn lie_clear_of_one_another(due: &mut [Due<'_>]) {
    for one in 0..due.len() {
        if !due[one].is_new {
            continue;
        }

        let Due {
            strand,
            step,
            meets_others,
            ..
        } = &due[one];
        let hung = &strand.hung;

        let reaches = hung.may_go_as_far_as(&step.holders);

        let others: Vec<Nearby> = due
            .iter()
            .enumerate()
            .filter(|(other, due)| *other < one || !due.is_new)
            .filter(|(other, due)| *other != one && due.meets_others && *meets_others)
            .map(|(_, due)| &due.strand.hung)
            .filter(|other| hung.may_meet(other))
            .flat_map(|other| other.lies_as_solids(reaches, hung.half_as_thick()))
            .collect();

        let Due { strand, step, .. } = &mut due[one];
        let nearby: Vec<Nearby> = step.nearby.iter().cloned().chain(others).collect();

        strand.hung.is_laid_clear_of(&nearby, step.aside);
    }
}

fn drape_what_is_new(due: &mut [Due<'_>], cloths: &[(&mut Hung, Dressed)]) {
    lie_clear_of_one_another(due);

    let mut lying: Vec<Hung> = due
        .iter()
        .filter(|due| !due.is_new && due.meets_others)
        .map(|due| due.strand.hung.as_it_lies())
        .chain(cloths.iter().map(|(hung, _)| hung.as_it_lies()))
        .collect();

    for _ in 0..STEPS_IT_IS_DRAPED_FOR {
        let (together, alone): (Vec<_>, Vec<_>) = due
            .iter_mut()
            .filter(|due| due.is_new)
            .partition(|due| due.meets_others);
        let all: Together<'_, '_> = together
            .into_iter()
            .map(|due| (&mut due.strand.hung, due.step.around()))
            .chain(lying.iter_mut().map(|hung| (hung, LIES_STILL)))
            .collect();

        go_on_where_they_meet(all, SOLVES_CABLES);

        go_on_alone(
            alone
                .into_iter()
                .map(|due| (&mut due.strand.hung, due.step.around()))
                .collect(),
        );
    }
}

fn go_on_alone(alone: Together<'_, '_>) {
    alone
        .into_par_iter()
        .for_each(|(hung, around)| hung.goes_on(&around));
}

fn cloths_that_meet(world: &mut World, aloft: impl FnOnce(&mut World) -> Aloft) -> Aloft {
    if any_meets_others(world) && any_meets_cloths(world) {
        aloft(world)
    } else {
        Aloft::default()
    }
}

fn take_a_step(mut due: Vec<Due<'_>>, mut cloths: Vec<(&mut Hung, Dressed)>) {
    for due in &mut due {
        let Due {
            strand,
            step,
            held,
            is_new,
            ..
        } = due;

        strand.hung.is_as_long_as(step.metres);
        *held = strand.is_taken_hold_of(step);
        *is_new = held.is_none() && strand.is_laid_anew(step);
    }

    if due.iter().any(|due| due.is_new) {
        drape_what_is_new(&mut due, &cloths);
    }

    let hands: Vec<_> = due
        .iter()
        .map(|due| due.held.as_ref().map(|held| [held.holds_what_is_below()]))
        .collect();
    let mut together: Together<'_, '_> = Vec::new();
    let mut alone: Together<'_, '_> = Vec::new();

    for (due, hands) in due.iter_mut().zip(&hands) {
        let into = if due.meets_others {
            &mut together
        } else {
            &mut alone
        };
        let around = due.step.around();

        match (&mut due.held, hands) {
            (Some(held), Some(hands)) => {
                let [above, below] = held.above_and_below();

                into.extend(above.map(|above| (above, LIES_STILL)));
                into.extend(below.map(|below| {
                    (
                        below,
                        Around {
                            holders: hands,
                            ..around
                        },
                    )
                }));
            }

            _ => into.push((&mut due.strand.hung, around)),
        }
    }

    together.extend(
        cloths
            .iter_mut()
            .map(|(hung, dressed)| (&mut **hung, dressed.around())),
    );
    go_on_where_they_meet(together, SOLVES_CABLES);

    go_on_alone(alone);

    for Due {
        strand, step, held, ..
    } in due
    {
        strand.has_gone_on(&step, held.as_ref());
    }
}

fn go_on_until(world: &mut World, going: &[Entity], mut cloths: Aloft, until: f64) {
    let mut slung: Vec<Slung> = going
        .iter()
        .map(|entity| Slung::taken_from(world, *entity))
        .collect();

    let many: usize = slung.iter().map(|Slung(strands)| strands.len()).sum();

    if many > MOST_SPANS_THAT_MEET_OTHERS && !world.contains_resource::<TooManyMeet>() {
        world.insert_resource(TooManyMeet);
        tracing::warn!(
            spans = many,
            most = MOST_SPANS_THAT_MEET_OTHERS,
            "more ropes and cables hang than can meet one another; the rest go through them"
        );
    }

    while let Some(number) = slung
        .iter()
        .flat_map(|Slung(strands)| strands)
        .filter_map(Strand::next_step)
        .chain(cloths.next_step())
        .filter(|number| *number <= until)
        .min_by(f64::total_cmp)
    {
        let due: Vec<Due<'_>> = slung
            .iter_mut()
            .flat_map(|Slung(strands)| strands)
            .enumerate()
            .filter_map(|(place, strand)| {
                let step = strand.step_due(number)?;

                Some(Due {
                    strand,
                    step,
                    held: None,
                    is_new: false,
                    meets_others: place < MOST_SPANS_THAT_MEET_OTHERS,
                })
            })
            .collect();

        take_a_step(due, cloths.dressed_for(number));
    }

    for (entity, slung) in going.iter().zip(slung) {
        world.entity_mut(*entity).insert(slung);
    }

    cloths.are_put_back(world);
}

pub fn what_crosses_goes_on(world: &mut World) {
    let going = ones_that_go_together(world);

    if going.is_empty() {
        return;
    }

    for entity in &going {
        slung_as_said(world, *entity);
    }

    begin_toward_what_is_shown(world, &going);

    let cloths = cloths_that_meet(world, Aloft::as_shown);
    let clock = world.resource::<Clock>();
    let until = clock.steps as f64 - 1.0 + f64::from(clock.share_of_a_step);

    go_on_until(world, &going, cloths, until);
}

pub fn all_that_cross_take_what_is_due(world: &mut World, until: f64) {
    let going: Vec<Entity> = ones_that_go_together(world)
        .into_iter()
        .filter(|entity| world.get::<Slung>(*entity).is_some())
        .collect();

    if going.is_empty() {
        return;
    }

    let cloths = cloths_that_meet(world, Aloft::as_last_shown);

    go_on_until(world, &going, cloths, until);
}
