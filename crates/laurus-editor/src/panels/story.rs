mod adding;
pub mod people;
pub mod side;
pub mod sidebar;
pub mod trying;
pub mod voiced;
pub mod worded;

use std::collections::{BTreeMap, btree_map::Entry};

use egui::{
    Button, Color32, Label, Layout, Rect, RichText, Sense, Ui, UiBuilder, emath::GuiRounding, vec2,
};
use laurus_scene::{
    Id, Value,
    story::{Does, Fault, Node, Sets, Spoken, Way},
};

use self::trying::{STOPS_TRYING, TRIES};
use crate::{
    aloud,
    bench::{Ask, Bench},
    glyph::Icon,
    look::{self, Blank},
    panels::{
        canvas::{
            Canvas, FITS,
            side::drawn_and_its_side,
            wired::{
                self, Asked, Boxed, Deed, Held, Line, Passes, Pictured as Portrait, Port, Seen,
            },
        },
        inspector::material::name_of,
        viewport::Sight,
    },
    pictured::{Look, Pictured},
    speaking::Speaking,
    storying::{COMES_IN, OfAStory, Told},
};

pub const ADDS_A_NODE: &str = "Add to the story";
pub const MAKES_A_STORY: &str = "Make a story";
pub const NODES_OF_A_STORY: &str = "Nodes of the story";
pub const SHOWS_THE_SIDEBAR: &str = "Stories, people and variables";
pub const SHOWS_IT_OVER_THE_SCENE: &str = "Show the line over the scene";
const OPENS_ITS_CUTSCENE: &str = "Open its cutscene in the Timeline";
const GOES_INTO_ITS_STORY: &str = "Open the story it goes on in";
const NOTHING_LEADS_TO_IT: &str = "nothing leads to it";
pub const WIDE: f32 = 240.0;
const STRIP: f32 = 26.0;
const SIDEBAR: f32 = 216.0;
const SHARE_OF_A_SIDEBAR: f32 = 0.4;
const LEAST_WIDE_FOR_A_SIDEBAR: f32 = 1000.0;
const LEAST_WIDE_TO_STAND_BESIDE: f32 = 640.0;
const LEAST_WIDE_FOR_A_SIDE: f32 = 300.0;
pub const LINES_SHOWN: usize = 3;
const MOST_FAULTS_SHOWN: usize = 3;
const MOST_OFFERED: usize = 6;
const LEAST_HIGH_FOR_THE_SCENE: f32 = 620.0;
const SHARE_OF_THE_SCENE: f32 = 0.42;
const AS_WIDE_AS_HIGH: f32 = 16.0 / 9.0;

type Portraits = BTreeMap<String, Option<Portrait>>;

#[derive(Default)]
pub struct Story {
    pub is_shown: bool,
    pub shows_the_scene_in: Option<Rect>,
    pub is_the_view_beside: bool,
    is_seen_over_the_scene: bool,
    canvases: BTreeMap<String, Canvas>,
    held: Option<Held>,
    returns_to_the_canvas: bool,
}

pub const fn kind_of(does: &Does) -> &'static str {
    match does {
        Does::Talk { .. } => "Talk",
        Does::Question { .. } => "Question",
        Does::If { .. } => "Turn",
        Does::Set { .. } => "Set a variable",
        Does::Told { .. } => "Tell the scripts",
        Does::Staged { .. } => "Play a cutscene",
        Does::Jump { .. } => "Another story",
        Does::Chance { .. } => "Chance",
    }
}

const fn icon_of(does: &Does) -> Icon {
    match does {
        Does::Talk { .. } => Icon::Talk,
        Does::Question { .. } => Icon::List,
        Does::If { .. } | Does::Chance { .. } => Icon::Branch,
        Does::Set { .. } => Icon::Adjust,
        Does::Told { .. } => Icon::Script,
        Does::Staged { .. } => Icon::Timeline,
        Does::Jump { .. } => Icon::Open,
    }
}

const fn colour_among(does: &Does) -> Color32 {
    match does {
        Does::Talk { .. } => look::ACCENT,
        Does::Question { .. } => look::NUMBER,
        Does::If { .. } | Does::Jump { .. } | Does::Chance { .. } => look::HOOK,
        Does::Set { .. } | Does::Told { .. } => look::VERB,
        Does::Staged { .. } => look::HANDLE,
    }
}

fn on_one_line(said: &str) -> String {
    said.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn words_of(speaking: &Speaking, key: &str, says: &str) -> String {
    let said = Some(key)
        .filter(|key| !key.is_empty())
        .and_then(|key| speaking.says(key, "").says);

    on_one_line(&said.unwrap_or_else(|| {
        if says.is_empty() {
            key.to_owned()
        } else {
            says.to_owned()
        }
    }))
}

pub fn name_of_a_person(told: &Told, speaking: &Speaking, who: &Id) -> String {
    told.cast
        .people
        .get(who)
        .map(|person| words_of(speaking, &person.key, &person.name))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| who.to_string())
}

fn said_by(told: &Told, speaking: &Speaking, spoken: &Spoken) -> Option<String> {
    spoken
        .who
        .as_ref()
        .map(|who| name_of_a_person(told, speaking, who))
}

pub fn said_of_a_line(told: &Told, speaking: &Speaking, spoken: &Spoken) -> String {
    let words = words_of(speaking, &spoken.key, &spoken.says);
    let words = if words.is_empty() {
        "no words yet".to_owned()
    } else {
        words
    };

    match said_by(told, speaking, spoken) {
        Some(who) => format!("{who}: {words}"),
        None => words,
    }
}

fn said_of_a_value(value: &Value) -> String {
    match value {
        Value::Flag(true) => "true".to_owned(),
        Value::Flag(false) => "false".to_owned(),
        Value::Number(number) => egui::emath::format_with_decimals_in_range(*number, 0..=3),
        Value::Text(text) => format!("“{text}”"),
        Value::Nothing | Value::Three(_) | Value::Texts(_) => String::new(),
    }
}

fn said_of_sets(name: &str, sets: &Sets) -> String {
    let name = if name.is_empty() { "nothing yet" } else { name };

    match sets {
        Sets::To(value) => format!("{name} = {}", said_of_a_value(value)),
        Sets::By(by) if *by < 0.0 => format!("{name} − {}", said_of_a_value(&Value::Number(-by))),
        Sets::By(by) => format!("{name} + {}", said_of_a_value(&Value::Number(*by))),
    }
}

fn title_of(told: &Told, speaking: &Speaking, does: &Does) -> String {
    let who = does
        .spoken()
        .first()
        .and_then(|spoken| said_by(told, speaking, spoken));

    match (does, who) {
        (Does::Talk { .. }, Some(who)) => who,
        (Does::Question { .. }, Some(who)) => format!("{who} asks"),
        (does, _) => kind_of(does).to_owned(),
    }
}

fn plain(says: impl Into<String>) -> Line {
    Line {
        says: says.into(),
        is_aside: false,
    }
}

fn aside(says: impl Into<String>) -> Line {
    Line {
        says: says.into(),
        is_aside: true,
    }
}

fn said_or(says: &str, otherwise: &str) -> Line {
    if says.is_empty() {
        aside(otherwise)
    } else {
        plain(on_one_line(says))
    }
}

fn lines_of(told: &Told, speaking: &Speaking, does: &Does) -> Vec<Line> {
    match does {
        Does::Talk { lines, .. } => {
            let first = lines.first().and_then(|line| line.spoken.who.as_ref());
            let shown = lines.iter().take(LINES_SHOWN).map(|line| {
                let spoken = &line.spoken;
                let words = words_of(speaking, &spoken.key, &spoken.says);

                match said_by(told, speaking, spoken) {
                    Some(who) if spoken.who.as_ref() != first => plain(format!("{who}: {words}")),
                    _ => said_or(&words, "no words yet"),
                }
            });
            let left = lines.len().saturating_sub(LINES_SHOWN);
            let more = (left > 0).then(|| {
                aside(if left == 1 {
                    "and 1 more line".to_owned()
                } else {
                    format!("and {left} more lines")
                })
            });

            shown.chain(more).collect()
        }

        Does::Question { asks, .. } => {
            let words = words_of(speaking, &asks.key, &asks.says);

            vec![said_or(&words, "asks nothing yet")]
        }

        Does::If { when, .. } => vec![said_or(when, "always")],
        Does::Set { name, sets, .. } => vec![plain(said_of_sets(name, sets))],
        Does::Told { word, .. } => vec![said_or(word, "no word yet")],

        Does::Staged { cutscene, .. } => vec![said_or(
            cutscene.as_ref().map_or("", Id::as_str),
            "no cutscene yet",
        )],

        Does::Jump { file } => vec![said_or(file, "no story yet")],

        Does::Chance { ways, .. } => vec![if ways.is_empty() {
            aside("no ways yet")
        } else {
            plain(format!("one of {}", counted(ways.len(), "way", "ways")))
        }],
    }
}

pub fn said_of_a_way(speaking: &Speaking, does: &Does, way: &Way) -> String {
    match (does, way) {
        (Does::Question { answers, .. }, Way::Answered(id)) => answers
            .iter()
            .find(|answer| answer.id == *id)
            .map(|answer| {
                let words = words_of(speaking, &answer.key, &answer.says);
                let words = if words.is_empty() {
                    id.to_string()
                } else {
                    words
                };

                let words = if answer.when.is_empty() {
                    words
                } else {
                    format!("{words} (if {})", on_one_line(&answer.when))
                };

                if answer.once {
                    format!("{words}, once")
                } else {
                    words
                }
            })
            .unwrap_or_else(|| id.to_string()),

        (Does::Question { .. }, _) => "with no answer to give".to_owned(),

        (Does::Chance { ways, .. }, Way::Chanced(id)) => ways
            .iter()
            .find(|way| way.id == *id)
            .map(|way| {
                let said = way.weight.map_or_else(
                    || id.to_string(),
                    |weight| format!("{id} ×{}", said_of_a_value(&Value::Number(weight))),
                );

                if way.when.is_empty() {
                    said
                } else {
                    format!("{said} (if {})", on_one_line(&way.when))
                }
            })
            .unwrap_or_else(|| id.to_string()),

        (Does::Chance { .. }, _) => "with no way open".to_owned(),
        (Does::If { .. }, Way::Then) => "where it holds".to_owned(),
        (_, Way::Otherwise) => "otherwise".to_owned(),
        _ => "then".to_owned(),
    }
}

fn given_of(speaking: &Speaking, does: &Does) -> Vec<Port> {
    does.ways()
        .into_iter()
        .map(|(way, to)| Port {
            name: way.name(),
            said: said_of_a_way(speaking, does, &way),
            passes: Passes::Onward,
            says: to.map_or_else(|| "ends it".to_owned(), |to| format!("leads to {to}")),
            is_wired: to.is_some(),
        })
        .collect()
}

fn taken_of(told: &Told, id: &Id) -> Port {
    let is_led_to = told.story.begins.as_ref() == Some(id) || !told.unled.contains(id);

    Port {
        name: COMES_IN.to_owned(),
        said: String::new(),
        passes: Passes::Onward,
        says: String::new(),
        is_wired: is_led_to,
    }
}

const fn opens_of(does: &Does) -> Option<&'static str> {
    match does {
        Does::Staged {
            cutscene: Some(_), ..
        } => Some(OPENS_ITS_CUTSCENE),
        Does::Jump { file } if !file.is_empty() => Some(GOES_INTO_ITS_STORY),
        _ => None,
    }
}

fn wrong_at(told: &Told, id: &Id) -> Option<String> {
    let said: Vec<String> = told
        .faults
        .iter()
        .filter(|fault| fault.node() == Some(id))
        .map(ToString::to_string)
        .collect();

    (!said.is_empty()).then(|| said.join("\n"))
}

fn portrait_in(told: &Told, does: &Does) -> Option<String> {
    let spoken = *does.spoken().first()?;
    let person = told.cast.people.get(spoken.who.as_ref()?)?;

    Some(person.portrait_in(&spoken.mood).to_owned()).filter(|picture| !picture.is_empty())
}

pub fn portrait(
    ui: &Ui,
    bench: &Bench,
    pictured: &mut Pictured,
    picture: &str,
) -> Option<Portrait> {
    let now = ui.input(|input| input.time);
    let stands = bench.stands_of(picture)?;

    match pictured.look(now, &stands.path, crate::files::Kind::Picture) {
        Look::Picture { texture, size } => Some(Portrait::squared(texture, size)),
        Look::Icon | Look::Unpictured(_) => None,
    }
}

fn portraits(ui: &Ui, bench: &Bench, pictured: &mut Pictured, told: &Told) -> Portraits {
    let mut portraits = Portraits::new();

    for picture in told
        .story
        .nodes
        .values()
        .filter_map(|node| portrait_in(told, &node.does))
    {
        if let Entry::Vacant(unseen) = portraits.entry(picture) {
            let seen = portrait(ui, bench, pictured, unseen.key());

            unseen.insert(seen);
        }
    }

    portraits
}

fn boxes<'a>(
    told: &'a Told,
    speaking: &Speaking,
    portraits: &Portraits,
    stood_on: Option<&Id>,
) -> Vec<Boxed<'a>> {
    told.story
        .nodes
        .iter()
        .map(|(id, Node { x, y, does })| Boxed {
            id,
            title: title_of(told, speaking, does).into(),
            lies: [*x as f32, *y as f32],
            wide: WIDE,
            lines: lines_of(told, speaking, does),
            begins: told.story.begins.as_ref() == Some(id),
            is_stood_on: stood_on == Some(id),
            colour: colour_among(does),
            icon: icon_of(does),
            picture: portrait_in(told, does)
                .and_then(|picture| portraits.get(&picture).copied().flatten()),
            takes: vec![taken_of(told, id)],
            gives: given_of(speaking, does),
            wrong: wrong_at(told, id),
            opens: opens_of(does),
            is_unread: told.unled.contains(id).then_some(NOTHING_LEADS_TO_IT),
        })
        .collect()
}

fn wires(told: &Told) -> Vec<wired::Wire<'_>> {
    told.story
        .nodes
        .iter()
        .flat_map(|(id, node)| {
            node.does.ways().into_iter().filter_map(move |(way, to)| {
                Some(wired::Wire {
                    from: (id, way.name()),
                    to: (to?, COMES_IN),
                    passes: Passes::Onward,
                    is_wrong: false,
                })
            })
        })
        .collect()
}

impl Story {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        (bench, sight): (&mut Bench, Option<&Sight<'_>>),
        pictured: &mut Pictured,
    ) {
        self.is_shown = true;
        ui.spacing_mut().item_spacing.y = 0.0;

        let passed = sight.map(|sight| sight.passed).unwrap_or_default();

        if bench.plays {
            bench.storying.tried = None;
        }

        bench.goes_on_trying(passed);
        bench.goes_on_saying(passed);
        bench.storying.live = bench.where_it_is_played(sight);

        let told = bench.what_is_told();
        let wide = ui.available_width();
        let stands_beside = wide >= LEAST_WIDE_TO_STAND_BESIDE;
        let is_shown_unasked = wide >= LEAST_WIDE_FOR_A_SIDEBAR;
        let is_high = ui.available_height() >= LEAST_HIGH_FOR_THE_SCENE;

        self.is_seen_over_the_scene = told.is_some()
            && bench
                .storying
                .is_seen_over_the_scene
                .unwrap_or(is_high || self.is_the_view_beside);

        let has_a_sidebar =
            bench.document.is_some() && bench.storying.sidebar.unwrap_or(is_shown_unasked);

        if bench.document.is_some() {
            head(
                ui,
                bench,
                told.as_deref(),
                (has_a_sidebar, self.is_seen_over_the_scene),
            );
            look::rule(ui);
        }

        if has_a_sidebar {
            let whole = ui.available_rect_before_wrap();
            let [aside, within] = if stands_beside {
                whole.split_left_right_at_x(whole.min.x + SIDEBAR).into()
            } else {
                whole
                    .split_top_bottom_at_fraction(SHARE_OF_A_SIDEBAR)
                    .into()
            };

            ui.allocate_rect(whole, Sense::hover());
            look::rule_over(ui, within);

            if stands_beside {
                look::parted_at(ui, within);
            }

            sidebar::show(
                &mut ui.new_child(UiBuilder::new().max_rect(aside)),
                bench,
                pictured,
                told.as_deref(),
            );
            self.within(
                &mut ui.new_child(UiBuilder::new().max_rect(within)),
                (bench, pictured),
                told.as_deref(),
            );
        } else {
            self.within(ui, (bench, pictured), told.as_deref());
        }
    }

    fn within(
        &mut self,
        ui: &mut Ui,
        (bench, pictured): (&mut Bench, &mut Pictured),
        told: Option<&Told>,
    ) {
        let person = bench
            .cast_shown()
            .and_then(|cast| Some((cast, bench.storying.person.clone()?)));

        let Some(told) = told else {
            match person {
                Some((cast, id)) => people::show(ui, (bench, pictured), &cast, &id),
                None => offers_one(ui, bench),
            }

            return;
        };

        let whole = ui.available_rect_before_wrap();
        let above = whole.with_max_y((whole.max.y - STRIP).max(whole.min.y));

        let strip = whole.with_min_y(above.max.y);

        ui.allocate_rect(whole, Sense::hover());
        says_how_it_stands(
            &mut ui.new_child(UiBuilder::new().max_rect(strip)),
            bench,
            told,
        );

        let mut above = ui.new_child(UiBuilder::new().max_rect(above));

        let has_no_side = above.max_rect().width() < LEAST_WIDE_FOR_A_SIDE
            && above.max_rect().height() < LEAST_WIDE_FOR_A_SIDE;

        if has_no_side {
            self.canvas_and_the_scene(&mut above, (bench, pictured), told);
        } else {
            let [mut drawn, mut beside] = drawn_and_its_side(&mut above);

            self.canvas_and_the_scene(&mut drawn, (bench, pictured), told);

            match person {
                Some((cast, id)) => {
                    people::show(&mut beside, (bench, pictured), &cast, &id);
                }

                None => match bench.storying.tried.take() {
                    Some(tried) => {
                        bench.storying.tried = trying::show(&mut beside, bench, told, tried);
                    }

                    None => side::show(&mut beside, bench, told),
                },
            }
        }
    }

    pub const fn shows_a_line(&self) -> bool {
        self.is_shown && self.is_seen_over_the_scene
    }

    fn canvas_and_the_scene(
        &mut self,
        ui: &mut Ui,
        with: (&mut Bench, &mut Pictured),
        told: &Told,
    ) {
        if !self.is_seen_over_the_scene || self.is_the_view_beside {
            self.canvas(ui, with, told);

            return;
        }

        let whole = ui.available_rect_before_wrap();
        let high = (whole.height() * SHARE_OF_THE_SCENE)
            .min(whole.width() / AS_WIDE_AS_HIGH)
            .floor();

        let (above, below) = whole.split_top_bottom_at_y(whole.max.y - high);
        let across = vec2((high * AS_WIDE_AS_HIGH).floor(), high);

        let seen_in =
            Rect::from_center_size(below.center(), across).round_to_pixels(ui.pixels_per_point());

        ui.allocate_rect(whole, Sense::hover());
        self.canvas(
            &mut ui.new_child(UiBuilder::new().max_rect(above)),
            with,
            told,
        );
        look::rule_over(ui, below);
        self.shows_the_scene_in = Some(seen_in);
    }

    fn canvas(&mut self, ui: &mut Ui, (bench, pictured): (&mut Bench, &mut Pictured), told: &Told) {
        if std::mem::take(&mut bench.storying.fits) {
            self.canvases.remove(&told.file);
        }

        let mut canvas = self.canvases.get(&told.file).copied().unwrap_or_default();
        let mut held = self.held.take();
        let portraits = portraits(ui, bench, pictured, told);
        let stood_on = bench.storying.live.as_ref().or_else(|| {
            let tried = bench.storying.tried.as_ref()?;

            tried.stand.node.as_ref().filter(|_| !tried.has_ended)
        });

        let (stop, asked) = wired::graph(
            ui,
            &Seen {
                named: NODES_OF_A_STORY,
                boxes: boxes(told, &bench.speaking, &portraits, stood_on),
                wires: wires(told),
                chosen: &bench.storying.picked.chosen,
                foremost: bench.storying.picked.foremost.as_ref(),
                deeds: &Deed::OF_STORIES,
                fits: &|end, _, port| end.is_given == (port == COMES_IN),
            },
            &mut canvas,
            &mut held,
        );

        if ui.input(|input| input.pointer.any_pressed()) {
            bench.storying.pastes_at = None;
        }

        if std::mem::take(&mut self.returns_to_the_canvas) {
            stop.request_focus();
        }

        bench.storying.middle = canvas.middle();
        bench.storying.is_worked_in = stop.has_focus() || bench.storying.pastes_at.is_some();
        self.held = held;

        for ask in asked {
            does(ui, ask, bench, told);
        }

        if let Some(adding) = bench.storying.adding.take() {
            bench.storying.adding = adding::show(ui, bench, &canvas, adding);
            self.returns_to_the_canvas = bench.storying.adding.is_none();
        }

        self.canvases.insert(told.file.clone(), canvas);
    }
}

fn opens(bench: &mut Bench, does: &Does) {
    match does {
        Does::Staged {
            cutscene: Some(cutscene),
            ..
        } => bench.asks.push(Ask::OpenCutscene(cutscene.clone())),

        Does::Jump { file } if !file.is_empty() => {
            bench.asks.push(Ask::OpenStory(file.clone()));
        }

        _ => {}
    }
}

fn does(ui: &Ui, asked: Asked, bench: &mut Bench, told: &Told) {
    match asked {
        Asked::Choose { id, adds } => bench.storying.chooses(&id, adds),
        Asked::ChooseAll { ids, adds } => bench.storying.picked.chooses_all(ids, adds),
        Asked::ChooseNothing => bench.storying.picked.chooses_nothing(),
        Asked::GoesOut => {}

        Asked::Open(id) => {
            if let Some(node) = told.story.nodes.get(&id) {
                opens(bench, &node.does);
            }
        }

        Asked::Moves { id, to } => {
            let hand = bench.hand();

            bench.moves_nodes_of_the_story(&id, to, hand);
        }

        Asked::Joins {
            from: (from, way),
            to: (to, _),
        }
        | Asked::JoinsWhereItFits {
            from: (from, way),
            to,
        } => bench.joins_in_the_story((&from, &way), &to),

        Asked::Cuts { at: (from, way) } => bench.cuts_in_the_story((&from, &way)),

        Asked::Adds { at, end } => {
            bench.storying.adding = Some(crate::storying::Adding {
                at: Some(at),
                end,
                ..crate::storying::Adding::default()
            });
        }

        Asked::Pastes(at) => {
            bench.storying.pastes_at = Some(at);
            bench.asks.push(Ask::Paste);
        }

        Asked::Does(deed) => match deed {
            Deed::Copies => {
                if let Some(text) = bench.copies_the_chosen_of_the_story() {
                    ui.ctx().copy_text(text);
                }
            }

            Deed::Duplicates => bench.duplicates_the_chosen_of_the_story(),
            Deed::Begins => bench.begins_with_the_chosen(),
            Deed::Removes => bench.deletes_the_chosen_of_the_story(),
            Deed::Groups | Deed::Ungroups => {}
        },

        Asked::GivesUp => {
            let hand = bench.hand();

            if let Some(document) = &mut bench.document {
                document.takes_back(hand);
            }
        }
    }
}

fn head(
    ui: &mut Ui,
    bench: &mut Bench,
    told: Option<&Told>,
    (has_a_sidebar, is_seen): (bool, bool),
) {
    look::head(ui, |ui| {
        ui.spacing_mut().item_spacing.x = look::TIGHT;

        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            if told.is_some() {
                if look::icon_toggle(ui, Icon::OneView, SHOWS_IT_OVER_THE_SCENE, is_seen)
                    .on_hover_text(SHOWS_IT_OVER_THE_SCENE)
                    .clicked()
                {
                    bench.storying.is_seen_over_the_scene = Some(!is_seen);
                }

                if look::icon_button(ui, Icon::Region, FITS)
                    .on_hover_text(FITS)
                    .clicked()
                {
                    bench.storying.fits = true;
                }

                let is_tried = bench.storying.tried.is_some();
                let (icon, said) = if is_tried {
                    (Icon::Stop, STOPS_TRYING)
                } else {
                    (Icon::Play, TRIES)
                };

                ui.add_enabled_ui(!bench.plays, |ui| {
                    if look::icon_toggle(ui, icon, said, is_tried)
                        .on_hover_text(said)
                        .clicked()
                    {
                        if is_tried {
                            bench.storying.tried = None;
                        } else {
                            bench.tries_the_story(None);
                        }
                    }
                });

                if look::icon_button(ui, Icon::Add, ADDS_A_NODE)
                    .on_hover_text(format!("{ADDS_A_NODE}, with A on the canvas"))
                    .clicked()
                {
                    bench.asks_to_add_to_the_story();
                }
            }

            ui.with_layout(Layout::left_to_right(egui::Align::Center), |ui| {
                if look::icon_toggle(ui, Icon::List, SHOWS_THE_SIDEBAR, has_a_sidebar)
                    .on_hover_text(SHOWS_THE_SIDEBAR)
                    .clicked()
                {
                    bench.storying.sidebar = Some(!has_a_sidebar);
                }

                let shown = told
                    .map(|told| told.file.clone())
                    .or_else(|| bench.storying.cast.clone());

                if let Some(file) = shown {
                    ui.add(Label::new(name_of(&file)).truncate())
                        .on_hover_text(file);
                }
            });
        });
    });
}

pub fn counted(of: usize, one: &str, many: &str) -> String {
    format!("{of} {}", if of == 1 { one } else { many })
}

fn says_how_it_stands(ui: &mut Ui, bench: &mut Bench, told: &Told) {
    let of = OfAStory::of(&told.story);
    let said = [
        counted(told.story.nodes.len(), "node", "nodes"),
        counted(of.lines, "line", "lines"),
        counted(of.answers, "answer", "answers"),
    ]
    .join(" · ");

    look::rule_over(ui, ui.max_rect());

    ui.with_layout(Layout::left_to_right(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = look::PAD;
        ui.add_space(look::PAD);
        ui.add(Label::new(RichText::new(&said).small().color(look::QUIET)).truncate());

        for fault in told.faults.iter().take(MOST_FAULTS_SHOWN) {
            let says = fault.to_string();
            let shown = ui
                .add(
                    Label::new(RichText::new(&says).small().color(look::WARNING))
                        .truncate()
                        .sense(Sense::click()),
                )
                .on_hover_text(&says);

            if shown.clicked()
                && let Some(at) = fault.node()
            {
                bench.storying.chooses(at, false);
            }
        }
    });

    let faults: Vec<String> = told.faults.iter().map(Fault::to_string).collect();

    aloud::says(ui, "what is wrong with the story", &faults.join(", "));
}

fn offers_one(ui: &mut Ui, bench: &mut Bench) {
    if bench.document.is_none() {
        look::nothing(
            ui,
            Icon::Talk,
            "No scene open",
            "The talks and questions of a project are laid out here",
        );

        return;
    }

    bench.looks_over_the_stories();

    let there: Vec<String> = bench
        .storying
        .shelf
        .stories()
        .map(|(file, _)| file.to_owned())
        .take(MOST_OFFERED)
        .collect();
    let told = Blank {
        icon: Some(Icon::Talk),
        title: "No story is open",
        line: "A story is made of talks, questions and turns, each leading to the next",
    };

    look::blank(ui, told, |ui| {
        let is_in_a_project = bench.shelves().is_ok();

        if look::primary(ui, is_in_a_project, Button::new(MAKES_A_STORY))
            .on_disabled_hover_text("Open a project to keep stories in")
            .clicked()
        {
            bench.makes_a_story(None);
        }

        for file in there {
            if ui.button(format!("Open {}", name_of(&file))).clicked() {
                bench.asks.push(Ask::OpenStory(file));
            }
        }
    });
}
