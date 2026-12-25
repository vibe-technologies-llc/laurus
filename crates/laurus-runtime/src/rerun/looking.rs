use std::{
    mem,
    time::{Duration, Instant},
};

use laurus_physics::Forms;

use super::{
    going::Goer,
    keeper::Keeper,
    past::{Past, Strayed},
    run::Run,
};
use crate::{
    course::Makes,
    error::{Error, Result},
    game::Game,
};

const FRAMES_SOONER_GONE_THROUGH_THAN_BEGUN: u64 = 90;

struct Shown {
    past: Box<Past>,
    played: Game,
}

pub(crate) struct Looking {
    goer: Goer,
    shown: Option<Shown>,
    goes_on_to: Option<u64>,
    failed: Option<Error>,
}

fn lends_the_forms(from: &mut Game, to: &mut Game) {
    let [mut of_the_one, mut of_the_other] =
        [&mut *from, &mut *to].map(|game| game.world.resource_mut::<Forms>());

    mem::swap(&mut *of_the_one, &mut *of_the_other);
}

fn is_soon_there(run: &Run, past: &Past, to: u64) -> bool {
    let at = past.frame();
    let Some(of) = run.stretch_of(to).filter(|_| at <= to) else {
        return false;
    };
    let nearest = &run.stretches[of];

    if at >= nearest.first {
        return true;
    }

    let is_cut_off = run
        .stretches
        .iter()
        .any(|stretch| stretch.is_apart && stretch.first > at && stretch.first <= to);

    !is_cut_off && past.strayed().is_none() && to - at <= FRAMES_SOONER_GONE_THROUGH_THAN_BEGUN
}

impl Looking {
    pub fn begin(makes: Makes) -> Result<Self> {
        Ok(Self {
            goer: Goer::begin(makes)?,
            shown: None,
            goes_on_to: None,
            failed: None,
        })
    }

    pub fn goes_to(&mut self, keeper: &Keeper, frame: u64) {
        let run = keeper.run();
        let Some(first) = run.first() else {
            return;
        };
        let to = frame.max(first);

        if self.goes_on_to == Some(to) || self.goer.is_going_to(to) {
            return;
        }

        self.failed = None;

        let is_soon_there = self
            .shown
            .as_ref()
            .is_some_and(|shown| is_soon_there(run, &shown.past, to));

        if is_soon_there {
            self.goer.is_called_off();
            self.goes_on_to = Some(to);
        } else {
            self.goes_on_to = None;
            self.goer.goes_to(run, to);
        }
    }

    pub fn is_shown(&self) -> bool {
        self.shown.is_some()
    }

    pub fn frame(&self) -> Option<u64> {
        self.shown.as_ref().map(|shown| shown.past.frame())
    }

    pub const fn goes_on_in_place(&self) -> bool {
        self.goes_on_to.is_some()
    }

    pub fn heads_for(&self) -> Option<u64> {
        self.goes_on_to.or_else(|| self.goer.heads_for())
    }

    pub fn strayed(&self) -> Option<&Strayed> {
        self.shown.as_ref()?.past.strayed()
    }

    pub const fn takes_why_it_failed(&mut self) -> Option<Error> {
        self.failed.take()
    }

    pub fn follows(&mut self, game: &mut Game, keeper: &Keeper, within: Duration) -> bool {
        if self.goes_on_to.is_some() {
            return self.goes_on(game, keeper, within);
        }

        let Some(arrived) = self.goer.takes_who_arrived() else {
            return false;
        };

        match arrived.how {
            Ok(past) => {
                self.shows(game, past);

                true
            }

            Err(error) => {
                self.failed = Some(error);

                false
            }
        }
    }

    fn goes_on(&mut self, game: &mut Game, keeper: &Keeper, within: Duration) -> bool {
        let (Some(shown), Some(to)) = (&mut self.shown, self.goes_on_to) else {
            self.goes_on_to = None;

            return false;
        };
        let begun = Instant::now();
        let past = &mut shown.past;

        lends_the_forms(game, &mut shown.played);
        mem::swap(game, &mut past.scenario.game);

        while past.frame() < to
            && past.is_led_on_by(keeper.run().shot(past.frame() + 1))
            && begun.elapsed() < within
        {}

        mem::swap(game, &mut past.scenario.game);
        lends_the_forms(&mut shown.played, game);

        let is_there = past.frame() >= to;

        if is_there {
            self.goes_on_to = None;
        }

        is_there
    }

    fn shows(&mut self, game: &mut Game, mut past: Box<Past>) {
        let played = match self.shown.take() {
            Some(Shown { mut played, .. }) => {
                lends_the_forms(game, &mut played);

                played
            }

            None => mem::replace(game, Game::empty()),
        };

        *game = mem::replace(&mut past.scenario.game, Game::empty());

        let mut shown = Shown { past, played };

        lends_the_forms(&mut shown.played, game);
        self.shown = Some(shown);
    }

    pub fn comes_back(&mut self, game: &mut Game) -> bool {
        self.goer.is_called_off();
        self.goes_on_to = None;
        self.failed = None;

        let Some(Shown { mut played, .. }) = self.shown.take() else {
            return false;
        };

        lends_the_forms(game, &mut played);
        *game = played;

        true
    }

    #[cfg(test)]
    pub fn waits_until_there(&mut self, game: &mut Game, keeper: &Keeper) {
        while let Some(arrived) = self.goer.waits_until_there() {
            match arrived.how {
                Ok(past) => self.shows(game, past),
                Err(error) => self.failed = Some(error),
            }
        }

        while self.goes_on_to.is_some() {
            self.goes_on(game, keeper, Duration::ZERO);
        }
    }
}
