use std::{mem, sync::Arc};

use laurus_scene::{
    Id,
    story::{Answer, Branch, Does, Line, Sets, StoryFile},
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
    pub questions: u32,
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
    fn casts(&mut self) -> f64;
    fn is_given(&mut self, file: &str, answer: &Id) -> bool;
    fn gives(&mut self, file: &str, answer: &Id);
    fn took_last(&mut self, file: &str, node: &Id) -> Option<Id>;
    fn takes(&mut self, file: &str, node: &Id, way: &Id);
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

fn is_offered(answer: &Answer, file: &str, hands: &mut impl Hands) -> bool {
    !(answer.once && hands.is_given(file, &answer.id)) && hands.holds(&answer.when)
}

fn open_ways<'a>(ways: &'a [Branch], last: Option<&Id>, hands: &mut impl Hands) -> Vec<&'a Branch> {
    let mut open: Vec<&Branch> = ways
        .iter()
        .filter(|way| way.weighs() > 0.0 && hands.holds(&way.when))
        .collect();

    if open.iter().any(|way| Some(&way.id) != last) {
        open.retain(|way| Some(&way.id) != last);
    }

    open
}

fn way_at<'a>(open: &[&'a Branch], share: f64) -> Option<&'a Branch> {
    let whole: f64 = open.iter().map(|way| way.weighs()).sum();
    let mut left = share * whole;

    open.iter()
        .find(|way| {
            left -= way.weighs();
            left < 0.0
        })
        .or_else(|| open.last())
        .copied()
}

impl Stand {
    fn goes_by_chance(
        &self,
        (node, ways, otherwise): (&Id, &[Branch], &Option<Id>),
        hands: &mut impl Hands,
    ) -> Turn {
        let last = hands.took_last(&self.file, node);
        let open = open_ways(ways, last.as_ref(), hands);

        if open.is_empty() {
            return Turn::To(otherwise.clone());
        }

        let share = hands.casts();

        way_at(&open, share).map_or_else(
            || Turn::To(otherwise.clone()),
            |way| {
                hands.takes(&self.file, node, &way.id);

                Turn::To(way.to.clone())
            },
        )
    }

    fn enters(
        &mut self,
        (node, does): (&Id, &Does),
        is_skipped: bool,
        hands: &mut impl Hands,
    ) -> Turn {
        self.line = 0;
        self.seconds = 0.0;
        self.offers.clear();

        match does {
            Does::Talk { lines, to } if is_skipped || lines.is_empty() => Turn::To(to.clone()),
            Does::Talk { .. } => Turn::Stays,

            Does::Question { answers, to, .. } => {
                self.offers = answers
                    .iter()
                    .filter(|answer| is_offered(answer, &self.file, hands))
                    .map(|answer| answer.id.clone())
                    .collect();

                if self.offers.is_empty() {
                    Turn::To(to.clone())
                } else {
                    self.questions = self.questions.wrapping_add(1);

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
            Does::Chance { ways, to } => self.goes_by_chance((node, ways, to), hands),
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

    fn stays(&mut self, at: (&Id, &Does), step: &Step, hands: &mut impl Hands) -> Turn {
        let (_, does) = at;

        match does {
            Does::Talk { lines, to } => self.says_on((lines, to), step, hands),

            Does::Question { answers, .. } if !self.offers.is_empty() => {
                let Asks::Answers(given) = &step.asks else {
                    return Turn::Stays;
                };

                let chosen = answers
                    .iter()
                    .find(|answer| answer.id == *given && self.offers.contains(given));

                chosen.map_or(Turn::Stays, |answer| {
                    if answer.once {
                        hands.gives(&self.file, &answer.id);
                    }

                    Turn::To(answer.to.clone())
                })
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

            _ => self.enters(at, step.asks == Asks::ToSkip, hands),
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
            stand.enters((id, &node.does), is_skipped, hands)
        } else {
            stand.stays((id, &node.does), &step, hands)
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
