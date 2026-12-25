use std::{collections::BTreeSet, sync::Arc, time::Duration};

use laurus_audio::{Desk, Ears};
use laurus_core::is_one_file;
use laurus_script::{Halt, Onward, Scripts, Standstill};

use super::Stage;
use crate::{
    attending::{Attending, with_the_clock_held},
    game::Goes,
    music,
};

impl Stage {
    pub fn halts_at(&mut self, halts: Vec<Halt>) {
        if self.halts == halts {
            return;
        }

        self.halts = halts;

        if self.plays_an_edited_scene() && !self.looks_back() {
            self.heeds_the_marks();
        }
    }

    pub fn halts(&self) -> &[Halt] {
        &self.halts
    }

    fn plays_an_edited_scene(&self) -> bool {
        self.edited
            .as_ref()
            .is_some_and(|edited| edited.set_aside.is_some())
    }

    pub(super) fn heeds_the_marks(&mut self) {
        if self.attending.is_none() {
            if self.halts.is_empty() {
                return;
            }

            self.attending = match Attending::begin() {
                Ok(attending) => Some(attending),

                Err(error) => {
                    tracing::error!(
                        error = &error as &dyn std::error::Error,
                        "the game is played without stopping at what is marked"
                    );

                    None
                }
            };
        }

        if let Some(attending) = &self.attending {
            attending.halts_at(&mut self.game.world, &self.halts);
        }
    }

    pub(super) fn forgets_the_marks_in(&mut self, written_again: &BTreeSet<String>) {
        let before = self.halts.len();

        self.halts.retain(|halt| {
            !written_again
                .iter()
                .any(|written| is_one_file(written, &halt.file))
        });

        if self.halts.len() < before {
            self.heeds_the_marks();
        }
    }

    pub fn halts_in_vain(&self) -> Vec<(Halt, String)> {
        self.game
            .world
            .get_resource::<Scripts>()
            .map(Scripts::halts_in_vain)
            .unwrap_or_default()
    }

    pub fn text_played_of(&self, file: &str) -> Option<Arc<str>> {
        self.game
            .world
            .get_resource::<Scripts>()
            .filter(|_| self.plays_an_edited_scene())?
            .text_of(file)
    }

    pub fn stands_still(&self) -> Option<&Standstill> {
        self.attending.as_ref().and_then(Attending::stands)
    }

    pub fn goes_on(&mut self, onward: Onward) {
        self.comes_back_from_its_run();

        if self.stands_still().is_none() {
            return;
        }

        if !matches!(
            onward,
            Onward::RunsOn | Onward::ToTheNextLine | Onward::IntoACall | Onward::OutOfTheCall
        ) {
            self.is_changed_from_outside();
        }

        let runs_on = onward == Onward::RunsOn;

        if let Some(attending) = &mut self.attending {
            attending.goes_on(&mut self.game, onward);
        }

        if runs_on {
            self.notes_where_it_stopped();
        }

        self.has_stepped();
    }

    pub(super) fn steps(&mut self, goes: Goes) {
        match &mut self.attending {
            Some(attending) if !self.halts.is_empty() => attending.steps(&mut self.game, goes),
            _ => self.game.goes(goes),
        }
    }

    pub(super) fn lets_go_what_is_written_again(&mut self) {
        let Some(attending) = &mut self.attending else {
            return;
        };

        if attending
            .stands()
            .is_some_and(|stands| self.scripts.has_rewritten_any_of(&stands.made_of))
        {
            attending.ends_its_stand(&mut self.game, Onward::RunsOn);
        }
    }

    pub fn gives_up_where_it_stands(&mut self) {
        self.comes_back_from_its_run();

        if let Some(attending) = &mut self.attending {
            attending.ends_its_stand(&mut self.game, Onward::GivenUp);
        }
    }

    pub(super) fn holds_its_sounds(
        &mut self,
        mut desk: Option<&mut Desk>,
        (ears, volume): (&Ears, f32),
    ) {
        let Self {
            game,
            films,
            sounds,
            music,
            ..
        } = self;

        films.fall_silent(desk.as_deref_mut());
        with_the_clock_held(&mut game.world, |world| {
            sounds.is_also_voiced_by(films.says(world, desk.as_deref()));
            sounds.hear(
                world,
                desk.as_deref_mut(),
                (ears, volume),
                &[],
                Duration::ZERO,
            );
            music.hears(
                world,
                sounds,
                desk,
                music::Heard {
                    volume,
                    passed: Duration::ZERO,
                    is_held: true,
                },
            );
        });
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        self.gives_up_where_it_stands();
    }
}
