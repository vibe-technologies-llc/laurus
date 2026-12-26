use egui::{
    Align, Atom, Button, ComboBox, Context, CornerRadius, Frame, Id, Key, Label, Layout, Modal,
    RichText, ScrollArea, Sense, Slider, Ui, UiBuilder, vec2,
};
use laurus_platform::{Event, WiredPad};
use laurus_runtime::{
    Binding, HOW_TO_GO_ON, Heard, Naming, Preview, Stage,
    settings::{
        Change, INVERT, Kind, Listening, NetworkChosen, OF_THE_NETWORK, OUTAGE_EVERY, Page,
        QUALITY, RATE, SPEED, Setting, UPSCALER,
    },
};
use toml::Table;

use crate::{
    aloud,
    glyph::Icon,
    handles::Tool,
    keys::{self, Rowed, asks_for_a_key, group},
    look,
    memory::Memory,
    shortcuts::{Does, HELD},
};

const SCALE: Setting = Setting {
    key: "scale",
    label: "Interface scale",
    kind: Kind::Choice(&["85%", "100%", "115%", "125%", "150%"]),
    default: 1.0,
};
const CAMERA: Setting = Setting::toggle("restore_camera", "Restore camera on open", true);
const METRICS: Setting = Setting::toggle("show_metrics", "Frame time and GPU usage", true);
const KEEPS_THE_RUN: Setting = Setting::toggle(
    "keep_the_run",
    "Keep the last two minutes of play to go back through",
    true,
);
const MONITOR: Setting = Setting::volume("preview_volume", "Play mode volume");
const MUTE: Setting = Setting::toggle("mute_preview", "Mute play mode", false);
const STILL: Setting = Setting::toggle("less_motion", "Less motion", false);
const WIDTH: f32 = 860.0;
const HEIGHT: f32 = 560.0;
const RAIL_ROW: f32 = 28.0;
const SETTING_ROW: f32 = 36.0;
const SHARE_OF_A_CONTROL: f32 = 0.54;
const CONTROL_WIDE: f32 = 280.0;
const MOST_BESIDE_EACH_OTHER: usize = 5;
const NUMBER: f32 = 72.0;
const LETTERS: &[&str] = &[
    "Q", "W", "E", "R", "A", "B", "C", "D", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "S",
    "T", "U", "V", "Y", "Z",
];

const fn shortcut(key: &'static str, label: &'static str, default: f32) -> Setting {
    Setting {
        key,
        label,
        kind: Kind::Choice(LETTERS),
        default,
    }
}

pub const TOOLS: [(Setting, Tool, Icon, &str); 6] = [
    (
        shortcut("select_key", "Select", 0.0),
        Tool::Select,
        Icon::Select,
        "",
    ),
    (
        shortcut("move_key", "Move", 1.0),
        Tool::Move,
        Icon::Move,
        "\nCtrl snaps to 0.25 m",
    ),
    (
        shortcut("turn_key", "Turn", 2.0),
        Tool::Turn,
        Icon::Turn,
        "\nCtrl snaps to 15°",
    ),
    (
        shortcut("scale_key", "Scale", 3.0),
        Tool::Scale,
        Icon::Scale,
        "\nCtrl snaps to 0.1",
    ),
    (
        shortcut("shape_key", "Shape", 5.0),
        Tool::Shape,
        Icon::Terrain,
        "\nBrushes over the terrain or the tilemap that is chosen",
    ),
    (
        shortcut("rooms_key", "Rooms", 6.0),
        Tool::Rooms,
        Icon::Rooms,
        "\nDraws boxes, ramps and stairs, stretches them and cuts doorways, to try a level",
    ),
];

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub enum Section {
    #[default]
    General,
    Editor(Page),
    Game(Page),
    Network,
}

#[derive(Default)]
pub struct Settings {
    pub open: bool,
    section: Section,
    listening: Option<Listening>,
    naming: Option<Naming>,
    pub changes: Vec<Change>,
}

impl Memory {
    pub fn scale(&self) -> f32 {
        let scale = SCALE.value(&self.besides);

        [0.85, 1.0, 1.15, 1.25, 1.5][scale as usize]
    }

    pub fn restores_camera(&self) -> bool {
        CAMERA.value(&self.besides) != 0.0
    }

    pub fn shows_metrics(&self) -> bool {
        METRICS.value(&self.besides) != 0.0
    }

    pub fn keeps_the_run(&self) -> bool {
        KEEPS_THE_RUN.value(&self.besides) != 0.0
    }

    pub fn wants_less_motion(&self) -> bool {
        STILL.value(&self.besides) != 0.0
    }

    pub fn preview(&self) -> Preview {
        let value = |setting: Setting| setting.value(&self.besides);

        Preview {
            quality: value(QUALITY),
            limit: value(RATE),
            volume: if value(MUTE) != 0.0 {
                0.0
            } else {
                value(MONITOR)
            },
            sensitivity: value(SPEED),
            inverted: value(INVERT) != 0.0,
        }
    }

    pub fn tool_keys(&self) -> [Key; 6] {
        let mut keys = TOOLS.map(|(setting, ..)| key(setting.default));

        for (index, (setting, ..)) in TOOLS.iter().enumerate() {
            if let Some(value) = setting.read(&self.besides) {
                let next = key(value);

                if let Some(other) = keys.iter().position(|&held| held == next) {
                    keys.swap(index, other);
                } else {
                    keys[index] = next;
                }
            }
        }

        keys
    }
}

fn key(value: f32) -> Key {
    let letter = LETTERS.get(value as usize).copied();

    letter.and_then(Key::from_name).expect("a letter")
}

impl Section {
    pub fn title(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Editor(Page::Graphics) => "Viewport",
            Self::Editor(page) | Self::Game(page) => page.title(),
            Self::Network => "Network",
        }
    }

    fn detail(self) -> &'static str {
        match self {
            Self::General => "How the editor looks and behaves on this computer.",

            Self::Editor(Page::Graphics) => {
                "Editing uses a fixed resolution. Play mode uses the game’s graphics settings."
            }

            Self::Editor(Page::Audio) => {
                "Adjust what you hear in the editor without changing game volumes."
            }

            Self::Editor(Page::Controls) => {
                "Adjust the cameras, assign tool shortcuts and look up the other keys."
            }

            Self::Game(Page::Graphics) => {
                "Fullscreen applies on launch. Display follows the screen’s refresh rate."
            }

            Self::Game(Page::Audio) => "Master volume affects every sound group.",

            Self::Game(Page::Controls) => {
                "Click a binding to replace it. Orange marks a conflict in the same context."
            }

            Self::Editor(Page::Accessibility) | Self::Game(Page::Accessibility) => {
                "What is played is shown as asked here. What is edited stays as it is authored."
            }

            Self::Network => {
                "Delay and loss made up for whoever joins a game while it is made, from the editor or with laurus --join. Exports have none."
            }
        }
    }

    pub fn settings(self) -> Vec<Setting> {
        match self {
            Self::General => vec![SCALE, CAMERA, METRICS, STILL, KEEPS_THE_RUN],
            Self::Editor(Page::Graphics) => vec![QUALITY, RATE],
            Self::Editor(Page::Audio) => vec![MONITOR, MUTE],
            Self::Editor(Page::Controls) => vec![SPEED, INVERT],
            Self::Editor(Page::Accessibility) => Vec::new(),
            Self::Game(page) => page.settings(),
            Self::Network => OF_THE_NETWORK.to_vec(),
        }
    }
}

impl Section {
    pub fn all() -> impl Iterator<Item = Self> {
        std::iter::once(Self::General)
            .chain(Page::ALL.map(Self::Editor))
            .filter(|section| !section.settings().is_empty())
            .chain(Page::ALL.map(Self::Game))
            .chain([Self::Network])
    }

    pub const fn is_of_the_game(self) -> bool {
        matches!(self, Self::Game(_) | Self::Network)
    }

    pub const fn icon(self) -> Icon {
        match self {
            Self::General => Icon::Adjust,
            Self::Network => Icon::Gauge,
            Self::Editor(Page::Graphics) => Icon::Camera,
            Self::Game(Page::Graphics) => Icon::Picture,
            Self::Editor(Page::Audio) | Self::Game(Page::Audio) => Icon::Sound,
            Self::Editor(Page::Controls) | Self::Game(Page::Controls) => Icon::Button,
            Self::Editor(Page::Accessibility) | Self::Game(Page::Accessibility) => Icon::Person,
        }
    }
}

impl Settings {
    pub const fn opens_at(&mut self, section: Section) {
        self.open = true;
        self.section = section;
    }

    pub fn show(
        &mut self,
        context: &Context,
        memory: &mut Memory,
        stage: Option<&Stage>,
        events: &[Event],
    ) {
        let frame = Frame::window(&context.global_style()).inner_margin(0);
        let room = context.content_rect().size() - vec2(look::INDENT, 2.0 * look::BAR);
        let size = vec2(room.x.min(WIDTH), room.y.min(HEIGHT)).max(egui::Vec2::ZERO);
        let listening = self.listening.is_some() || self.naming.is_some();
        let mut done = false;

        let modal = Modal::new(Id::unique("settings"))
            .frame(frame)
            .backdrop_color(look::UNDER_ALL.gamma_multiply(0.68))
            .show(context, |ui| {
                let (whole, _) = ui.allocate_exact_size(size, Sense::hover());
                let rail = whole.with_max_x(whole.left() + (size.x * 0.24).clamp(136.0, 192.0));

                ui.painter().rect_filled(
                    rail,
                    CornerRadius {
                        ne: 0,
                        se: 0,
                        ..look::FLOATS
                    },
                    look::WINDOW,
                );

                ui.scope_builder(UiBuilder::new().max_rect(rail.shrink(look::PAD)), |ui| {
                    ui.add_enabled_ui(!listening, |ui| {
                        ScrollArea::vertical()
                            .id_salt("categories")
                            .auto_shrink(false)
                            .show(ui, |ui| self.navigation(ui, stage.is_some()));
                    });
                });

                let beside = whole.with_min_x(rail.right());
                let (told, below) =
                    beside.split_top_bottom_at_y(beside.bottom() - look::SECTION - look::INDENT);

                ui.scope_builder(
                    UiBuilder::new()
                        .max_rect(told.with_min_x(told.left() + look::INDENT))
                        .id_salt(self.section),
                    |ui| {
                        ui.add_enabled_ui(!listening, |ui| {
                            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                                ui.set_width(ui.available_width() - look::INDENT);
                                self.content(ui, memory, stage);
                            });
                        });
                    },
                );

                ui.painter().hline(
                    below.x_range(),
                    below.top(),
                    look::hairline(ui.ctx(), look::LINE),
                );
                ui.scope_builder(
                    UiBuilder::new()
                        .max_rect(below.shrink2(vec2(look::INDENT, look::PAD)))
                        .layout(Layout::left_to_right(Align::Center)),
                    |ui| done = self.ends(ui, &mut memory.besides),
                );
            });

        if listening && let Some(naming) = &mut self.naming {
            match naming.heard(events) {
                Heard::Nothing | Heard::AsksForTheNext => {}
                Heard::GivenUp => self.naming = None,

                Heard::Named(change) => {
                    self.changes.push(change);
                    self.naming = None;
                }
            }
        } else if listening {
            if let Some(change) = self
                .listening
                .as_mut()
                .and_then(|capture| capture.heard(events))
            {
                self.changes.extend(change);
                self.listening = None;
            }
        } else if done || modal.should_close() {
            self.open = false;
            self.listening = None;
            self.naming = None;
        }
    }

    fn ends(&mut self, ui: &mut Ui, besides: &mut Table) -> bool {
        if let Some(naming) = &self.naming {
            let (step, steps) = naming.step();

            let answered = format!("{step} of {steps}, {}", naming.name());
            let how = RichText::new(HOW_TO_GO_ON.to_string()).small();

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = look::TIGHT;
                ui.spacing_mut().interact_size.y = 0.0;

                ui.horizontal(|ui| {
                    ui.colored_label(look::ACCENT, naming.asks().to_string());
                    ui.add(Label::new(RichText::new(answered).color(look::DIM)).truncate());
                });
                ui.add(Label::new(how.color(look::QUIET)).truncate());
            });

            return false;
        }

        if let Some(capture) = &self.listening {
            asks_for_a_key(ui, capture);

            return false;
        }

        let restores = look::flat(ui, |ui| {
            ui.add(Button::new("Restore defaults").min_size(vec2(0.0, look::SECTION)))
        });

        if restores
            .on_hover_text("Only the settings of this section")
            .clicked()
        {
            self.reset(besides);
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            look::primary(
                ui,
                true,
                Button::new("Done").min_size(vec2(72.0, look::SECTION)),
            )
            .clicked()
        })
        .inner
    }

    fn navigation(&mut self, ui: &mut Ui, available: bool) {
        let mut select = |ui: &mut Ui, section: Section| {
            let is_chosen = section == self.section;
            let icon = section.icon().toned(look::QUIET);

            let button = Button::selectable(is_chosen, (icon, section.title(), Atom::grow()))
                .min_size(vec2(ui.available_width(), RAIL_ROW));

            if ui.add(button).clicked() {
                self.section = section;
            }
        };

        look::among_choices(ui);
        ui.spacing_mut().item_spacing.y = look::TIGHT;
        heads(ui, "Editor");

        for section in Section::all().filter(|section| !section.is_of_the_game()) {
            select(ui, section);
        }

        ui.add_space(look::PAD);
        heads(ui, "Game");

        ui.add_enabled_ui(available, |ui| {
            for section in Section::all().filter(|section| section.is_of_the_game()) {
                select(ui, section);
            }
        });
    }

    fn reset(&mut self, table: &mut Table) {
        if let Section::Game(page) = self.section {
            self.changes.push(Change::Reset(page));

            return;
        }

        if self.section == Section::Network {
            for setting in OF_THE_NETWORK {
                self.changes.push(Change::Set(setting, setting.default));
            }

            return;
        }

        for setting in self.section.settings() {
            table.remove(setting.key);
        }

        if self.section == Section::Editor(Page::Controls) {
            for (setting, ..) in TOOLS {
                table.remove(setting.key);
            }
        }
    }

    fn content(&mut self, ui: &mut Ui, memory: &mut Memory, stage: Option<&Stage>) {
        ui.add_space(look::INDENT);
        ui.label(look::title(self.section.title()).size(look::TITLE));
        ui.label(RichText::new(self.section.detail()).color(look::QUIET));
        ui.add_space(look::SPACE);

        let game = self.section.is_of_the_game();
        let means_something =
            |setting: &Setting| stage.is_none_or(|stage| stage.means_something_here(*setting));

        for setting in self.section.settings().into_iter().filter(means_something) {
            let value = if game {
                let Some(stage) = stage else { return };

                stage.setting(setting)
            } else {
                setting.value(&memory.besides)
            };

            if let Some(reason) = stage.and_then(|stage| stage.unavailable(setting)) {
                cannot_be_set(
                    ui,
                    setting,
                    &format!("{}. {reason}", shown_in(stage, setting, value)),
                );

                if let Some(stage) = stage.filter(|_| setting == UPSCALER) {
                    says_what_upscales(ui, stage);
                }

                continue;
            }

            let unavailable = stage
                .and_then(Stage::upscaler_unavailable)
                .filter(|_| setting == UPSCALER);

            if let Some(unavailable) = unavailable {
                ui.weak(unavailable.reason().to_string());
            }

            if let Some(value) = row(ui, setting, value, stage.filter(|_| game)) {
                if game {
                    self.changes.push(Change::Set(setting, value));
                } else {
                    setting.store(&mut memory.besides, value);
                }
            }

            if let Some(stage) = stage.filter(|_| setting == UPSCALER) {
                says_what_upscales(ui, stage);
            }

            if let Some(stage) = stage.filter(|_| setting == OUTAGE_EVERY) {
                let made_worse = NetworkChosen::of(|one| stage.setting(one))
                    .conditions()
                    .to_string();

                ui.label(RichText::new(made_worse).small().color(look::QUIET));
            }
        }

        match self.section {
            Section::Game(Page::Controls) => {
                if let Some(stage) = stage {
                    self.pads(ui, stage);
                    self.bindings(ui, stage);
                }
            }

            Section::Editor(Page::Controls) => {
                ui.add_space(look::SPACE);
                group(ui, "Tool shortcuts");

                let mut keys = memory.tool_keys();

                for (index, (setting, ..)) in TOOLS.iter().enumerate() {
                    let value = LETTERS
                        .iter()
                        .position(|&letter| letter == keys[index].name())
                        .unwrap_or_default();

                    if let Some(next) = row(ui, *setting, value as f32, None) {
                        let next = key(next);

                        if let Some(other) = keys.iter().position(|&held| held == next) {
                            keys.swap(index, other);
                        } else {
                            keys[index] = next;
                        }

                        for ((setting, ..), key) in TOOLS.into_iter().zip(keys) {
                            memory.besides.insert(setting.key.into(), key.name().into());
                        }
                    }
                }

                aloud::scrolls(ui, "Other keys");

                for (of, keys) in HELD {
                    ui.add_space(look::SPACE);
                    group(ui, of);

                    for does in keys {
                        held(ui, *does);
                    }
                }
            }

            _ => {}
        }
    }

    pub fn names(&mut self, pad: WiredPad) {
        self.naming = Some(Naming::of(pad));
    }

    fn pads(&mut self, ui: &mut Ui, stage: &Stage) {
        let pads = stage.pads();

        if pads.is_empty() {
            return;
        }

        for (heading, is_known) in [
            ("Pads unknown to the system", false),
            ("Pads the system knows", true),
        ] {
            let those: Vec<_> = pads
                .iter()
                .filter(|there| there.pad.is_known == is_known)
                .collect();

            if those.is_empty() {
                continue;
            }

            ui.add_space(look::SPACE);
            group(ui, heading);

            for there in those {
                ui.horizontal_wrapped(|ui| {
                    keys::label(ui, &there.pad.name, &there.pad.name, false);

                    let names = match (is_known, there.is_named) {
                        (true, _) => "Name it again",
                        (false, true) => "Name again",
                        (false, false) => "Name its buttons",
                    };

                    if ui.button(names).clicked() {
                        self.names(there.pad.clone());
                    }

                    if there.is_named && ui.button("Forget").clicked() {
                        self.changes.push(Change::Wire(there.pad.model, None));
                    }
                });
            }
        }
    }

    fn bindings(&mut self, ui: &mut Ui, stage: &Stage) {
        let mut context = "";

        for binding in stage.bindings() {
            if binding.context != context {
                context = binding.context;

                ui.add_space(look::SPACE);
                group(ui, &keys::named_context(context));
            }

            ui.horizontal_wrapped(|ui| {
                self.binding(ui, &binding);
            });
        }
    }

    fn binding(&mut self, ui: &mut Ui, binding: &Binding) {
        let change = match keys::row(ui, binding, false, Some("Restore this binding")) {
            None => return,

            Some(Rowed::Listens(slot)) => {
                self.listening = Some(Listening::to(binding.clone(), slot));

                return;
            }

            Some(Rowed::Becomes(sources)) => Some(sources),
            Some(Rowed::Resets) => None,
        };

        self.changes.push(Change::Bind(binding.clone(), change));
    }
}

fn heads(ui: &mut Ui, said: &str) {
    ui.horizontal(|ui| {
        ui.set_height(RAIL_ROW);
        ui.add_space(look::PAD);
        ui.label(look::eyebrow(said));
    });
}

fn shown_in(stage: Option<&Stage>, setting: Setting, value: f32) -> String {
    stage.map_or_else(|| setting.shown(value), |stage| stage.shown(setting, value))
}

fn cannot_be_set(ui: &mut Ui, setting: Setting, said: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.set_min_height(SETTING_ROW);
        ui.label(setting.title());
        ui.weak(said);
    });
}

fn says_what_upscales(ui: &mut Ui, stage: &Stage) {
    for (index, said) in stage.said_of_what_upscales().enumerate() {
        let colour = if index == 0 { look::QUIET } else { look::DIM };

        ui.label(RichText::new(said).small().color(colour));
    }
}

fn held(ui: &mut Ui, (does, keys): Does) {
    let wide = ui.available_width();
    let ends = (wide * SHARE_OF_A_CONTROL).min(CONTROL_WIDE);

    let row = ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;

        for (wide, said, colour) in [(wide - ends, does, look::TEXT), (ends, keys, look::QUIET)] {
            ui.allocate_ui_with_layout(vec2(wide, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_min_width(wide);
                ui.add_space(look::PAD);
                ui.add(Label::new(RichText::new(said).color(colour)).wrap());
                ui.add_space(look::PAD);
            });
        }
    });
    let under = row.response.rect;

    ui.painter().hline(
        under.x_range(),
        under.bottom(),
        look::hairline(ui.ctx(), look::LINE),
    );
}

fn row(ui: &mut Ui, setting: Setting, value: f32, stage: Option<&Stage>) -> Option<f32> {
    let mut next = value;
    let is_a_switch = matches!(setting.kind, Kind::Toggle);
    let sense = if is_a_switch {
        Sense::CLICK
    } else {
        Sense::hover()
    };
    let (within, pressed) = ui.allocate_exact_size(vec2(ui.available_width(), SETTING_ROW), sense);
    let room = (within.width() * SHARE_OF_A_CONTROL).min(CONTROL_WIDE);

    let (label, control) = within.split_left_right_at_x(within.right() - room);

    look::name(
        ui,
        label.with_max_x(label.right() - look::PAD),
        &setting.title(),
        look::TEXT,
    );
    ui.painter().hline(
        within.x_range(),
        within.bottom(),
        look::hairline(ui.ctx(), look::LINE),
    );

    ui.scope_builder(
        UiBuilder::new()
            .max_rect(control)
            .layout(Layout::right_to_left(Align::Center)),
        |ui| {
            ui.name_inputs(setting.title(), |ui| match setting.kind {
                Kind::Toggle => {
                    let mut on = (value != 0.0) != pressed.clicked();

                    look::switch(ui, &mut on, &setting.title());
                    next = f32::from(u8::from(on));
                }

                Kind::Choice(names) => {
                    let offered: Vec<f32> = (0..names.len())
                        .map(|index| index as f32)
                        .filter(|one| stage.is_none_or(|stage| stage.offers(setting, *one)))
                        .collect();
                    let said = |one: &f32| shown_in(stage, setting, *one);

                    let beside = look::wide_beside_each_other(ui, offered.iter().map(said));

                    if offered.len() <= MOST_BESIDE_EACH_OTHER && beside <= ui.available_width() {
                        let across = Layout::left_to_right(Align::Center);

                        ui.allocate_ui_with_layout(vec2(beside, look::CONTROL), across, |ui| {
                            look::segments(ui, |ui| {
                                for one in &offered {
                                    look::choice(ui, &mut next, *one, said(one));
                                }
                            });
                        });

                        return;
                    }

                    let shown = ComboBox::from_id_salt(setting.key)
                        .icon(look::chevron)
                        .width(ui.available_width())
                        .truncate()
                        .selected_text(shown_in(stage, setting, value))
                        .show_ui(ui, |ui| {
                            for one in &offered {
                                look::choice(ui, &mut next, *one, said(one));
                            }
                        });

                    shown
                        .response
                        .on_hover_text(shown_in(stage, setting, value));
                }

                Kind::Range {
                    least,
                    most,
                    step,
                    unit,
                } => {
                    ui.spacing_mut().slider_width = (ui.available_width() - NUMBER).max(54.0);

                    let slider = Slider::new(&mut next, least..=most)
                        .step_by(f64::from(step))
                        .logarithmic(setting == RATE)
                        .custom_formatter(move |v, _| setting.shown(v as f32))
                        .custom_parser(move |text| {
                            if setting == RATE && text.trim().eq_ignore_ascii_case("display") {
                                return Some(f64::from(RATE.default));
                            }

                            let number = text
                                .trim()
                                .trim_end_matches(unit)
                                .trim()
                                .parse::<f64>()
                                .ok()?;

                            number.is_finite().then_some(if unit == "%" {
                                number / 100.0
                            } else {
                                number
                            })
                        });

                    let across = Layout::left_to_right(Align::Center);

                    ui.with_layout(across, |ui| look::slider(ui, slider));
                }

                Kind::Screen => {}
            });
        },
    );
    ui.advance_cursor_after_rect(within);

    (value != next).then_some(next)
}

#[cfg(test)]
mod tests {
    use egui::Key;
    use toml::Value;

    use super::{SCALE, Section, Settings, TOOLS};
    use crate::memory::Memory;

    #[test]
    fn editor_settings_fall_back_on_unknown_choices_and_shortcuts_never_collide() {
        let mut memory = Memory::default();

        memory
            .besides
            .insert(SCALE.key.into(), Value::String("giant".into()));
        TOOLS[0].0.store(&mut memory.besides, 1.0);

        assert_eq!(memory.scale(), 1.0);
        assert_eq!(
            memory.tool_keys(),
            [Key::W, Key::Q, Key::E, Key::R, Key::B, Key::C]
        );

        let mut settings = Settings {
            section: Section::Editor(laurus_runtime::settings::Page::Controls),
            ..Settings::default()
        };

        settings.reset(&mut memory.besides);

        assert_eq!(
            memory.tool_keys(),
            [Key::Q, Key::W, Key::E, Key::R, Key::B, Key::C]
        );
    }
}
