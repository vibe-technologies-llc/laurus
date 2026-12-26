use laurus_runtime::{Cue, Sound, is_a_voice};
use laurus_scene::{Id, Model, Part, Written};

use super::{Bar, Played, found, name_of};
use crate::document::Document;

const SECONDS_THAT_ARE_NONE: f64 = 0.02;

#[derive(Clone, Debug, PartialEq)]
pub struct Rings {
    pub past: f64,
    pub until: f64,
    pub runs_into: Option<String>,
}

pub(super) struct Spoken {
    speaker: Id,
    cue: Id,
    named: String,
    begins: f64,
    past: f64,
    until: f64,
}

fn speaker_of(document: &Document, of: &Id, said_by: &str) -> Id {
    if let Some((speaker, _)) = found(document, of, said_by) {
        return speaker;
    }

    let entities = &document.scene().entities;
    let mut above = Some(of);

    while let Some(id) = above {
        let Some(written) = entities.get(id) else {
            break;
        };

        if written.parts.contains_key(Model::NAME) {
            return id.clone();
        }

        above = written.parent.as_ref();
    }

    of.clone()
}

impl Spoken {
    pub(super) fn of(
        document: &Document,
        (cue_id, written): (&Id, &Written),
        (of, plays): (&Id, &Played),
        (cue, lasts): (&Cue, f64),
    ) -> Option<Self> {
        let sound = document.scene().entities.get(of)?.part::<Sound>()?;

        if sound.loops {
            return None;
        }

        let (named_lasts, heard_lasts) = plays.lasts_as_named_and_as_heard()?;

        let is_told_in_languages = (heard_lasts - named_lasts).abs() > SECONDS_THAT_ARE_NONE;

        let group = document.sound_groups().of_the_five(&sound.group);

        if !is_told_in_languages && !is_a_voice(group, &sound.said_by) {
            return None;
        }

        let heard_over = cue.begins + heard_lasts;
        let cue_over = cue.begins + cue.lasts.unwrap_or(named_lasts);

        let is_cut_by_the_cue = cue
            .lasts
            .is_some_and(|said| said < named_lasts - SECONDS_THAT_ARE_NONE);
        let is_cut_by_the_cutscene =
            !cue.goes_on && cue.begins + named_lasts > lasts + SECONDS_THAT_ARE_NONE;

        let (past, until) = if is_cut_by_the_cue {
            (0.0, heard_over.min(cue_over))
        } else if is_cut_by_the_cutscene {
            (0.0, heard_over.min(lasts))
        } else {
            ((heard_over - cue_over).max(0.0), heard_over)
        };

        Some(Self {
            speaker: speaker_of(document, of, &sound.said_by),
            cue: cue_id.clone(),
            named: name_of(cue_id, written),
            begins: cue.begins,
            past,
            until,
        })
    }

    fn comes_after(&self, other: &Self) -> bool {
        (self.begins, &self.cue) > (other.begins, &other.cue)
    }
}

pub(super) fn marks<'a>(bars: impl Iterator<Item = &'a mut Bar>, spoken: &[Spoken]) {
    for bar in bars {
        let Some(line) = spoken.iter().find(|line| line.cue == bar.id) else {
            continue;
        };

        let next = spoken
            .iter()
            .filter(|other| other.speaker == line.speaker && other.comes_after(line))
            .min_by(|one, other| {
                one.begins
                    .total_cmp(&other.begins)
                    .then_with(|| one.cue.cmp(&other.cue))
            });
        let runs_into = next
            .filter(|next| line.until > next.begins + SECONDS_THAT_ARE_NONE)
            .map(|next| next.named.clone());

        let rings_past = line.past > SECONDS_THAT_ARE_NONE;

        if rings_past || runs_into.is_some() {
            bar.rings = Some(Rings {
                past: line.past,
                until: line.until,
                runs_into,
            });
        }
    }
}
