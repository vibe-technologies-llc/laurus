use std::{
    collections::BTreeSet,
    mem,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use bevy_ecs::{entity::Entity, world::World};
use laurus_input::Reads;
use laurus_scene::Id;
use laurus_script::{Asks, Faults, Plays, Refusal, Said, Scripts, Telling, Told, line_at};
use parking_lot::Mutex;

use super::{
    fell::Fell,
    tape::{Moment, Tape},
};
use crate::{
    course::{FillsTheScreen, Kept, Makes, Wish, Wished},
    error::Result,
    game::{Bound, Game, STEP},
    project::Opened,
    roots::Roots,
    saves::{Saved, Saves},
    scenario::Scenario,
    screen::WINDOW,
    sketches::MAKING,
    speech::SpokenIn,
    stage::{Folders, NOT_LOADED, NOT_SAVED, SAVED},
};

const LONGEST_CASE: Duration = Duration::from_mins(10);
const AHEAD_OF_THE_FIRST_STEP: Duration = Duration::from_micros(100);

pub struct Staged {
    pub scene: PathBuf,
    pub beside_the_test: Roots,
    pub folders: Folders,
    pub makes: Makes,
    pub frame: Duration,
}

struct Winding {
    tape: Tape,
    began: Duration,
}

type WentWrong = Arc<Mutex<Option<Fell>>>;

pub struct Playing {
    staged: Staged,
    scenario: Scenario,
    roots: Roots,
    saves: Saves,
    kept_before: Kept,
    elapsed: Duration,
    is_left: bool,
    held: BTreeSet<String>,
    winds: Option<Winding>,
    went_wrong: WentWrong,
}

#[derive(Default)]
struct Brings<'a> {
    saved: Option<Saved>,
    kept: Kept,
    after: Option<&'a Game>,
}

impl Staged {
    fn opens(&self, scene: &Path, saves: &Saves, brings: Brings<'_>) -> Result<Scenario> {
        let Brings { saved, kept, after } = brings;

        let mut game = match after {
            Some(before) => self.makes.another_after(before)?,
            None => self.makes.another()?,
        };

        if let Some(before) = after {
            let fills = before.world.resource::<FillsTheScreen>().0;

            game.world.insert_resource(FillsTheScreen(fills));

            if saved.is_none() {
                game.has_the_music_of(before);
            }
        }

        game.world.insert_resource(SpokenIn::WhatItIsMadeIn);
        game.world.insert_resource(saves.clone());
        game.world.insert_resource(kept);

        let mut scenario = Scenario::open_undrawn(scene, &self.folders, saved, game)?;

        scenario.advance(AHEAD_OF_THE_FIRST_STEP, &[]);

        Ok(scenario)
    }
}

fn steps_in(seconds: f64) -> u32 {
    (seconds / STEP.as_secs_f64()).round().max(1.0) as u32
}

fn within_a_lean(by: [f32; 2]) -> [f32; 2] {
    by.map(|by| by.clamp(-1.0, 1.0))
}

fn asked_as(action: &str, reads: &Reads, asks: Asks) -> std::result::Result<[f32; 2], Refusal> {
    let (is, asks_for) = match (reads, asks) {
        (Reads::Button(_), Asks::Pressed) => return Ok([1.0, 0.0]),

        (Reads::Between { .. }, Asks::Leant([across, _])) => {
            return Ok(within_a_lean([across, 0.0]));
        }

        (Reads::Way { .. }, Asks::Leant(by)) => return Ok(within_a_lean(by)),

        (Reads::Push { .. } | Reads::Wheel { .. } | Reads::Turn { .. }, Asks::Pushed(by)) => {
            return Ok(by);
        }

        (Reads::Button(_) | Reads::Between { .. } | Reads::Way { .. }, Asks::LetGo) => {
            return Ok([0.0; 2]);
        }

        (Reads::Button(_), _) => ("a button", "press, release and tap are for"),
        (Reads::Between { .. } | Reads::Way { .. }, _) => ("leant", "stick is for"),

        (Reads::Push { .. } | Reads::Wheel { .. } | Reads::Turn { .. }, _) => {
            ("pushed", "push is for")
        }
    };

    Err(Refusal::AnotherActionThan {
        name: action.to_owned(),
        is,
        asks_for,
    })
}

impl Playing {
    pub fn begun(staged: Staged) -> Result<Self> {
        let project = Opened::around(&staged.scene);
        let saves = Saves::of_the_game_of(&staged.scene, project.as_ref(), &staged.folders.saves);
        let roots = Roots::of(&staged.scene, project.as_ref(), &staged.folders.sources);
        let scenario = staged.opens(&staged.scene, &saves, Brings::default())?;

        let mut playing = Self {
            staged,
            scenario,
            roots,
            saves,
            kept_before: Kept::default(),
            elapsed: Duration::ZERO,
            is_left: false,
            held: BTreeSet::new(),
            winds: None,
            went_wrong: WentWrong::default(),
        };

        playing.hears_what_went_wrong().ok();

        Ok(playing)
    }

    pub fn went_wrong(&self) -> WentWrong {
        Arc::clone(&self.went_wrong)
    }

    fn falls(&self, fell: Fell) -> Refusal {
        self.went_wrong.lock().get_or_insert(fell);

        Refusal::TheGameWentWrong
    }

    fn hears_what_went_wrong(&mut self) -> std::result::Result<(), Refusal> {
        let seconds = self.seconds();
        let world = &mut self.scenario.game.world;
        let faults = mem::take(&mut world.resource_mut::<Faults>().0);

        if let Some((_, error)) = faults.into_iter().next() {
            let text = world.resource::<Scripts>().text_of(error.file());
            let line = text.map_or_else(String::new, |text| line_at(&text, error.at()));

            return Err(self.falls(Fell::OfAScript {
                error,
                line,
                seconds,
            }));
        }

        self.scenario
            .what_went_wrong()
            .map_err(|error| self.falls(Fell::OfTheGame { error, seconds }))
    }

    fn goes_to(&mut self, scene: PathBuf, brings: Brings<'_>) -> Result<()> {
        let saves = self.saves.clone();
        let kept = brings
            .saved
            .as_ref()
            .map_or_else(|| brings.kept.clone(), Saved::kept_before);

        self.scenario = self.staged.opens(
            &scene,
            &saves,
            Brings {
                after: Some(&self.scenario.game),
                ..brings
            },
        )?;
        self.kept_before = kept;
        self.roots = Roots::of(
            &scene,
            Opened::around(&scene).as_ref(),
            &self.staged.folders.sources,
        );
        self.staged.scene = scene;
        self.held.clear();

        Ok(())
    }

    fn is_told_of_a_slot(&mut self, to: Entity, what: &str, slot: &Id) {
        self.scenario
            .game
            .world
            .resource_mut::<Told>()
            .0
            .push(Telling {
                to,
                what: what.to_owned(),
                with_it: Said::Text(slot.to_string()),
            });
    }

    fn saves_into(&mut self, slot: &Id, by: Entity) {
        let taken = self
            .roots
            .named(&self.staged.scene)
            .map(|scene| self.scenario.taken(&scene, &self.kept_before));

        if let Some(taken) = taken {
            self.saves.writes(slot, (taken, None), Some(by));
            self.saves.wait_for_all();
        }

        let is_saved = self
            .saves
            .take_how_it_went()
            .into_iter()
            .any(|went| went.slot == *slot && went.how.is_ok());

        self.is_told_of_a_slot(by, if is_saved { SAVED } else { NOT_SAVED }, slot);
    }

    fn saved_in(&self, slot: &Id) -> Result<(PathBuf, Saved)> {
        let world = &self.scenario.game.world;
        let saved = Saved::read(
            &self.saves.path(slot),
            self.scenario.game.registry(),
            world.resource(),
        )?;

        Ok((self.roots.found(&saved.scene)?, saved))
    }

    fn comes_back_to(&mut self, slot: &Id, by: Entity) -> Result<()> {
        match self.saved_in(slot) {
            Ok((scene, saved)) => self.goes_to(
                scene,
                Brings {
                    saved: Some(saved),
                    ..Brings::default()
                },
            ),

            Err(error) => {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "the game goes on as it is"
                );
                self.is_told_of_a_slot(by, NOT_LOADED, slot);

                Ok(())
            }
        }
    }

    fn grants(&mut self, wish: Wish) -> Result<()> {
        match wish {
            Wish::GoTo { scene } => {
                let kept = self.scenario.game.world.resource::<Kept>().clone();

                self.goes_to(
                    self.roots.found(&scene)?,
                    Brings {
                        kept,
                        ..Brings::default()
                    },
                )
            }

            Wish::StartOver => {
                let kept = self.kept_before.clone();

                self.goes_to(
                    self.staged.scene.clone(),
                    Brings {
                        kept,
                        ..Brings::default()
                    },
                )
            }

            Wish::Save { slot, by } => {
                self.saves_into(&slot, by);

                Ok(())
            }

            Wish::Load { slot, by } => self.comes_back_to(&slot, by),

            Wish::Leave => {
                self.is_left = true;

                Ok(())
            }

            Wish::FillTheScreen { fills } => {
                self.scenario
                    .game
                    .world
                    .insert_resource(FillsTheScreen(fills));

                Ok(())
            }

            Wish::OpenSettings => Ok(()),
        }
    }

    fn grants_what_is_wished(&mut self) -> std::result::Result<(), Refusal> {
        let wishes = mem::take(&mut self.scenario.game.world.resource_mut::<Wished>().0);

        for wish in wishes {
            if self.is_left {
                break;
            }

            let seconds = self.seconds();

            self.grants(wish)
                .map_err(|error| self.falls(Fell::OfTheGame { error, seconds }))?;
        }

        self.hears_what_went_wrong()
    }

    fn a_frame_passes(&mut self, most: Duration) -> std::result::Result<Duration, Refusal> {
        if self.is_left {
            return Err(Refusal::WasLeft);
        }

        let lasts = self
            .winds
            .as_ref()
            .and_then(|winds| winds.next_moment().checked_sub(self.elapsed))
            .map_or(most, |left| most.min(left));

        self.scenario.advance(lasts, &[]);
        self.elapsed += lasts;

        self.hears_what_went_wrong()?;
        self.grants_what_is_wished()?;
        self.goes_on_with_the_tape();

        Ok(lasts)
    }

    fn may_pass(&self, lasts: Duration) -> std::result::Result<(), Refusal> {
        if self.elapsed.saturating_add(lasts) > LONGEST_CASE {
            return Err(Refusal::PlaysTooLong {
                most: LONGEST_CASE.as_secs(),
            });
        }

        Ok(())
    }

    fn steps_pass(&mut self, steps: u32) -> std::result::Result<(), Refusal> {
        let mut left = STEP.saturating_mul(steps);

        self.may_pass(left)?;

        loop {
            left -= self.a_frame_passes(self.staged.frame.min(left))?;

            if left.is_zero() || self.is_left {
                return Ok(());
            }
        }
    }

    fn controls_do(&mut self, does: impl FnOnce(&mut laurus_input::Controls)) {
        does(&mut self.scenario.game.world.resource_mut::<Bound>().0);
    }

    fn actions(&self) -> String {
        let controls = &self.scenario.game.world.resource::<Bound>().0;
        let actions: BTreeSet<&str> = controls
            .contexts()
            .filter(|(context, _)| ![WINDOW, MAKING].contains(context))
            .flat_map(|(_, context)| context.actions())
            .collect();

        actions.into_iter().collect::<Vec<_>>().join(", ")
    }

    fn lets_go(&mut self) {
        for action in mem::take(&mut self.held) {
            self.controls_do(|controls| controls.holds_by_name(&action, [0.0; 2]));
        }
    }

    fn is_asked_as_on_the_tape(&mut self, moment: &Moment) {
        for (action, by) in &moment.holds {
            self.held.insert(action.clone());
            self.controls_do(|controls| controls.holds_by_name(action, *by));
        }

        for action in &moment.lets_go {
            self.held.remove(action);
            self.controls_do(|controls| controls.holds_by_name(action, [0.0; 2]));
        }

        for (action, by) in &moment.pushes {
            self.controls_do(|controls| controls.pushes_by_name(action, *by));
        }
    }

    fn goes_on_with_the_tape(&mut self) {
        let Some(mut winds) = self.winds.take() else {
            return;
        };

        while let Some(moment) = winds.moment_due_by(self.elapsed) {
            self.is_asked_as_on_the_tape(&moment);
        }

        if self.elapsed < winds.end() {
            self.winds = Some(winds);
        } else {
            self.lets_go();
        }
    }
}

impl Winding {
    fn at(&self, step: u32) -> Duration {
        self.began.saturating_add(STEP.saturating_mul(step))
    }

    fn end(&self) -> Duration {
        self.at(self.tape.steps)
    }

    fn next_moment(&self) -> Duration {
        self.tape
            .moments
            .first_key_value()
            .map_or_else(|| self.end(), |(step, _)| self.at(*step))
    }

    fn moment_due_by(&mut self, now: Duration) -> Option<Moment> {
        let step = *self.tape.moments.first_key_value()?.0;

        (self.at(step) <= now).then(|| self.tape.moments.remove(&step))?
    }
}

impl Plays for Playing {
    fn world(&mut self) -> &mut World {
        &mut self.scenario.game.world
    }

    fn seconds(&self) -> f64 {
        self.elapsed.as_secs_f64()
    }

    fn passes(&mut self, seconds: f64) -> std::result::Result<(), Refusal> {
        self.steps_pass(steps_in(seconds))
    }

    fn passes_a_frame_of(&mut self, seconds: f64) -> std::result::Result<f64, Refusal> {
        let all = STEP.saturating_mul(steps_in(seconds));
        let most = self.staged.frame.min(all);

        self.may_pass(most)?;

        let passed = self.a_frame_passes(most)?.as_secs_f64();
        let is_as_good_as_all = seconds - passed < STEP.as_secs_f64() / 2.0;

        Ok(if is_as_good_as_all { seconds } else { passed })
    }

    fn holds(&mut self, action: &str, asks: Asks) -> std::result::Result<(), Refusal> {
        let controls = &self.scenario.game.world.resource::<Bound>().0;

        let Some(reads) = controls.asks_by_name(action) else {
            return Err(Refusal::NoSuchAction {
                name: action.to_owned(),
                there_are: self.actions(),
            });
        };
        let by = asked_as(action, reads, asks)?;

        if matches!(asks, Asks::Pushed(_)) {
            self.controls_do(|controls| controls.pushes_by_name(action, by));

            return Ok(());
        }

        if by == [0.0; 2] {
            self.held.remove(action);
        } else {
            self.held.insert(action.to_owned());
        }

        self.controls_do(|controls| controls.holds_by_name(action, by));

        Ok(())
    }

    fn begins_tape(&mut self, tape: &str) -> std::result::Result<f64, Refusal> {
        let read = self
            .staged
            .beside_the_test
            .found(tape)
            .and_then(|path| Tape::read(&path));

        let tape = read.map_err(|error| {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "a tape cannot be played"
            );

            Refusal::NoTape {
                file: tape.to_owned(),
            }
        })?;
        let winds = Winding {
            tape,
            began: self.elapsed,
        };
        let lasts = winds.end() - winds.began;

        self.may_pass(lasts)?;
        self.lets_go();
        self.winds = Some(winds);
        self.goes_on_with_the_tape();

        Ok(lasts.as_secs_f64())
    }

    fn has_left(&self) -> bool {
        self.is_left
    }
}
