use std::{collections::BTreeMap, time::Duration};

use laurus_runtime::{By, Condition, Mind, Senses, States, Taken, Values};

const SOMEWHERE: [f64; 3] = [0.0; 3];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tried {
    pub mind: Mind,
    pub senses: Senses,
    pub given: BTreeMap<String, f32>,
    pub took: Option<Taken>,
    pub is_done: bool,
}

struct Sensed<'a>(&'a Tried);

impl Values for Sensed<'_> {
    fn number(&self, name: &str) -> f32 {
        let Self(tried) = self;

        tried
            .mind
            .knows(&tried.senses, name)
            .or_else(|| tried.given.get(name).copied())
            .unwrap_or_default()
    }

    fn is_set(&self, name: &str) -> bool {
        self.number(name) != 0.0
    }
}

fn remembers(is_sensed: bool, last: &mut Option<[f64; 3]>, since: &mut f64, seconds: f64) {
    if is_sensed {
        *last = Some(SOMEWHERE);
        *since = 0.0;
    } else if last.is_some() {
        *since += seconds;
    }
}

impl Tried {
    pub fn beginning(states: &States) -> Self {
        Self {
            mind: Mind {
                state: states
                    .beginning()
                    .map(|intent| intent.name.clone())
                    .unwrap_or_default(),
                ..Mind::default()
            },
            ..Self::default()
        }
    }

    pub fn is_put_in(&mut self, state: &str) {
        if self.mind.state != state {
            self.enters(Taken {
                from: self.mind.state.clone(),
                to: state.to_owned(),
                by: By::AnotherHand,
            });
        }
    }

    fn enters(&mut self, taken: Taken) {
        self.mind.state.clone_from(&taken.to);
        self.mind.seconds = 0.0;
        self.took = Some(taken);
    }

    pub fn goes_on(&mut self, states: &States, passed: Duration) {
        let seconds = passed.as_secs_f64();
        let mind = &mut self.mind;

        if states.intent(&mind.state).is_none() {
            *self = Self {
                senses: self.senses,
                given: self.given.clone(),
                ..Self::beginning(states)
            };

            return;
        }

        mind.seconds += seconds;
        remembers(
            self.senses.sees,
            &mut mind.seen_at,
            &mut mind.unseen,
            seconds,
        );
        remembers(
            self.senses.hears,
            &mut mind.heard_at,
            &mut mind.unheard,
            seconds,
        );

        let has_lasted = states
            .intent(&mind.state)
            .and_then(|intent| intent.lasts)
            .is_some_and(|lasts| mind.seconds >= f64::from(lasts));

        self.senses.done = self.is_done || has_lasted;

        let turned = states.takes(&self.mind.state, self.senses.done, |when| {
            Condition::read(when).is_ok_and(|condition| condition.holds(&Sensed(self)))
        });

        self.is_done = false;
        self.senses.reaches = false;
        self.mind.heard.clear();

        if let Some(turned) = turned {
            self.enters(turned);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use laurus_runtime::{By, Intent, States, Turn};

    use super::Tried;

    const A_TENTH: Duration = Duration::from_millis(100);

    fn states() -> States {
        let intent = |name: &str, lasts: Option<f32>, then: &str| Intent {
            name: name.to_owned(),
            lasts,
            then: then.to_owned(),
            begins: name == "watches",
            ..Intent::default()
        };
        let turn = |from: &str, to: &str, when: &str| Turn {
            from: from.to_owned(),
            to: to.to_owned(),
            when: when.to_owned(),
            ..Turn::default()
        };

        States::of(
            vec![
                intent("chases", None, ""),
                intent("looks", Some(0.25), "watches"),
                intent("watches", None, ""),
            ],
            vec![
                turn("", "chases", "sees"),
                turn("chases", "looks", "unseen > 0.5"),
                turn("watches", "looks", "alarm"),
            ],
        )
    }

    fn after(tried: &mut Tried, tenths: usize) -> &str {
        for _ in 0..tenths {
            tried.goes_on(&states(), A_TENTH);
        }

        &tried.mind.state
    }

    #[test]
    fn a_mind_tried_by_hand_turns_as_one_in_a_game_would() {
        let mut tried = Tried::beginning(&states());

        assert_eq!(after(&mut tried, 5), "watches");

        tried.senses.sees = true;

        assert_eq!(after(&mut tried, 1), "chases");
        assert!(matches!(
            tried.took.as_ref().map(|took| &took.by),
            Some(By::ItsTurn(turn)) if turn.when == "sees"
        ));
        assert_eq!(after(&mut tried, 9), "chases");

        tried.senses.sees = false;

        assert_eq!(after(&mut tried, 5), "chases");
        assert_eq!(after(&mut tried, 1), "looks");
        assert_eq!(after(&mut tried, 2), "looks");
        assert_eq!(after(&mut tried, 1), "watches");
        assert_eq!(
            tried.took.as_ref().map(|took| &took.by),
            Some(&By::BeingDone)
        );
    }

    #[test]
    fn a_word_is_heeded_once_and_what_is_said_to_be_done_goes_on() {
        let mut tried = Tried::beginning(&states());

        tried.mind.heard = "alarm".to_owned();

        assert_eq!(after(&mut tried, 1), "looks");

        tried.is_done = true;

        assert_eq!(after(&mut tried, 1), "watches");
        assert_eq!(after(&mut tried, 5), "watches");
    }

    #[test]
    fn a_point_reached_by_hand_is_heard_for_one_step() {
        let states = States::of(
            vec![
                Intent {
                    name: "rounds".to_owned(),
                    does: "rounds".to_owned(),
                    begins: true,
                    ..Intent::default()
                },
                Intent {
                    name: "looks".to_owned(),
                    ..Intent::default()
                },
            ],
            vec![Turn {
                from: "rounds".to_owned(),
                to: "looks".to_owned(),
                when: "reaches".to_owned(),
                ..Turn::default()
            }],
        );
        let mut tried = Tried::beginning(&states);

        tried.senses.reaches = true;
        tried.goes_on(&states, A_TENTH);

        assert_eq!(tried.mind.state, "looks");
        assert!(!tried.senses.reaches);
    }
}
