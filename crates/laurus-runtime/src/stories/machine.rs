use std::{mem, sync::Arc};

use laurus_scene::{
    Id,
    story::{Does, Line, Sets, StoryFile},
};

pub const MOST_NODES_IN_A_STEP: usize = 64;
pub const MOST_NODES_SKIPPED: usize = 1024;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stand {
    pub file: String,
    pub node: Option<Id>,
    pub enters: bool,
    pub line: usize,
    pub seconds: f64,
    pub offers: Vec<Id>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Asks {
    #[default]
    Nothing,
    ToGoOn,
    ToSkip,
    Answers(Id),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comes {
    Waits,
    GoesRound,
    Ends,
}

pub trait Hands {
    fn story(&mut self, file: &str) -> Option<Arc<StoryFile>>;
    fn comes_to(&mut self, node: &Id);
    fn holds(&mut self, when: &str) -> bool;
    fn sets(&mut self, name: &str, sets: &Sets);
    fn tells(&mut self, word: &str);
    fn lasts(&mut self, line: &Line) -> f64;
    fn goes_on_by_itself(&mut self, line: &Line) -> bool;
    fn stages(&mut self, cutscene: &Id) -> bool;
    fn is_staged(&mut self, cutscene: &Id) -> bool;
    fn skips(&mut self, cutscene: &Id);
}

enum Turn {
    Stays,
    To(Option<Id>),
    Into(String),
}

struct Step {
    asks: Asks,
    passed: f64,
}

impl Stand {
    fn enters(&mut self, does: &Does, is_skipped: bool, hands: &mut impl Hands) -> Turn {
        self.line = 0;
        self.seconds = 0.0;
        self.offers.clear();

        match does {
            Does::Talk { lines, to } if is_skipped || lines.is_empty() => Turn::To(to.clone()),
            Does::Talk { .. } => Turn::Stays,

            Does::Question { answers, to, .. } => {
                self.offers = answers
                    .iter()
                    .filter(|answer| hands.holds(&answer.when))
                    .map(|answer| answer.id.clone())
                    .collect();

                if self.offers.is_empty() {
                    Turn::To(to.clone())
                } else {
                    Turn::Stays
                }
            }

            Does::If {
                when,
                to,
                otherwise,
            } => Turn::To(if hands.holds(when) { to } else { otherwise }.clone()),

            Does::Set { name, sets, to } => {
                hands.sets(name, sets);

                Turn::To(to.clone())
            }

            Does::Told { word, to } => {
                hands.tells(word);

                Turn::To(to.clone())
            }

            Does::Staged { cutscene, to } => match cutscene {
                Some(cutscene) if hands.stages(cutscene) => {
                    if is_skipped {
                        hands.skips(cutscene);

                        Turn::To(to.clone())
                    } else {
                        Turn::Stays
                    }
                }

                _ => Turn::To(to.clone()),
            },

            Does::Jump { file } if file.is_empty() => Turn::To(None),
            Does::Jump { file } => Turn::Into(file.clone()),
        }
    }

    fn says_on(
        &mut self,
        (lines, to): (&[Line], &Option<Id>),
        step: &Step,
        hands: &mut impl Hands,
    ) -> Turn {
        let Some(line) = lines.get(self.line).filter(|_| step.asks != Asks::ToSkip) else {
            return Turn::To(to.clone());
        };

        let lasts = hands.lasts(line);

        self.seconds = (self.seconds + step.passed).min(lasts);

        let is_over =
            step.asks == Asks::ToGoOn || self.seconds >= lasts && hands.goes_on_by_itself(line);

        if !is_over {
            return Turn::Stays;
        }

        self.line += 1;
        self.seconds = 0.0;

        if self.line < lines.len() {
            Turn::Stays
        } else {
            Turn::To(to.clone())
        }
    }

    fn stays(&mut self, does: &Does, step: &Step, hands: &mut impl Hands) -> Turn {
        match does {
            Does::Talk { lines, to } => self.says_on((lines, to), step, hands),

            Does::Question { answers, .. } if !self.offers.is_empty() => {
                let Asks::Answers(given) = &step.asks else {
                    return Turn::Stays;
                };

                answers
                    .iter()
                    .find(|answer| answer.id == *given && self.offers.contains(given))
                    .map_or(Turn::Stays, |answer| Turn::To(answer.to.clone()))
            }

            Does::Staged {
                cutscene: Some(cutscene),
                to,
            } => {
                if !hands.is_staged(cutscene) {
                    return Turn::To(to.clone());
                }

                if step.asks == Asks::ToSkip {
                    hands.skips(cutscene);

                    return Turn::To(to.clone());
                }

                Turn::Stays
            }

            does => self.enters(does, step.asks == Asks::ToSkip, hands),
        }
    }
}

pub fn goes_on(stand: &mut Stand, asks: Asks, passed: f64, hands: &mut impl Hands) -> Comes {
    let is_skipped = asks == Asks::ToSkip;
    let most = if is_skipped {
        MOST_NODES_SKIPPED
    } else {
        MOST_NODES_IN_A_STEP
    };
    let step = Step { asks, passed };

    let Some(mut story) = hands.story(&stand.file) else {
        return Comes::Ends;
    };

    if stand.node.is_none() {
        stand.node.clone_from(&story.begins);
        stand.enters = true;
    }

    for _ in 0..most {
        let Some((id, node)) = stand
            .node
            .as_ref()
            .and_then(|id| story.nodes.get_key_value(id))
        else {
            return Comes::Ends;
        };

        let turn = if mem::take(&mut stand.enters) {
            hands.comes_to(id);
            stand.enters(&node.does, is_skipped, hands)
        } else {
            stand.stays(&node.does, &step, hands)
        };

        match turn {
            Turn::Stays => return Comes::Waits,
            Turn::To(to) => stand.node = to,

            Turn::Into(file) => {
                let Some(into) = hands.story(&file) else {
                    return Comes::Ends;
                };

                stand.file = file;
                stand.node.clone_from(&into.begins);
                story = into;
            }
        }

        stand.enters = true;
    }

    if stand.node.is_none() {
        Comes::Ends
    } else {
        Comes::GoesRound
    }
}
