mod side;
mod trying;

use std::{collections::BTreeMap, time::Duration};

use egui::{Button, Ui};
use laurus_runtime::{By, Intent, Mind, Minded, Senses, States, Taken, Turn};
use laurus_scene::Id;

use self::trying::Tried;
use crate::{
    bench::Bench,
    glyph::Icon,
    graphing::deletes,
    look::{self, Blank},
    minding::{
        Chart, DELETES_A_TURN, Whose, begins_with, deletes_a_state, draws_a_turn, makes_a_mind,
        makes_a_state, moves_a_state, whose,
    },
    panels::{
        canvas::{self, Asked, Boxed, Canvas, FITS, Held, Line, Words, side::drawn_and_its_side},
        viewport::Sight,
    },
};

pub const TRIES: &str = "Try it by hand";
pub const STOPS_TRYING: &str = "Stop trying it";
pub const MAKES_A_STATE: &str = "Make a state";
pub const MAKES_A_MIND: &str = "Give it a mind";
const PUTS_IT_HERE: &str = "Put it in this state";
const SECONDS_A_TURN_RUNS_ALONG: f64 = 0.6;
const WORDS: Words = Words {
    named: "States of the mind",
    draws: "Draw a turn from here to another state",
    makes_one_to: "Make a turn to",
    makes_one_from_any_to: "Make a turn from any state to",
};

struct Now<'a> {
    mind: &'a Mind,
    senses: &'a Senses,
    took: Option<&'a Taken>,
}

#[derive(Default)]
pub struct Thinking {
    pub is_shown: bool,
    chart: Chart,
    states: States,
    read_at: Option<(Id, u64)>,
    canvases: BTreeMap<Id, Canvas>,
    held: Option<Held>,
    tried: Option<Tried>,
    live: Option<Minded>,
    plays: bool,
}

fn aim_said(intent: &Intent) -> &str {
    if !intent.at.is_empty() {
        &intent.at
    } else if intent.to.is_some() {
        "a place"
    } else if intent.by == "sound" {
        "what it heard"
    } else {
        "who it watches"
    }
}

fn does_said(intent: &Intent) -> String {
    let aim = aim_said(intent);
    let has_an_aim = !intent.at.is_empty() || intent.to.is_some();

    match intent.does.as_str() {
        "wait" => "waits".to_owned(),
        "go" => format!("goes to {aim}"),
        "follow" => format!("follows {aim}"),
        "flee" => format!("flees {aim}"),
        "wander" if has_an_aim => format!("wanders round {aim}"),
        "wander" => "wanders".to_owned(),
        "look" => format!("looks at {aim}"),
        "rounds" if intent.at.is_empty() => "goes rounds of nothing".to_owned(),
        "rounds" => format!("goes rounds of {}", intent.at),
        other => other.to_owned(),
    }
}

fn seconds_said(seconds: f64) -> String {
    egui::emath::format_with_decimals_in_range(seconds, 0..=1) + " s"
}

fn once_done(intent: &Intent) -> String {
    intent.lasts.map_or_else(
        || "once done".to_owned(),
        |lasts| format!("after {}", seconds_said(lasts.into())),
    )
}

fn boxes(chart: &Chart, is_tried: bool) -> Vec<Boxed<'_>> {
    let entry = chart.entry();

    chart
        .intents
        .iter()
        .map(|(id, intent)| Boxed {
            id,
            name: &intent.name,
            says: does_said(intent),
            at: intent.x.zip(intent.y).map(<[f32; 2]>::from),
            begins: entry == Some(id),
            opens: is_tried.then_some(PUTS_IT_HERE),
            is_a_graph: false,
        })
        .collect()
}

fn lines<'a>(chart: &'a Chart, now: Option<&Now<'_>>) -> Vec<Line<'a>> {
    let share = |is_the_one: &dyn Fn(&Taken) -> bool| {
        let now = now.filter(|now| now.took.is_some_and(is_the_one))?;

        Some((now.mind.seconds / SECONDS_A_TURN_RUNS_ALONG).min(1.0) as f32)
    };
    let is_by = |taken: &Taken, turn: &Turn| matches!(&taken.by, By::ItsTurn(by) if by == turn);

    let turns = chart.turns.iter().map(|(id, turn)| Line {
        id,
        of_its_own: true,
        from: &turn.from,
        to: &turn.to,
        said: turn.when.clone(),
        taken: share(&|taken| is_by(taken, turn)),
    });
    let once_done = chart
        .intents
        .iter()
        .filter(|(_, intent)| !intent.then.is_empty() && intent.then != intent.name)
        .map(|(id, intent)| Line {
            id,
            of_its_own: false,
            from: &intent.name,
            to: &intent.then,
            said: once_done(intent),
            taken: share(&|taken| {
                taken.by == By::BeingDone && taken.from == intent.name && taken.to == intent.then
            }),
        });

    turns.chain(once_done).collect()
}

impl Thinking {
    pub fn show(&mut self, ui: &mut Ui, bench: &mut Bench, sight: Option<&Sight<'_>>) {
        self.is_shown = true;
        self.plays = bench.plays;
        ui.spacing_mut().item_spacing.y = 0.0;

        let Some(document) = &bench.document else {
            look::nothing(
                ui,
                Icon::Mind,
                "No scene open",
                "The mind of a character in a scene is laid out here",
            );

            return;
        };

        let of = match whose(document, bench.foremost.as_ref()) {
            Some(Whose::Minded(of)) => of,

            Some(Whose::Walks(walker)) => {
                self.lets_go();
                offers_a_mind(ui, bench, &walker);

                return;
            }

            None => {
                self.lets_go();
                look::nothing(
                    ui,
                    Icon::Mind,
                    "Choose a character",
                    "What it does by itself, and what turns it from one thing to another, is laid \
                     out here",
                );

                return;
            }
        };

        self.follows(document.revision(), &of, |of| Chart::of(document, of));
        self.goes_on(sight.map(|sight| sight.passed).unwrap_or_default());
        self.live = sight
            .filter(|_| self.plays)
            .and_then(|sight| sight.stage.mind_of(&of));

        if self.chart.intents.is_empty() {
            offers_a_mind(ui, bench, &of);

            return;
        }

        let mut asked = self.head(ui, &of);

        look::rule(ui);

        let [mut drawn, mut beside] = drawn_and_its_side(ui);
        let mut canvas = self.canvases.get(&of).copied().unwrap_or_default();
        let mut held = self.held.take();

        let now = self.now();

        asked.extend(canvas::graph(
            &mut drawn,
            &canvas::Seen {
                boxes: boxes(&self.chart, self.tried.is_some()),
                lines: lines(&self.chart, now.as_ref()),
                current: now.as_ref().map(|now| now.mind.state.as_str()),
                chosen: bench.foremost.as_ref(),
                words: WORDS,
            },
            &mut canvas,
            &mut held,
        ));

        self.held = held;
        self.canvases.insert(of.clone(), canvas);

        side::show(&mut beside, self, bench);

        for ask in asked {
            self.does(ask, bench, &of);
        }
    }

    #[cfg(test)]
    pub fn current(&self) -> Option<&str> {
        self.now().map(|now| now.mind.state.as_str())
    }

    #[cfg(test)]
    pub const fn tries(&self) -> bool {
        self.tried.is_some()
    }

    fn lets_go(&mut self) {
        self.held = None;
        self.tried = None;
        self.live = None;
    }

    fn now(&self) -> Option<Now<'_>> {
        if let Some(live) = &self.live {
            return Some(Now {
                mind: &live.mind,
                senses: &live.senses,
                took: live.took.as_ref(),
            });
        }

        self.tried.as_ref().map(|tried| Now {
            mind: &tried.mind,
            senses: &tried.senses,
            took: tried.took.as_ref(),
        })
    }

    fn follows(&mut self, revision: u64, of: &Id, read: impl FnOnce(&Id) -> Chart) {
        let is_another = self.read_at.as_ref().is_none_or(|(read, _)| read != of);
        let is_stale = self
            .read_at
            .as_ref()
            .is_none_or(|(_, read_at)| *read_at != revision);

        if is_another {
            self.lets_go();
        }

        if is_another || is_stale {
            self.chart = read(of);
            self.states = self.chart.states();
            self.read_at = Some((of.clone(), revision));
        }
    }

    fn goes_on(&mut self, passed: Duration) {
        if self.plays {
            self.tried = None;
        }

        if let Some(tried) = &mut self.tried {
            tried.goes_on(&self.states, passed);
        }
    }

    fn begins_to_try(&mut self) -> &mut Tried {
        self.tried
            .get_or_insert_with(|| Tried::beginning(&self.states))
    }

    fn head(&mut self, ui: &mut Ui, of: &Id) -> Vec<Asked> {
        let mut asked = Vec::new();

        look::head(ui, |ui| {
            ui.spacing_mut().item_spacing.x = look::TIGHT;

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if look::icon_button(ui, Icon::Region, FITS)
                    .on_hover_text(FITS)
                    .clicked()
                {
                    self.canvases.remove(of);
                }

                if look::icon_button(ui, Icon::Add, MAKES_A_STATE)
                    .on_hover_text(MAKES_A_STATE)
                    .clicked()
                {
                    let middle = self.canvases.get(of).map(Canvas::middle);

                    asked.push(Asked::MakeAState(middle.unwrap_or_default()));
                }

                if !self.plays {
                    let is_tried = self.tried.is_some();
                    let (icon, said) = if is_tried {
                        (Icon::Pause, STOPS_TRYING)
                    } else {
                        (Icon::Play, TRIES)
                    };

                    if look::icon_toggle(ui, icon, said, is_tried)
                        .on_hover_text(said)
                        .clicked()
                    {
                        if is_tried {
                            self.tried = None;
                        } else {
                            self.begins_to_try();
                        }
                    }
                }

                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add_space(look::SMALL);
                    ui.add(egui::Label::new(of.as_str()).truncate());
                });
            });
        });

        asked
    }

    fn does(&mut self, asked: Asked, bench: &mut Bench, of: &Id) {
        let hand = bench.hand();
        let chart = &self.chart;

        let Some(document) = &mut bench.document else {
            return;
        };

        let chooses = match asked {
            Asked::Choose(id) => Some(id),
            Asked::ChooseNothing => Some(of.clone()),
            Asked::MakeAState(at) => makes_a_state(document, chart, at),
            Asked::Joins { from, to } => draws_a_turn(document, chart, &from, &to),

            Asked::Moves(id, to) => {
                moves_a_state(document, &id, to, hand);
                None
            }

            Asked::Deletes(id) => {
                deletes_a_state(document, chart, &id);
                None
            }

            Asked::DeletesALine(id) => {
                deletes(document, DELETES_A_TURN, &id);
                None
            }

            Asked::Begins(id) => {
                begins_with(document, chart, &id);
                None
            }

            Asked::GivesUp => {
                document.takes_back(hand);
                None
            }

            Asked::Open(id) => {
                if let Some((tried, intent)) = self.tried.as_mut().zip(chart.intent(&id)) {
                    tried.is_put_in(&intent.name);
                }

                None
            }
        };

        if let Some(id) = chooses {
            bench.choose(&id, false);
        }
    }
}

fn offers_a_mind(ui: &mut Ui, bench: &mut Bench, walker: &Id) {
    let told = Blank {
        icon: Some(Icon::Mind),
        title: "No mind yet",
        line: "A mind sends a character about by itself: it waits, goes, follows, flees and wanders",
    };
    let made = look::blank(ui, told, |ui| {
        look::primary(ui, true, Button::new(MAKES_A_MIND)).clicked()
    });

    if made
        && let Some(document) = &mut bench.document
        && let Some(id) = makes_a_mind(document, walker)
    {
        bench.choose(&id, false);
    }
}
