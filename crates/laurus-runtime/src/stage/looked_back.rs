use std::{mem, time::Duration};

use laurus_scene::Clock;

use super::Stage;
use crate::{
    course::Makes,
    error::{Error, Result},
    net::Net,
    prefabs::PrefabFiles,
    rerun::{Happening, Keeper, Looking, Strayed, Whence},
};

const GOES_THROUGH_FOR_A_FRAME: Duration = Duration::from_millis(8);

#[derive(Default)]
pub(super) struct LookedBack {
    keeper: Option<Keeper>,
    looking: Option<Looking>,
    is_a_joiners: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhyNoRun {
    IsNotKept,
    IsOfWhoJoined,
    HasNothingYet,
}

impl Stage {
    pub fn keeps_its_run(&mut self, keeps: bool) {
        if keeps == self.looked_back.keeper.is_some() {
            return;
        }

        self.comes_back_from_its_run();

        if !keeps {
            self.looked_back.keeper = None;

            return;
        }

        match Keeper::begin() {
            Ok(keeper) => {
                self.looked_back.keeper = Some(keeper);
                self.begins_a_run(None);
            }

            Err(error) => tracing::error!(
                error = &error as &dyn std::error::Error,
                "the last of the game cannot be gone back through"
            ),
        }
    }

    pub(super) fn begins_a_run(&mut self, how: Option<Happening>) {
        self.looked_back.is_a_joiners = self
            .game
            .world
            .get_resource::<Net>()
            .is_some_and(Net::is_joined);

        let keeps = !self.is_still() && !self.looked_back.is_a_joiners;
        let whence = keeps.then(|| self.whence()).flatten();
        let Some(keeper) = &mut self.looked_back.keeper else {
            return;
        };

        match whence {
            Some(whence) => keeper.follows_another_game(whence, how),
            None => keeper.follows_none(),
        }
    }

    fn whence(&self) -> Option<Whence> {
        Some(Whence {
            path: self.played.path.clone(),
            roots: self.roots.clone(),
            library: self.folders.library.clone(),
            prefabs: self.game.world.get_resource::<PrefabFiles>()?.clone(),
            began: self.played.began.clone(),
            kept_before: self.played.kept_before.clone(),
            played_before: self.played.played_before,
            scene: self.roots.named(&self.played.path)?,
        })
    }

    pub(super) fn is_about_to_step(&mut self, passed: Duration) {
        if let Some(keeper) = &mut self.looked_back.keeper {
            keeper.before_a_frame(&mut self.game, passed);
        }
    }

    pub(super) fn has_stepped(&mut self) {
        if self.stands_still().is_some() {
            return;
        }

        if let Some(keeper) = &mut self.looked_back.keeper {
            keeper.after_a_frame(&mut self.game);
        }
    }

    pub(super) fn notes_where_it_stopped(&mut self) {
        let stopped = self
            .stands_still()
            .and_then(|stands| stands.levels.first())
            .map(|level| Happening::StoppedAt {
                file: level.file.clone(),
                line: level.line,
            });

        if let (Some(stopped), Some(keeper)) = (stopped, &mut self.looked_back.keeper) {
            keeper.notes(stopped);
        }
    }

    pub(super) const fn is_changed_from_outside(&mut self) {
        if let Some(keeper) = &mut self.looked_back.keeper {
            keeper.is_changed_from_outside();
        }
    }

    pub fn looks_back_to(&mut self, frame: u64, makes: &Makes) -> Result<()> {
        if self.is_still() || !(self.keeps_still() || self.stands_still().is_some()) {
            return Ok(());
        }

        let stands_whole = self.stands_still().is_none() && !self.looks_back();
        let Some(keeper) = &mut self.looked_back.keeper else {
            return Ok(());
        };

        if stands_whole {
            keeper.stands_still(&mut self.game);
        }

        let is_the_run_itself = keeper.frames().is_none_or(|kept| frame >= *kept.end());

        if is_the_run_itself {
            self.comes_back_from_its_run();

            return Ok(());
        }

        let looking = match &mut self.looked_back.looking {
            Some(looking) => looking,
            none => none.insert(Looking::begin(makes.clone())?),
        };

        looking.goes_to(keeper, frame);

        Ok(())
    }

    pub fn looks_back(&self) -> bool {
        self.looked_back
            .looking
            .as_ref()
            .is_some_and(Looking::is_shown)
    }

    pub fn heads_back_for(&self) -> Option<u64> {
        self.looked_back.looking.as_ref()?.heads_for()
    }

    pub fn looks_back_on(&self) -> Option<u64> {
        self.looked_back.looking.as_ref()?.frame()
    }

    pub fn strayed(&self) -> Option<&Strayed> {
        self.looked_back.looking.as_ref()?.strayed()
    }

    pub fn takes_why_it_could_not_look_back(&mut self) -> Option<Error> {
        self.looked_back.looking.as_mut()?.takes_why_it_failed()
    }

    pub fn run_kept(&self) -> std::result::Result<&Keeper, WhyNoRun> {
        if self.looked_back.is_a_joiners {
            return Err(WhyNoRun::IsOfWhoJoined);
        }

        let keeper = self
            .looked_back
            .keeper
            .as_ref()
            .ok_or(WhyNoRun::IsNotKept)?;

        keeper
            .frames()
            .map(|_| keeper)
            .ok_or(WhyNoRun::HasNothingYet)
    }

    pub fn time_of_its_run(&self) -> Option<Duration> {
        self.looked_back.keeper.as_ref().map(Keeper::time)
    }

    pub(super) fn ends_its_run(&mut self) {
        self.looked_back.looking = None;
        self.looked_back.is_a_joiners = false;

        if let Some(keeper) = &mut self.looked_back.keeper {
            keeper.follows_none();
        }
    }

    pub fn comes_back_from_its_run(&mut self) {
        let Some(mut looking) = self.looked_back.looking.take() else {
            return;
        };

        if looking.comes_back(&mut self.game) {
            self.shows_another_moment();
            self.heeds_the_marks();
            self.lets_the_game_go();
        }

        self.looked_back.looking = Some(looking);
    }

    fn shows_another_moment(&mut self) {
        self.falls_silent = true;
        self.screen.shows_another_game();
        self.captions.starts_over();
    }

    pub(super) fn follows_its_look_back(&mut self, passed: Duration) -> bool {
        let (Some(looking), Some(keeper)) =
            (&mut self.looked_back.looking, &self.looked_back.keeper)
        else {
            return false;
        };

        let is_another = looking.follows(&mut self.game, keeper, GOES_THROUGH_FOR_A_FRAME);
        let is_shown = looking.is_shown();
        let is_on_its_way = looking.goes_on_in_place();

        if is_another {
            self.shows_another_moment();
        }

        if is_shown && !is_on_its_way {
            self.gathers_with_the_clock_held(passed);
        }

        is_shown
    }

    pub(super) fn gathers_with_the_clock_held(&mut self, passed: Duration) {
        let was_paused = mem::replace(&mut self.game.world.resource_mut::<Clock>().is_paused, true);

        self.gather(passed);
        self.game.world.resource_mut::<Clock>().is_paused = was_paused;
    }
}
