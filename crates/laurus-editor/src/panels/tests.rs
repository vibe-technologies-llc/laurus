use egui::{Color32, Rect, Role, ScrollArea, Sense, Ui, vec2};
use laurus_runtime::{ReachedByTests, TestsChosen, share_reached as share};

use crate::{
    aloud::{self, End, Laid, Shown, Thing},
    bench::{Ask, Bench},
    glyph::Icon,
    log::with_its_causes,
    look::{self, Marked},
    testing::{Key, Outcome, Spot, TestFile, Testing},
};

pub const NAMED: &str = "Tests";
pub const RUNS_ALL: &str = "Run all";
pub const RUNS_THE_CHOSEN: &str = "Run chosen";
pub const STOPS: &str = "Stop";
pub const COUNTS_WHAT_IS_REACHED: &str = "Count what is reached";
const REACHED: &str = "reached";
pub const PLAYS_WHAT_IS_SAVED: &str = "Tests play what is on the disk, not what is unsaved";
const ROOM_FOR_STATE: f32 = 320.0;
const WIDTH_OF_A_STATE: f32 = 130.0;
const LISTING: &str = "Reading the tests…";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    NotRun,
    Running,
    Held,
    Fallen,
}

#[derive(Clone, Debug, PartialEq)]
struct Row {
    of: (Key, usize),
    depth: u8,
    icon: Icon,
    tone: Color32,
    said: String,
    state: String,
    name: String,
    goes: Option<Spot>,
    opens_on_a_click: bool,
    is_run: bool,
}

#[derive(Default)]
pub struct Tests {
    rows: Vec<Row>,
    made_of: Option<u64>,
    stands_on: Option<(Key, usize)>,
    is_pressed: bool,
}

impl State {
    fn of(testing: &Testing, key: &Key, outcome: Option<&Outcome>) -> Self {
        match outcome {
            _ if testing.running() == Some(key) => Self::Running,
            None => Self::NotRun,
            Some(outcome) if outcome.has_held => Self::Held,
            Some(_) => Self::Fallen,
        }
    }

    const fn says(self) -> &'static str {
        match self {
            Self::NotRun => "not run",
            Self::Running => "running",
            Self::Held => "holds",
            Self::Fallen => "fails",
        }
    }

    const fn icon(self) -> Icon {
        match self {
            Self::NotRun => Icon::Flag,
            Self::Running => Icon::Play,
            Self::Held => Icon::Check,
            Self::Fallen => Icon::Failure,
        }
    }

    const fn tone(self) -> Color32 {
        match self {
            Self::NotRun => look::QUIET,
            Self::Running => look::ACCENT,
            Self::Held => look::SUCCESS,
            Self::Fallen => look::WRONG,
        }
    }
}

fn details(rows: &mut Vec<Row>, key: &Key, outcome: &Outcome, depth: u8) {
    for (at, line) in outcome.said.iter().enumerate() {
        rows.push(Row {
            of: (key.clone(), at + 1),
            depth,
            icon: Icon::NextLine,
            tone: look::DIM,
            said: line.trim().to_owned(),
            state: String::new(),
            name: line.trim().to_owned(),
            goes: outcome.spot.clone(),
            opens_on_a_click: !outcome.has_held,
            is_run: true,
        });
    }
}

fn rows_of_a_file(testing: &Testing, file: &TestFile, rows: &mut Vec<Row>) {
    let key: Key = (file.file.clone(), None);
    let unread = testing.outcome_of(&key).or(file.unread.as_ref());

    let states: Vec<State> = file
        .cases
        .iter()
        .map(|case| {
            let key = (file.file.clone(), Some(case.name.clone()));

            State::of(testing, &key, testing.outcome_of(&key))
        })
        .collect();
    let held = states.iter().filter(|state| **state == State::Held).count();

    let state = if unread.is_some() || states.contains(&State::Fallen) {
        State::Fallen
    } else if states.contains(&State::Running) {
        State::Running
    } else if held == states.len() && held > 0 {
        State::Held
    } else {
        State::NotRun
    };
    let said = if unread.is_some() {
        "cannot be read".to_owned()
    } else {
        format!("{held} of {} hold", states.len())
    };

    rows.push(Row {
        of: (key.clone(), 0),
        depth: 0,
        icon: state.icon(),
        tone: state.tone(),
        name: format!("{}, {said}", file.file),
        said: file.file.clone(),
        state: said,
        goes: unread.and_then(|unread| unread.spot.clone()).or(Some(Spot {
            path: file.path.clone(),
            line: 1,
        })),
        opens_on_a_click: unread.is_some(),
        is_run: true,
    });

    if let Some(unread) = unread {
        details(rows, &key, unread, 1);
    }

    for (case, state) in file.cases.iter().zip(states) {
        let key = (file.file.clone(), Some(case.name.clone()));
        let outcome = testing.outcome_of(&key);
        let fell = outcome.filter(|outcome| !outcome.has_held);

        let timed = match outcome {
            Some(outcome) if state != State::Running => {
                format!("{} {:.1} s", state.says(), outcome.seconds)
            }

            _ => state.says().to_owned(),
        };

        rows.push(Row {
            of: (key.clone(), 0),
            depth: 1,
            icon: state.icon(),
            tone: state.tone(),
            name: format!("{}, {timed}, of {}", case.name, file.file),
            said: case.name.clone(),
            state: timed,
            goes: fell
                .and_then(|fell| fell.spot.clone())
                .or_else(|| Some(case.spot.clone())),
            opens_on_a_click: fell.is_some(),
            is_run: true,
        });

        if let Some(outcome) = outcome {
            details(rows, &key, outcome, 2);
        }
    }
}

fn share_of(reached: usize, may_run: usize) -> String {
    format!("{}% reached", share(reached, may_run))
}

fn rows_of_what_is_reached(reached: &ReachedByTests, rows: &mut Vec<Row>) {
    let (ran, may_run) = reached.lines();

    let in_all = share_of(ran, may_run);

    rows.push(Row {
        of: ((REACHED.to_owned(), None), 0),
        depth: 0,
        icon: Icon::Script,
        tone: look::QUIET,
        said: "Scripts".to_owned(),
        name: format!("Scripts, {in_all}"),
        state: in_all,
        goes: None,
        opens_on_a_click: false,
        is_run: false,
    });

    for file in &reached.files {
        let state = if file.is_loaded {
            share_of(file.reached.len(), file.may_run.len())
        } else {
            "not loaded".to_owned()
        };
        let line = file.not_reached().next().unwrap_or(1);

        rows.push(Row {
            of: ((REACHED.to_owned(), Some(file.file.clone())), 0),
            depth: 1,
            icon: Icon::Script,
            tone: look::DIM,
            said: file.file.clone(),
            name: format!("{}, {state}", file.file),
            state,
            goes: Some(Spot {
                path: file.path.clone(),
                line,
            }),
            opens_on_a_click: true,
            is_run: false,
        });
    }
}

impl Row {
    fn paints(&self, ui: &Ui, rect: Rect) {
        let within = rect.shrink2(vec2(look::PAD, 0.0));
        let within = within.with_min_x(within.left() + f32::from(self.depth) * look::ICON);
        let icon = within.left_center() + vec2(look::ICON * 0.5, 0.0);
        let mut said = within.with_min_x(within.left() + look::ICON + look::GAP);

        self.icon.paint(ui.painter(), icon, self.tone);

        if !self.state.is_empty() && rect.width() >= ROOM_FOR_STATE {
            let state = said.with_min_x(said.right() - WIDTH_OF_A_STATE);

            said.max.x = state.left() - look::GAP;
            look::name(ui, state, &self.state, look::DIM);
        }

        let colour = if self.depth == 2 {
            look::QUIET
        } else {
            look::TEXT
        };

        look::name(ui, said, &self.said, colour);
    }

    fn chosen(&self) -> Option<TestsChosen> {
        self.is_run.then(|| match &self.of.0 {
            (file, None) => TestsChosen::File(file.clone()),

            (file, Some(case)) => TestsChosen::Case {
                file: file.clone(),
                case: case.clone(),
            },
        })
    }

    fn opens(&self, asks: &mut Vec<Ask>) {
        if let Some(Spot { path, line }) = self.goes.clone() {
            asks.push(Ask::GoToLine { path, line });
        }
    }
}

impl Tests {
    fn follows(&mut self, testing: &Testing) {
        if self.made_of == Some(testing.revision()) {
            return;
        }

        self.rows.clear();

        if let Some(Ok(files)) = testing.known() {
            for file in files {
                rows_of_a_file(testing, file, &mut self.rows);
            }

            if let Some(reached) = testing.reached() {
                rows_of_what_is_reached(reached, &mut self.rows);
            }
        }

        self.made_of = Some(testing.revision());
    }

    fn standing(&self) -> Option<usize> {
        let (key, line) = self.stands_on.as_ref()?;

        self.rows
            .iter()
            .position(|row| row.of.0 == *key && row.of.1 == *line)
            .or_else(|| self.rows.iter().position(|row| row.of.0 == *key))
    }

    fn head(&self, ui: &mut Ui, bench: &mut Bench) {
        let chosen = self.standing().and_then(|at| self.rows[at].chosen());

        look::head(ui, |ui| {
            if ui.button(RUNS_ALL).clicked() {
                bench.testing.runs(TestsChosen::All);
            }

            if ui
                .add_enabled(chosen.is_some(), egui::Button::new(RUNS_THE_CHOSEN))
                .clicked()
                && let Some(chosen) = chosen
            {
                bench.testing.runs(chosen);
            }

            if ui
                .add_enabled(bench.testing.is_running(), egui::Button::new(STOPS))
                .clicked()
            {
                bench.testing.stops();
            }

            ui.checkbox(&mut bench.testing.counts, COUNTS_WHAT_IS_REACHED);
        });

        let is_unsaved = bench
            .document
            .as_ref()
            .is_some_and(crate::document::Document::is_unsaved)
            || !bench.scripts.unsaved().is_empty();

        if is_unsaved {
            look::quiet(ui, PLAYS_WHAT_IS_SAVED);
        }

        if let Some(failed) = bench.testing.failed() {
            look::quiet(ui, &with_its_causes(failed));
        }

        look::rule(ui);
    }

    pub fn show(&mut self, ui: &mut Ui, bench: &mut Bench) {
        ui.spacing_mut().item_spacing.y = 0.0;

        if bench.project.is_none() {
            look::nothing(
                ui,
                Icon::Check,
                "No project is open",
                "A game's own tests are those of a project",
            );

            return;
        }

        bench.testing.is_looked_at();
        self.follows(&bench.testing);
        self.head(ui, bench);
        self.follows(&bench.testing);

        match bench.testing.known() {
            None => look::nothing(ui, Icon::Check, LISTING, ""),

            Some(Err(error)) => {
                let said = with_its_causes(error);

                look::nothing(ui, Icon::Failure, "The tests could not be read", &said);
            }

            Some(Ok(files)) if files.is_empty() => look::nothing(
                ui,
                Icon::Check,
                "No tests",
                "A test is a script among the tests of the project",
            ),

            Some(Ok(_)) => self.lists(ui, bench),
        }
    }

    fn lists(&mut self, ui: &mut Ui, bench: &mut Bench) {
        let rows = std::mem::take(&mut self.rows);

        ScrollArea::vertical().auto_shrink(false).show_rows(
            ui,
            look::ROW,
            rows.len(),
            |ui, seen| {
                let first = ui
                    .max_rect()
                    .translate(vec2(0.0, -(seen.start as f32) * look::ROW));
                let laid = Laid {
                    first: first.with_max_y(first.top() + look::ROW),
                    columns: 1,
                    across: 0.0,
                    down: look::ROW,
                };

                self.steps(ui, &rows, (&laid, seen.start), bench);

                for at in seen {
                    let row = &rows[at];
                    let (rect, _) = ui
                        .allocate_exact_size(vec2(ui.available_width(), look::ROW), Sense::hover());
                    let response =
                        ui.interact(rect, ui.make_persistent_id(("test", at)), Sense::CLICK);
                    let marked = if self.stands_on.as_ref() == Some(&row.of) {
                        Marked::Foremost
                    } else {
                        Marked::Not
                    };

                    look::band(ui, &response, marked);
                    row.paints(ui, rect);

                    if response.clicked() {
                        self.stands_on = Some(row.of.clone());
                        self.is_pressed = true;

                        if row.opens_on_a_click {
                            row.opens(&mut bench.asks);
                        }
                    }

                    response.on_hover_text(&row.name);
                }
            },
        );

        self.rows = rows;
    }

    fn steps(&mut self, ui: &Ui, rows: &[Row], (laid, seen): (&Laid, usize), bench: &mut Bench) {
        let within = ui.clip_rect();
        let stop = aloud::stop(ui, within, "tests", NAMED);

        if std::mem::take(&mut self.is_pressed) {
            aloud::is_pressed_into(&stop);
        }

        aloud::ring(ui, &stop, within);

        let stands_on = self
            .stands_on
            .as_ref()
            .and_then(|of| rows.iter().position(|row| row.of == *of));
        let told = aloud::things(
            ui,
            &stop,
            stands_on.as_ref(),
            aloud::about(rows.len(), stands_on, seen).map(|at| Thing {
                of: at,
                shown: Shown::At(laid.at(at).intersect(within)),
                is: Role::Button,
                name: rows[at].name.clone(),
                is_chosen: stands_on == Some(at),
            }),
        );

        aloud::stands_at(ui, &stop, stands_on.map(|at| laid.at(at)));

        let pressed = aloud::pressed(ui, &stop);
        let by = pressed.goes.down + pressed.pages * laid.a_page(ui);

        let goes = match pressed.ends_at {
            Some(End::First) => aloud::after(rows.len(), Some(0), 0),
            Some(End::Last) => aloud::after(rows.len(), None, -1),
            None if by != 0 => aloud::after(rows.len(), stands_on, by),
            None => None,
        };

        if let Some(to) = told.or(goes) {
            self.stands_on = rows.get(to).map(|row| row.of.clone());
            ui.scroll_to_rect(laid.at(to), None);
        }

        if pressed.opens
            && let Some(row) = self
                .stands_on
                .as_ref()
                .and_then(|of| rows.iter().find(|row| row.of == *of))
        {
            row.opens(&mut bench.asks);
        }
    }
}
