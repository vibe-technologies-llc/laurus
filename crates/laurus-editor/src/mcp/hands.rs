use std::{collections::BTreeMap, time::Duration};

use laurus_runtime::{Tape, TapeMoment};
use laurus_scene::Id;
use laurus_script::Asks;

use super::{
    given::{Given, Kind, Takes, id_of},
    refusal::{Refusal, Result},
};

pub const MOST_HANDS: usize = 256;
pub const LONGEST_PLAYED: f64 = 120.0;
const AT: &str = "at";
const PRESS: &str = "press";
const STICK: &str = "stick";
const PUSH: &str = "push";
const RELEASE: &str = "release";
const BUTTON: &str = "button";
const BY: &str = "by";
const FOR: &str = "for";
const DOES: [&str; 5] = [PRESS, STICK, PUSH, RELEASE, BUTTON];
const PRESSED: [f32; 2] = [1.0, 0.0];
const STEPS_OF_A_TAP: u32 = 1;

const SECONDS_FROM_THE_BEGINNING: Kind = Kind::Number {
    least: 0.0,
    most: LONGEST_PLAYED,
};

pub const HAND: &[Takes] = &[
    Takes::needed(
        AT,
        SECONDS_FROM_THE_BEGINNING,
        "Seconds from the beginning.",
    ),
    Takes::may(
        PRESS,
        Kind::Text,
        "A button action, tapped unless for is said.",
    ),
    Takes::may(
        STICK,
        Kind::Text,
        "An action leant by by, until another or release.",
    ),
    Takes::may(
        PUSH,
        Kind::Text,
        "A look, pointer or wheel action, moved once by by.",
    ),
    Takes::may(RELEASE, Kind::Text, "An action let go."),
    Takes::may(
        BUTTON,
        Kind::Text,
        "The id of a button of the game's interface, chosen.",
    ),
    Takes::may(
        BY,
        Kind::Two,
        "Across and along: -1 to 1 for a stick; degrees or notches for a push.",
    ),
    Takes::may(
        FOR,
        SECONDS_FROM_THE_BEGINNING,
        "Seconds a press or a stick is held.",
    ),
];

#[derive(Debug, PartialEq)]
pub struct Asked {
    pub step: u32,
    pub name: String,
    pub asks: Asks,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Chooses {
    pub step: u32,
    pub id: Id,
}

#[derive(Debug, Default, PartialEq)]
pub struct Hands {
    pub tape: Tape,
    pub asked: Vec<Asked>,
    pub chooses: Vec<Chooses>,
}

enum Does<'a> {
    Acts(&'a str, Asks),
    Chooses(Id),
}

struct Hand<'a> {
    step: u32,
    held: Option<u32>,
    does: Does<'a>,
}

pub fn step_of(seconds: f64) -> u32 {
    Tape::steps_in(Duration::from_secs_f64(seconds))
}

fn leant(by: [f64; 2]) -> [f32; 2] {
    by.map(|by| (by as f32).clamp(-1.0, 1.0))
}

fn hand<'a>(given: &Given<'a>, argument: &str, total: u32) -> Result<Hand<'a>> {
    let mut does = DOES.into_iter().filter(|does| given.has(does));

    let (Some(one), None) = (does.next(), does.next()) else {
        return Err(Refusal::HandNotOneThing {
            argument: argument.to_owned(),
        });
    };

    let moves = one == STICK || one == PUSH;
    let lasts = one == PRESS || one == STICK;

    for (field, is_taken, with) in [(BY, moves, "stick or push"), (FOR, lasts, "press or stick")] {
        if given.has(field) && !is_taken {
            return Err(Refusal::TakenOnlyWith {
                argument: format!("{argument}.{field}"),
                with,
            });
        }
    }

    let step = given.number(AT).map_or(0, step_of);

    if step >= total {
        return Err(Refusal::AfterThePlay {
            argument: format!("{argument}.{AT}"),
        });
    }

    let by = || {
        given.two(BY).ok_or_else(|| Refusal::NoArgument {
            argument: format!("{argument}.{BY}"),
            says: "Where to, as two numbers.",
        })
    };
    let name = given.text(one)?;

    let does = match one {
        PRESS => Does::Acts(name, Asks::Pressed),
        STICK => Does::Acts(name, Asks::Leant(leant(by()?))),
        PUSH => Does::Acts(name, Asks::Pushed(by()?.map(|by| by as f32))),
        RELEASE => Does::Acts(name, Asks::LetGo),
        _ => Does::Chooses(id_of(name)?),
    };
    let held = given.number(FOR).map(|seconds| step_of(seconds).max(1));

    Ok(Hand {
        step,
        held: held.or((one == PRESS).then_some(STEPS_OF_A_TAP)),
        does,
    })
}

#[derive(Default)]
struct Winding {
    moments: BTreeMap<u32, TapeMoment>,
    lets_go_at: BTreeMap<String, u32>,
}

impl Winding {
    fn moment(&mut self, step: u32) -> &mut TapeMoment {
        self.moments.entry(step).or_default()
    }

    fn takes_over(&mut self, action: &str, step: u32) {
        let Some(at) = self.lets_go_at.remove(action).filter(|at| *at >= step) else {
            return;
        };

        self.moment(at).lets_go.remove(action);
    }

    fn holds(&mut self, action: &str, by: [f32; 2], (step, held): (u32, Option<u32>), total: u32) {
        self.takes_over(action, step);

        let moment = self.moment(step);

        moment.lets_go.remove(action);
        moment.holds.insert(action.to_owned(), by);

        if let Some(at) = held
            .map(|held| step.saturating_add(held))
            .filter(|at| *at < total)
        {
            self.moment(at).lets_go.insert(action.to_owned());
            self.lets_go_at.insert(action.to_owned(), at);
        }
    }

    fn lets_go(&mut self, action: &str, step: u32) {
        self.takes_over(action, step);

        let moment = self.moment(step);

        moment.holds.remove(action);
        moment.lets_go.insert(action.to_owned());
    }

    fn pushes(&mut self, action: &str, by: [f32; 2], step: u32) {
        let all = self
            .moment(step)
            .pushes
            .entry(action.to_owned())
            .or_default();

        for (all, by) in all.iter_mut().zip(by) {
            *all += by;
        }
    }
}

impl Hands {
    pub fn read(given: &[Given<'_>], named: &str, total: u32) -> Result<Self> {
        let mut all = given
            .iter()
            .enumerate()
            .map(|(index, given)| hand(given, &format!("{named}[{index}]"), total))
            .collect::<Result<Vec<_>>>()?;

        all.sort_by_key(|hand| hand.step);

        let mut winding = Winding::default();
        let mut hands = Self::default();

        for Hand { step, held, does } in all {
            match does {
                Does::Chooses(id) => hands.chooses.push(Chooses { step, id }),

                Does::Acts(name, asks) => {
                    match asks {
                        Asks::Pressed => winding.holds(name, PRESSED, (step, held), total),
                        Asks::Leant(by) => winding.holds(name, by, (step, held), total),
                        Asks::Pushed(by) => winding.pushes(name, by, step),
                        Asks::LetGo => winding.lets_go(name, step),
                    }

                    hands.asked.push(Asked {
                        step,
                        name: name.to_owned(),
                        asks,
                    });
                }
            }
        }

        hands.tape = Tape {
            steps: total,
            moments: winding.moments,
        };

        Ok(hands)
    }
}

#[cfg(test)]
mod tests;
