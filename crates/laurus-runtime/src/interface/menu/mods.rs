use std::collections::BTreeMap;

use bevy_ecs::entity::Entity;
use laurus_interface::{Given, Number, Speech};
use laurus_scene::Met;

use super::{
    BLUE, Does, INK, LONGEST_NAME_OF_AN_ACTION, Layout, SECONDARY, SELECTED, TYPE, WARNING, limited,
};
use crate::{
    mods::{Goes, LeftOut, ModsOfAGame, ModsPlayed, Named, Note, OthersThan},
    speech::engine::EngineWords,
};

pub(super) const TITLE: EngineWords = EngineWords::by("engine.mods.title");
pub(super) const BEGIN_ANEW: EngineWords = EngineWords::by("engine.mods.begin-anew");
const BY: EngineWords = EngineWords::by("engine.mods.by");
const EARLIER: EngineWords = EngineWords::by("engine.mods.earlier");
const LATER: EngineWords = EngineWords::by("engine.mods.later");
const HOLDS_WHEN_BEGUN_ANEW: EngineWords = EngineWords::by("engine.mods.holds-when-begun-anew");
const DID_NOT_OPEN: EngineWords = EngineWords::by("engine.mods.did-not-open");
const LOAD: EngineWords = EngineWords::by("engine.mods.load");
const ARE_MISSING: EngineWords = EngineWords::by("engine.mods.are-missing");
const ARE_NEW: EngineWords = EngineWords::by("engine.mods.are-new");
const AND_MORE: EngineWords = EngineWords::by("engine.mods.and-more");
const UNREADABLE: EngineWords = EngineWords::by("engine.mods.unreadable");
const FOR_ANOTHER_GAME: EngineWords = EngineWords::by("engine.mods.for-another-game");
const FOR_RELEASES_FROM: EngineWords = EngineWords::by("engine.mods.for-releases-from");
const FOR_RELEASES_UP_TO: EngineWords = EngineWords::by("engine.mods.for-releases-up-to");
const FOR_RELEASES_BETWEEN: EngineWords = EngineWords::by("engine.mods.for-releases-between");
const TURNED_ON_AS: EngineWords = EngineWords::by("engine.mods.turned-on-as");
const NEEDS: EngineWords = EngineWords::by("engine.mods.needs");
const CANNOT_BE_WITH: EngineWords = EngineWords::by("engine.mods.cannot-be-with");
const LEFT_OUT: EngineWords = EngineWords::by("engine.mods.left-out");
const ALSO_BROUGHT_BY: EngineWords = EngineWords::by("engine.mods.also-brought-by");
const ALSO_CHANGED_BY: EngineWords = EngineWords::by("engine.mods.also-changed-by");
const TAKEN_AWAY_BY: EngineWords = EngineWords::by("engine.mods.taken-away-by");
const NOT_THERE: EngineWords = EngineWords::by("engine.mods.not-there");
const NOT_AS_WRITTEN: EngineWords = EngineWords::by("engine.mods.not-as-written");
const FILE_NOT_CHANGED: EngineWords = EngineWords::by("engine.mods.file-not-changed");
const CODE_LEFT_OUT: EngineWords = EngineWords::by("engine.mods.code-left-out");
const PROJECT_LEFT_OUT: EngineWords = EngineWords::by("engine.mods.project-left-out");

const MOST_SAID_OF_ONE: usize = 6;
const MOST_NAMED: usize = 16;
const WIDE_OF_A_SWITCH: f32 = 130.0;
const WIDE_OF_A_MOVE: f32 = 150.0;
const HIGH_OF_THE_LAST: f32 = 64.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Line {
    pub title: String,
    pub by: Option<String>,
    pub is_on: bool,
    pub amiss: Vec<String>,
}

fn with(words: EngineWords, speech: &Speech, given: &[(&str, &str)]) -> String {
    let given: BTreeMap<String, Given> = given
        .iter()
        .map(|(key, said)| ((*key).to_owned(), Given::Text((*said).to_owned())))
        .collect();

    words.said_with(speech, &given)
}

fn and_more(count: usize, speech: &Speech) -> String {
    let count = Number {
        is: count as f64,
        decimals: Some(0),
    };

    AND_MORE.said_with(speech, &[("count".to_owned(), Given::Number(count))].into())
}

fn why_left_out(left_out: &LeftOut, speech: &Speech) -> String {
    match left_out {
        LeftOut::Unreadable => UNREADABLE.said_by(speech),
        LeftOut::ForAnotherGame { game } => with(FOR_ANOTHER_GAME, speech, &[("game", game)]),

        LeftOut::ForOtherReleases { lowest, highest } => {
            let text = |release: &Option<_>| release.as_ref().map(ToString::to_string);

            match (text(lowest), text(highest)) {
                (Some(lowest), Some(highest)) => with(
                    FOR_RELEASES_BETWEEN,
                    speech,
                    &[("lowest", &lowest), ("highest", &highest)],
                ),
                (Some(lowest), None) => with(FOR_RELEASES_FROM, speech, &[("lowest", &lowest)]),

                (None, highest) => with(
                    FOR_RELEASES_UP_TO,
                    speech,
                    &[("highest", &highest.unwrap_or_default())],
                ),
            }
        }

        LeftOut::TurnedOnAs { release } => with(TURNED_ON_AS, speech, &[("release", release)]),
        LeftOut::Lacks { needs } => with(NEEDS, speech, &[("other", needs)]),
        LeftOut::CannotBeWith { other } => with(CANNOT_BE_WITH, speech, &[("other", other)]),
        LeftOut::KeptTheGameFromOpening => LEFT_OUT.said_by(speech),
    }
}

fn what_is_amiss(note: &Note, speech: &Speech) -> String {
    match note {
        Note::AlsoBroughtBy { file, other } => {
            with(ALSO_BROUGHT_BY, speech, &[("file", file), ("other", other)])
        }

        Note::Met { file, met } => match met {
            Met::ByBoth { at, earlier } => with(
                ALSO_CHANGED_BY,
                speech,
                &[("at", at), ("file", file), ("other", earlier)],
            ),
            Met::NotThere {
                at,
                taken_by: Some(other),
            } => with(
                TAKEN_AWAY_BY,
                speech,
                &[("at", at), ("file", file), ("other", other)],
            ),

            Met::NotThere { at, taken_by: None } => {
                with(NOT_THERE, speech, &[("at", at), ("file", file)])
            }

            Met::AlreadyThere { at }
            | Met::MakesNoSense { at }
            | Met::OfAnotherVersion { at, .. } => {
                with(NOT_AS_WRITTEN, speech, &[("at", at), ("file", file)])
            }
        },

        Note::ChangesUnread { file }
        | Note::NothingToChange { file }
        | Note::CannotBeChanged { file } => with(FILE_NOT_CHANGED, speech, &[("file", file)]),

        Note::BringsCodeForTheCard => CODE_LEFT_OUT.said_by(speech),
        Note::BringsAProject => PROJECT_LEFT_OUT.said_by(speech),
    }
}

pub(super) fn lines(mods: &ModsOfAGame, played: &ModsPlayed, speech: &Speech) -> Vec<Line> {
    mods.rows()
        .iter()
        .map(|row| {
            let notes = mods.notes_of(row, played);
            let mut amiss: Vec<String> = row
                .left_out
                .iter()
                .map(|left_out| why_left_out(left_out, speech))
                .chain(
                    notes
                        .iter()
                        .take(MOST_SAID_OF_ONE)
                        .map(|note| what_is_amiss(note, speech)),
                )
                .collect();

            if notes.len() > MOST_SAID_OF_ONE {
                amiss.push(and_more(notes.len() - MOST_SAID_OF_ONE, speech));
            }

            Line {
                title: row.found.named.to_string(),
                by: row
                    .found
                    .by
                    .as_ref()
                    .map(|by| with(BY, speech, &[("who", by)])),
                is_on: row.is_on,
                amiss,
            }
        })
        .collect()
}

fn names_of(some: &[Named], speech: &Speech) -> Vec<String> {
    some.iter()
        .take(MOST_NAMED)
        .map(ToString::to_string)
        .chain((some.len() > MOST_NAMED).then(|| and_more(some.len() - MOST_NAMED, speech)))
        .collect()
}

pub(super) fn differs(others: &OthersThan, speech: &Speech) -> Vec<(String, Vec<String>)> {
    [(ARE_MISSING, &others.missing), (ARE_NEW, &others.new)]
        .into_iter()
        .filter(|(_, some)| !some.is_empty())
        .map(|(says, some)| (says.said_by(speech), names_of(some, speech)))
        .collect()
}

impl Layout {
    pub(super) fn mods(&mut self, list: Entity, mods: &ModsOfAGame, played: &ModsPlayed) {
        let speech = self.speech.clone();
        let lines = lines(mods, played, &speech);
        let last = lines.len().saturating_sub(1);

        if mods.has_failed() {
            let failed = self.said_in_full(list, &DID_NOT_OPEN.said_by(&speech), WARNING);

            self.speaks_up(failed);
        }

        for (index, line) in lines.iter().enumerate() {
            let row = self.raised_row(list);
            let title = limited(&line.title, LONGEST_NAME_OF_AN_ACTION);

            self.text(row, &title, TYPE, INK, None);

            let switch = self.button(
                row,
                &super::said_of_a_switch(line.is_on).said_by(&speech),
                Some(WIDE_OF_A_SWITCH),
                Does::TurnMod(index),
            );

            self.calls(switch, &line.title);

            if line.is_on {
                self.highlight(switch, SELECTED, INK);
            }

            for (says, goes, can) in [
                (EARLIER, Goes::Earlier, index > 0),
                (LATER, Goes::Later, index < last),
            ] {
                if can {
                    let button = self.button(
                        row,
                        &says.said_by(&speech),
                        Some(WIDE_OF_A_MOVE),
                        Does::MoveMod(index, goes),
                    );

                    self.calls(button, &line.title);
                } else {
                    self.text(row, "", TYPE, INK, Some(WIDE_OF_A_MOVE));
                }
            }

            if let Some(by) = &line.by {
                self.said_in_full(list, by, SECONDARY);
            }

            for amiss in &line.amiss {
                self.said_in_full(list, amiss, WARNING);
            }
        }

        if !mods.are_as_played(played) {
            let waits = self.said_in_full(list, &HOLDS_WHEN_BEGUN_ANEW.said_by(&speech), BLUE);

            self.speaks_up(waits);
        }

        let row = self.row(list, HIGH_OF_THE_LAST);

        self.button(row, &BEGIN_ANEW.said_by(&speech), None, Does::BeginAnew);
    }

    pub(super) fn others(&mut self, list: Entity, others: &OthersThan) {
        let speech = self.speech.clone();

        for (says, named) in differs(others, &speech) {
            let says = self.said_in_full(list, &says, INK);

            self.speaks_up(says);

            for name in named {
                let name = self.said_in_full(list, &name, WARNING);

                self.speaks_up(name);
            }
        }

        let row = self.raised_row(list);

        self.button(row, &LOAD.said_by(&speech), None, Does::LoadAllTheSame);
    }
}

#[cfg(test)]
mod tests;
