use rtrb::Producer;

use crate::{
    desk::Finished,
    giving_way::{Group, MOST_GROUPS, Slope, of_group},
    kernel::Kernel,
    meter::When,
    mixer::Block,
    score::{Course, Performed},
    speakers::Speakers,
    treating::Treating,
};

pub const MOST_SCORES: usize = 4;

pub struct Stand {
    scores: [Option<Box<Performed>>; MOST_SCORES],
    leads: Option<usize>,
    waits: Option<usize>,
}

impl Stand {
    pub const fn new() -> Self {
        Self {
            scores: [const { None }; MOST_SCORES],
            leads: None,
            waits: None,
        }
    }

    fn at(&mut self, which: Option<usize>) -> Option<&mut Performed> {
        self.scores[which?].as_deref_mut()
    }

    fn of(&mut self, turn: u32) -> Option<&mut Performed> {
        self.scores
            .iter_mut()
            .flatten()
            .map(Box::as_mut)
            .find(|score| score.turn == turn)
    }

    pub fn takes(&mut self, performed: Box<Performed>) {
        let waited = self.waits.take();

        if let Some(waited) = self.at(waited) {
            waited.course = Course::IsOver;
        }

        if let Some(free) = self.scores.iter().position(Option::is_none) {
            self.scores[free] = Some(performed);
            self.waits = Some(free);
        }
    }

    pub fn layers(&mut self, turn: u32, layer: usize, wanted: f32, over: f32) {
        let Some(score) = self.of(turn) else {
            return;
        };
        let has_begun = score.course != Course::Waits;

        match score.strand(layer) {
            Some(strand) if has_begun => strand.is_wanted(wanted, over),
            Some(strand) => strand.stands_at(wanted),
            None => {}
        }
    }

    pub fn is_heard_as(&mut self, turn: u32, gain: f32, rests: bool) {
        if let Some(score) = self.of(turn) {
            score.is_heard_as(gain, rests);
        }
    }

    pub fn stops(&mut self, turn: u32, over: f32) {
        let has_that_turn =
            |score: Option<&mut Performed>| score.is_some_and(|score| score.turn == turn);

        if has_that_turn(self.at(self.leads)) {
            self.leads = None;
        }

        if has_that_turn(self.at(self.waits)) {
            self.waits = None;
        }

        if let Some(score) = self.of(turn) {
            match score.course {
                Course::Waits => score.course = Course::IsOver,
                Course::Sounds | Course::IsOver => score.leaves(over),
            }
        }
    }

    fn changes_after(&mut self) -> Option<usize> {
        let waits = self.at(self.waits)?;
        let when = waits.enters.when;

        if !waits.is_ready() {
            return None;
        }

        let Some(leads) = self.at(self.leads).filter(|leads| !leads.is_at_rest()) else {
            return Some(0);
        };

        if when == When::AtOnce {
            return Some(0);
        }

        usize::try_from(leads.mixed_until(when))
            .ok()
            .filter(|after| *after <= Block::FRAMES)
    }

    pub fn mixed(
        &mut self,
        kernel: &Kernel,
        (speakers, sinks, treating): (&Speakers, &[Slope; MOST_GROUPS], &Treating),
        into: &mut Block,
    ) {
        if self.scores.iter().all(Option::is_none) {
            return;
        }

        let changes_after = self.changes_after();
        let until = changes_after.unwrap_or(Block::FRAMES);

        for score in self.scores.iter_mut().flatten() {
            let within = (of_group(sinks, score.group), treating.of_group(score.group));

            score.plays(kernel, (speakers, within), &mut into.frames[..until]);
        }

        if changes_after.is_some() {
            self.changes();

            for score in self.scores.iter_mut().flatten() {
                let within = (
                    of_group(sinks, score.group).after(until),
                    treating.of_group(score.group),
                );

                score.plays(kernel, (speakers, within), &mut into.frames[until..]);
            }
        }

        if self
            .at(self.leads)
            .is_some_and(|leads| leads.has_come_to_its_end())
        {
            self.leads = None;
        }
    }

    fn changes(&mut self) {
        let (left, begins) = (self.leads, self.waits.take());
        let over = self.at(begins).map_or(0.0, |begins| begins.enters.over);

        let before = self.at(left).map(|leads| {
            leads.leaves(over);
            leads.place_after(0)
        });

        if let Some(begins) = self.at(begins) {
            begins.begins(before);
        }

        self.leads = begins;
    }

    pub fn has_read_enough(&self) -> bool {
        self.scores.iter().flatten().all(|score| score.is_ready())
    }

    #[cfg(test)]
    pub fn is_a_second_ahead(&self) -> bool {
        self.scores
            .iter()
            .flatten()
            .all(|score| score.is_a_second_ahead())
    }

    pub fn leads(&mut self) -> Option<(u32, f64)> {
        self.at(self.leads)
            .map(|leads| (leads.turn, leads.seconds()))
    }

    pub fn well_heard(&mut self) -> Option<Group> {
        self.at(self.leads)
            .filter(|leads| leads.is_well_heard())
            .and_then(|leads| leads.group)
    }

    pub fn gives_back(&mut self, finished: &mut Producer<Finished>) {
        for held in &mut self.scores {
            let is_over = held
                .as_ref()
                .is_some_and(|score| score.course == Course::IsOver);

            if is_over
                && !finished.is_full()
                && let Some(score) = held.take()
            {
                finished.push(Finished::Score(score)).ok();
            }
        }
    }
}

#[cfg(test)]
mod tests;
