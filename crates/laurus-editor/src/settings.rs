use egui::{
    Align, Atom, Button, ComboBox, Context, Frame, Id, Key, Layout, Modal, RichText, ScrollArea,
    Sense, Slider, Ui, vec2,
};
use laurus_platform::{Event, WiredPad};
use laurus_runtime::{
    Binding, HOW_TO_GO_ON, Heard, Naming, Preview, Stage,
    settings::{
        Change, INVERT, Kind, Listening, Page, QUALITY, RATE, SPEED, Setting, UPSCALER, capitalized,
    },
};
use toml::Table;

use crate::{
    glyph::Icon,
    handles::Tool,
    keys::{self, Rowed, asks_for_a_key, group},
    look,
    memory::Memory,
};

const SCALE: Setting = Setting {
    key: "scale",
    label: "Interface scale",
    kind: Kind::Choice(&["85%", "100%", "115%", "125%", "150%"]),
    default: 1.0,
};
const CAMERA: Setting = Setting::toggle("restore_camera", "Restore camera on open", true);
const METRICS: Setting = Setting::toggle("show_metrics", "Frame time and GPU usage", true);
const MONITOR: Setting = Setting::volume("preview_volume", "Play mode volume");
const MUTE: Setting = Setting::toggle("mute_preview", "Mute play mode", false);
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

pub const TOOLS: [(Setting, Tool, Icon, &str); 5] = [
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
];

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
enum Section {
    #[default]
    General,
    Editor(Page),
    Game(Page),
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

    pub fn tool_keys(&self) -> [Key; 5] {
        let mut keys = TOOLS.map(|(setting, ..)| key(setting, setting.default));

        for (index, (setting, ..)) in TOOLS.iter().enumerate() {
            if let Some(value) = setting.read(&self.besides) {
                let next = key(*setting, value);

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

fn key(setting: Setting, value: f32) -> Key {
    Key::from_name(&setting.shown(value)).expect("a letter")
}

impl Section {
    fn title(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Editor(Page::Graphics) => "Viewport",
            Self::Editor(page) | Self::Game(page) => page.title(),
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
                "Adjust the fly and orbit cameras and assign tool shortcuts."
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
        }
    }

    fn settings(self) -> Vec<Setting> {
        match self {
            Self::General => vec![SCALE, CAMERA, METRICS],
            Self::Editor(Page::Graphics) => vec![QUALITY, RATE],
            Self::Editor(Page::Audio) => vec![MONITOR, MUTE],
            Self::Editor(Page::Controls) => vec![SPEED, INVERT],
            Self::Editor(Page::Accessibility) => Vec::new(),
            Self::Game(page) => page.settings(),
        }
    }
}

impl Settings {
    pub fn show(
        &mut self,
        context: &Context,
        memory: &mut Memory,
        stage: Option<&Stage>,
        events: &[Event],
    ) {
        let frame = Frame::window(&context.global_style());
        let room = context.content_rect().size()
            - frame.total_margin().sum()
            - egui::Vec2::splat(look::INDENT);
        let width = room.x.clamp(0.0, 800.0);
        let height = (room.y - 2.0 * look::BAR).clamp(120.0, 448.0);
        let listening = self.listening.is_some() || self.naming.is_some();
        let mut done = false;

        let modal = Modal::new(Id::unique("settings"))
            .frame(frame)
            .backdrop_color(look::UNDER_ALL.gamma_multiply(0.68))
            .show(context, |ui| {
                ui.set_width(width);
                ui.heading("Settings");
                ui.add_space(look::GAP);
                look::rule(ui);
                ui.add_enabled_ui(!listening, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.set_height(height);

                        let rail = (width * 0.23).min(160.0);

                        ui.allocate_ui_with_layout(
                            vec2(rail, height),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(rail);
                                ScrollArea::vertical()
                                    .id_salt("categories")
                                    .max_height(height)
                                    .show(ui, |ui| {
                                        self.navigation(ui, stage.is_some());
                                    });
                            },
                        );
                        ui.add_space(look::SPACE);
                        ui.vertical(|ui| {
                            ui.set_width(ui.available_width());
                            ScrollArea::vertical()
                                .id_salt(self.section)
                                .max_height(height)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    self.content(ui, memory, stage);
                                });
                        });
                    });
                });
                look::rule(ui);
                ui.add_space(look::GAP);

                if let Some(naming) = &self.naming {
                    let (step, steps) = naming.step();

                    ui.horizontal(|ui| {
                        ui.colored_label(look::ACCENT, naming.asks().to_string());
                        ui.weak(format!("{step} of {steps}. {HOW_TO_GO_ON}"));
                    });
                } else if let Some(capture) = &self.listening {
                    asks_for_a_key(ui, capture);
                } else {
                    ui.horizontal(|ui| {
                        let restores =
                            Button::new("Restore defaults").min_size(vec2(0.0, look::SECTION));

                        if ui
                            .add(restores)
                            .on_hover_text("Only the settings of this section")
                            .clicked()
                        {
                            self.reset(&mut memory.besides);
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            done = look::primary(
                                ui,
                                true,
                                Button::new("Done").min_size(vec2(72.0, look::SECTION)),
                            )
                            .clicked();
                        });
                    });
                }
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
                .as_ref()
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

    fn navigation(&mut self, ui: &mut Ui, available: bool) {
        let mut select = |ui: &mut Ui, section: Section| {
            let label = section.title();
            let button = Button::selectable(section == self.section, (label, Atom::grow()))
                .min_size(vec2(ui.available_width(), look::SECTION));

            if ui.add(button).clicked() {
                self.section = section;
            }
        };

        look::among_choices(ui);
        ui.spacing_mut().item_spacing.y = look::TIGHT;
        group(ui, "Editor");
        select(ui, Section::General);

        for section in Page::ALL.map(Section::Editor) {
            if !section.settings().is_empty() {
                select(ui, section);
            }
        }

        ui.add_space(look::SPACE);
        group(ui, "Game");

        ui.add_enabled_ui(available, |ui| {
            for page in Page::ALL {
                select(ui, Section::Game(page));
            }
        });
    }

    fn reset(&mut self, table: &mut Table) {
        if let Section::Game(page) = self.section {
            self.changes.push(Change::Reset(page));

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
        ui.add_space(look::GAP);
        ui.heading(self.section.title());
        ui.label(RichText::new(self.section.detail()).color(look::QUIET));
        ui.add_space(look::SPACE);

        let game = matches!(self.section, Section::Game(_));

        for setting in self.section.settings() {
            let value = if game {
                let Some(stage) = stage else { return };

                stage.setting(setting)
            } else {
                setting.value(&memory.besides)
            };

            if let Some(reason) = stage.and_then(|stage| stage.unavailable(setting)) {
                ui.horizontal(|ui| {
                    ui.label(setting.title());
                    ui.strong(shown_in(stage, setting, value));
                    ui.weak(reason.to_string());
                });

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
                        let next = key(*setting, next);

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
                    ui.label(&there.pad.name);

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
                group(ui, &capitalized(context));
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
                self.listening = Some(Listening {
                    binding: binding.clone(),
                    slot,
                });

                return;
            }

            Some(Rowed::Becomes(sources)) => Some(sources),
            Some(Rowed::Resets) => None,
        };

        self.changes.push(Change::Bind(binding.clone(), change));
    }
}

fn shown_in(stage: Option<&Stage>, setting: Setting, value: f32) -> String {
    stage.map_or_else(|| setting.shown(value), |stage| stage.shown(setting, value))
}

fn says_what_upscales(ui: &mut Ui, stage: &Stage) {
    for (index, said) in stage.said_of_what_upscales().enumerate() {
        if index == 0 {
            ui.label(said);
        } else {
            ui.weak(said);
        }
    }
}

fn row(ui: &mut Ui, setting: Setting, value: f32, stage: Option<&Stage>) -> Option<f32> {
    const LABEL: f32 = 0.42;
    const NUMBER: f32 = 72.0;

    let mut next = value;

    ui.horizontal(|ui| {
        let labelled = (ui.available_width() * LABEL).round();
        let (label, _) = ui.allocate_exact_size(vec2(labelled, look::CONTROL), Sense::hover());

        look::name(ui, label, &setting.title(), look::QUIET);

        let width = ui.available_width() - look::INDENT;

        match setting.kind {
            Kind::Toggle => {
                let mut on = value != 0.0;

                look::tick(ui, &mut on, &setting.title());
                next = f32::from(u8::from(on));
            }

            Kind::Choice(names) => {
                ComboBox::from_id_salt(setting.key)
                    .icon(look::chevron)
                    .width(width)
                    .selected_text(shown_in(stage, setting, value))
                    .show_ui(ui, |ui| {
                        let offered = (0..names.len())
                            .map(|index| index as f32)
                            .filter(|one| stage.is_none_or(|stage| stage.offers(setting, *one)));

                        for one in offered {
                            look::choice(ui, &mut next, one, shown_in(stage, setting, one));
                        }
                    });
            }

            Kind::Range {
                least,
                most,
                step,
                unit,
            } => {
                ui.spacing_mut().slider_width = (width - NUMBER).max(54.0);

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

                look::slider(ui, slider);
            }
        }
    });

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
        assert_eq!(memory.tool_keys(), [Key::W, Key::Q, Key::E, Key::R, Key::B]);

        let mut settings = Settings {
            section: Section::Editor(laurus_runtime::settings::Page::Controls),
            ..Settings::default()
        };

        settings.reset(&mut memory.besides);

        assert_eq!(memory.tool_keys(), [Key::Q, Key::W, Key::E, Key::R, Key::B]);
    }
}
