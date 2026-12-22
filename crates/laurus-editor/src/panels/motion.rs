pub mod matched;
mod plane;
mod side;

use std::collections::BTreeMap;

use egui::{Button, Sense, Ui, vec2};
use laurus_runtime::{
    ACROSS, ALONG, Clause, Condition, Given, Graphed, NUMBER, Stage, TRIGGER, Way,
};
use laurus_scene::Id;

use crate::{
    bench::Bench,
    glyph::Icon,
    graphing::{
        Chart, DELETES_A_WAY, Opened, REMOVES_A_SAMPLE, adds_a_sample, begins_with, deletes,
        deletes_a_state, draws_a_way, makes_a_graph, makes_a_state, moves_a_sample, moves_a_state,
    },
    look::{self, Blank},
    panels::{
        canvas::{self, Boxed, Canvas, FITS, Line, Words, side::drawn_and_its_side},
        viewport::Sight,
    },
};

pub const PREVIEWS: &str = "Try the values on the model";
pub const STOPS_PREVIEWING: &str = "Stop trying the values";
pub const MAKES_A_STATE: &str = "Make a state";
pub const ADDS_A_SAMPLE: &str = "Add a sample";
pub const MAKES_A_GRAPH: &str = "Make a graph";
const OPEN: &str = "Open";
const WORDS: Words = Words {
    named: "States of the motion",
    draws: "Draw a way from here to another state",
    makes_one_to: "Make a way to",
    makes_one_from_any_to: "Make a way from any state to",
};
const PACES_ASKED_FOR: [(&str, [f32; 2]); 2] = [(ALONG, [-1.0, 3.0]), (ACROSS, [-1.0, 1.0])];
const ROOM_FOR_A_SLIDER_BEYOND: f32 = 1.5;

#[derive(Clone, Debug, PartialEq)]
enum Asked {
    OnTheCanvas(canvas::Asked),
    Chooses(Id),
    GivesUp,
    MovesASample(Id, [f32; 2]),
    AddsASample(String, [f32; 2]),
    RemovesASample(Id),
    PointsAt([f32; 2]),
}

#[derive(Clone, Debug, PartialEq)]
struct Tried {
    of: Id,
    given: BTreeMap<String, Given>,
    fired: Vec<String>,
}

#[derive(Default)]
pub struct Motion {
    pub is_shown: bool,
    chart: Chart,
    read_at: Option<(Id, u64)>,
    opened: Vec<Opened>,
    canvases: BTreeMap<(Id, Opened), Canvas>,
    held: Option<canvas::Held>,
    sampled: Option<plane::Held>,
    tried: Option<Tried>,
    live: Option<Graphed>,
    plays: bool,
    current: Option<String>,
    followed: Option<Id>,
}

fn level_of<'a>(chart: &'a Chart, state: &'a str, graph: &str) -> Option<&'a str> {
    let mut within = chart.motion.clip.as_str();

    for name in state.split('/') {
        if within == graph {
            return Some(name);
        }

        within = chart
            .states_of(within)
            .find(|(_, state)| state.name == name)
            .map(|(_, state)| state.plays.as_str())?;
    }

    None
}

fn said_of(way: &Way) -> String {
    let mut said = Vec::new();

    if !way.when.is_empty() {
        said.push(way.when.clone());
    }

    if way.ended {
        said.push("at its end".to_owned());
    }

    if !way.marked.is_empty() {
        said.push(format!("at {}", way.marked));
    }

    said.join(", ")
}

fn plays_said(chart: &Chart, plays: &str) -> String {
    match chart.opens(plays) {
        Some(Opened::Graph(_)) => format!("graph {plays}"),
        Some(Opened::Space(_)) => format!("space {plays}"),
        Some(Opened::Repertoire(_)) => format!("repertoire {plays}"),
        None if plays.is_empty() => "plays nothing".to_owned(),
        None => plays.to_owned(),
    }
}

fn boxes<'a>(chart: &'a Chart, graph: &'a str) -> Vec<Boxed<'a>> {
    let entry = chart.entry(graph);

    chart
        .states_of(graph)
        .map(|(id, state)| {
            let opens = chart.opens(&state.plays);

            Boxed {
                id,
                name: &state.name,
                says: plays_said(chart, &state.plays),
                at: state.x.zip(state.y).map(<[f32; 2]>::from),
                begins: entry == Some(id),
                is_a_graph: matches!(opens, Some(Opened::Graph(_))),
                opens: opens.map(|_| OPEN),
            }
        })
        .collect()
}

fn lines<'a>(chart: &'a Chart, graph: &'a str, switching: Option<&(Way, f32)>) -> Vec<Line<'a>> {
    chart
        .ways_of(graph)
        .map(|(id, way)| Line {
            id,
            of_its_own: true,
            from: &way.from,
            to: &way.to,
            said: said_of(way),
            taken: switching
                .filter(|(switching, _)| switching == way)
                .map(|(_, share)| *share),
        })
        .collect()
}

impl Motion {
    fn lets_go(&mut self) {
        self.held = None;
        self.sampled = None;
    }

    pub fn show(&mut self, ui: &mut Ui, bench: &mut Bench, sight: Option<&Sight<'_>>) {
        self.is_shown = true;
        self.plays = bench.plays;
        ui.spacing_mut().item_spacing.y = 0.0;

        let Some(model) = bench.moves.whose().cloned() else {
            self.tried = None;
            self.current = None;
            look::nothing(
                ui,
                Icon::Motion,
                "Choose a model that moves",
                "Its clips, layers and graph of motion are laid out here",
            );

            return;
        };

        let Some(document) = &bench.document else {
            look::nothing(
                ui,
                Icon::Motion,
                "No scene open",
                "The motion of a model in a scene is laid out here",
            );

            return;
        };

        self.follows(document.revision(), &model, |model| {
            Chart::of(document, model)
        });
        self.follows_the_choice(bench.foremost.as_ref());

        if self.plays || self.tried.as_ref().is_some_and(|tried| tried.of != model) {
            self.tried = None;
        }

        self.live = sight.and_then(|sight| sight.stage.graph_of(&model));

        let Some(at) = self.opened.last().cloned() else {
            self.offers_a_graph(ui, bench, &model);

            return;
        };

        let mut asked = self.head(ui, bench, &at);

        look::rule(ui);

        let [mut drawn, mut beside] = drawn_and_its_side(ui);
        let key = (model.clone(), at.clone());
        let mut canvas = self.canvases.get(&key).copied().unwrap_or_default();

        asked.extend(match &at {
            Opened::Graph(graph) => {
                self.current = self
                    .live
                    .as_ref()
                    .and_then(|live| level_of(&self.chart, &live.state, graph))
                    .map(str::to_owned);

                let is_live = self.is_live();
                let switching = self
                    .live
                    .as_ref()
                    .filter(|_| is_live)
                    .and_then(|live| live.switching.as_ref());

                canvas::graph(
                    &mut drawn,
                    &canvas::Seen {
                        boxes: boxes(&self.chart, graph),
                        lines: lines(&self.chart, graph, switching),
                        current: self.current.as_deref().filter(|_| is_live),
                        chosen: bench.foremost.as_ref(),
                        words: WORDS,
                    },
                    &mut canvas,
                    &mut self.held,
                )
                .into_iter()
                .map(Asked::OnTheCanvas)
                .collect()
            }

            Opened::Space(space) => plane::plane(
                &mut drawn,
                &plane::Seen {
                    chart: &self.chart,
                    space,
                    point: self.point_in(space),
                    is_live: self.is_live(),
                    chosen: bench.foremost.as_ref(),
                    clips: bench.moves.names(crate::moving::GAIT, crate::moving::CLIP),
                },
                &mut self.sampled,
            ),

            Opened::Repertoire(_) => {
                let matches = self
                    .live
                    .as_ref()
                    .filter(|_| self.is_live())
                    .and_then(|live| live.matches.as_ref());

                matched::matched(
                    &mut drawn,
                    &matched::Seen {
                        matches,
                        lasts: matches.and_then(|matches| bench.moves.seconds_of(&matches.clip)),
                    },
                );
                Vec::new()
            }
        });

        self.canvases.insert(key, canvas);

        side::show(&mut beside, self, bench, &model);

        self.does(asked, bench, &model, &at);
    }

    pub fn tries_on(&mut self, stage: &mut Stage) {
        if !self.is_shown || self.plays {
            self.tried = None;
        }

        let given: Vec<(String, Given)> = self
            .tried
            .as_mut()
            .map(|tried| {
                let fired = tried.fired.drain(..).map(|name| (name, Given::Fired));

                tried
                    .given
                    .iter()
                    .map(|(name, given)| (name.clone(), *given))
                    .chain(fired)
                    .collect()
            })
            .unwrap_or_default();

        stage.tries(self.tried.as_ref().map(|tried| &tried.of), &given);
    }

    #[cfg(test)]
    pub const fn previews(&self) -> bool {
        self.tried.is_some()
    }

    #[cfg(test)]
    pub fn current(&self) -> Option<&str> {
        self.current.as_deref()
    }

    #[cfg(test)]
    pub fn opened(&self) -> Option<&Opened> {
        self.opened.last()
    }

    const fn is_live(&self) -> bool {
        self.plays || self.tried.is_some()
    }

    fn follows(&mut self, revision: u64, model: &Id, read: impl FnOnce(&Id) -> Chart) {
        let is_another = self.read_at.as_ref().is_none_or(|(of, _)| of != model);
        let is_stale = self
            .read_at
            .as_ref()
            .is_none_or(|(_, read_at)| *read_at != revision);

        if is_stale || is_another {
            self.chart = read(model);
            self.read_at = Some((model.clone(), revision));
        }

        if is_another {
            self.opened = self.chart.first().into_iter().collect();
            self.lets_go();
            self.tried = None;
        }

        let lasts = self
            .opened
            .iter()
            .take_while(|opened| self.chart.opens(opened.name()).as_ref() == Some(*opened))
            .count();

        self.opened.truncate(lasts);

        if self.opened.is_empty() {
            self.opened.extend(self.chart.first());
        }
    }

    fn follows_the_choice(&mut self, foremost: Option<&Id>) {
        if self.followed.as_ref() == foremost {
            return;
        }

        self.followed = foremost.cloned();

        if let Some(holder) = foremost.and_then(|id| self.chart.holder_of(id))
            && self.opened.last() != Some(&holder)
        {
            self.opened = self.chart.path_to(&holder);
            self.lets_go();
        }
    }

    fn offers_a_graph(&self, ui: &mut Ui, bench: &mut Bench, model: &Id) {
        let told = Blank {
            icon: Some(Icon::States),
            title: "No graph of motion yet",
            line: "A graph turns from clip to clip as the character walks, runs and leaps",
        };
        let made = look::blank(ui, told, |ui| {
            look::primary(ui, true, Button::new(MAKES_A_GRAPH)).clicked()
        });

        if made && let Some(document) = &mut bench.document {
            let clip = self.chart.motion.clip.clone();

            if let Some(id) = makes_a_graph(document, model, &clip) {
                bench.choose(&id, false);
            }
        }
    }

    fn head(&mut self, ui: &mut Ui, bench: &mut Bench, at: &Opened) -> Vec<Asked> {
        let mut asked = Vec::new();

        look::head(ui, |ui| {
            ui.spacing_mut().item_spacing.x = look::TIGHT;

            let buttons = if self.plays { 2.0 } else { 3.0 };
            let room = ui.available_width() - buttons * (look::CONTROL + look::TIGHT);

            if let Some(back) = crumbs(ui, &self.opened, room) {
                self.opened.truncate(back + 1);
                self.lets_go();
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let is_drawn = !matches!(at, Opened::Repertoire(_));

                if is_drawn
                    && look::icon_button(ui, Icon::Region, FITS)
                        .on_hover_text(FITS)
                        .clicked()
                {
                    self.canvases.retain(|(_, opened), _| opened != at);
                }

                match at {
                    Opened::Graph(_) => {
                        if look::icon_button(ui, Icon::Add, MAKES_A_STATE)
                            .on_hover_text(MAKES_A_STATE)
                            .clicked()
                        {
                            asked.push(Asked::OnTheCanvas(canvas::Asked::MakeAState(
                                self.middle_of(bench, at),
                            )));
                        }
                    }

                    Opened::Space(space) => {
                        let clips = bench.moves.names(crate::moving::GAIT, crate::moving::CLIP);
                        let middle = self
                            .chart
                            .span_of(space)
                            .map(|[least, most]| (least + most) * 0.5);

                        look::icon_menu(ui, Icon::Add, ADDS_A_SAMPLE, |ui| {
                            look::long_menu(ui, |ui| {
                                if clips.is_empty() {
                                    ui.label("The model has no clips yet");
                                }

                                for clip in clips {
                                    if ui.button(clip).clicked() {
                                        asked.push(Asked::AddsASample(clip.to_owned(), middle));
                                    }
                                }
                            });
                        })
                        .on_hover_text(ADDS_A_SAMPLE);
                    }

                    Opened::Repertoire(_) => {}
                }

                if !self.plays {
                    let (icon, said) = if self.tried.is_some() {
                        (Icon::Pause, STOPS_PREVIEWING)
                    } else {
                        (Icon::Play, PREVIEWS)
                    };

                    if look::icon_toggle(ui, icon, said, self.tried.is_some())
                        .on_hover_text(said)
                        .clicked()
                    {
                        self.previews_or_stops(bench);
                    }
                }
            });
        });

        asked
    }

    fn middle_of(&self, bench: &Bench, at: &Opened) -> [f32; 2] {
        let key = bench
            .moves
            .whose()
            .cloned()
            .map(|model| (model, at.clone()));

        key.and_then(|key| self.canvases.get(&key))
            .map_or([0.0; 2], |canvas| canvas.middle())
    }

    fn previews_or_stops(&mut self, bench: &mut Bench) {
        if self.tried.take().is_none()
            && let Some(of) = bench.moves.whose().cloned()
        {
            bench.preview = None;
            self.tried = Some(Tried {
                of,
                given: BTreeMap::new(),
                fired: Vec::new(),
            });
        }
    }

    fn gives(&mut self, bench: &mut Bench, name: &str, given: Given) {
        let Some(of) = bench.moves.whose().cloned() else {
            return;
        };
        let tried = self.tried.get_or_insert_with(|| Tried {
            of,
            given: BTreeMap::new(),
            fired: Vec::new(),
        });

        bench.preview = None;

        if given == Given::Fired {
            tried.fired.push(name.to_owned());
        } else {
            tried.given.insert(name.to_owned(), given);
        }
    }

    fn given(&self, name: &str) -> Option<Given> {
        self.tried
            .as_ref()
            .and_then(|tried| tried.given.get(name))
            .copied()
    }

    fn number_of(&self, name: &str) -> Option<f32> {
        if let Some(given) = self.given(name).filter(|_| !self.plays) {
            return Some(match given {
                Given::Number(number) => number,
                Given::Flag(set) => f32::from(u8::from(set)),
                Given::Fired => 1.0,
            });
        }

        let live = self.live.as_ref().filter(|_| self.is_live());

        let own = |along: f32, across: f32| match name {
            ALONG => Some(along),
            ACROSS => Some(across),
            _ => None,
        };

        if let Some(live) = live {
            let valued = live.values.iter().find(|value| value.name == name);

            return valued
                .map(|value| {
                    if value.is == NUMBER {
                        value.number
                    } else {
                        f32::from(u8::from(value.set))
                    }
                })
                .or_else(|| own(live.along, live.across));
        }

        self.chart
            .values
            .iter()
            .map(|(_, value)| value)
            .find(|value| value.name == name)
            .map(|value| {
                if value.is == NUMBER {
                    value.number
                } else {
                    f32::from(u8::from(value.set))
                }
            })
            .or_else(|| own(self.chart.motion.along, self.chart.motion.across))
    }

    fn point_in(&self, space: &str) -> Option<[f32; 2]> {
        let [x, y] = self.chart.space(space).map_or_else(
            || [ALONG.to_owned(), ACROSS.to_owned()],
            |space| [space.x.clone(), space.y.clone()],
        );

        let is_flat = self
            .chart
            .space(space)
            .is_some_and(|space| space.y.is_empty());

        Some([
            self.number_of(&x)?,
            if is_flat { 0.0 } else { self.number_of(&y)? },
        ])
    }

    fn axes_of(&self, space: &str) -> [Option<String>; 2] {
        self.chart.space(space).map_or_else(
            || [Some(ALONG.to_owned()), Some(ACROSS.to_owned())],
            |space| {
                [
                    Some(space.x.clone()).filter(|x| !x.is_empty()),
                    Some(space.y.clone()).filter(|y| !y.is_empty()),
                ]
            },
        )
    }

    fn reach_of(&self, name: &str) -> [f32; 2] {
        let mut reach: Option<[f32; 2]> = None;

        let mut widen = |figure: f32| {
            let [least, most] = reach.get_or_insert([figure, figure]);

            *least = least.min(figure);
            *most = most.max(figure);
        };

        for space in self.chart.spaces() {
            let [x, y] = self.axes_of(space);
            let span = self.chart.span_of(space);

            for (axis, named) in [x, y].into_iter().enumerate() {
                if named.as_deref() == Some(name) {
                    span[axis].into_iter().for_each(&mut widen);
                }
            }
        }

        if !self.chart.repertoires.is_empty() {
            PACES_ASKED_FOR
                .into_iter()
                .filter(|(asked, _)| *asked == name)
                .flat_map(|(_, span)| span)
                .for_each(&mut widen);
        }

        for (_, way) in &self.chart.ways {
            let Ok(condition) = Condition::read(&way.when) else {
                continue;
            };

            for clause in condition.clauses() {
                if let Clause::Compares {
                    name: compared,
                    with,
                    ..
                } = clause
                    && compared == name
                {
                    widen(0.0);
                    widen(*with * ROOM_FOR_A_SLIDER_BEYOND);
                }
            }
        }

        if let Some(now) = self.number_of(name) {
            widen(now);
        }

        match reach {
            Some([least, most]) if most - least > f32::EPSILON => [least, most],
            Some([least, _]) => [least - 1.0, least + 1.0],
            None => [0.0, 1.0],
        }
    }

    fn does_on_the_canvas(
        &mut self,
        asked: canvas::Asked,
        bench: &mut Bench,
        (model, graph): (&Id, &str),
    ) {
        let hand = bench.hand();
        let chart = &self.chart;

        if let canvas::Asked::Open(id) = &asked {
            let opens = chart
                .state(id)
                .and_then(|state| self.chart.opens(&state.plays));

            if let Some(opens) = opens {
                self.opened.push(opens);
                self.lets_go();
            }

            return;
        }

        let Some(document) = &mut bench.document else {
            return;
        };

        let chooses = match asked {
            canvas::Asked::Choose(id) => Some(id),
            canvas::Asked::ChooseNothing => Some(model.clone()),
            canvas::Asked::MakeAState(at) => makes_a_state(document, chart, graph, at),

            canvas::Asked::Joins { from, to } => draws_a_way(document, chart, graph, &from, &to),

            canvas::Asked::Moves(id, to) => {
                moves_a_state(document, chart, &id, to, hand);
                None
            }

            canvas::Asked::Deletes(id) => {
                deletes_a_state(document, chart, &id);
                None
            }

            canvas::Asked::DeletesALine(id) => {
                deletes(document, DELETES_A_WAY, &id);
                None
            }

            canvas::Asked::Begins(id) => {
                begins_with(document, chart, &id);
                None
            }

            canvas::Asked::GivesUp => {
                document.takes_back(hand);
                None
            }

            canvas::Asked::Open(_) => None,
        };

        if let Some(id) = chooses {
            bench.choose(&id, false);
        }
    }

    fn does(&mut self, asked: Vec<Asked>, bench: &mut Bench, model: &Id, at: &Opened) {
        for ask in asked {
            match (ask, at) {
                (Asked::OnTheCanvas(ask), Opened::Graph(graph)) => {
                    self.does_on_the_canvas(ask, bench, (model, graph));
                }

                (ask, Opened::Space(space)) => self.does_in_a_space(ask, bench, space),
                _ => {}
            }
        }
    }

    fn does_in_a_space(&mut self, asked: Asked, bench: &mut Bench, space: &str) {
        let hand = bench.hand();

        if let Asked::PointsAt([x, y]) = asked {
            let [along, across] = self.axes_of(space);

            for (name, figure) in [(along, x), (across, y)] {
                if let Some(name) = name {
                    self.gives(bench, &name, Given::Number(figure));
                }
            }

            return;
        }

        let Some(document) = &mut bench.document else {
            return;
        };
        let chart = &self.chart;

        let chooses = match asked {
            Asked::Chooses(id) => Some(id),
            Asked::AddsASample(clip, to) => adds_a_sample(document, chart, space, &clip, to),

            Asked::MovesASample(id, to) => {
                moves_a_sample(document, chart, &id, to, hand);
                None
            }

            Asked::RemovesASample(id) => {
                deletes(document, REMOVES_A_SAMPLE, &id);
                None
            }

            Asked::GivesUp => {
                document.takes_back(hand);
                None
            }

            Asked::OnTheCanvas(_) | Asked::PointsAt(_) => None,
        };

        if let Some(id) = chooses {
            bench.choose(&id, false);
        }
    }
}

fn crumbs(ui: &mut Ui, opened: &[Opened], room: f32) -> Option<usize> {
    let count = opened.len().max(1) as f32;
    let between = look::ICON;

    let each = ((room - between * (count - 1.0)) / count).max(look::CONTROL);
    let mut back = None;

    for (at, step) in opened.iter().enumerate() {
        if at > 0 {
            let (rect, _) = ui.allocate_exact_size(vec2(between, look::CONTROL), Sense::hover());

            Icon::Closed.paint(ui.painter(), rect.center(), look::DIM);
        }

        let said = step.name();
        let wide = ui
            .painter()
            .layout_no_wrap(
                said.to_owned(),
                egui::FontId::proportional(look::BODY),
                look::TEXT,
            )
            .size()
            .x
            + look::PAD;
        let is_last = at + 1 == opened.len();

        let (rect, response) = ui.allocate_exact_size(
            vec2(wide.min(each), look::CONTROL),
            if is_last {
                Sense::hover()
            } else {
                Sense::click()
            },
        );
        let colour = if is_last {
            look::TEXT
        } else if response.hovered() {
            look::BRIGHT
        } else {
            look::QUIET
        };

        look::named(ui, &response, said);

        if look::name(ui, rect.shrink2(vec2(look::SMALL * 0.5, 0.0)), said, colour) {
            response.clone().on_hover_text(said);
        }

        if response.clicked() {
            back = Some(at);
        }
    }

    back
}

fn is_a_trigger(is: &str) -> bool {
    is == TRIGGER
}
