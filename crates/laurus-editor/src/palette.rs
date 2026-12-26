use egui::{
    Align2, Color32, Context, FontId, Id, Key, Modal, Modifiers, Rect, ScrollArea, Sense,
    TextFormat, Ui, epaint::text::LayoutJob, text::TextWrapping, vec2,
};
use laurus_scene::Id as OfAnEntity;

use crate::{
    bench::{Ask, Bench},
    commands,
    dock::{Pane, workspaces::Workspace},
    figuring::is_a_figure,
    files::{Found, Kind},
    glyph::Icon,
    look::{self, Marked},
    panels::tree::{ADDABLE, glyph_of},
    settings::{Section, TOOLS},
};

pub mod sought;

use sought::Matched;
pub use sought::matched;

pub const SOUGHT: &str = "Search commands, entities, files and settings";
pub const FINDS_NOTHING: &str = "Nothing is called that";
const WIDEST: f32 = 640.0;
const HIGHEST: f32 = 420.0;
const MOST_SHOWN: usize = 200;
const BELOW_THE_BAR: f32 = look::BAR + look::PAD;
const LINE: f32 = 28.0;
const SHARE_OF_THE_NAME: f32 = 0.62;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Among {
    #[default]
    All,
    Commands,
    Entities,
    Files,
    Settings,
}

impl Among {
    const ALL: [Self; 5] = [
        Self::All,
        Self::Commands,
        Self::Entities,
        Self::Files,
        Self::Settings,
    ];

    const fn said(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Commands => "Commands",
            Self::Entities => "Entities",
            Self::Files => "Files",
            Self::Settings => "Settings",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Goes {
    Does(usize),
    Asks(String),
    Adds(usize),
    Takes(usize),
    Turns(Workspace),
    Shows(Pane),
    Chooses(OfAnEntity),
    Opens(Found),
    Sets(Section),
    CopiesThePart(&'static str),
    PutsBack(&'static str),
}

struct Entry {
    said: String,
    aside: String,
    keys: String,
    icon: Icon,
    among: Among,
    goes: Goes,
}

struct Shown {
    entry: usize,
    matched: Matched,
}

#[derive(Default)]
pub struct Palette {
    is_open: bool,
    typed: String,
    among: Among,
    entries: Vec<Entry>,
    shown: Vec<Shown>,
    at: usize,
    looked_for: Option<(String, Among)>,
    scrolls: bool,
}

fn entry(among: Among, icon: Icon, said: impl Into<String>, goes: Goes) -> Entry {
    Entry {
        said: said.into(),
        aside: String::new(),
        keys: String::new(),
        icon,
        among,
        goes,
    }
}

fn of_commands(bench: &Bench) -> Vec<Entry> {
    let commands = commands::ALL
        .iter()
        .enumerate()
        .filter(|(_, command)| command.is_possible(bench))
        .map(|(at, command)| Entry {
            keys: command.keys.to_owned(),
            aside: command.says.to_owned(),
            ..entry(Among::Commands, command.icon, command.said, Goes::Does(at))
        });
    let workspaces = Workspace::ALL.into_iter().map(|workspace| Entry {
        aside: workspace.says().to_owned(),
        ..entry(
            Among::Commands,
            workspace.icon(),
            format!("{} workspace", workspace.title()),
            Goes::Turns(workspace),
        )
    });
    let panes = Pane::ALL.into_iter().map(|pane| {
        entry(
            Among::Commands,
            pane.icon(),
            format!("Show {}", pane.title()),
            Goes::Shows(pane),
        )
    });
    let of_the_scene = |entries: Vec<Entry>| bench.document.is_some().then_some(entries);

    let tools = TOOLS
        .iter()
        .zip(bench.tool_keys)
        .enumerate()
        .map(|(at, ((setting, _, icon, _), key))| Entry {
            keys: key.name().to_owned(),
            ..entry(
                Among::Commands,
                *icon,
                format!("{} tool", setting.label),
                Goes::Takes(at),
            )
        })
        .collect();
    let of_its_own = bench
        .tooling
        .each()
        .map(|tool| Entry {
            aside: tool.about.says.clone(),
            keys: bench
                .tooling
                .key_text(&tool.about.name)
                .unwrap_or_default()
                .to_owned(),
            ..entry(
                Among::Commands,
                Icon::Hammer,
                tool.about.name.as_str(),
                Goes::Asks(tool.about.name.clone()),
            )
        })
        .collect();
    let adds = ADDABLE
        .iter()
        .enumerate()
        .map(|(at, kind)| {
            entry(
                Among::Commands,
                kind.icon,
                format!("Add {}", kind.said.to_lowercase()),
                Goes::Adds(at),
            )
        })
        .collect();

    commands
        .chain(of_the_parts(bench))
        .chain(workspaces)
        .chain(of_the_scene(panes.collect()).into_iter().flatten())
        .chain(of_the_scene(tools).into_iter().flatten())
        .chain(of_the_scene(of_its_own).into_iter().flatten())
        .chain(of_the_scene(adds).into_iter().flatten())
        .collect()
}

fn of_the_parts(bench: &Bench) -> Vec<Entry> {
    let Some(document) = &bench.document else {
        return Vec::new();
    };

    document
        .parts_of_what_is(bench.whose_part_is_copied())
        .into_iter()
        .flat_map(|part| {
            let copies = entry(
                Among::Commands,
                Icon::Copy,
                format!("Copy {part} part"),
                Goes::CopiesThePart(part),
            );
            let puts_back = document.differs_as_made(&bench.chosen, part).then(|| {
                entry(
                    Among::Commands,
                    Icon::Undo,
                    format!("Put {part} part back as made"),
                    Goes::PutsBack(part),
                )
            });

            [Some(copies), puts_back].into_iter().flatten()
        })
        .collect()
}

fn of_settings(has_a_game: bool) -> impl Iterator<Item = Entry> {
    Section::all()
        .filter(move |section| has_a_game || !section.is_of_the_game())
        .flat_map(|section| {
            let whose = if section.is_of_the_game() {
                "Game"
            } else {
                "Editor"
            };
            let within = format!("{whose}, {}", section.title());

            section.settings().into_iter().map(move |setting| Entry {
                aside: within.clone(),
                ..entry(
                    Among::Settings,
                    section.icon(),
                    setting.title(),
                    Goes::Sets(section),
                )
            })
        })
}

fn of_entities(bench: &Bench) -> impl Iterator<Item = Entry> {
    bench
        .document
        .iter()
        .flat_map(|document| &document.scene().entities)
        .map(|(id, written)| {
            let own = id.as_str().rsplit('/').next().unwrap_or(id.as_str());
            let said = written.name.as_deref().unwrap_or(own);
            let aside = if said == id.as_str() { "" } else { id.as_str() };

            Entry {
                aside: aside.to_owned(),
                ..entry(
                    Among::Entities,
                    glyph_of(written),
                    said,
                    Goes::Chooses(id.clone()),
                )
            }
        })
}

fn of_files(bench: &Bench) -> impl Iterator<Item = Entry> {
    bench.files.all().map(|found| {
        let (folder, name) = found.file.rsplit_once('/').unwrap_or(("", &found.file));

        Entry {
            aside: folder.to_owned(),
            ..entry(
                Among::Files,
                found.kind.glyph(),
                name,
                Goes::Opens(found.clone()),
            )
        }
    })
}

fn goes(bench: &mut Bench, context: &Context, goes: Goes) {
    match goes {
        Goes::Does(at) => (commands::ALL[at].does)(bench, context),
        Goes::Asks(name) => bench.asks_for_a_tool(&name),
        Goes::Adds(at) => ADDABLE[at].is_added(bench),
        Goes::CopiesThePart(part) => bench.copies_a_part(context, part),
        Goes::PutsBack(part) => bench.puts_back_as_made(part),
        Goes::Takes(at) => bench.tool = TOOLS[at].1,
        Goes::Turns(workspace) => bench.asks.push(Ask::TurnTo(workspace)),
        Goes::Shows(pane) => bench.asks.push(Ask::Show(pane)),
        Goes::Sets(section) => bench.asks.push(Ask::SettingsAt(section)),

        Goes::Chooses(id) => {
            bench.choose(&id, false);
            bench.scrolls_to_the_foremost = true;
            bench.asks.push(Ask::Frame);
        }

        Goes::Opens(found) => match (found.kind, bench.files.path_of(&found)) {
            (Kind::Scene, Some(path)) => bench.asks.push(Ask::OpenThis(path)),
            (Kind::Script | Kind::Shader, _) => bench.asks.push(Ask::OpenScript(found.file)),
            (Kind::Material, _) => bench.asks.push(Ask::OpenMaterial(found.file)),

            (Kind::Model, _) if is_a_figure(&found.file) => {
                bench.asks.push(Ask::OpenFigure(found.file));
            }

            (Kind::Effect, _) => bench.asks.push(Ask::OpenNodes(found.file)),
            (Kind::Story, _) => bench.asks.push(Ask::OpenStory(found.file)),
            (Kind::Values, _) => bench.asks.push(Ask::OpenShared(Some(found.file))),
            _ => bench.asks.push(Ask::Reveal(found.file)),
        },
    }
}

impl Palette {
    pub const fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn opens(&mut self, bench: &Bench) {
        *self = Self {
            is_open: true,
            entries: of_commands(bench),
            ..Self::default()
        };
        self.entries.extend(of_settings(bench.document.is_some()));
        self.entries.extend(of_files(bench));
        self.entries.extend(of_entities(bench));
    }

    pub fn types(&mut self, typed: &str) {
        typed.clone_into(&mut self.typed);
    }

    pub fn closes(&mut self) {
        *self = Self::default();
    }

    fn looks(&mut self) {
        let is_current = self
            .looked_for
            .as_ref()
            .is_some_and(|(typed, among)| *typed == self.typed && *among == self.among);

        if is_current {
            return;
        }

        let sought = self.typed.trim().to_lowercase();
        let mut shown: Vec<Shown> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| self.among == Among::All || entry.among == self.among)
            .filter_map(|(at, entry)| {
                Some(Shown {
                    entry: at,
                    matched: matched(&entry.said, &entry.aside, &sought)?,
                })
            })
            .collect();

        if !sought.is_empty() {
            shown.sort_by_key(|shown| (std::cmp::Reverse(shown.matched.score), shown.entry));
        }

        shown.truncate(MOST_SHOWN);

        self.shown = shown;
        self.at = 0;
        self.scrolls = true;
        self.looked_for = Some((self.typed.clone(), self.among));
    }

    fn hears_the_keys(&mut self, ui: &Ui) -> bool {
        let pressed = |key| ui.input_mut(|input| input.count_and_consume_key(Modifiers::NONE, key));
        let steps = [
            (Key::ArrowDown, 1),
            (Key::ArrowUp, -1),
            (Key::PageDown, 8),
            (Key::PageUp, -8),
        ]
        .into_iter()
        .map(|(key, by)| pressed(key) as isize * by)
        .sum::<isize>();

        if steps != 0 && !self.shown.is_empty() {
            let last = self.shown.len() as isize - 1;
            let next = self.at as isize + steps;

            self.at = match (steps, next) {
                (1, next) if next > last => 0,
                (-1, next) if next < 0 => last as usize,
                (_, next) => next.clamp(0, last) as usize,
            };
            self.scrolls = true;
        }

        for (held, by) in [
            (Modifiers::NONE, 1),
            (Modifiers::SHIFT, Among::ALL.len() - 1),
        ] {
            if ui.input_mut(|input| input.consume_key(held, Key::Tab)) {
                self.among = Among::ALL[(self.among as usize + by) % Among::ALL.len()];
            }
        }

        pressed(Key::Enter) > 0
    }

    pub fn show(&mut self, context: &Context, bench: &mut Bench) {
        if !self.is_open {
            return;
        }

        let id = Id::unique("palette");
        let room = context.content_rect();
        let width = (room.width() - 2.0 * look::INDENT).clamp(0.0, WIDEST);
        let high = (room.height() - BELOW_THE_BAR - look::STATUS - 3.0 * look::BAR)
            .clamp(3.0 * LINE, HIGHEST);
        let area = Modal::default_area(id).anchor(Align2::CENTER_TOP, vec2(0.0, BELOW_THE_BAR));

        let modal = Modal::new(id)
            .area(area)
            .frame(egui::Frame::window(&context.global_style()).inner_margin(look::PAD))
            .backdrop_color(Color32::from_black_alpha(96))
            .show(context, |ui| {
                ui.set_width(width);

                let enters = self.hears_the_keys(ui);

                self.field(ui);
                ui.add_space(look::SMALL);
                self.scopes(ui);
                self.looks();
                ui.add_space(look::SMALL);
                self.rows(ui, high, enters)
            });

        if let Some(chosen) = modal.inner {
            self.closes();
            goes(bench, context, chosen);
        } else if modal.should_close() {
            self.closes();
        }
    }

    fn field(&mut self, ui: &mut Ui) {
        let field = ui.add(
            look::field(&mut self.typed)
                .prefix(Icon::Search.toned(look::QUIET))
                .hint_text(SOUGHT)
                .font(FontId::proportional(look::HEADING))
                .margin(vec2(look::PAD, look::GAP))
                .desired_width(f32::INFINITY),
        );

        field.request_focus();
    }

    fn scopes(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            look::segments(ui, |ui| {
                for among in Among::ALL {
                    look::choice(ui, &mut self.among, among, among.said())
                        .on_hover_text("Tab goes to the next of these");
                }
            });
        });
    }

    fn rows(&mut self, ui: &mut Ui, high: f32, enters: bool) -> Option<Goes> {
        let mut chosen = None;

        ui.spacing_mut().item_spacing.y = 0.0;
        ui.set_min_height(high);

        if self.shown.is_empty() {
            look::blank(
                ui,
                look::Blank {
                    icon: Some(Icon::Search),
                    title: FINDS_NOTHING,
                    line: "Try fewer letters, or look among all of it.",
                },
                |_| {},
            );

            return None;
        }

        let mut scroll = ScrollArea::vertical()
            .id_salt("found")
            .max_height(high)
            .auto_shrink(false);

        if std::mem::take(&mut self.scrolls) {
            let offset = ui.data(|data| data.get_temp::<f32>(Id::unique("palette offset")));
            let (top, bottom) = (self.at as f32 * LINE, (self.at + 1) as f32 * LINE);

            let seen = offset
                .unwrap_or_default()
                .clamp((bottom - high).max(0.0), top);

            scroll = scroll.vertical_scroll_offset(seen);
        }

        let shown = scroll.show_rows(ui, LINE, self.shown.len(), |ui, rows| {
            for at in rows {
                let entry = &self.entries[self.shown[at].entry];
                let (rect, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), LINE), Sense::click());
                let marked = if at == self.at {
                    Marked::Foremost
                } else {
                    Marked::Not
                };

                look::band(ui, &response, marked);
                look::named(ui, &response, &entry.said);
                paint(ui, rect, entry, &self.shown[at].matched);

                if response.clicked() || (enters && at == self.at) {
                    chosen = Some(entry.goes.clone());
                }
            }
        });

        ui.data_mut(|data| {
            data.insert_temp(Id::unique("palette offset"), shown.state.clamped_offset().y);
        });

        chosen.or_else(|| {
            enters
                .then(|| self.shown.get(self.at))
                .flatten()
                .map(|shown| self.entries[shown.entry].goes.clone())
        })
    }
}

fn paint(ui: &Ui, rect: Rect, entry: &Entry, matched: &Matched) {
    let mut within = rect.shrink2(vec2(look::SPACE, 0.0));

    entry.icon.paint(
        ui.painter(),
        within.left_center() + vec2(look::ICON * 0.5, 0.0),
        look::QUIET,
    );
    within.min.x += look::ICON + look::PAD;

    if !entry.keys.is_empty() {
        let keys = ui.painter().layout_no_wrap(
            entry.keys.clone(),
            FontId::new(look::SMALL_TYPE, look::medium()),
            look::QUIET,
        );
        let at = Align2::RIGHT_CENTER
            .align_size_within_rect(keys.size(), within.with_max_x(within.right() - look::SMALL));

        ui.painter().rect_filled(
            at.expand2(vec2(look::GAP, look::TIGHT)),
            look::NESTED,
            look::HOVERED,
        );
        ui.painter().galley(at.min, keys, look::QUIET);
        within.max.x = at.left() - look::SPACE;
    }

    let mut job = LayoutJob {
        wrap: TextWrapping::truncate_at_width(if entry.aside.is_empty() {
            within.width()
        } else {
            within.width() * SHARE_OF_THE_NAME
        }),
        ..LayoutJob::default()
    };

    for (at, letter) in entry.said.char_indices() {
        let is_matched = matched.at.contains(&at);
        let mut bytes = [0; 4];

        job.append(
            letter.encode_utf8(&mut bytes),
            0.0,
            TextFormat {
                font_id: FontId::new(look::BODY, look::medium()),
                color: if is_matched { look::ACCENT } else { look::TEXT },
                ..TextFormat::default()
            },
        );
    }

    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let start = Align2::LEFT_CENTER
        .align_size_within_rect(galley.size(), within)
        .min;

    within.min.x += galley.size().x + look::SPACE;
    ui.painter().galley(start, galley, look::TEXT);
    look::said_in(
        ui,
        within,
        &entry.aside,
        look::DIM,
        FontId::proportional(look::SMALL_TYPE),
    );
}
