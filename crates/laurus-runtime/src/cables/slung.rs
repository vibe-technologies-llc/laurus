use std::{collections::VecDeque, mem};

use bevy_ecs::{
    component::Component,
    entity::Entity,
    query::{With, Without},
    world::World,
};
use glam::{DAffine3, DVec3, Vec3};
use laurus_core::span;
use laurus_physics::{
    Around, Blowing, Hanging, Hung, Nearby, Past, Physics, Plane, Strung, Walker, Wears,
    would_be_a_body,
};
use laurus_scene::{Clock, Standing};
use rayon::prelude::*;
use toml::Value;

use super::{
    Cable,
    spans::{Span, spans_of},
};
use crate::{
    cloths::{Blows, Eyes, Lies, it_and_all_above},
    game::STEP,
    motion::stands_now,
    regions::Afar,
    shelter::Sheltered,
};

const STEPS_IT_IS_DRAPED_FOR: usize = 45;
const METRES_ONE_IS_SEEN_TO_MOVE_FROM: f64 = 80.0;
const METRES_BETWEEN_ITS_CORNERS: f64 = 0.15;
const FEWEST_STRANDS: f64 = 8.0;
const MOST_STRANDS: f64 = 96.0;
const MOST_SPANS_WORKED_OUT: usize = 64;

struct AStep {
    number: f64,
    holders: Vec<DAffine3>,
    metres: f32,
    aside: DVec3,
    nearby: Vec<Nearby>,
    blowing: Blowing,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hangs {
    pub changed: u64,
    pub about: DVec3,
    pub at: Vec<Vec3>,
}

struct Strand {
    span: Span,
    wears: Wears,
    hung: Hung,
    steps: VecDeque<AStep>,
    shown_with: Option<Vec<DAffine3>>,
    shown: Hangs,
    is_draped: bool,
    is_left_alone: bool,
}

struct Now {
    at: f64,
    share: f32,
    holders: Vec<DAffine3>,
    is_left_alone: bool,
}

#[derive(Default, Component)]
pub struct Slung(Vec<Strand>);

#[derive(Clone, Debug, PartialEq, Component)]
pub struct SlungAs(Vec<Lies>);

fn holders_of(span: &Span) -> Vec<DAffine3> {
    span.holders()
        .map(|held| DAffine3::from_translation(held.at))
        .collect()
}

fn metres_of(span: &Span) -> f32 {
    span.metres.max(span.apart().unwrap_or_default()) as f32
}

fn carried_by(world: &World, entity: Entity) -> Option<Entity> {
    it_and_all_above(world, entity)
        .find(|entity| would_be_a_body(world, *entity) || world.get::<Walker>(*entity).is_some())
}

impl SlungAs {
    pub fn read(value: &Value) -> Option<Self> {
        value
            .as_array()
            .filter(|strands| strands.len() <= MOST_SPANS_WORKED_OUT)?
            .iter()
            .map(Lies::read)
            .collect::<Option<Vec<_>>>()
            .map(Self)
    }

    pub fn written(&self) -> Value {
        Value::Array(self.0.iter().map(Lies::written).collect())
    }
}

impl Slung {
    pub fn lies(&self) -> SlungAs {
        SlungAs(
            self.0
                .iter()
                .map(|strand| Lies(strand.hung.how_it_hangs()))
                .collect(),
        )
    }

    pub fn feels_the_wind(&self) -> bool {
        self.0
            .iter()
            .any(|strand| strand.wears.drag > 0.0 && !strand.is_left_alone)
    }

    pub fn middle_of(world: &World, entity: Entity) -> Option<DVec3> {
        let spans = spans_of(world, entity, |entity| stands_now(world, entity));

        spans
            .iter()
            .map(|span| {
                let hangs = span.hangs().at(0.5);

                [hangs; 2]
            })
            .reduce(|[least, most], [at, _]| [least.min(at), most.max(at)])
            .map(|[least, most]| least.midpoint(most))
    }

    pub fn shown(&self, span: usize) -> Option<&Hangs> {
        self.0.get(span).map(|strand| &strand.shown)
    }
}

impl Strand {
    fn anew(
        (span, wears, plane): (Span, Wears, Option<Plane>),
        lay: Option<&Hanging>,
    ) -> Option<Self> {
        let metres = metres_of(&span);
        let strands = (f64::from(metres) / METRES_BETWEEN_ITS_CORNERS)
            .ceil()
            .clamp(FEWEST_STRANDS, MOST_STRANDS) as u32;
        let hangs = span.hangs();

        let at: Vec<DVec3> = lay.map_or_else(
            || {
                (0..=strands)
                    .map(|corner| hangs.at(f64::from(corner) / f64::from(strands)))
                    .collect()
            },
            |lay| lay.corners().collect(),
        );
        let holders = holders_of(&span);

        let mut hung = Hung::strung(&Strung {
            at: &at,
            metres,
            wears,
            holders: &holders,
            plane,
        })?;

        let is_draped = lay.is_some_and(|lay| hung.hangs_as(lay));

        Some(Self {
            span,
            wears,
            hung,
            steps: VecDeque::new(),
            shown_with: None,
            shown: Hangs {
                changed: 0,
                about: span.from.at,
                at: Vec::new(),
            },
            is_draped,
            is_left_alone: false,
        })
    }

    fn a_step(
        &self,
        world: &World,
        (cable, span, aside): (&Cable, &Span, DVec3),
        (number, blowing): (f64, Blowing),
    ) -> Option<AStep> {
        if self.is_left_alone || !self.span.is_held_as(span) {
            return None;
        }

        let holders = holders_of(span);
        let carriers: Vec<Entity> = span
            .holders()
            .filter_map(|held| carried_by(world, held.by))
            .collect();

        let nearby = world.resource::<Physics>().nearby(
            self.hung.may_go_as_far_as(&holders),
            Past {
                one: None,
                others: &[],
                layers: &cable.passes,
            },
            |owner| carried_by(world, owner).is_some_and(|by| carriers.contains(&by)),
        );

        Some(AStep {
            number,
            holders,
            metres: metres_of(span),
            aside,
            nearby,
            blowing: if self.wears.drag > 0.0 {
                blowing
            } else {
                Blowing::default()
            },
        })
    }

    fn begins_toward(&mut self, now: &Now) {
        if now.is_left_alone {
            self.steps.clear();
            self.is_left_alone = true;
        } else if mem::take(&mut self.is_left_alone) {
            self.hung.comes_along_with(&now.holders);
            self.steps.clear();
        }
    }

    fn takes(&mut self, step: &AStep) {
        let around = Around {
            seconds: STEP.as_secs_f64(),
            holders: &step.holders,
            limbs: &[],
            nearby: &step.nearby,
            blowing: step.blowing,
        };

        self.hung.is_as_long_as(step.metres);

        let was_draped = mem::replace(&mut self.is_draped, true);
        let is_run_through = was_draped && self.hung.is_run_through_by_what_came(&step.nearby);

        if is_run_through {
            let hangs = self.span.hangs();

            self.hung.is_laid_along(|share| hangs.at(share));
        }

        if is_run_through || !was_draped {
            self.hung.is_laid_clear_of(&step.nearby, step.aside);

            for _ in 0..STEPS_IT_IS_DRAPED_FOR {
                self.hung.goes_on(&around);
            }
        }

        self.hung.goes_on(&around);
    }

    fn hangs(&mut self, now: &Now) {
        self.begins_toward(now);

        while let Some(step) = self.steps.pop_front_if(|step| step.number <= now.at) {
            self.takes(&step);
        }

        let is_as_it_was = self.shown_with.as_ref() == Some(&now.holders);

        if is_as_it_was && (self.hung.is_at_rest() || self.is_left_alone) {
            return;
        }

        let about = now
            .holders
            .first()
            .map_or(self.shown.about, |holder| holder.translation);

        self.shown = Hangs {
            changed: self.shown.changed + 1,
            about,
            at: self.hung.shown(now.share, &now.holders, &[], about),
        };
        self.shown_with = Some(now.holders.clone());
    }
}

pub fn cables_feel_a_step(world: &mut World) {
    let mut slung = world.query_filtered::<Entity, (With<Slung>, With<Cable>, Without<Afar>)>();

    let slung: Vec<Entity> = slung.iter(world).collect();

    if slung.is_empty() {
        return;
    }

    let blowing = world.resource::<Blows>().blowing();
    let number = (world.resource::<Clock>().steps + 1) as f64;

    for entity in slung {
        let reaches = world
            .get::<Sheltered>(entity)
            .and_then(Sheltered::share_of_the_wind)
            .unwrap_or(1.0);
        let blowing = Blowing {
            velocity: blowing.velocity * reaches,
            ..blowing
        };
        let spans = spans_of(world, entity, |entity| stands_now(world, entity));

        let aside = stands_now(world, entity).turned.x_axis.as_dvec3();

        let felt: Vec<Option<AStep>> = world
            .get::<Slung>(entity)
            .zip(world.get::<Cable>(entity))
            .map(|(Slung(strands), cable)| {
                strands
                    .iter()
                    .zip(&spans)
                    .map(|(strand, span)| {
                        strand.a_step(world, (cable, span, aside), (number, blowing))
                    })
                    .collect()
            })
            .unwrap_or_default();

        if let Some(mut slung) = world.get_mut::<Slung>(entity) {
            for (strand, step) in slung.0.iter_mut().zip(felt) {
                strand.steps.extend(step);
            }
        }
    }
}

fn slung_as_said(world: &mut World, entity: Entity) {
    let spans = spans_of(world, entity, |entity| stands_now(world, entity));
    let Some(wears) = world
        .get::<Cable>(entity)
        .zip(world.get::<Standing>(entity))
        .map(|(cable, standing)| cable.wears(standing.scale()))
    else {
        return;
    };
    let plane = Plane::of_the_world(world);

    let as_kept = world.entity_mut(entity).take::<SlungAs>();
    let before = world
        .get_mut::<Slung>(entity)
        .map(|mut slung| mem::take(&mut slung.0));

    if before.is_none() && spans.len() > MOST_SPANS_WORKED_OUT {
        tracing::warn!(
            spans = spans.len(),
            most = MOST_SPANS_WORKED_OUT,
            "a cable goes through more points than are worked out; past them it only hangs"
        );
    }

    let mut before = before.unwrap_or_default().into_iter();

    let strands = spans
        .into_iter()
        .take(MOST_SPANS_WORKED_OUT)
        .enumerate()
        .filter_map(|(number, span)| {
            let was = before.next();
            let kept = as_kept.as_ref().and_then(|SlungAs(kept)| kept.get(number));

            match (kept, was) {
                (Some(Lies(lay)), _) => Strand::anew((span, wears, plane), Some(lay)),

                (None, Some(mut was)) if was.span.is_held_as(&span) => {
                    if was.wears != wears {
                        was.hung.dresses(wears);
                        was.wears = wears;
                    }

                    was.span = span;

                    Some(was)
                }

                (None, Some(was)) if was.is_draped => {
                    Strand::anew((span, wears, plane), Some(&was.hung.how_it_hangs()))
                }

                _ => Strand::anew((span, wears, plane), None),
            }
        })
        .collect();

    world.entity_mut(entity).insert(Slung(strands));
}

pub fn cables_hang(world: &mut World) {
    let mut cables = world.query_filtered::<(Entity, &Cable), (With<Standing>, Without<Afar>)>();
    let mut unmade = world.query_filtered::<(Entity, Option<&Cable>), With<Slung>>();

    let solved: Vec<Entity> = cables
        .iter(world)
        .filter(|(_, cable)| cable.meets_solids)
        .map(|(entity, _)| entity)
        .collect();
    let unmade: Vec<Entity> = unmade
        .iter(world)
        .filter(|(_, cable)| !cable.is_some_and(|cable| cable.meets_solids))
        .map(|(entity, _)| entity)
        .collect();

    for entity in unmade {
        world.entity_mut(entity).remove::<(Slung, Sheltered)>();
    }

    if solved.is_empty() {
        return;
    }

    for entity in &solved {
        slung_as_said(world, *entity);
    }

    let clock = world.resource::<Clock>();
    let share = clock.share_of_a_step;

    let at = clock.steps as f64 - 1.0 + f64::from(share);

    let eyes = Eyes::all_in(world);
    let stands = |entity: Entity| {
        world
            .get::<Standing>(entity)
            .copied()
            .unwrap_or_else(|| stands_now(world, entity))
    };

    let shown: Vec<Vec<Span>> = solved
        .iter()
        .map(|entity| spans_of(world, *entity, stands))
        .collect();
    let mut slung: Vec<Slung> = solved
        .iter()
        .map(|entity| {
            world
                .get_mut::<Slung>(*entity)
                .map(|mut slung| mem::take(&mut *slung))
                .unwrap_or_default()
        })
        .collect();

    slung
        .par_iter_mut()
        .zip(&shown)
        .flat_map(|(Slung(strands), spans)| strands.par_iter_mut().zip(spans.par_iter()))
        .for_each_init(
            || span("solve cables"),
            |_, (strand, span)| {
                let holders = holders_of(span);
                let reaches = strand.hung.may_go_as_far_as(&holders);

                strand.hangs(&Now {
                    at,
                    share,
                    is_left_alone: !eyes.is_empty()
                        && eyes
                            .iter()
                            .all(|eyes| eyes.leave_alone(reaches, METRES_ONE_IS_SEEN_TO_MOVE_FROM)),
                    holders,
                });
            },
        );

    for (entity, slung) in solved.into_iter().zip(slung) {
        world.entity_mut(entity).insert(slung);
    }
}
