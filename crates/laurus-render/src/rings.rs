use std::{cell::Cell, collections::BTreeSet};

use glam::{DVec2, DVec3, Vec2};
use laurus_platform::Size;
use laurus_vk::{Bend, Compute, Graph, Kept, Placed, Records};

use crate::{
    bodies::{BENDS_CORNERS, word_of},
    error::Result,
    gpu::Gpu,
    shaders::{self, ringed, rippled, rolled},
    world::{Stock, World},
};

const ACROSS: i64 = 512;
const METRES_OF_A_RING: f64 = 0.125;
const CELLS: u64 = (ACROSS * ACROSS) as u64;
const BYTES_KEPT_A_CELL: u64 = 16;
const BYTES_TURNED_A_CELL: u64 = 8;
const BYTES_SHOWN_A_CELL: u64 = 8;
const AT_A_WORD: u64 = 4;
const THREADS: u32 = 64;
const CORNERS_OF_A_ROW: u32 = 1 << 16;
const IS_OF_RINGS: u32 = 0xffff_fffe;
pub(crate) const NO_RINGS: u32 = u32::MAX;
const MOST_STEPS_AT_ONCE: u64 = 12;
const MOST_CELLS_WENT_AT_ONCE: i64 = 64;
const LONGEST_ROUND: f64 = 0.5;
const MOST_STIRS: usize = 32;
const LEAST_HALF: f32 = 0.2;
const DEEPEST: f32 = 1.0;
const WEIGHS_HALF_FROM: f64 = 8.0;
const FASTEST_RUN: f32 = 12.0;
const NOTHING: [u8; 16] = [0; 16];
pub(crate) const HIGHEST_RING: f64 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stir {
    pub whose: u64,
    pub at: DVec2,
    pub right: Vec2,
    pub half: Vec2,
    pub carried: Vec2,
    pub draught: f32,
    pub churn: f32,
    pub is_round: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stirred {
    pub step: u64,
    pub stirs: Vec<Stir>,
}

#[derive(Clone, Copy, Debug)]
pub struct Stirring<'a> {
    pub past: &'a [Stirred],
    pub seconds_a_step: f64,
    pub share_of_a_step: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    step: u64,
    share: f32,
}

#[derive(Clone)]
struct Last {
    shown: Shown,
    steps: u64,
    cell: [i64; 2],
    room: usize,
    whose: BTreeSet<u64>,
    runs: Vec2,
}

struct Round {
    pushed: Vec<u8>,
    stirs: Vec<u8>,
    is_afresh: bool,
}

pub struct Ringing {
    rounds: Vec<Round>,
    writes: bool,
    now: Last,
    pub word: u32,
    ringed: shaders::Ringed,
    has_run: Cell<bool>,
}

#[derive(Default)]
pub struct Rings {
    kept: [Kept; 2],
    latest: usize,
    rooms: Option<(Stock, [Placed; 2])>,
    last: Option<Last>,
}

#[derive(Clone, Copy)]
pub struct States {
    pub before: Records,
    pub now: Records,
}

pub struct Ringer {
    rippled: Compute,
    rolled: Compute,
    ringed: Compute,
}

fn cell_of(eye: DVec3) -> ([i64; 2], Vec2) {
    let at = DVec2::new(eye.x, eye.z) / METRES_OF_A_RING;
    let cell = at.floor();

    (
        [cell.x as i64, cell.y as i64],
        ((at - cell) * METRES_OF_A_RING).as_vec2(),
    )
}

fn stored(cell: [i64; 2]) -> [i32; 2] {
    cell.map(|part| part.rem_euclid(ACROSS) as i32)
}

pub fn cell_under(eye: DVec3) -> ([i32; 2], [f32; 2]) {
    let (cell, aside) = cell_of(eye);

    (stored(cell), aside.to_array())
}

fn went(from: [i64; 2], to: [i64; 2]) -> [i64; 2] {
    [to[0].saturating_sub(from[0]), to[1].saturating_sub(from[1])]
}

const fn row_of_groups() -> Size {
    Size {
        width: THREADS,
        height: ACROSS as u32,
    }
}

const fn pairs_of_columns() -> Size {
    Size {
        width: THREADS,
        height: ACROSS as u32 / 2 + 1,
    }
}

impl Stir {
    fn is_sound(&self) -> bool {
        self.at.is_finite()
            && self.right.is_finite()
            && self.half.is_finite()
            && self.carried.is_finite()
            && self.draught.is_finite()
            && self.churn.is_finite()
    }

    fn told(&self, cell: [i64; 2], begins: bool) -> shaders::Stir {
        let origin = DVec2::new(cell[0] as f64, cell[1] as f64) * METRES_OF_A_RING;

        shaders::Stir {
            at: (self.at - origin).as_vec2().to_array(),
            right: self.right.normalize_or(Vec2::X).to_array(),
            half: self.half.max(Vec2::splat(LEAST_HALF)).to_array(),
            draught: self.draught.clamp(0.0, DEEPEST),
            churn: self.churn.clamp(0.0, 1.0),
            begins: begins.into(),
            is_round: self.is_round.into(),
        }
    }
}

impl Round {
    fn over(
        seconds: f64,
        (stirred, runs): (&Stirred, Vec2),
        known: Option<&BTreeSet<u64>>,
        (from, cell): (Option<[i64; 2]>, [i64; 2]),
    ) -> Self {
        let mut stirs: Vec<&Stir> = stirred
            .stirs
            .iter()
            .filter(|stir| stir.is_sound())
            .collect();
        let middle = DVec2::new(cell[0] as f64, cell[1] as f64) * METRES_OF_A_RING;

        stirs.sort_by(|one, other| {
            let [one, other] = [one, other].map(|stir| stir.at.distance_squared(middle));

            one.total_cmp(&other)
        });
        stirs.truncate(MOST_STIRS);

        let mut told: Vec<u8> = stirs
            .iter()
            .flat_map(|stir| {
                let begins = known.is_none_or(|known| !known.contains(&stir.whose));

                stir.told(cell, begins).bytes()
            })
            .collect();
        let count = stirs.len() as u32;

        if told.is_empty() {
            told.extend(shaders::Stir::ZEROED.bytes());
        }

        let before = from.unwrap_or(cell);
        let seconds = seconds.clamp(0.0, LONGEST_ROUND) as f32;

        Self {
            pushed: shaders::Round {
                cell: stored(cell),
                cell_before: stored(before),
                went: went(before, cell).map(|part| part as i32),
                seconds,
                stirs: count,
                is_afresh: from.is_none().into(),
                drift: (runs * seconds).to_array(),
            }
            .bytes()
            .to_vec(),
            stirs: told,
            is_afresh: from.is_none(),
        }
    }
}

fn whose(stirred: &Stirred) -> BTreeSet<u64> {
    stirred.stirs.iter().map(|stir| stir.whose).collect()
}

fn runs_about(cell: [i64; 2], stirred: &Stirred) -> Option<Vec2> {
    let middle = DVec2::new(cell[0] as f64, cell[1] as f64) * METRES_OF_A_RING;
    let near = |stir: &Stir| {
        let away = (stir.at.distance(middle) / WEIGHS_HALF_FROM) as f32;

        (1.0 + away * away).recip()
    };

    let (runs, weight) = stirred
        .stirs
        .iter()
        .filter(|stir| stir.is_sound())
        .fold((Vec2::ZERO, 0.0), |(runs, weight), stir| {
            (runs + stir.carried * near(stir), weight + near(stir))
        });

    (weight > 0.0).then(|| (runs / weight).clamp_length_max(FASTEST_RUN))
}

fn all_anew(past: &[Stirred], seconds_a_step: f64, cell: [i64; 2]) -> (Vec<Round>, Vec2) {
    let mut rounds = Vec::with_capacity(past.len() + 1);
    let mut runs = Vec2::ZERO;
    let mut before: Option<&Stirred> = None;

    for stirred in past {
        let steps = before.map_or(0, |before| stirred.step.saturating_sub(before.step));

        runs = runs_about(cell, stirred).unwrap_or(runs);

        rounds.push(Round::over(
            steps as f64 * seconds_a_step,
            (stirred, runs),
            before.map(whose).as_ref(),
            (before.map(|_| cell), cell),
        ));
        before = Some(stirred);
    }

    if let (1, Some(stirred)) = (rounds.len(), before) {
        rounds.push(Round::over(
            0.0,
            (stirred, runs),
            Some(&whose(stirred)),
            (Some(cell), cell),
        ));
    }

    (rounds, runs)
}

impl Rings {
    fn word(&self, room: usize) -> u32 {
        self.rooms
            .as_ref()
            .map_or(NO_RINGS, |(_, rooms)| word_of(&rooms[room]))
    }

    pub fn shows(stirring: Option<&Stirring<'_>>) -> Option<Shown> {
        let stirring = stirring?;

        Some(Shown {
            step: stirring.past.last()?.step,
            share: stirring.share_of_a_step,
        })
    }

    pub fn follow(
        &mut self,
        world: &World,
        stirring: Option<&Stirring<'_>>,
        eye: DVec3,
    ) -> Result<Option<Ringing>> {
        let (Some(stirring), Some(shown)) = (stirring, Self::shows(stirring)) else {
            return Ok(None);
        };
        let Some(latest) = stirring.past.last() else {
            return Ok(None);
        };
        let stock = world.stock();

        if self.rooms.as_ref().is_none_or(|(of, _)| *of != stock) {
            let room = || world.heap.room(CELLS * BYTES_SHOWN_A_CELL, AT_A_WORD);

            self.rooms = Some((stock, [room()?, room()?]));
            self.last = None;
        }

        let (cell, aside) = cell_of(eye);
        let goes_on = self.last.as_ref().filter(|last| {
            shown.step >= last.shown.step
                && shown.step - last.shown.step <= MOST_STEPS_AT_ONCE
                && went(last.cell, cell)
                    .into_iter()
                    .all(|part| part.saturating_abs() <= MOST_CELLS_WENT_AT_ONCE)
        });

        let (rounds, steps, runs) = match goes_on {
            Some(last) if shown.step == last.shown.step && last.cell == cell => {
                (Vec::new(), last.steps, last.runs)
            }

            Some(last) => {
                let steps = shown.step - last.shown.step;
                let runs = runs_about(cell, latest).unwrap_or(last.runs);

                let round = Round::over(
                    steps as f64 * stirring.seconds_a_step,
                    (latest, runs),
                    Some(&last.whose),
                    (Some(last.cell), cell),
                );

                (vec![round], steps.max(1), runs)
            }

            None => {
                let before = stirring.past.len().checked_sub(2);
                let steps = before.map_or(1, |before| {
                    shown.step.saturating_sub(stirring.past[before].step)
                });

                let (rounds, runs) = all_anew(stirring.past, stirring.seconds_a_step, cell);

                (rounds, steps.max(1), runs)
            }
        };

        let shown_before = self.last.as_ref().map(|last| (last.room, last.cell));
        let is_as_shown = self
            .last
            .as_ref()
            .is_some_and(|last| last.shown == shown && rounds.is_empty());
        let room = match &self.last {
            Some(last) if is_as_shown => last.room,
            Some(last) => 1 - last.room,
            None => 0,
        };
        let from_the_cell = |cell: [i64; 2]| {
            (DVec2::new(eye.x, eye.z)
                - DVec2::new(cell[0] as f64, cell[1] as f64) * METRES_OF_A_RING)
                .as_vec2()
                .to_array()
        };

        let (before, cell_before) = shown_before.unwrap_or((room, cell));

        Ok(Some(Ringing {
            writes: !is_as_shown,
            word: self.word(room),
            ringed: shaders::Ringed {
                cell: stored(cell),
                aside: aside.to_array(),
                cell_before: stored(cell_before),
                aside_before: from_the_cell(cell_before),
                share: (1.0 - (1.0 - f64::from(shown.share)) / steps as f64).clamp(0.0, 1.0) as f32,
                before: if shown_before.is_some() {
                    self.word(before)
                } else {
                    NO_RINGS
                },
                are_there: true.into(),
            },
            now: Last {
                shown,
                steps,
                cell,
                room,
                whose: whose(latest),
                runs,
            },
            rounds,
            has_run: Cell::new(false),
        }))
    }

    pub fn saw(&mut self, ringing: Option<Ringing>) {
        let ringing = ringing.filter(|ringing| ringing.has_run.get());

        if let Some(ringing) = &ringing
            && ringing.rounds.len() % 2 == 1
        {
            self.latest = 1 - self.latest;
        }

        self.last = ringing.map(|ringing| ringing.now);
    }

    pub fn bend(&self, ringing: &Ringing) -> Option<Bend<'_>> {
        let (_, rooms) = self.rooms.as_ref()?;
        let into = rooms[ringing.now.room].clone();

        ringing.writes.then(|| Bend {
            of: None,
            over: Size {
                width: CORNERS_OF_A_ROW,
                height: (CELLS / u64::from(CORNERS_OF_A_ROW)) as u32,
            },
            pushed: shaders::Bend {
                corners: CELLS as u32,
                into: word_of(&into),
                climbs_from: BENDS_CORNERS,
                swell: IS_OF_RINGS,
                ..shaders::Bend::ZEROED
            }
            .bytes()
            .to_vec(),
            into,
            then: Vec::new(),
        })
    }
}

impl Ringing {
    pub fn told(&self) -> Vec<u8> {
        self.ringed.bytes().to_vec()
    }
}

impl Ringer {
    pub fn new(gpu: &Gpu) -> laurus_vk::Result<Self> {
        let device = gpu.device();

        Ok(Self {
            rippled: Compute::new(device, &rippled::PROGRAM, &rippled::COMPUTE_MAIN)?,
            rolled: Compute::new(device, &rolled::PROGRAM, &rolled::COMPUTE_MAIN)?,
            ringed: Compute::new(device, &ringed::PROGRAM, &ringed::COMPUTE_MAIN)?,
        })
    }

    fn goes_round<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        round: &Round,
        had: Option<Records>,
    ) -> Records {
        let [rows, columns] = [(); 2].map(|()| graph.records(CELLS * BYTES_TURNED_A_CELL));
        let blank = graph.records(CELLS * BYTES_KEPT_A_CELL);

        let mut pass = graph.compute(&self.rippled, row_of_groups(), &round.pushed);

        pass.is_given(rippled::bound::STIRS, &round.stirs);

        match had {
            Some(had) => pass.reads_records(rippled::bound::BEFORE, had),
            None => pass.is_given(rippled::bound::BEFORE, &NOTHING),
        };

        let rows = pass.writes_records(rippled::bound::TURNING, rows);
        let mut pass = graph.compute(&self.rolled, pairs_of_columns(), &round.pushed);

        pass.reads_records(rolled::bound::TURNED, rows);

        let columns = pass.writes_records(rolled::bound::TURNING, columns);
        let mut pass = graph.compute(&self.ringed, row_of_groups(), &round.pushed);

        pass.is_given(ringed::bound::STIRS, &round.stirs)
            .reads_records(ringed::bound::TURNED, columns);

        match had {
            Some(had) => pass.reads_records(ringed::bound::BEFORE, had),
            None => pass.is_given(ringed::bound::BEFORE, &NOTHING),
        };

        pass.writes_records(ringed::bound::AFTER, blank)
    }

    pub fn ripples<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        rings: &'a Rings,
        ringing: &Ringing,
    ) -> Option<States> {
        let states = self.states(graph, rings, ringing);

        ringing.has_run.set(states.is_some());

        states
    }

    fn states<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        rings: &'a Rings,
        ringing: &Ringing,
    ) -> Option<States> {
        let bytes = CELLS * BYTES_KEPT_A_CELL;
        let [latest, other] = [rings.latest, 1 - rings.latest].map(|which| &rings.kept[which]);

        if ringing.rounds.is_empty() {
            return Some(States {
                before: graph.records_left_in(other, bytes)?,
                now: graph.records_left_in(latest, bytes)?,
            });
        }

        let is_afresh = ringing.rounds.first().is_some_and(|round| round.is_afresh);
        let mut had = if is_afresh {
            None
        } else {
            Some(graph.records_left_in(latest, bytes)?)
        };

        let mut before = had;

        for round in &ringing.rounds {
            before = had;
            had = Some(self.goes_round(graph, round, had));
        }

        let now = had?;
        let before = before?;
        let odd = ringing.rounds.len() % 2 == 1;
        let (keeps_now, keeps_before) = if odd {
            (other, latest)
        } else {
            (latest, other)
        };

        graph.keep_records(now, keeps_now);

        if ringing.rounds.len() > 1 {
            graph.keep_records(before, keeps_before);
        }

        Some(States { before, now })
    }
}
