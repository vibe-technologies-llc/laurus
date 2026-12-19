use std::{collections::BTreeMap, time::Duration};

use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    world::{Mut, World},
};
use laurus_input::{Binding, Controls, Source};
use laurus_interface::{Button, Interface, Panel, Scrolls, Slider, Words};
use laurus_platform::{Event, Key, PadButton};
use laurus_render::{Area, Overlay, View};

use super::{Going, Hearing, INTERFACE, Pointing, Screen, among_buttons, goes};
use crate::{
    error::Result,
    settings::{Change, Kind, Listening, Page, Setting, UPSCALER, capitalized, opens},
    stage::Stage,
};

const INK: [f32; 3] = [0.87, 0.91, 0.98];
const SECONDARY: [f32; 3] = [0.48, 0.55, 0.67];
const BLUE: [f32; 3] = [0.33, 0.54, 0.97];
const WARNING: [f32; 3] = [0.96, 0.57, 0.17];
const WINDOW: [f32; 3] = [0.012, 0.015, 0.021];
const PANEL: [f32; 3] = [0.021, 0.025, 0.035];
const RAISED: [f32; 3] = [0.04, 0.05, 0.07];
const SELECTED: [f32; 3] = [0.042, 0.074, 0.17];
const OVER: [f32; 3] = [0.088, 0.135, 0.25];
const TYPE: f32 = 26.0;
const GAP: f32 = 12.0;
const PAD: f32 = 32.0;
const ROUND: f32 = 8.0;
const WIDE: f32 = 1110.0;

#[derive(Clone, Copy)]
enum Does {
    Show(Page),
    Alter(Setting),
    Next(usize),
    Listen(usize),
    Add(usize),
    Remove(usize),
    Restore(usize),
    Reset,
    Close,
}

#[derive(Default)]
struct Layout {
    world: World,
    does: BTreeMap<Entity, Does>,
    rank: i32,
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
    pointing: Pointing,
    going: Going,
    controls: Controls,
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

    fn setting(&mut self, list: Entity, setting: Setting, value: f32) {
        let row = self.panel(
            list,
            Panel {
                holds: "across".into(),
                high: Some(92.0),
                within: 16.0,
                gap: 16.0,
                colour: PANEL,
                round: ROUND,
                opacity: 1.0,
                ..Panel::default()
            },
        );

        self.text(row, &setting.title(), TYPE, INK, Some(355.0));

        let shown = setting.shown(value);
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

    fn binding(&mut self, list: Entity, binding: &Binding, index: usize, slot: usize) {
        let row = self.panel(
            list,
            Panel {
                holds: "across".into(),
                high: Some(76.0),
                within: 10.0,
                gap: 8.0,
                colour: PANEL,
                round: ROUND,
                opacity: 1.0,
                ..Panel::default()
            },
        );
        let conflict = !binding.conflicts.is_empty();
        let mut title = limited(&capitalized(&binding.label()), 20);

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
        let label = source.map_or_else(|| "Unbound".into(), |source| source.label());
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
            self.button(row, "Clear", Some(100.0), Does::Remove(index));
        } else {
            self.text(row, "", TYPE, SECONDARY, Some(100.0));
        }

        self.button(row, "Reset", Some(110.0), Does::Restore(index));
    }
}

fn limited(text: &str, most: usize) -> String {
    if text.chars().count() > most {
        let first = text.chars().take(most - 1).collect::<String>();

        format!("{first}…")
    } else {
        text.to_owned()
    }
}

fn words(says: &str, size: f32, colour: [f32; 3], stands: &str) -> Words {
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
            pointing: Pointing::default(),
            going: Going::default(),
            controls,
        };

        menu.build(stage, false);

        menu
    }

    fn build(&mut self, stage: &Stage, keep: bool) {
        let mut layout = Layout::default();
        let scroll = self
            .layout
            .world
            .get::<Scrolls>(self.list)
            .cloned()
            .filter(|_| keep)
            .unwrap_or_default();
        let interface = self
            .layout
            .world
            .remove_resource::<Interface>()
            .unwrap_or_default();

        layout.world.insert_resource(interface);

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

        layout.text(top, "Settings", 42.0, INK, None);
        layout.text(top, "F10   /   Esc", 23.0, SECONDARY, Some(132.0));

        let tabs = layout.row(root, 66.0);

        for page in Page::ALL {
            let tab = layout.button(tabs, page.title(), None, Does::Show(page));

            if self.page == page {
                layout.highlight(tab, SELECTED, INK);
            }
        }

        let help = match self.page {
            Page::Graphics => {
                "Native AA uses the full viewport. Lower presets use a fixed resolution."
            }

            Page::Audio => "Master volume affects every sound group.",

            Page::Controls => {
                "Select a binding to replace it. Cycle with the counter.   +   Add      !   Conflict"
            }
        };
        let row = layout.row(root, 36.0);

        self.hint = layout.text(row, help, 23.0, SECONDARY, None);
        self.list = layout.panel(
            root,
            Panel {
                fills: true,
                gap: GAP,
                ..Panel::default()
            },
        );
        layout.world.entity_mut(self.list).insert(scroll);

        for setting in self.page.settings() {
            if setting == UPSCALER
                && let Some(reason) = stage.fsr_unavailable()
            {
                let row = layout.row(self.list, 92.0);

                layout.text(row, "Upscaler    ·    Laurus", TYPE, INK, Some(355.0));
                layout.text(row, reason, TYPE, SECONDARY, None);

                continue;
            }

            layout.setting(self.list, setting, stage.setting(setting));
        }

        if self.page == Page::Controls {
            self.bindings = stage.bindings();

            let mut context = "";

            for (index, binding) in self.bindings.iter().enumerate() {
                if binding.context != context {
                    context = binding.context;

                    let row = layout.row(self.list, 46.0);

                    layout.text(row, &context.to_uppercase(), 22.0, BLUE, None);
                }

                let slot = self.slots.entry(index).or_default();

                *slot = (*slot).min(binding.sources.len().saturating_sub(1));

                layout.binding(self.list, binding, index, *slot);
            }
        }

        let bottom = layout.row(root, 64.0);

        layout.button(bottom, "Restore defaults", Some(268.0), Does::Reset);
        layout.text(bottom, "", TYPE, INK, None);

        let done = layout.button(bottom, "Done", Some(192.0), Does::Close);

        layout.highlight(done, SELECTED, INK);
        self.layout = layout;
    }

    pub fn refresh(&mut self, stage: &Stage) {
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
            hint.says = format!(
                "{}   /   Press a key, mouse or pad button.   Esc   Cancel",
                limited(&capitalized(&binding.label()), 24)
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
            Kind::Choice(names) => (before + 1.0) % names.len() as f32,
            Kind::Range { .. } => self
                .layout
                .world
                .get::<Slider>(entity)
                .map_or(before, |slider| slider.at),
        };

        stage.adjust(Change::Set(setting, value));

        for (&entity, does) in &self.layout.does {
            if matches!(does, Does::Alter(s) if *s == setting)
                && let Some(mut words) = self.layout.world.get_mut::<Words>(entity)
            {
                words.says = setting.shown(value);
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
        let chosen =
            self.layout
                .world
                .resource_scope(|world, mut interface: Mut<'_, Interface>| {
                    interface.lays_out(world, self.pointing.screen, &|_| None);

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
