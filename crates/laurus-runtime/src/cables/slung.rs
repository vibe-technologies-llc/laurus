use std::{collections::VecDeque, iter, mem};

use bevy_ecs::{
    component::Component,
    entity::{Entity, EntityHashMap},
    query::{Has, With, Without},
    world::World,
};
use glam::{DAffine3, DVec3, Vec3};
use laurus_core::span;
use laurus_physics::{
    Around, Blowing, Grasp, Hanging, HeldByHands, Hung, Nearby, Past, Physics, Plane, RopePiece,
    Strung, Wears,
};
use laurus_scene::{Clock, Standing};
use rayon::prelude::*;
use toml::Value;

use super::{
    Cable,
    crossed::all_that_cross_take_what_is_due,
    held::{Hands, carried_by, who_holds_which},
    spans::{Span, spans_of},
};
use crate::{
    cloths::{Blows, Eyes, Lies},
    game::STEP,
    motion::stands_now,
    regions::Afar,
    shelter::Sheltered,
};

pub(super) const STEPS_IT_IS_DRAPED_FOR: usize = 45;
const METRES_ONE_IS_SEEN_TO_MOVE_FROM: f64 = 80.0;
const METRES_BETWEEN_ITS_CORNERS: f64 = 0.15;
const FEWEST_STRANDS: f64 = 8.0;
const MOST_STRANDS: f64 = 96.0;
const MOST_SPANS_WORKED_OUT: usize = 64;
const LEAST_SHARE_OF_A_STRAND_BESIDE_A_CUT: f64 = 0.25;

pub(super) struct AStep {
    number: f64,
    pub(super) holders: Vec<DAffine3>,
    pub(super) metres: f32,
    pub(super) aside: DVec3,
    pub(super) nearby: Vec<Nearby>,
    blowing: Blowing,
    grasp: Option<Grasp>,
}

#[derive(Clone, Copy)]
struct Grasped {
    share: f64,
    hands: [DVec3; 2],
    ends: [DVec3; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hangs {
    pub changed: u64,
    pub about: DVec3,
    pub at: Vec<Vec3>,
}

pub(super) struct Strand {
    span: Span,
    wears: Wears,
    pub(super) hung: Hung,
    steps: VecDeque<AStep>,
    shown_with: Option<Vec<DAffine3>>,
    shown: Hangs,
    is_draped: bool,
    is_left_alone: bool,
    grasped: Option<Grasped>,
}

struct Shown {
    at: f64,
    share: f32,
    eyes: Vec<Eyes>,
    ones: Vec<(bool, Vec<Span>)>,
}

struct Now {
    at: f64,
    share: f32,
    holders: Vec<DAffine3>,
    is_left_alone: bool,
}

#[derive(Default, Component)]
pub struct Slung(pub(super) Vec<Strand>);

#[derive(Clone, Debug, PartialEq, Component)]
pub struct SlungAs(Vec<Lies>);

fn is_solved(cable: &Cable) -> bool {
    cable.meets_solids || cable.is_climbed
}

fn holders_of(span: &Span) -> Vec<DAffine3> {
    span.holders()
        .map(|held| DAffine3::from_translation(held.at))
        .collect()
}

fn metres_of(span: &Span) -> f32 {
    span.metres.max(span.apart().unwrap_or_default()) as f32
}

fn strands_of(metres: f64) -> u32 {
    (metres / METRES_BETWEEN_ITS_CORNERS)
        .ceil()
        .clamp(FEWEST_STRANDS, MOST_STRANDS) as u32
}

fn corners_of_a_piece(metres_of_the_link: f64, [from, to]: [f64; 2]) -> Vec<f32> {
    let strands = strands_of(metres_of_the_link);
    let aside = LEAST_SHARE_OF_A_STRAND_BESIDE_A_CUT / f64::from(strands);

    let within = (1..strands)
        .map(|corner| f64::from(corner) / f64::from(strands))
        .filter(|share| *share > from + aside && *share < to - aside)
        .map(|share| ((share - from) / (to - from)) as f32);

    iter::once(0.0)
        .chain(within)
        .chain(iter::once(1.0))
        .collect()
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

impl AStep {
    pub(super) fn around(&self) -> Around<'_> {
        Around {
            seconds: STEP.as_secs_f64(),
            holders: &self.holders,
            limbs: &[],
            nearby: &self.nearby,
            blowing: self.blowing,
        }
    }
}

impl Shown {
    fn of(world: &World, solved: &[Entity]) -> Self {
        let clock = world.resource::<Clock>();
        let share = clock.share_of_a_step;

        let stands = |entity: Entity| {
            world
                .get::<Standing>(entity)
                .copied()
                .unwrap_or_else(|| stands_now(world, entity))
        };
        let ones = solved
            .iter()
            .map(|entity| {
                let is_climbed = world
                    .get::<Cable>(*entity)
                    .is_some_and(|cable| cable.is_climbed);

                (is_climbed, spans_of(world, *entity, stands))
            })
            .collect();

        Self {
            at: clock.steps as f64 - 1.0 + f64::from(share),
            share,
            eyes: Eyes::all_in(world),
            ones,
        }
    }

    fn now(&self, strand: &Strand, is_climbed: bool, span: &Span) -> Now {
        let holders = holders_of(span);
        let reaches = strand.hung.may_go_as_far_as(&holders);

        Now {
            at: self.at,
            share: self.share,
            is_left_alone: !is_climbed
                && !self.eyes.is_empty()
                && self
                    .eyes
                    .iter()
                    .all(|eyes| eyes.leave_alone(reaches, METRES_ONE_IS_SEEN_TO_MOVE_FROM)),
            holders,
        }
    }
}

impl Slung {
    pub(super) fn taken_from(world: &mut World, entity: Entity) -> Self {
        world
            .get_mut::<Self>(entity)
            .map(|mut slung| mem::take(&mut *slung))
            .unwrap_or_default()
    }

    fn has_steps_to_take(&self) -> bool {
        self.0.iter().any(|strand| !strand.steps.is_empty())
    }

    pub fn lies(&self) -> SlungAs {
        SlungAs(
            self.0
                .iter()
                .map(|strand| Lies(strand.hung.how_it_hangs()))
                .collect(),
        )
    }

    fn is_parted_otherwise(&self, parted: Option<f32>) -> bool {
        self.0.iter().any(|strand| strand.span.parted != parted)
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
        let shares: Vec<f32> = if span.is_a_piece_of_its_link() {
            corners_of_a_piece(span.metres_of_its_link(), span.of_the_link)
        } else {
            let strands = strands_of(f64::from(metres));

            (0..=strands)
                .map(|corner| corner as f32 / strands as f32)
                .collect()
        };
        let lay = lay.filter(|lay| !span.is_a_piece_of_its_link() || lay.at.len() == shares.len());
        let hangs = span.hangs();

        let at: Vec<DVec3> = lay.map_or_else(
            || {
                shares
                    .iter()
                    .map(|share| hangs.at(f64::from(*share)))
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
            is_held_at: [span.from.is_some(), span.to.is_some()],
            shares: span.is_a_piece_of_its_link().then_some(&shares),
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
                about: span.pivot(),
                at: Vec::new(),
            },
            is_draped,
            is_left_alone: false,
            grasped: None,
        })
    }

    fn cut_from(whole: &Self, said: (Span, Wears, Option<Plane>)) -> Option<Self> {
        let mut piece = Self::anew(said, None)?;

        piece.hung.goes_on_from(&whole.hung, piece.span.of_the_link);
        piece.is_draped = true;
        piece.is_left_alone = whole.is_left_alone;
        piece.shown.changed = whole.shown.changed + 1;

        Some(piece)
    }

    fn takes_what_is_due(&mut self) {
        while let Some(step) = self.steps.pop_front() {
            self.takes(&step);
        }
    }

    fn a_step(
        &self,
        world: &World,
        (cable, span, aside): (&Cable, &Span, DVec3),
        (number, blowing): (f64, Blowing),
        hands: Option<&Hands>,
    ) -> Option<AStep> {
        if self.is_left_alone || !self.span.is_the_same_piece(span) {
            return None;
        }

        let holders = holders_of(span);
        let carriers: Vec<Entity> = span
            .holders()
            .filter_map(|held| carried_by(world, held.by))
            .chain(hands.map(|hands| hands.by))
            .collect();

        let near = || {
            world.resource::<Physics>().nearby(
                self.hung.may_go_as_far_as(&holders),
                Past {
                    one: None,
                    others: &[],
                    layers: &cable.passes,
                },
                |owner| carried_by(world, owner).is_some_and(|by| carriers.contains(&by)),
            )
        };
        let nearby = if cable.meets_solids {
            near()
        } else {
            Vec::new()
        };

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
            grasp: hands.and_then(|hands| hands.grasp(span)),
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

    pub(super) fn next_step(&self) -> Option<f64> {
        self.steps.front().map(|step| step.number)
    }

    pub(super) fn step_due(&mut self, number: f64) -> Option<AStep> {
        self.steps.pop_front_if(|step| step.number == number)
    }

    pub(super) fn is_taken_hold_of(&self, step: &AStep) -> Option<HeldByHands> {
        let grasp = step.grasp.as_ref()?;

        self.hung.is_taken_hold_of(&step.around(), grasp)
    }

    pub(super) fn is_laid_anew(&mut self, step: &AStep) -> bool {
        let was_draped = mem::replace(&mut self.is_draped, true);
        let is_run_through = was_draped && self.hung.is_run_through_by_what_came(&step.nearby);

        if is_run_through {
            let hangs = self.span.hangs();

            self.hung.is_laid_along(|share| hangs.at(share));
        }

        is_run_through || !was_draped
    }

    pub(super) fn has_gone_on(&mut self, step: &AStep, held: Option<&HeldByHands>) {
        let Some((held, grasp)) = held.zip(step.grasp.as_ref()) else {
            self.grasped = None;

            return;
        };

        let ends = [&self.hung.ends_were(), step.holders.as_slice()]
            .map(|ends| ends.first().map_or(grasp.at, |end| end.translation));
        let had = self.grasped.map_or_else(
            || self.hung.at_share(grasp.share),
            |grasped| grasped.hands[1],
        );

        self.hung.lies_in_the_hands(&step.around(), held);
        self.is_draped = true;
        self.grasped = Some(Grasped {
            share: grasp.share,
            hands: [had, held.hands()],
            ends,
        });
    }

    fn takes(&mut self, step: &AStep) {
        let around = step.around();

        self.hung.is_as_long_as(step.metres);

        if let Some(mut held) = self.is_taken_hold_of(step) {
            held.goes_on_by_itself(&around);
            self.has_gone_on(step, Some(&held));

            return;
        }

        if self.is_laid_anew(step) {
            self.hung.is_laid_clear_of(&step.nearby, step.aside);

            for _ in 0..STEPS_IT_IS_DRAPED_FOR {
                self.hung.goes_on(&around);
            }
        }

        self.hung.goes_on(&around);
        self.has_gone_on(step, None);
    }

    fn with_a_corner_at_the_hands(&self, shown: Vec<Vec3>, share: f32) -> Vec<Vec3> {
        let Some(grasped) = &self.grasped else {
            return shown;
        };

        let share = f64::from(share);
        let last = shown.len() - 1;
        let along = grasped.share.clamp(0.0, 1.0) * last as f64;

        let corner = (along.round() as usize).clamp(1, last);

        let [hands, end] = [grasped.hands, grasped.ends].map(|[were, are]| were.lerp(are, share));

        let hands = shown[0] + (hands - end).as_vec3();
        let sampled = |at: f64| {
            let first = (at as usize).min(last - 1);

            shown[first].lerp(shown[first + 1], (at - first as f64) as f32)
        };

        let above = (0..corner).map(|one| sampled(along * one as f64 / corner as f64));

        above
            .chain(iter::once(hands))
            .chain(shown[corner + 1..].iter().copied())
            .collect()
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
            at: self.with_a_corner_at_the_hands(
                self.hung.shown(now.share, &now.holders, &[], about),
                now.share,
            ),
        };
        self.shown_with = Some(now.holders.clone());
    }
}

fn steps_taken(world: &World) -> f64 {
    world.resource::<Clock>().steps as f64
}

pub fn as_it_hangs_now(world: &mut World, entity: Entity) -> Vec<Vec<(f64, DVec3)>> {
    if world
        .get::<Slung>(entity)
        .is_some_and(Slung::has_steps_to_take)
    {
        all_that_cross_take_what_is_due(world, steps_taken(world));
    }

    let Some(mut slung) = world.get_mut::<Slung>(entity) else {
        return Vec::new();
    };

    slung
        .0
        .iter_mut()
        .map(|strand| {
            strand.takes_what_is_due();

            strand
                .hung
                .shares()
                .zip(strand.hung.how_it_hangs().corners())
                .collect()
        })
        .collect()
}

pub fn ropes_to_climb(world: &mut World) -> Vec<Entity> {
    let mut cables = world.query_filtered::<(Entity, &Cable), (With<Standing>, Without<Afar>)>();

    cables
        .iter(world)
        .filter(|(_, cable)| cable.is_climbed)
        .map(|(entity, _)| entity)
        .collect()
}

pub fn begins_to_hang_as_said(world: &mut World, rope: Entity) {
    let is_kept = world.get::<SlungAs>(rope).is_some();
    let is_missing = world.get::<Slung>(rope).is_none()
        && world
            .get::<Cable>(rope)
            .is_some_and(|cable| cable.meets_solids);

    if is_kept || is_missing {
        slung_as_said(world, rope);
    }
}

fn kept_ones_are_hung_first(world: &mut World) {
    let mut kept =
        world.query_filtered::<Entity, (With<SlungAs>, With<Slung>, With<Cable>, Without<Afar>)>();

    for entity in kept.iter(world).collect::<Vec<_>>() {
        slung_as_said(world, entity);
    }
}

pub fn cables_feel_a_step(world: &mut World) {
    kept_ones_are_hung_first(world);

    let mut slung = world.query_filtered::<Entity, (With<Slung>, With<Cable>, Without<Afar>)>();

    let mut slung: Vec<Entity> = slung.iter(world).collect();
    let climbed = ropes_to_climb(world);

    let held = if climbed.is_empty() {
        EntityHashMap::default()
    } else {
        who_holds_which(world)
    };

    for entity in climbed {
        if held.contains_key(&entity) && world.get::<Slung>(entity).is_none() {
            slung_as_said(world, entity);
            slung.push(entity);
        }
    }

    if slung.is_empty() {
        return;
    }

    let blowing = world.resource::<Blows>().blowing();
    let number = steps_taken(world) + 1.0;

    for entity in &slung {
        let is_cut_anew = world
            .get::<Slung>(*entity)
            .zip(world.get::<Cable>(*entity))
            .is_some_and(|(slung, cable)| slung.is_parted_otherwise(cable.parted));

        if is_cut_anew {
            slung_as_said(world, *entity);
        }
    }

    for entity in &slung {
        let entity = *entity;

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
                        strand.a_step(
                            world,
                            (cable, span, aside),
                            (number, blowing),
                            held.get(&entity),
                        )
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

    let to_climb: Vec<Entity> = slung
        .into_iter()
        .filter(|entity| {
            world
                .get::<Cable>(*entity)
                .is_some_and(|cable| cable.is_climbed)
        })
        .collect();

    if !to_climb.is_empty() {
        all_that_cross_take_what_is_due(world, number);
    }

    for entity in to_climb {
        one_to_climb_goes_on_at_once(world, entity, held.contains_key(&entity));
    }
}

fn one_to_climb_goes_on_at_once(world: &mut World, entity: Entity, is_held: bool) {
    let meets_solids = world
        .get::<Cable>(entity)
        .is_some_and(|cable| cable.meets_solids);

    let Some(mut slung) = world.get_mut::<Slung>(entity) else {
        return;
    };

    slung.0.iter_mut().for_each(Strand::takes_what_is_due);

    let is_at_rest = slung.0.iter().all(|strand| strand.hung.is_at_rest());

    if !meets_solids && !is_held && is_at_rest {
        world.entity_mut(entity).remove::<(Slung, Sheltered)>();
    }
}

pub(super) fn slung_as_said(world: &mut World, entity: Entity) {
    let is_cut_anew = world
        .get::<Slung>(entity)
        .zip(world.get::<Cable>(entity))
        .is_some_and(|(slung, cable)| {
            slung.has_steps_to_take() && slung.is_parted_otherwise(cable.parted)
        });

    if is_cut_anew {
        all_that_cross_take_what_is_due(world, steps_taken(world));
    }

    let spans = spans_of(world, entity, |entity| stands_now(world, entity));
    let Some((wears, parted, meets_solids)) = world
        .get::<Cable>(entity)
        .zip(world.get::<Standing>(entity))
        .map(|(cable, standing)| {
            (
                cable.wears(standing.scale()),
                cable.parted,
                cable.meets_solids,
            )
        })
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

    let mut before = before.unwrap_or_default();

    if before.iter().any(|was| was.span.parted != parted) {
        before.iter_mut().for_each(Strand::takes_what_is_due);
    }

    let as_kept = as_kept.filter(|SlungAs(kept)| {
        parted.is_none() || kept.len() == spans.len().min(MOST_SPANS_WORKED_OUT)
    });

    let mut strands: Vec<Strand> = spans
        .into_iter()
        .take(MOST_SPANS_WORKED_OUT)
        .enumerate()
        .filter_map(|(number, span)| {
            let kept = as_kept.as_ref().and_then(|SlungAs(kept)| kept.get(number));
            let said = (span, wears, plane);

            if let Some(Lies(lay)) = kept {
                return Strand::anew(said, Some(lay));
            }

            if let Some(same) = before
                .iter()
                .position(|was| was.span.is_the_same_piece(&span))
            {
                let mut was = before.swap_remove(same);

                if was.wears != wears {
                    was.hung.dresses(wears);
                    was.wears = wears;
                }

                was.span = span;

                return Some(was);
            }

            match before.iter().find(|was| was.span.link == span.link) {
                Some(was)
                    if was.is_draped && was.span.parted.is_none() && span.parted.is_some() =>
                {
                    Strand::cut_from(was, said)
                }

                Some(was) if was.is_draped && was.span.parted == span.parted => {
                    let lay = was.hung.how_it_hangs().as_it_goes_on_otherwise();

                    Strand::anew(said, Some(&lay))
                }

                _ => Strand::anew(said, None),
            }
        })
        .collect();

    for strand in &mut strands {
        let Strand { span, hung, .. } = strand;

        hung.is_a_piece_of(RopePiece {
            of: entity.to_bits(),
            begins: (span.metres_before + span.of_the_link[0] * span.metres_of_its_link()) as f32,
        });

        strand.is_draped |= !meets_solids;
    }

    world.entity_mut(entity).insert(Slung(strands));
}

pub(super) fn are_solved(world: &mut World) -> Vec<Entity> {
    let mut cables = world.query_filtered::<(
        Entity,
        &Cable,
        Has<Slung>,
        Has<SlungAs>,
    ), (With<Standing>, Without<Afar>)>();

    cables
        .iter(world)
        .filter(|(_, cable, is_slung, is_kept)| {
            cable.meets_solids || cable.is_climbed && (*is_slung || *is_kept)
        })
        .map(|(entity, ..)| entity)
        .collect()
}

pub(super) fn begin_toward_what_is_shown(world: &mut World, solved: &[Entity]) {
    let shown = Shown::of(world, solved);

    for (entity, (is_climbed, spans)) in solved.iter().zip(&shown.ones) {
        let Some(mut slung) = world.get_mut::<Slung>(*entity) else {
            continue;
        };

        for (strand, span) in slung.0.iter_mut().zip(spans) {
            let now = shown.now(strand, *is_climbed, span);

            strand.begins_toward(&now);
        }
    }
}

pub fn cables_hang(world: &mut World) {
    let solved = are_solved(world);
    let mut unmade = world.query_filtered::<(Entity, Option<&Cable>), With<Slung>>();

    let unmade: Vec<Entity> = unmade
        .iter(world)
        .filter(|(_, cable)| !cable.is_some_and(is_solved))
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

    let shown = Shown::of(world, &solved);
    let mut slung: Vec<Slung> = solved
        .iter()
        .map(|entity| Slung::taken_from(world, *entity))
        .collect();

    slung
        .par_iter_mut()
        .zip(&shown.ones)
        .flat_map(|(Slung(strands), (is_climbed, spans))| {
            strands
                .par_iter_mut()
                .zip(spans.par_iter())
                .map(|(strand, span)| (*is_climbed, strand, span))
        })
        .for_each_init(
            || span("solve cables"),
            |_, (is_climbed, strand, span)| {
                let now = shown.now(strand, is_climbed, span);

                strand.hangs(&now);
            },
        );

    for (entity, slung) in solved.into_iter().zip(slung) {
        world.entity_mut(entity).insert(slung);
    }
}
