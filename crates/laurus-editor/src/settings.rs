use egui::{
    Align, Button, ComboBox, Context, Frame, Id, Key, Layout, Modal, RichText, ScrollArea, Slider,
    Ui, vec2,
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
    glyph::{self, Icon},
    handles::Tool,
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
        "   Ctrl snaps to 0.25 m",
    ),
    (
        shortcut("turn_key", "Turn", 2.0),
        Tool::Turn,
        Icon::Turn,
        "   Ctrl snaps to 15°",
    ),
    (
        shortcut("scale_key", "Scale", 3.0),
        Tool::Scale,
        Icon::Scale,
        "   Ctrl snaps to 0.1",
    ),
    (
        shortcut("shape_key", "Shape", 5.0),
        Tool::Shape,
        Icon::Shape,
        "   Brushes over the terrain that is chosen",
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
            Self::General => "Appearance and behavior on this computer.",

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
                "Choose a binding to replace it. Amber marks conflicts in the same context."
            }
        }
    }

    fn settings(self) -> Vec<Setting> {
        match self {
            Self::General => vec![SCALE, CAMERA, METRICS],
            Self::Editor(Page::Graphics) => vec![QUALITY, RATE],
            Self::Editor(Page::Audio) => vec![MONITOR, MUTE],
            Self::Editor(Page::Controls) => vec![SPEED, INVERT],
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
                ui.horizontal(|ui| {
                    ui.heading("Settings");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.weak("Ctrl+,");
                    });
                });
                ui.separator();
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
                        ui.separator();
                        ui.add_space(look::GAP);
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
                ui.separator();

                if let Some(naming) = &self.naming {
                    let (step, steps) = naming.step();

                    ui.horizontal(|ui| {
                        ui.colored_label(look::ACCENT, naming.asks());
                        ui.weak(format!("{step} / {steps}   ·   {HOW_TO_GO_ON}"));
                    });
                } else if let Some(capture) = &self.listening {
                    ui.colored_label(
                        look::ACCENT,
                        format!(
                            "{}   ·   Press a key, mouse or pad button. Esc cancels.",
                            capitalized(&capture.binding.label())
                        ),
                    );
                } else {
                    ui.horizontal(|ui| {
                        if ui
                            .button("Restore defaults")
                            .on_hover_text("Reset this section")
                            .clicked()
                        {
                            self.reset(&mut memory.besides);
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            done = look::primary(
                                ui,
                                true,
                                Button::new("Done")
                                    .min_size(vec2(look::CONTROL * 3.0, look::SECTION)),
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
            let button = Button::selectable(section == self.section, label)
                .min_size(vec2(ui.available_width(), look::SECTION));

            if ui.add(button).clicked() {
                self.section = section;
            }
        };

        group(ui, "EDITOR");
        select(ui, Section::General);

        for page in Page::ALL {
            select(ui, Section::Editor(page));
        }

        ui.add_space(look::SPACE);
        group(ui, "GAME");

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

            if setting == UPSCALER
                && let Some(reason) = stage.and_then(Stage::fsr_unavailable)
            {
                ui.horizontal(|ui| {
                    ui.label(setting.title());
                    ui.strong("Laurus");
                    ui.weak(reason);
                });
                ui.separator();

                continue;
            }

            if let Some(value) = row(ui, setting, value) {
                if game {
                    self.changes.push(Change::Set(setting, value));
                } else {
                    setting.store(&mut memory.besides, value);
                }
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
                group(ui, "TOOL SHORTCUTS");

                let mut keys = memory.tool_keys();

                for (index, (setting, ..)) in TOOLS.iter().enumerate() {
                    let value = LETTERS
                        .iter()
                        .position(|&letter| letter == keys[index].name())
                        .unwrap_or_default();

                    if let Some(next) = row(ui, *setting, value as f32) {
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

        ui.add_space(look::SPACE);
        group(ui, "PADS UNKNOWN TO THE SYSTEM");

        for there in pads {
            ui.horizontal_wrapped(|ui| {
                ui.label(&there.pad.name);

                let names = if there.is_named {
                    "Name again"
                } else {
                    "Name its buttons"
                };

                if ui.button(names).clicked() {
                    self.names(there.pad.clone());
                }

                if there.is_named && ui.button("Forget").clicked() {
                    self.changes.push(Change::Wire(there.pad.model, None));
                }
            });
            ui.separator();
        }
    }

    fn bindings(&mut self, ui: &mut Ui, stage: &Stage) {
        let mut context = "";

        for binding in stage.bindings() {
            if binding.context != context {
                context = binding.context;

                ui.add_space(look::SPACE);
                group(ui, &context.to_uppercase());
            }

            ui.horizontal_wrapped(|ui| {
                self.binding(ui, &binding);
            });
            ui.separator();
        }
    }

    fn binding(&mut self, ui: &mut Ui, binding: &Binding) {
        let width = (ui.available_width() * 0.32).min(155.0);

        ui.allocate_ui_with_layout(
            vec2(width, look::ROW),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_width(width);
                ui.add(egui::Label::new(capitalized(&binding.label())).truncate())
                    .on_hover_text(binding.label());
            },
        );

        for (slot, source) in binding.sources.iter().enumerate() {
            let mut label = RichText::new(source.label());

            if binding.conflicts.contains(source) {
                label = label.color(look::WARNING);
            }

            if ui.button(label).on_hover_text("Replace binding").clicked() {
                self.listening = Some(Listening {
                    binding: binding.clone(),
                    slot,
                });
            }

            if ui
                .small_button(glyph::REMOVE)
                .on_hover_text("Remove binding")
                .clicked()
            {
                let mut sources = binding.sources.clone();

                sources.remove(slot);
                self.changes
                    .push(Change::Bind(binding.clone(), Some(sources)));
            }
        }

        if ui.button("+").on_hover_text("Add binding").clicked() {
            self.listening = Some(Listening {
                binding: binding.clone(),
                slot: binding.sources.len(),
            });
        }

        if ui
            .button("Reset")
            .on_hover_text("Restore this binding")
            .clicked()
        {
            self.changes.push(Change::Bind(binding.clone(), None));
        }
    }
}

fn group(ui: &mut Ui, label: &str) {
    ui.label(RichText::new(label).small().color(look::ACCENT).strong());
}

fn row(ui: &mut Ui, setting: Setting, value: f32) -> Option<f32> {
    let mut next = value;

    ui.horizontal(|ui| {
        let width = ui.available_width();

        ui.allocate_ui_with_layout(
            vec2(width * 0.45, look::TAB),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_min_width(width * 0.45);
                ui.label(setting.title());
            },
        );

        let width = ui.available_width() - look::INDENT;

        match setting.kind {
            Kind::Toggle => {
                let mut on = value != 0.0;

                ui.checkbox(&mut on, setting.shown(value));
                next = f32::from(u8::from(on));
            }

            Kind::Choice(names) => {
                ComboBox::from_id_salt(setting.key)
                    .width(width)
                    .selected_text(setting.shown(value))
                    .show_ui(ui, |ui| {
                        for index in 0..names.len() {
                            ui.selectable_value(
                                &mut next,
                                index as f32,
                                setting.shown(index as f32),
                            );
                        }
                    });
            }

            Kind::Range {
                least,
                most,
                step,
                unit,
            } => {
                ui.spacing_mut().slider_width = (width - 82.0).max(54.0);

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

                ui.add(slider);
            }
        }
    });
    ui.separator();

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
