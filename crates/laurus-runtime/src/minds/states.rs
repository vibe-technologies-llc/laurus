use super::parts::{Intent, Mind, Turn};

const NEVER: f32 = f32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sense {
    Seconds,
    Done,
    Arrived,
    FallsShort,
    Sees,
    Unseen,
    Distance,
    Hears,
    Unheard,
    Reaches,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct States {
    intents: Vec<Intent>,
    turns: Vec<Turn>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Senses {
    pub sees: bool,
    pub hears: bool,
    pub done: bool,
    pub arrived: bool,
    pub falls_short: bool,
    pub reaches: bool,
    pub distance: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum By {
    ItsTurn(Turn),
    BeingDone,
    AnotherHand,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Taken {
    pub from: String,
    pub to: String,
    pub by: By,
}

impl Sense {
    const ALL: [(&str, Self); 10] = [
        ("seconds", Self::Seconds),
        ("done", Self::Done),
        ("arrived", Self::Arrived),
        ("falls_short", Self::FallsShort),
        ("sees", Self::Sees),
        ("unseen", Self::Unseen),
        ("distance", Self::Distance),
        ("hears", Self::Hears),
        ("unheard", Self::Unheard),
        ("reaches", Self::Reaches),
    ];

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|(word, _)| *word == name)
            .map(|(_, sense)| sense)
    }
}

const fn as_a_number(flag: bool) -> f32 {
    if flag { 1.0 } else { 0.0 }
}

impl States {
    pub fn of(mut intents: Vec<Intent>, mut turns: Vec<Turn>) -> Self {
        intents.sort_by(|one, other| one.name.cmp(&other.name));
        turns.sort_by(|one, other| {
            (one.rank, &one.from, &one.to, &one.when).cmp(&(
                other.rank,
                &other.from,
                &other.to,
                &other.when,
            ))
        });

        Self { intents, turns }
    }

    pub fn beginning(&self) -> Option<&Intent> {
        self.intents
            .iter()
            .find(|intent| intent.begins)
            .or_else(|| self.intents.first())
    }

    pub fn intent(&self, state: &str) -> Option<&Intent> {
        self.intents.iter().find(|intent| intent.name == state)
    }

    pub fn takes(
        &self,
        state: &str,
        is_done: bool,
        mut holds: impl FnMut(&str) -> bool,
    ) -> Option<Taken> {
        let to = |to: &str, by: By| Taken {
            from: state.to_owned(),
            to: to.to_owned(),
            by,
        };

        let heeded = self
            .turns
            .iter()
            .filter(|turn| turn.to != state && self.intent(&turn.to).is_some())
            .filter(|turn| turn.from.is_empty() || turn.from == state)
            .find(|turn| holds(&turn.when));

        if let Some(turn) = heeded {
            return Some(to(&turn.to, By::ItsTurn(turn.clone())));
        }

        self.intent(state)
            .map(|intent| intent.then.as_str())
            .filter(|then| is_done && *then != state && self.intent(then).is_some())
            .map(|then| to(then, By::BeingDone))
    }
}

impl Mind {
    pub fn knows(&self, senses: &Senses, name: &str) -> Option<f32> {
        let since = |last: Option<[f64; 3]>, seconds: f64| {
            if last.is_some() {
                seconds as f32
            } else {
                NEVER
            }
        };

        Some(match Sense::named(name) {
            Some(Sense::Seconds) => self.seconds as f32,
            Some(Sense::Done) => as_a_number(senses.done),
            Some(Sense::Arrived) => as_a_number(senses.arrived),
            Some(Sense::FallsShort) => as_a_number(senses.falls_short),
            Some(Sense::Reaches) => as_a_number(senses.reaches),
            Some(Sense::Sees) => as_a_number(senses.sees),
            Some(Sense::Unseen) => since(self.seen_at, self.unseen),
            Some(Sense::Hears) => as_a_number(senses.hears),
            Some(Sense::Unheard) => since(self.heard_at, self.unheard),
            Some(Sense::Distance) => senses.distance.map_or(NEVER, |distance| distance as f32),
            None if name == self.heard => 1.0,
            None => return None,
        })
    }
}
