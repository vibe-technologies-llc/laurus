use std::{
    collections::VecDeque,
    mem,
    ops::RangeInclusive,
    sync::Arc,
    time::{Duration, Instant},
};

use bevy_ecs::{change_detection::Tick, world::World};
use laurus_scene::Clock;
use laurus_script::Faults;

use super::{
    footing::{Footing, Scribe, Whence},
    print::Print,
    run::{Bounds, Happened, Happening, MomentOfARun, Run, Shot, Stretch},
};
use crate::{
    error::Result,
    game::{Game, LONGEST_FRAME},
    regions::Regions,
};

pub const MOST_TIME_KEPT: Duration = Duration::from_secs(120);
pub const MOST_BYTES_KEPT: usize = 256 << 20;
const BETWEEN_FOOTINGS: RangeInclusive<Duration> = Duration::from_secs(2)..=Duration::from_secs(15);
const TIMES_WHAT_IT_TOOK: u32 = 1000;
const BETWEEN_PRINTS: RangeInclusive<Duration> =
    Duration::from_millis(500)..=Duration::from_secs(5);
const MOST_HAPPENINGS: usize = 512;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CostsOfKeeping {
    pub footings: u32,
    pub longest_footing: Duration,
    pub prints: u32,
    pub longest_print: Duration,
}

pub struct Keeper {
    run: Run,
    scribe: Scribe,
    bounds: Bounds,
    whence: Option<Arc<Whence>>,
    frames: u64,
    time: Duration,
    since_a_footing: Duration,
    between_footings: Duration,
    footed_between: RangeInclusive<Duration>,
    since_a_print: Duration,
    between_prints: Duration,
    printed_at: Option<Tick>,
    faults: usize,
    is_changed_from_outside: bool,
    is_another_game: bool,
    costs: CostsOfKeeping,
}

fn faults_in(world: &World) -> usize {
    world
        .get_resource::<Faults>()
        .map_or(0, |faults| faults.0.len())
}

impl Keeper {
    pub fn begin() -> Result<Self> {
        Ok(Self {
            run: Run::default(),
            scribe: Scribe::begin()?,
            bounds: Bounds {
                time: MOST_TIME_KEPT,
                bytes: MOST_BYTES_KEPT,
            },
            whence: None,
            frames: 0,
            time: Duration::ZERO,
            since_a_footing: Duration::ZERO,
            between_footings: *BETWEEN_FOOTINGS.start(),
            footed_between: BETWEEN_FOOTINGS,
            since_a_print: Duration::ZERO,
            between_prints: *BETWEEN_PRINTS.start(),
            printed_at: None,
            faults: 0,
            is_changed_from_outside: true,
            is_another_game: true,
            costs: CostsOfKeeping::default(),
        })
    }

    #[must_use]
    pub const fn within(mut self, bounds: Bounds) -> Self {
        self.bounds = bounds;
        self
    }

    #[must_use]
    pub const fn footed_every(mut self, time: Duration) -> Self {
        self.between_footings = time;
        self.footed_between = time..=time;
        self
    }

    pub(crate) fn follows_another_game(&mut self, whence: Whence, how: Option<Happening>) {
        self.whence = Some(Arc::new(whence));
        self.printed_at = None;
        self.faults = 0;
        self.is_changed_from_outside = true;
        self.is_another_game = true;

        match how {
            Some(how) => self.notes(how),
            None => self.forgets(),
        }
    }

    pub(crate) fn follows_none(&mut self) {
        self.whence = None;
        self.forgets();
    }

    pub fn forgets(&mut self) {
        self.run = Run::default();
        self.time = Duration::ZERO;
        self.is_changed_from_outside = true;
    }

    pub const fn is_changed_from_outside(&mut self) {
        self.is_changed_from_outside = true;
    }

    pub fn notes(&mut self, what: Happening) {
        if self.run.happened.len() == MOST_HAPPENINGS {
            self.run.happened.pop_front();
        }

        self.run.happened.push_back(Happened {
            frame: self.frames,
            what,
        });
    }

    pub fn before_a_frame(&mut self, game: &mut Game, passed: Duration) {
        let Some(whence) = self.whence.clone() else {
            return;
        };

        self.since_a_footing += passed;

        if self.is_changed_from_outside {
            game.recorded();
        }

        if !self.is_due() || !Self::may_stand(&game.world) {
            return;
        }

        let begun = Instant::now();
        let footing = Footing::taken(game, &whence, &self.scribe);
        let took = begun.elapsed();
        let clock = game.world.resource::<Clock>();

        self.costs.footings += 1;
        self.costs.longest_footing = self.costs.longest_footing.max(took);
        self.between_footings = took
            .saturating_mul(TIMES_WHAT_IT_TOOK)
            .clamp(*self.footed_between.start(), *self.footed_between.end());
        self.since_a_footing = Duration::ZERO;
        self.is_another_game = false;
        self.run.stretches.push_back(Stretch {
            footing: Arc::new(footing),
            first: self.frames,
            begins: self.time,
            seconds: clock.since_the_start,
            steps: clock.steps,
            is_apart: mem::take(&mut self.is_changed_from_outside),
            shots: Vec::new(),
            weight: 0,
        });
        self.run.is_kept_within(self.bounds);
        game.record();
    }

    fn is_due(&self) -> bool {
        let is_long_since = self.since_a_footing >= self.between_footings;
        let has_nothing_yet = self.run.stretches.is_empty() || self.is_another_game;

        is_long_since || (self.is_changed_from_outside && has_nothing_yet)
    }

    fn may_stand(world: &World) -> bool {
        world
            .get_resource::<Regions>()
            .is_none_or(|regions| regions.are_settled(world))
    }

    pub fn after_a_frame(&mut self, game: &mut Game) {
        for taped in game.takes_what_was_recorded() {
            let passed = taped.passed.min(LONGEST_FRAME);

            self.time += passed;
            self.since_a_print += passed;
            self.frames += 1;

            let print = (self.since_a_print >= self.between_prints).then(|| self.prints(game));
            let clock = game.world.resource::<Clock>();

            let shot = Shot {
                taped: Arc::new(taped),
                at: self.time,
                seconds: clock.since_the_start,
                steps: clock.steps,
                print: print.map(Arc::new),
            };

            if let Some(stretch) = self.run.stretches.back_mut() {
                stretch.takes(shot);
            }
        }

        if self.since_a_print.is_zero() {
            self.run.is_kept_within(self.bounds);
            self.is_changed_from_outside |= self.run.stretches.is_empty();
        }

        self.notes_what_failed(&game.world);
    }

    fn prints(&mut self, game: &mut Game) -> Print {
        let begun = Instant::now();
        let print = Print::of(&mut game.world, self.printed_at);

        self.printed_at = Some(game.world.change_tick());
        game.world.increment_change_tick();
        self.since_a_print = Duration::ZERO;
        self.costs.prints += 1;

        let took = begun.elapsed();

        self.costs.longest_print = self.costs.longest_print.max(took);
        self.between_prints = took
            .saturating_mul(TIMES_WHAT_IT_TOOK)
            .clamp(*BETWEEN_PRINTS.start(), *BETWEEN_PRINTS.end());

        print
    }

    pub fn stands_still(&mut self, game: &mut Game) {
        let is_printed = self
            .run
            .stretches
            .back()
            .and_then(|stretch| stretch.shots.last())
            .is_none_or(|shot| shot.print.is_some());

        if is_printed {
            return;
        }

        let print = self.prints(game);

        if let Some(shot) = self
            .run
            .stretches
            .back_mut()
            .and_then(|stretch| stretch.shots.last_mut())
        {
            shot.print = Some(Arc::new(print));
        }
    }

    fn notes_what_failed(&mut self, world: &World) {
        let now = faults_in(world);
        let before = mem::replace(&mut self.faults, now);

        let failed: Vec<String> = world
            .get_resource::<Faults>()
            .into_iter()
            .flat_map(|faults| faults.0.iter().skip(before))
            .map(|(_, error)| error.to_string())
            .collect();

        for says in failed {
            self.notes(Happening::ScriptFailed { says });
        }
    }

    pub(crate) const fn run(&self) -> &Run {
        &self.run
    }

    pub const fn happened(&self) -> &VecDeque<Happened> {
        &self.run.happened
    }

    pub fn frames(&self) -> Option<RangeInclusive<u64>> {
        Some(self.run.first()?..=self.run.last()?)
    }

    pub fn moment(&self, frame: u64) -> Option<MomentOfARun> {
        self.run.moment(frame)
    }

    pub fn frame_at(&self, at: Duration) -> Option<u64> {
        self.run.frame_at(at)
    }

    pub fn a_step_on_from(&self, frame: u64) -> Option<u64> {
        let from = self.run.moment(frame)?;
        let mut on = (frame + 1..=self.run.last()?).filter_map(|frame| self.run.moment(frame));

        on.find(|moment| moment.steps != from.steps)
            .map(|moment| moment.frame)
    }

    pub fn a_step_back_from(&self, frame: u64) -> Option<u64> {
        let from = self.run.moment(frame)?;
        let mut back = (self.run.first()?..frame)
            .rev()
            .filter_map(|frame| self.run.moment(frame));

        back.find(|moment| moment.steps != from.steps)
            .map(|moment| moment.frame)
    }

    pub fn happened_after(&self, frame: u64) -> Option<&Happened> {
        self.run
            .happened
            .iter()
            .find(|happened| happened.frame > frame)
    }

    pub fn happened_before(&self, frame: u64) -> Option<&Happened> {
        self.run
            .happened
            .iter()
            .rfind(|happened| happened.frame < frame)
    }

    pub const fn time(&self) -> Duration {
        self.time
    }

    pub fn time_kept(&self) -> Duration {
        self.run.time()
    }

    pub fn bytes_kept(&self) -> usize {
        self.run.bytes()
    }

    pub const fn costs(&self) -> CostsOfKeeping {
        self.costs
    }
}
