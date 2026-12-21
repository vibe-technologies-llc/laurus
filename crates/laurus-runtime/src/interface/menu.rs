use std::{collections::BTreeMap, mem, time::Duration};

use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    world::{Mut, World},
};
use laurus_input::{Binding, Controls, Source};
use laurus_interface::{Button, Given, Interface, Panel, Scrolls, Slider, Speech, Words};
use laurus_platform::{Event, Key, PadButton};
use laurus_render::{Area, Overlay, View};

use super::{Going, Hearing, INTERFACE, Pointing, Screen, among_buttons, goes};
use crate::{
    error::Result,
    naming::{HOW_TO_GO_ON, Heard, Naming},
    pads::PadThere,
    settings::{
        Change, Kind, LANGUAGE, Listening, Page, Setting, UPSCALER, WORDS, capitalized, opens,
    },
    speech::engine::{EngineWords, said_by_the_name},
    stage::Stage,
};

pub(super) const INK: [f32; 3] = [0.87, 0.91, 0.98];
const SECONDARY: [f32; 3] = [0.48, 0.55, 0.67];
pub(super) const BLUE: [f32; 3] = [0.33, 0.54, 0.97];
const WARNING: [f32; 3] = [0.96, 0.57, 0.17];
pub(super) const WINDOW: [f32; 3] = [0.012, 0.015, 0.021];
const PANEL: [f32; 3] = [0.021, 0.025, 0.035];
pub(super) const RAISED: [f32; 3] = [0.04, 0.05, 0.07];
pub(super) const SELECTED: [f32; 3] = [0.042, 0.074, 0.17];
pub(super) const OVER: [f32; 3] = [0.088, 0.135, 0.25];
const TYPE: f32 = 26.0;
const GAP: f32 = 12.0;
const PAD: f32 = 32.0;
const ROUND: f32 = 8.0;
const WIDE: f32 = 1110.0;
const HIGH: f32 = 76.0;
const TYPE_OF_WHAT_IS_SAID: f32 = 23.0;
const WIDE_OF_WHAT_CANNOT_BE_CHANGED: f32 = 385.0;
const LONGEST_NAME_OF_A_PAD: usize = 36;

const TITLE: &str = "engine.menu.settings";
const KEYS_THAT_CLOSE: EngineWords = EngineWords::by("engine.menu.keys-that-close");
const RESTORE_DEFAULTS: EngineWords = EngineWords::by("engine.menu.restore-defaults");
const DONE: EngineWords = EngineWords::by("engine.menu.done");
const UNBOUND: EngineWords = EngineWords::by("engine.menu.unbound");
const CLEAR: EngineWords = EngineWords::by("engine.menu.clear");
const RESET: EngineWords = EngineWords::by("engine.menu.reset");
const PRESS_ANYTHING: EngineWords = EngineWords::by("engine.menu.press-anything");
const PADS_UNKNOWN: EngineWords = EngineWords::by("engine.menu.pads-unknown");
const PADS_KNOWN: EngineWords = EngineWords::by("engine.menu.pads-known");
const NAME_ITS_BUTTONS: EngineWords = EngineWords::by("engine.pads.name-its-buttons");
const NAME_AGAIN: EngineWords = EngineWords::by("engine.pads.name-again");
const NAME_IT_AGAIN: EngineWords = EngineWords::by("engine.pads.name-it-again");
const FORGET: EngineWords = EngineWords::by("engine.pads.forget");
const HELP_NAMING: EngineWords = EngineWords::by("engine.help.naming");
const HELP_GRAPHICS: EngineWords = EngineWords::by("engine.help.graphics");
const HELP_AUDIO: EngineWords = EngineWords::by("engine.help.audio");
const HELP_CONTROLS: EngineWords = EngineWords::by("engine.help.controls");

#[derive(Clone, Copy)]
enum Does {
    Show(Page),
    Alter(Setting),
    Next(usize),
    Listen(usize),
    Add(usize),
    Remove(usize),
    Restore(usize),
    Name(usize),
    Forget(usize),
    Reset,
    Close,
}

#[derive(Default)]
struct Layout {
    world: World,
    does: BTreeMap<Entity, Does>,
    rank: i32,
    speech: Speech,
}

pub(crate) struct Menu {
    screen: Screen,
    layout: Layout,
    page: Page,
    bindings: Vec<Binding>,
    slots: BTreeMap<usize, usize>,
    list: Entity,
    hint: Entity,
    listening: Option<Listening>,
    pads: Vec<PadThere>,
    naming: Option<Naming>,
    pointing: Pointing,
    going: Going,
    controls: Controls,
    is_written_anew: bool,
}

impl Layout {
    fn panel(&mut self, parent: Entity, mut panel: Panel) -> Entity {
        self.rank += 1;
        panel.rank = self.rank;

        self.world.spawn((panel, ChildOf(parent))).id()
    }

    fn row(&mut self, parent: Entity, high: f32) -> Entity {
        self.panel(
            parent,
            Panel {
                holds: "across".into(),
                high: Some(high),
                gap: GAP,
                ..Panel::default()
            },
        )
    }

    fn text(
        &mut self,
        parent: Entity,
        says: &str,
        size: f32,
        colour: [f32; 3],
        wide: Option<f32>,
    ) -> Entity {
        let entity = self.panel(
            parent,
            Panel {
                wide,
                fills: wide.is_none(),
                ..Panel::default()
            },
        );

        self.world
            .entity_mut(entity)
            .insert(words(says, size, colour, "left"));

        entity
    }

    fn button(&mut self, parent: Entity, label: &str, wide: Option<f32>, does: Does) -> Entity {
        let entity = self.panel(
            parent,
            Panel {
                wide,
                fills: wide.is_none(),
                colour: RAISED,
                round: ROUND,
                opacity: 1.0,
                ..Panel::default()
            },
        );

        self.world.entity_mut(entity).insert((
            Button {
                over: OVER,
                ..Button::default()
            },
            words(label, TYPE, INK, "middle"),
        ));
        self.does.insert(entity, does);

        entity
    }

    fn highlight(&mut self, entity: Entity, colour: [f32; 3], text: [f32; 3]) {
        if let Some(mut panel) = self.world.get_mut::<Panel>(entity) {
            panel.colour = colour;
        }

        if let Some(mut words) = self.world.get_mut::<Words>(entity) {
            words.colour = text;
        }
    }

    fn setting(&mut self, list: Entity, setting: Setting, stage: &Stage) {
        let value = stage.setting(setting);
        let row = self.panel(
            list,
            Panel {
                holds: "across".into(),
                high: Some(HIGH),
                within: 10.0,
                gap: 16.0,
                colour: PANEL,
                round: ROUND,
                opacity: 1.0,
                ..Panel::default()
            },
        );

        self.text(row, &setting.title_by(&self.speech), TYPE, INK, Some(355.0));

        let shown = stage.shown_by(&self.speech, setting, value);
        let does = Does::Alter(setting);

        if let Kind::Range {
            least, most, step, ..
        } = setting.kind
        {
            let slider = self.button(row, "", None, does);

            self.world
                .entity_mut(slider)
                .remove::<Words>()
                .insert(Slider {
                    at: value,
                    least,
                    most,
                    step,
                    colour: BLUE,
                    ground: WINDOW,
                    ..Slider::default()
                });

            let value = self.text(row, &shown, TYPE, BLUE, Some(130.0));

            self.does.insert(value, does);
        } else {
            let button = self.button(row, &shown, None, does);

            self.highlight(button, SELECTED, INK);
        }
    }

    fn says_what_upscales(&mut self, list: Entity, stage: &Stage) {
        for (said, colour) in stage
            .said_of_what_upscales_by(&self.speech)
            .zip([INK, SECONDARY])
        {
            let line = self.panel(
                list,
                Panel {
                    share: Some(1.0),
                    within: 10.0,
                    ..Panel::default()
                },
            );

            self.world.entity_mut(line).insert(Words {
                wraps: true,
                ..words(&said, TYPE_OF_WHAT_IS_SAID, colour, "left")
            });
        }
    }

    fn pad(&mut self, list: Entity, there: &PadThere, index: usize) {
        let row = self.panel(
            list,
            Panel {
                holds: "across".into(),
                high: Some(HIGH),
                within: 10.0,
                gap: 8.0,
                colour: PANEL,
                round: ROUND,
                opacity: 1.0,
                ..Panel::default()
            },
        );
        let name = limited(&there.pad.name, LONGEST_NAME_OF_A_PAD);

        self.text(row, &name, TYPE, INK, None);

        if there.pad.is_known {
            self.button(
                row,
                &NAME_IT_AGAIN.said_by(&self.speech),
                Some(250.0),
                Does::Name(index),
            );

            if there.is_named {
                self.button(
                    row,
                    &FORGET.said_by(&self.speech),
                    Some(130.0),
                    Does::Forget(index),
                );
            }
        } else if there.is_named {
            self.button(
                row,
                &NAME_AGAIN.said_by(&self.speech),
                Some(220.0),
                Does::Name(index),
            );
            self.button(
                row,
                &FORGET.said_by(&self.speech),
                Some(130.0),
                Does::Forget(index),
            );
        } else {
            let button = self.button(
                row,
                &NAME_ITS_BUTTONS.said_by(&self.speech),
                Some(290.0),
                Does::Name(index),
            );

            self.highlight(button, SELECTED, INK);
        }
    }

    fn naming(&mut self, list: Entity, naming: &Naming) {
        let (step, steps) = naming.step();
        let room = self.panel(
            list,
            Panel {
                fills: true,
                within: PAD,
                gap: PAD,
                colour: PANEL,
                round: ROUND,
                opacity: 1.0,
                ..Panel::default()
            },
        );

        let name = limited(naming.name(), LONGEST_NAME_OF_A_PAD);

        self.text(
            room,
            &format!("{name}   ·   {step} / {steps}"),
            TYPE,
            SECONDARY,
            None,
        );
        self.text(room, &naming.asks().said_by(&self.speech), 42.0, INK, None);
        self.text(room, &HOW_TO_GO_ON.said_by(&self.speech), TYPE, BLUE, None);
    }

    fn binding(&mut self, list: Entity, binding: &Binding, index: usize, slot: usize) {
        let row = self.panel(
            list,
            Panel {
                holds: "across".into(),
                high: Some(HIGH),
                within: 10.0,
                gap: 8.0,
                colour: PANEL,
                round: ROUND,
                opacity: 1.0,
                ..Panel::default()
            },
        );
        let conflict = !binding.conflicts.is_empty();
        let mut title = limited(&title_of(binding, &self.speech), 20);

        if conflict {
            title.insert_str(0, "!  ");
        }

        self.text(
            row,
            &title,
            TYPE,
            if conflict { WARNING } else { INK },
            Some(290.0),
        );

        let source = binding.sources.get(slot);
        let label = source.map_or_else(|| UNBOUND.said_by(&self.speech), |source| source.label());
        let count = binding.sources.len();
        let next = format!("{}/{}", if count == 0 { 0 } else { slot + 1 }, count);
        let button = self.button(row, &label, None, Does::Listen(index));

        if source.is_some_and(|s| binding.conflicts.contains(s)) {
            self.highlight(button, RAISED, WARNING);
        }

        if count > 1 {
            self.button(row, &next, Some(83.0), Does::Next(index));
        } else {
            self.text(row, "", TYPE, SECONDARY, Some(83.0));
        }

        self.button(row, "+", Some(58.0), Does::Add(index));

        if count > 0 {
            self.button(
                row,
                &CLEAR.said_by(&self.speech),
                Some(100.0),
                Does::Remove(index),
            );
        } else {
            self.text(row, "", TYPE, SECONDARY, Some(100.0));
        }

        self.button(
            row,
            &RESET.said_by(&self.speech),
            Some(110.0),
            Does::Restore(index),
        );
    }
}

fn title_of(binding: &Binding, speech: &Speech) -> String {
    let label = binding.label();

    said_by_the_name(speech, &format!("action.{}", binding.context), &label)
        .unwrap_or_else(|| capitalized(&label))
}

fn limited(text: &str, most: usize) -> String {
    if text.chars().count() > most {
        let first = text.chars().take(most - 1).collect::<String>();

        format!("{first}…")
    } else {
        text.to_owned()
    }
}

pub(super) fn words(says: &str, size: f32, colour: [f32; 3], stands: &str) -> Words {
    Words {
        says: says.into(),
        size,
        colour,
        stands: stands.into(),
        wraps: false,
        ..Words::default()
    }
}

impl Menu {
    pub fn new(screen: Screen, stage: &Stage) -> Self {
        let mut controls = Controls::default();

        controls
            .declare(INTERFACE, among_buttons())
            .enter(INTERFACE);

        let mut menu = Self {
            screen,
            layout: Layout::default(),
            page: Page::Graphics,
            bindings: Vec::new(),
            slots: BTreeMap::new(),
            list: Entity::PLACEHOLDER,
            hint: Entity::PLACEHOLDER,
            listening: None,
            pads: Vec::new(),
            naming: None,
            pointing: Pointing::default(),
            going: Going::default(),
            controls,
            is_written_anew: false,
        };

        menu.build(stage, false);

        menu
    }

    fn build(&mut self, stage: &Stage, keep: bool) {
        let speech = stage.speech_as_asked().as_it_says(TITLE);
        let mut layout = Layout {
            speech: speech.clone(),
            ..Layout::default()
        };
        let scroll = self
            .layout
            .world
            .get::<Scrolls>(self.list)
            .cloned()
            .filter(|_| keep)
            .unwrap_or_default();
        let mut interface = self
            .layout
            .world
            .remove_resource::<Interface>()
            .unwrap_or_default();

        interface.writes_larger(stage.times_words_are_larger());
        layout.world.insert_resource(interface);
        layout.world.insert_resource(speech.clone());

        let shade = layout
            .world
            .spawn(Panel {
                fills: true,
                holds: "over".into(),
                opacity: 0.66,
                colour: WINDOW,
                ..Panel::default()
            })
            .id();
        let root = layout.panel(
            shade,
            Panel {
                wide: Some(WIDE),
                high: Some(902.0),
                within: PAD,
                gap: 20.0,
                round: 18.0,
                opacity: 1.0,
                colour: WINDOW,
                ..Panel::default()
            },
        );
        let top = layout.row(root, 60.0);

        layout.text(
            top,
            &EngineWords::by(TITLE).said_by(&speech),
            42.0,
            INK,
            None,
        );
        layout.text(
            top,
            &KEYS_THAT_CLOSE.said_by(&speech),
            23.0,
            SECONDARY,
            Some(132.0),
        );

        let tabs = layout.row(root, 66.0);

        for page in Page::ALL {
            let tab = layout.button(tabs, &page.title_by(&speech), None, Does::Show(page));

            if self.page == page {
                layout.highlight(tab, SELECTED, INK);
            }
        }

        let help = match self.page {
            _ if self.naming.is_some() => HELP_NAMING,
            Page::Graphics => HELP_GRAPHICS,
            Page::Audio => HELP_AUDIO,
            Page::Controls => HELP_CONTROLS,
        };
        let row = layout.row(root, 36.0);

        self.hint = layout.text(row, &help.said_by(&speech), 23.0, SECONDARY, None);

        if let Some(mut hint) = layout.world.get_mut::<Words>(self.hint) {
            hint.wraps = true;
        }

        self.list = layout.panel(
            root,
            Panel {
                fills: true,
                gap: GAP,
                ..Panel::default()
            },
        );
        layout.world.entity_mut(self.list).insert(scroll);

        if let Some(naming) = &self.naming {
            layout.naming(self.list, naming);
        } else {
            self.lists(&mut layout, stage);
        }

        if self.naming.is_none() {
            let bottom = layout.row(root, 64.0);

            layout.button(
                bottom,
                &RESTORE_DEFAULTS.said_by(&speech),
                Some(268.0),
                Does::Reset,
            );
            layout.text(bottom, "", TYPE, INK, None);

            let done = layout.button(bottom, &DONE.said_by(&speech), Some(192.0), Does::Close);

            layout.highlight(done, SELECTED, INK);
        }

        self.layout = layout;
    }

    fn lists(&mut self, layout: &mut Layout, stage: &Stage) {
        if self.page == Page::Controls {
            self.pads = stage.pads();

            for (heading, is_known) in [(PADS_UNKNOWN, false), (PADS_KNOWN, true)] {
                let those = || {
                    self.pads
                        .iter()
                        .enumerate()
                        .filter(move |(_, there)| there.pad.is_known == is_known)
                };

                if those().next().is_none() {
                    continue;
                }

                let row = layout.row(self.list, 46.0);

                layout.text(row, &heading.said_by(&layout.speech), 22.0, BLUE, None);

                for (index, there) in those() {
                    layout.pad(self.list, there, index);
                }
            }
        }

        for setting in self.page.settings() {
            if let Some(reason) = stage.unavailable(setting) {
                let row = layout.row(self.list, HIGH);
                let shown = format!(
                    "{}    ·    {}",
                    setting.title_by(&layout.speech),
                    stage.shown_by(&layout.speech, setting, stage.setting(setting))
                );

                layout.text(row, &shown, TYPE, INK, Some(WIDE_OF_WHAT_CANNOT_BE_CHANGED));

                let reason =
                    layout.text(row, &reason.said_by(&layout.speech), TYPE, SECONDARY, None);

                if let Some(mut words) = layout.world.get_mut::<Words>(reason) {
                    words.wraps = true;
                }
            } else {
                layout.setting(self.list, setting, stage);

                let unavailable = stage.upscaler_unavailable().filter(|_| setting == UPSCALER);

                if let Some(unavailable) = unavailable {
                    let row = layout.row(self.list, HIGH);

                    layout.text(
                        row,
                        &unavailable.reason().said_by(&layout.speech),
                        TYPE,
                        SECONDARY,
                        None,
                    );
                }
            }

            if setting == UPSCALER {
                layout.says_what_upscales(self.list, stage);
            }
        }

        if self.page != Page::Controls {
            return;
        }

        self.bindings = stage.bindings();

        let mut context = "";

        for (index, binding) in self.bindings.iter().enumerate() {
            if binding.context != context {
                context = binding.context;

                let heading = said_by_the_name(&layout.speech, "context", context)
                    .unwrap_or_else(|| context.to_uppercase());
                let row = layout.row(self.list, 46.0);

                layout.text(row, &heading, 22.0, BLUE, None);
            }

            let slot = self.slots.entry(index).or_default();

            *slot = (*slot).min(binding.sources.len().saturating_sub(1));

            layout.binding(self.list, binding, index, *slot);
        }
    }

    pub fn refresh(&mut self, stage: &Stage) {
        if self.listening.is_none() {
            self.build(stage, true);
        }
    }

    fn name(&mut self, stage: &mut Stage, events: &[Event]) {
        let Some(naming) = &mut self.naming else {
            return;
        };

        match naming.heard(events) {
            Heard::Nothing => return,
            Heard::AsksForTheNext => {}
            Heard::GivenUp => self.naming = None,

            Heard::Named(change) => {
                stage.adjust(change);
                self.naming = None;
            }
        }

        self.controls.let_go();
        self.build(stage, true);
    }

    pub fn overlay(&self) -> Overlay<'_> {
        self.screen.overlay()
    }

    pub fn show(&mut self, area: Area, view: &View) -> Result<()> {
        self.screen.shows(&mut self.layout.world, area, view)
    }

    fn listen(&mut self, index: usize, slot: usize) {
        self.slots.insert(index, slot);

        let binding = self.bindings[index].clone();

        if let Some(mut hint) = self.layout.world.get_mut::<Words>(self.hint) {
            let action = limited(&title_of(&binding, &self.layout.speech), 24);

            hint.says = PRESS_ANYTHING.said_with(
                &self.layout.speech,
                &[("action".to_owned(), Given::Text(action))].into(),
            );
            hint.colour = BLUE;
        }

        self.listening = Some(Listening { binding, slot });
        self.controls.let_go();
        self.going = Going::default();
    }

    fn alter(&mut self, stage: &mut Stage, setting: Setting, entity: Entity) {
        let before = stage.setting(setting);

        let value = match setting.kind {
            Kind::Toggle => 1.0 - before,
            Kind::Choice(names) => stage.chosen_next(setting, names.len()),
            Kind::Range { .. } => self
                .layout
                .world
                .get::<Slider>(entity)
                .map_or(before, |slider| slider.at),
        };

        stage.adjust(Change::Set(setting, value));

        if setting == WORDS {
            self.layout
                .world
                .resource_mut::<Interface>()
                .writes_larger(stage.times_words_are_larger());
            self.is_written_anew = true;
        }

        if setting == LANGUAGE {
            stage.follow_the_language();
            self.build(stage, true);

            return;
        }

        for (&entity, does) in &self.layout.does {
            if matches!(does, Does::Alter(s) if *s == setting)
                && let Some(mut words) = self.layout.world.get_mut::<Words>(entity)
            {
                words.says = stage.shown_by(&self.layout.speech, setting, value);
            }
        }
    }

    pub fn hear(
        &mut self,
        stage: &mut Stage,
        events: &[Event],
        area: Area,
        passed: Duration,
    ) -> bool {
        self.pointing.has_moved = false;
        self.pointing.hears(events, area);

        if self.naming.is_some() {
            self.name(stage, events);

            return true;
        }

        if let Some(listening) = &self.listening {
            if let Some(change) = listening.heard(events) {
                if let Some(change) = change {
                    stage.adjust(change);
                }

                self.listening = None;
                self.build(stage, true);
            }

            return true;
        }

        for event in events {
            if Source::struck(event).is_some_and(|s| {
                opens(s) || matches!(s, Source::Key(Key::Escape) | Source::Pad(PadButton::East))
            }) {
                return false;
            }

            self.controls.hear(event);
        }

        let asked = self.controls.since_the_last_frame();
        let is_written_anew = mem::take(&mut self.is_written_anew);

        let chosen =
            self.layout
                .world
                .resource_scope(|world, mut interface: Mut<'_, Interface>| {
                    interface.lays_out(world, self.pointing.screen, &|_| None);

                    if is_written_anew {
                        interface.brings_what_is_over_into_sight(world);
                        interface.lays_out(world, self.pointing.screen, &|_| None);
                    }

                    let mut hearing = Hearing {
                        world,
                        interface: &mut interface,
                        chosen: Vec::new(),
                    };

                    hearing.the_pointer(&asked, &self.pointing);
                    hearing.the_keys(&asked, goes(&mut self.going, &asked, passed));
                    hearing.the_wheel(&asked, &self.pointing, &|_| None);

                    hearing.chosen
                });

        if let Some(&entity) = chosen.last()
            && let Some(&does) = self.layout.does.get(&entity)
        {
            match does {
                Does::Show(page) => {
                    self.page = page;
                    self.build(stage, false);
                }

                Does::Alter(setting) => self.alter(stage, setting, entity),

                Does::Next(index) => {
                    let count = self.bindings[index].sources.len().max(1);
                    let slot = self.slots.entry(index).or_default();

                    *slot = (*slot + 1) % count;
                    self.build(stage, true);
                }

                Does::Listen(index) => self.listen(index, self.slots[&index]),
                Does::Add(index) => self.listen(index, self.bindings[index].sources.len()),

                Does::Remove(index) => {
                    let binding = &self.bindings[index];
                    let mut sources = binding.sources.clone();

                    if !sources.is_empty() {
                        sources.remove(self.slots[&index]);
                        stage.adjust(Change::Bind(binding.clone(), Some(sources)));
                        self.build(stage, true);
                    }
                }

                Does::Restore(index) => {
                    stage.adjust(Change::Bind(self.bindings[index].clone(), None));
                    self.build(stage, true);
                }

                Does::Name(index) => {
                    self.naming = Some(Naming::of(self.pads[index].pad.clone()));
                    self.going = Going::default();
                    self.build(stage, true);
                }

                Does::Forget(index) => {
                    stage.adjust(Change::Wire(self.pads[index].pad.model, None));
                    self.build(stage, true);
                }

                Does::Reset => {
                    stage.adjust(Change::Reset(self.page));
                    self.build(stage, true);
                }

                Does::Close => return false,
            }
        }

        true
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs, path::PathBuf, process, time::Duration};

    use laurus_interface::{Interface, Rect};
    use laurus_platform::{
        Event, Key, PadButton, PadId, PadModel, PadPart, Press, Size, Toward, Wire, WiredPad,
    };
    use laurus_render::{
        Area, Brand, Gpu, MadeWhole, Mode, Model, Preset, Runs, Validation, Vendor,
    };

    use super::{Does, Menu};
    use crate::{
        capture::without_a_window,
        game::Game,
        interface::Words,
        settings::{Change, LANGUAGE, Page, Setting, WORDS},
        stage::{Folders, Stage},
        upscaling::MAY_RUN_ANOTHER_MODEL,
    };

    const SIZE: Size = Size {
        width: 1920,
        height: 1080,
    };
    const A_SCENE: &str = "laurus = \"scene\"\nversion = 1\n[sky]\n";
    const MODEL: PadModel = PadModel {
        vendor: 0x0810,
        product: 0xe501,
        version: 0x0110,
    };

    struct Scratch(PathBuf);

    impl Drop for Scratch {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    struct Seen {
        menu: Menu,
        stage: Stage,
    }

    impl Seen {
        fn hears(&mut self, events: &[Event]) -> bool {
            self.menu.hear(
                &mut self.stage,
                events,
                Area::whole(SIZE),
                Duration::from_millis(16),
            )
        }

        fn taps(&mut self, keys: &[Key]) {
            for &key in keys {
                for press in [Press::Pressed, Press::Released] {
                    assert!(self.hears(&[Event::Key { key, press }]), "{key}");
                }
            }
        }

        fn strikes(&mut self, wire: Wire) {
            for press in [Press::Pressed, Press::Released] {
                self.hears(&[Event::PadWired {
                    pad: PadId(1),
                    model: MODEL,
                    wire,
                    press,
                }]);
            }
        }
    }

    fn folder_of(named: &str) -> PathBuf {
        env::temp_dir().join(format!("laurus-{named}-{}", process::id()))
    }

    fn opened(named: &str) -> Option<(Scratch, Gpu, Seen)> {
        opened_with(named, false)
    }

    fn opened_with(named: &str, is_known: bool) -> Option<(Scratch, Gpu, Seen)> {
        if env::var("LAURUS_GPU").as_deref() == Ok("skip") {
            return None;
        }

        let scratch = Scratch(folder_of(named));
        let folder = |name: &str| scratch.0.join(name);
        let folders = Folders {
            sources: folder("sources"),
            library: folder("library"),
            settings: folder("settings"),
            saves: folder("saves"),
            upscalers: folder("data"),
            packs: folder("packs"),
        };

        fs::create_dir_all(&scratch.0).expect("a folder");
        fs::write(folder("scene.toml"), A_SCENE).expect("a scene");

        let gpu = without_a_window(Validation::Required).expect("a device");
        let mut stage = Stage::open(&gpu, &folder("scene.toml"), &folders, Game::default())
            .expect("a staged scene");

        assert!(stage.pads_are_there(&[WiredPad {
            model: MODEL,
            name: "USB Gamepad".to_owned(),
            is_known,
        }]));
        assert!(stage.take_what_pads_were_named().is_some());

        let menu = Menu::new(stage.screen_for_settings(&gpu), &stage);

        Some((scratch, gpu, Seen { menu, stage }))
    }

    #[test]
    fn a_pad_that_is_not_known_is_named_from_the_controls_page() {
        let Some((scratch, _gpu, mut seen)) = opened("menu") else {
            return;
        };

        seen.taps(&[Key::ArrowDown, Key::ArrowRight, Key::ArrowRight, Key::Enter]);

        assert_eq!(seen.menu.page, Page::Controls);

        seen.taps(&[Key::ArrowDown, Key::Enter]);

        assert!(seen.menu.naming.is_some());

        seen.strikes(Wire::Button { number: 290 });
        seen.strikes(Wire::Button { number: 289 });

        while seen
            .menu
            .naming
            .as_ref()
            .is_some_and(|naming| naming.asks().to_string() != "Press up on the cross")
        {
            seen.taps(&[Key::Space]);
        }

        seen.strikes(Wire::Axis {
            number: 1,
            toward: Toward::Less,
        });

        while seen.menu.naming.is_some() {
            seen.taps(&[Key::Space]);
        }

        let wirings = seen
            .stage
            .take_what_pads_were_named()
            .expect("what it was named");
        let written = fs::read_to_string(scratch.0.join("settings/pads.toml")).expect("a file");

        assert_eq!(
            wirings[&MODEL],
            [
                (
                    PadPart::Button(PadButton::South),
                    Wire::Button { number: 290 }
                ),
                (
                    PadPart::Button(PadButton::East),
                    Wire::Button { number: 289 }
                ),
                (
                    PadPart::Button(PadButton::Up),
                    Wire::Axis {
                        number: 1,
                        toward: Toward::Less
                    }
                ),
            ]
            .into()
        );
        assert!(written.contains("USB Gamepad"), "{written}");
        assert!(seen.stage.pads()[0].is_named);
    }

    #[test]
    fn a_pad_that_is_known_is_named_again_and_forgotten_from_the_controls_page() {
        let Some((scratch, _gpu, mut seen)) = opened_with("known", true) else {
            return;
        };

        seen.taps(&[Key::ArrowDown, Key::ArrowRight, Key::ArrowRight, Key::Enter]);
        seen.taps(&[Key::ArrowDown, Key::Enter]);

        assert!(seen.menu.naming.is_some());

        seen.strikes(Wire::Button { number: 290 });

        while seen.menu.naming.is_some() {
            seen.taps(&[Key::Space]);
        }

        let wirings = seen
            .stage
            .take_what_pads_were_named()
            .expect("what it was named");
        let written = fs::read_to_string(scratch.0.join("settings/pads.toml")).expect("a file");

        assert_eq!(
            wirings[&MODEL],
            [(
                PadPart::Button(PadButton::South),
                Wire::Button { number: 290 }
            )]
            .into()
        );
        assert!(written.contains("USB Gamepad"), "{written}");
        assert!(seen.stage.pads()[0].is_named);
        assert!(seen.stage.pads()[0].pad.is_known);

        seen.taps(&[Key::ArrowRight, Key::Enter]);

        assert_eq!(seen.stage.take_what_pads_were_named(), Some([].into()));
        assert!(!seen.stage.pads()[0].is_named);
        assert!(
            !fs::read_to_string(scratch.0.join("settings/pads.toml"))
                .expect("a file")
                .contains("USB Gamepad")
        );
    }

    #[test]
    fn the_graphics_page_says_what_upscales_in_full_and_anew_as_it_changes() {
        let Some((_scratch, _gpu, mut seen)) = opened("upscales") else {
            return;
        };
        let dlss = |mode, asked_for| {
            MadeWhole::By(Runs::Dlss {
                mode,
                asked_for,
                version: Some("310.9.16"),
            })
        };
        let table = [
            (MadeWhole::NothingYet, "Now running: Nothing drawn yet"),
            (MadeWhole::ByLaurus, "Now running: Laurus"),
            (
                dlss(Mode::Dlaa, Model::K),
                "Now running: DLAA · asked for model K (transformer) · 310.9.16",
            ),
            (
                dlss(Mode::Quality, Model::M),
                "Now running: DLSS Quality · asked for model M (second-generation transformer) · 310.9.16",
            ),
            (
                MadeWhole::By(Runs::Fsr {
                    version: "4.1.2".into(),
                }),
                "Now running: FSR · 4.1.2",
            ),
            (
                MadeWhole::By(Runs::Xess {
                    preset: Preset::NativeAntiAliasing,
                    version: "2.0.2".into(),
                }),
                "Now running: XeSS Native AA · 2.0.2",
            ),
        ];

        for (made_whole, wanted) in table {
            let may_be_another = matches!(made_whole, MadeWhole::By(Runs::Dlss { .. }));

            seen.stage.upscaling.made_whole = made_whole;
            seen.menu.refresh(&seen.stage);

            let words = seen.words();

            assert!(words.iter().any(|said| said == wanted), "{words:?}");
            assert_eq!(
                words
                    .iter()
                    .any(|said| *said == MAY_RUN_ANOTHER_MODEL.to_string()),
                may_be_another
            );
        }
    }

    #[test]
    fn the_menu_says_why_no_model_of_dlss_can_be_chosen() {
        let Some((_scratch, gpu, seen)) = opened("model") else {
            return;
        };
        let words = seen.words();

        assert!(
            words
                .iter()
                .any(|said| said == "DLSS model    ·    By the mode"),
            "{words:?}"
        );

        if gpu.vendor() != Vendor::Nvidia {
            assert!(!gpu.takes(Brand::Dlss));
            assert!(
                words
                    .iter()
                    .any(|said| said == "DLSS needs an NVIDIA RTX card and driver"),
                "{words:?}"
            );
        }
    }

    impl Seen {
        fn words(&self) -> Vec<String> {
            self.menu
                .layout
                .world
                .iter_entities()
                .filter_map(|entity| Some(entity.get::<Words>()?.says.clone()))
                .collect()
        }

        fn goes_down_to(&mut self, wanted: Setting) {
            self.taps(&[Key::ArrowUp; 20]);

            for _ in 0..20 {
                self.taps(&[Key::ArrowDown]);

                if matches!(self.over(), Some(Does::Alter(setting)) if setting == wanted) {
                    return;
                }
            }

            panic!("{} is not gone to", wanted.label);
        }

        fn interface(&self) -> &Interface {
            self.menu.layout.world.resource()
        }

        fn over(&self) -> Option<Does> {
            let over = self.interface().over()?;

            self.menu.layout.does.get(&over).copied()
        }

        fn rects_of_its_buttons(&self) -> Vec<Rect> {
            self.menu
                .layout
                .does
                .keys()
                .filter_map(|button| self.interface().is_laid_in(*button))
                .filter(|rect| rect.size[1] > 0.0)
                .collect()
        }
    }

    #[test]
    fn the_menu_speaks_the_language_as_it_is_chosen_and_offers_only_those_the_game_has() {
        const ENGLISH: f32 = 1.0;

        let written_into = Scratch(folder_of("speaks"));

        let table = |file: &str, says: &str| {
            let folder = written_into.0.join("words");

            fs::create_dir_all(&folder).expect("a folder");
            fs::write(
                folder.join(file),
                format!("laurus = \"words\"\nversion = 1\n{says}"),
            )
            .expect("a table");
        };

        table("en.toml", "play = \"Play\"\n");
        table(
            "ar.toml",
            "play = \"العب\"\nengine.menu.settings = \"الإعدادات\"\nengine.setting.language = \"اللغة\"\n",
        );

        let Some((_scratch, _gpu, mut seen)) = opened("speaks") else {
            return;
        };
        let done_stands_at = |seen: &Seen| {
            let (done, _) = seen
                .menu
                .layout
                .does
                .iter()
                .find(|(_, does)| matches!(does, Does::Close))
                .expect("a button that closes");

            seen.interface()
                .is_laid_in(*done)
                .expect("it is laid out")
                .at[0]
        };
        let middle = SIZE.width as f32 / 2.0;

        seen.stage.adjust(Change::Set(LANGUAGE, ENGLISH));
        seen.menu.build(&seen.stage, false);
        seen.goes_down_to(LANGUAGE);

        assert!(seen.words().contains(&"Settings".to_owned()));
        assert!(done_stands_at(&seen) > middle);

        seen.taps(&[Key::Enter]);
        seen.hears(&[]);

        let words = seen.words();

        assert_eq!(seen.stage.speech_as_asked().language(), "ar");
        assert!(words.contains(&"الإعدادات".to_owned()), "{words:?}");
        assert!(words.contains(&"Restore defaults".to_owned()));
        assert!(done_stands_at(&seen) < middle);
        assert!(matches!(seen.over(), Some(Does::Alter(LANGUAGE))));

        seen.taps(&[Key::Enter]);

        assert_eq!(seen.stage.setting(LANGUAGE), LANGUAGE.default);
    }

    #[test]
    fn the_menu_itself_is_written_larger_as_it_is_chosen_and_stays_on_the_screen() {
        let Some((_scratch, _gpu, mut seen)) = opened("larger") else {
            return;
        };

        seen.goes_down_to(WORDS);

        let of_the_row = seen.interface().over().expect("a button");
        let high = |seen: &Seen| {
            seen.interface()
                .is_laid_in(of_the_row)
                .expect("it is laid out")
                .size[1]
        };

        let before = high(&seen);

        seen.taps(&[Key::Enter; 4]);

        assert_eq!(seen.stage.setting(WORDS), 4.0);
        assert_eq!(seen.interface().over(), Some(of_the_row));

        seen.hears(&[]);

        assert!(high(&seen) > before, "{} {before}", high(&seen));

        for page in Page::ALL {
            seen.menu.page = page;
            seen.menu.build(&seen.stage, false);
            seen.hears(&[]);

            let rects = seen.rects_of_its_buttons();

            assert!(rects.len() > 4);
            assert!(
                rects.iter().all(|rect| {
                    rect.at[0] >= 0.0
                        && rect.at[1] >= 0.0
                        && rect.at[0] + rect.size[0] <= SIZE.width as f32
                        && rect.at[1] + rect.size[1] <= SIZE.height as f32
                }),
                "{page:?} {rects:?}"
            );
        }

        seen.menu.page = Page::Graphics;
        seen.menu.build(&seen.stage, false);
        seen.goes_down_to(WORDS);
        seen.taps(&[Key::Enter]);

        assert_eq!(seen.stage.setting(WORDS), 0.0);
    }
}
