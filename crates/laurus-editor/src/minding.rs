use laurus_runtime::{Clause, Condition, Intent, Mind, States, Turn};
use laurus_scene::{Id, Written};

use crate::{
    document::{Document, Hand},
    graphing::{Fault, Misnamed, a_free_name, as_it_reads, called, fault_in, hung_from, put},
};

pub const MAKES_A_MIND: &str = "make a mind";
pub const MAKES_A_STATE: &str = "make a state";
pub const RENAMES_A_STATE: &str = "rename a state";
pub const CHANGES_A_STATE: &str = "change a state";
pub const MOVES_A_STATE: &str = "move a state";
pub const DELETES_A_STATE: &str = "delete a state";
pub const BEGINS_HERE: &str = "begin here";
pub const DRAWS_A_TURN: &str = "draw a turn";
pub const CHANGES_A_TURN: &str = "change a turn";
pub const DELETES_A_TURN: &str = "delete a turn";
pub const CHANGES_A_MIND: &str = "change a mind";
const MIND: &str = "mind";
const INTENT: &str = "intent";
const TURN: &str = "turn";
const WALKER: &str = "walker";
const FIRST_STATE: &str = "waits";
const TAKEN_AT_FIRST: &str = "done";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chart {
    pub of: Option<Id>,
    pub intents: Vec<(Id, Intent)>,
    pub turns: Vec<(Id, Turn)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Whose {
    Minded(Id),
    Walks(Id),
}

pub fn whose(document: &Document, foremost: Option<&Id>) -> Option<Whose> {
    let entities = &document.scene().entities;
    let has = |id: &Id, part: &str| {
        entities
            .get(id)
            .is_some_and(|written| written.parts.contains_key(part))
    };
    let foremost = foremost?;

    if has(foremost, MIND) {
        return Some(Whose::Minded(foremost.clone()));
    }

    let above = entities.get(foremost)?.parent.as_ref();

    if let Some(above) = above.filter(|above| has(above, MIND)) {
        return Some(Whose::Minded(above.clone()));
    }

    has(foremost, WALKER).then(|| Whose::Walks(foremost.clone()))
}

fn changed<T: laurus_scene::Part>(written: &mut Written, part: &str, changes: impl FnOnce(&mut T)) {
    if let Some(mut held) = written.part::<T>() {
        changes(&mut held);
        put(written, part, &held);
    }
}

impl Chart {
    pub fn of(document: &Document, mind: &Id) -> Self {
        let below = || {
            document
                .scene()
                .entities
                .iter()
                .filter(|(_, written)| written.parent.as_ref() == Some(mind))
        };
        let mut intents: Vec<(Id, Intent)> = below()
            .filter(|(_, written)| written.parts.contains_key(INTENT))
            .filter_map(|(id, written)| Some((id.clone(), written.part::<Intent>()?)))
            .collect();

        intents.sort_by(|(one_id, one), (other_id, other)| {
            (&one.name, one_id).cmp(&(&other.name, other_id))
        });

        Self {
            of: Some(mind.clone()),
            intents,
            turns: below()
                .filter(|(_, written)| written.parts.contains_key(TURN))
                .filter_map(|(id, written)| Some((id.clone(), written.part::<Turn>()?)))
                .collect(),
        }
    }

    pub fn states(&self) -> States {
        States::of(
            self.intents
                .iter()
                .map(|(_, intent)| intent.clone())
                .collect(),
            self.turns.iter().map(|(_, turn)| turn.clone()).collect(),
        )
    }

    pub fn intent(&self, id: &Id) -> Option<&Intent> {
        self.intents
            .iter()
            .find(|(of, _)| of == id)
            .map(|(_, intent)| intent)
    }

    pub fn named(&self, state: &str) -> Option<&Intent> {
        self.intents
            .iter()
            .map(|(_, intent)| intent)
            .find(|intent| intent.name == state)
    }

    pub fn turn(&self, id: &Id) -> Option<&Turn> {
        self.turns
            .iter()
            .find(|(of, _)| of == id)
            .map(|(_, turn)| turn)
    }

    pub fn entry(&self) -> Option<&Id> {
        self.intents
            .iter()
            .find(|(_, intent)| intent.begins)
            .or_else(|| self.intents.first())
            .map(|(id, _)| id)
    }

    pub fn heeds(&self) -> Vec<Clause> {
        self.turns
            .iter()
            .filter_map(|(_, turn)| Condition::read(&turn.when).ok())
            .flat_map(|condition| condition.clauses().to_vec())
            .collect()
    }

    pub fn may_name(&self, id: &Id, name: &str) -> Result<(), Misnamed> {
        let is_taken = self
            .intents
            .iter()
            .any(|(other, intent)| other != id && intent.name == name);

        if name.trim().is_empty() {
            Err(Misnamed::Nothing)
        } else if is_taken {
            Err(Misnamed::Taken)
        } else {
            Ok(())
        }
    }
}

pub fn makes_a_mind(document: &mut Document, walker: &Id) -> Option<Id> {
    let id = document.unused(&called(&[walker.as_str(), FIRST_STATE]))?;
    let intent = Intent {
        name: FIRST_STATE.to_owned(),
        begins: true,
        x: Some(0.0),
        y: Some(0.0),
        ..Intent::default()
    };

    document.edit(MAKES_A_MIND, None, |editing| {
        if let Some(written) = editing.entity(walker)
            && !written.parts.contains_key(MIND)
        {
            put(written, MIND, &Mind::default());
        }

        editing.put(&id, hung_from(walker, INTENT, &intent));
    });

    Some(id)
}

pub fn makes_a_state(document: &mut Document, chart: &Chart, at: [f32; 2]) -> Option<Id> {
    let mind = chart.of.as_ref()?;
    let name = a_free_name(|name| chart.named(name).is_none());

    let id = document.unused(&called(&[mind.as_str(), &name]))?;
    let intent = Intent {
        name,
        x: Some(at[0].round()),
        y: Some(at[1].round()),
        ..Intent::default()
    };

    document.edit(MAKES_A_STATE, None, |editing| {
        editing.put(&id, hung_from(mind, INTENT, &intent));
    });

    Some(id)
}

pub fn renames_a_state(
    document: &mut Document,
    chart: &Chart,
    id: &Id,
    name: &str,
    hand: Hand,
) -> Result<(), Misnamed> {
    chart.may_name(id, name)?;

    let (Some(mind), Some(intent)) = (&chart.of, chart.intent(id)) else {
        return Ok(());
    };
    let was = &intent.name;

    document.edit(RENAMES_A_STATE, Some(hand), |editing| {
        if let Some(written) = editing.entity(id) {
            changed::<Intent>(written, INTENT, |intent| {
                name.clone_into(&mut intent.name);
            });
        }

        if was.is_empty() {
            return;
        }

        for (of, _) in chart
            .intents
            .iter()
            .filter(|(_, intent)| intent.then == *was)
        {
            if let Some(written) = editing.entity(of) {
                changed::<Intent>(written, INTENT, |intent| name.clone_into(&mut intent.then));
            }
        }

        for (of, turn) in &chart.turns {
            if turn.from != *was && turn.to != *was {
                continue;
            }

            if let Some(written) = editing.entity(of) {
                changed::<Turn>(written, TURN, |turn| {
                    for state in [&mut turn.from, &mut turn.to] {
                        if state == was {
                            name.clone_into(state);
                        }
                    }
                });
            }
        }

        if let Some(written) = editing.entity(mind)
            && written
                .part::<Mind>()
                .is_some_and(|mind| mind.state == *was)
        {
            changed::<Mind>(written, MIND, |mind| name.clone_into(&mut mind.state));
        }
    });

    Ok(())
}

pub fn changes_a_state(
    document: &mut Document,
    id: &Id,
    hand: Hand,
    named: &'static str,
    changes: impl FnOnce(&mut Intent),
) {
    document.edit(named, Some(hand), |editing| {
        if let Some(written) = editing.entity(id) {
            changed::<Intent>(written, INTENT, changes);
        }
    });
}

pub fn changes_a_mind(
    document: &mut Document,
    id: &Id,
    hand: Hand,
    changes: impl FnOnce(&mut Mind),
) {
    document.edit(CHANGES_A_MIND, Some(hand), |editing| {
        if let Some(written) = editing.entity(id) {
            changed::<Mind>(written, MIND, changes);
        }
    });
}

pub fn moves_a_state(document: &mut Document, id: &Id, at: [f32; 2], hand: Hand) {
    changes_a_state(document, id, hand, MOVES_A_STATE, |intent| {
        intent.x = Some(at[0].round());
        intent.y = Some(at[1].round());
    });
}

pub fn deletes_a_state(document: &mut Document, chart: &Chart, id: &Id) {
    let Some(name) = chart.intent(id).map(|intent| intent.name.as_str()) else {
        return;
    };

    document.edit(DELETES_A_STATE, None, |editing| {
        editing.take(id);

        if name.is_empty() {
            return;
        }

        for (of, turn) in &chart.turns {
            if turn.from == name || turn.to == name {
                editing.take(of);
            }
        }

        for (of, intent) in &chart.intents {
            if of != id
                && intent.then == name
                && let Some(written) = editing.entity(of)
            {
                changed::<Intent>(written, INTENT, |intent| intent.then.clear());
            }
        }
    });
}

pub fn begins_with(document: &mut Document, chart: &Chart, id: &Id) {
    document.edit(BEGINS_HERE, None, |editing| {
        for (other, intent) in &chart.intents {
            if intent.begins != (other == id)
                && let Some(written) = editing.entity(other)
            {
                changed::<Intent>(written, INTENT, |intent| intent.begins = other == id);
            }
        }
    });
}

pub fn draws_a_turn(document: &mut Document, chart: &Chart, from: &str, to: &str) -> Option<Id> {
    let mind = chart.of.as_ref()?;
    let leaves = if from.is_empty() { "any" } else { from };

    let id = document.unused(&called(&[mind.as_str(), leaves, "to", to]))?;
    let turn = Turn {
        from: from.to_owned(),
        to: to.to_owned(),
        when: TAKEN_AT_FIRST.to_owned(),
        ..Turn::default()
    };

    document.edit(DRAWS_A_TURN, None, |editing| {
        editing.put(&id, hung_from(mind, TURN, &turn));
    });

    Some(id)
}

pub fn changes_a_turn(
    document: &mut Document,
    id: &Id,
    hand: Hand,
    changes: impl FnOnce(&mut Turn),
) {
    document.edit(CHANGES_A_TURN, Some(hand), |editing| {
        if let Some(written) = editing.entity(id) {
            changed::<Turn>(written, TURN, changes);
        }
    });
}

pub fn sets_a_condition(
    document: &mut Document,
    id: &Id,
    typed: &str,
    hand: Hand,
) -> Result<(), Fault> {
    if let Some(fault) = fault_in(typed) {
        return Err(fault);
    }

    let read = as_it_reads(typed);

    changes_a_turn(document, id, hand, |turn| turn.when = read);

    Ok(())
}

#[cfg(test)]
mod tests;
