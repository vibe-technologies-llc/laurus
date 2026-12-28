mod mods;
mod voices;

use std::{collections::BTreeMap, mem, time::Duration};

use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    world::{Mut, World},
};
use laurus_core::{Asking, Is, Read, ReadId, Reading};
use laurus_input::{Binding, Controls, Source};
use laurus_interface::{
    Button, Given, Interface, Number, Panel, Scrolls, Slider, Speech, Way, Words,
};
use laurus_platform::{Caps, Event, Key, PadButton};
use laurus_render::{Area, Overlay, View};

use super::{Going, Hearing, INTERFACE, Pointing, Screen, among_buttons, goes, keys_shown::called};
use crate::{
    course::{Wish, is_wished},
    driving::DRIVING,
    error::Result,
    mods::{Goes, ModsOfAGame, OthersThan},
    naming::{HOW_TO_GO_ON, Heard, Naming},
    pads::PadThere,
    person::ON_FOOT,
    preferences::HowLoud,
    screen::WINDOW as OF_THE_WINDOW,
    settings::{
        CROUCH, Change, Kind, LANGUAGE, LOUD_OF_ANOTHER, Listening, MICROPHONE, MOTION_AIM, Page,
        Setting, UPSCALER, VOICE_LANGUAGE, WORDS, opens, title_in,
    },
    sketches::MAKING,
    speech::engine::{EngineWords, said_by_the_name},
    stage::{Stage, TalkShown},
    talkover::TALKING,
    verbs::SCRIPTED,
    walk::FLYING,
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
const LONGEST_NAME_OF_AN_ACTION: usize = 26;
const LONGEST_LIST_OF_KEYS: usize = 44;
pub(crate) const LISTENS_FOR: Duration = Duration::from_secs(10);
pub(crate) const CROUCHES: &str = "crouch";

const OF_THE_MENU: u32 = 1 << 31;

const TITLE: &str = "engine.menu.settings";
const KEYS_THAT_CLOSE: EngineWords = EngineWords::by("engine.menu.keys-that-close");
const RESTORE_DEFAULTS: EngineWords = EngineWords::by("engine.menu.restore-defaults");
const DONE: EngineWords = EngineWords::by("engine.menu.done");
pub const UNBOUND: EngineWords = EngineWords::by("engine.menu.unbound");
const PRESS_ANYTHING: EngineWords = EngineWords::by("engine.menu.press-anything");
const GIVES_UP_IN: EngineWords = EngineWords::by("engine.menu.gives-up-in");
const OR_ANOTHER_WITH_IT: EngineWords = EngineWords::by("engine.menu.or-another-with-it");
const REPLACE: EngineWords = EngineWords::by("engine.menu.replace");
const REMOVE: EngineWords = EngineWords::by("engine.menu.remove");
const ADD_ANOTHER: EngineWords = EngineWords::by("engine.menu.add-another");
const PUT_BACK: EngineWords = EngineWords::by("engine.menu.put-back");
const BACK: EngineWords = EngineWords::by("engine.menu.back");
const HOW_IT_IS_HELD: EngineWords = EngineWords::by("engine.menu.how-it-is-held");
const HOLD: EngineWords = EngineWords::by("engine.choice.crouch.hold");
const PRESS_ONCE: EngineWords = EngineWords::by("engine.choice.crouch.press-once");
const ALSO_DOES: EngineWords = EngineWords::by("engine.menu.also-does");
const USE_IT_HERE_ONLY: EngineWords = EngineWords::by("engine.menu.use-it-here-only");
const KEEP_BOTH: EngineWords = EngineWords::by("engine.menu.keep-both");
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
const HELP_BINDING: EngineWords = EngineWords::by("engine.help.binding");
const HELP_MODS: EngineWords = EngineWords::by("engine.help.mods");
const HELP_OTHER_MODS: EngineWords = EngineWords::by("engine.help.other-mods");
const ON: EngineWords = EngineWords::by("engine.on");
const OFF: EngineWords = EngineWords::by("engine.off");
const HELP_ACCESSIBILITY: EngineWords = EngineWords::by("engine.help.accessibility");

#[derive(Clone, Copy, Debug, PartialEq)]
enum Does {
    Show(Page),
    ShowMods,
    ShowVoices,
    NextMicrophone,
    HearOneself,
    SetLoudOf(usize),
    Silence(usize),
    TurnMod(usize),
    MoveMod(usize, Goes),
    BeginAnew,
    LoadAllTheSame,
    Alter(Setting),
    Open(usize),
    Listen(usize),
    Remove(usize),
    PressOnce,
    PutBack,
    UseItHereOnly,
    KeepBoth,
    Back,
    Name(usize),
    Forget(usize),
    Reset,
    Close,
}

#[derive(Clone, Default)]
enum Shows {
    #[default]
    ThePage,
    Sources(Binding),
    Clash(Clash),
    Mods,
    Voices,
    OtherMods(Wish, OthersThan),
}

#[derive(Clone)]
struct Clash {
    binding: Binding,
    source: Source,
    sources: Vec<Source>,
    others: Vec<Binding>,
}

struct Capture {
    listening: Listening,
    left: Duration,
}

#[derive(Default)]
struct Layout {
    world: World,
    does: BTreeMap<Entity, Does>,
    shown_of: BTreeMap<Entity, Entity>,
    rank: i32,
    speech: Speech,
    caps: Caps,
}

pub(crate) struct Menu {
    screen: Screen,
    layout: Layout,
    page: Page,
    bindings: Vec<Binding>,
    shows: Shows,
    scrolled_to: Scrolls,
    list: Entity,
    counts_down: Entity,
    capture: Option<Capture>,
    pads: Vec<PadThere>,
    naming: Option<Naming>,
    pointing: Pointing,
    going: Going,
    controls: Controls,
    is_written_anew: bool,
    times_built: u32,
    mods: Option<ModsOfAGame>,
    talk: Option<TalkShown>,
}

impl Shows {
    const fn is_a_page(&self) -> bool {
        matches!(self, Self::ThePage | Self::Mods | Self::Voices)
    }
}

impl Does {
    const fn is_a_tab(&self) -> bool {
        matches!(self, Self::Show(_) | Self::ShowMods | Self::ShowVoices)
    }
}

const fn said_of_a_switch(is_on: bool) -> EngineWords {
    if is_on { ON } else { OFF }
}

impl Capture {
    fn said_by(&self, speech: &Speech, caps: &Caps) -> String {
        if let Some(held) = self.listening.held() {
            return OR_ANOTHER_WITH_IT.said_with(
                speech,
                &[("source".to_owned(), Given::Text(called(speech, caps, held)))].into(),
            );
        }

        let seconds = Number {
            is: self.left.as_secs_f64().ceil(),
            decimals: Some(0),
        };

        GIVES_UP_IN.said_with(
            speech,
            &[("seconds".to_owned(), Given::Number(seconds))].into(),
        )
    }
}

impl Layout {
    fn first_that(&self, is_one: impl Fn(&Does) -> bool) -> Option<Entity> {
        self.does
            .iter()
            .filter(|(_, does)| is_one(does))
            .filter_map(|(&entity, _)| Some((self.world.get::<Panel>(entity)?.rank, entity)))
            .min_by_key(|(rank, _)| *rank)
            .map(|(_, entity)| entity)
    }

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

    fn calls(&mut self, entity: Entity, called: &str) {
        if let Some(mut panel) = self.world.get_mut::<Panel>(entity) {
            called.clone_into(&mut panel.called);
        }
    }

    fn speaks_up(&mut self, entity: Entity) {
        if let Some(mut panel) = self.world.get_mut::<Panel>(entity) {
            panel.speaks_up = true;
        }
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

        let title = setting.title_by(&self.speech);

        self.text(row, &title, TYPE, INK, Some(355.0));

        let shown = stage.shown_by(&self.speech, setting, value);
        let does = Does::Alter(setting);

        if let Kind::Range {
            least, most, step, ..
        } = setting.kind
        {
            let slider = self.button(row, "", None, does);

            self.calls(slider, &title);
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
            self.shown_of.insert(slider, value);
        } else {
            let button = self.button(row, &shown, None, does);

            self.calls(button, &title);
            self.highlight(button, SELECTED, INK);
        }
    }

    fn cannot_be_changed(&mut self, list: Entity, setting: Setting, reason: &str, stage: &Stage) {
        let shown = format!(
            "{}    ·    {}",
            setting.title_by(&self.speech),
            stage.shown_by(&self.speech, setting, stage.setting(setting))
        );

        if stage.times_words_are_larger() > 1.0 {
            self.said_in_full(list, &shown, INK);
            self.said_in_full(list, reason, SECONDARY);

            return;
        }

        let row = self.row(list, HIGH);

        self.text(row, &shown, TYPE, INK, Some(WIDE_OF_WHAT_CANNOT_BE_CHANGED));

        let reason = self.text(row, reason, TYPE, SECONDARY, None);

        if let Some(mut words) = self.world.get_mut::<Words>(reason) {
            words.wraps = true;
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

        let forgets = || {
            there
                .is_named
                .then_some((FORGET, 130.0, Does::Forget(index)))
        };
        let names = |says, wide| Some((says, wide, Does::Name(index)));

        let offered = if there.pad.is_known {
            [names(NAME_IT_AGAIN, 250.0), forgets()]
        } else if there.is_named {
            [names(NAME_AGAIN, 220.0), forgets()]
        } else {
            [names(NAME_ITS_BUTTONS, 290.0), None]
        };

        for (says, wide, does) in offered.into_iter().flatten() {
            let button = self.button(row, &says.said_by(&self.speech), Some(wide), does);

            self.calls(button, &name);

            if !there.pad.is_known && !there.is_named {
                self.highlight(button, SELECTED, INK);
            }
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

        let asks = self.text(room, &naming.asks().said_by(&self.speech), 42.0, INK, None);

        self.speaks_up(asks);
        self.text(room, &HOW_TO_GO_ON.said_by(&self.speech), TYPE, BLUE, None);
    }

    fn binding(&mut self, list: Entity, binding: &Binding, index: usize, clashes: bool) {
        let row = self.raised_row(list);
        let mut title = limited(&title_in(&self.speech, binding), LONGEST_NAME_OF_AN_ACTION);

        if clashes {
            title.insert_str(0, "!  ");
        }

        self.text(
            row,
            &title,
            TYPE,
            if clashes { WARNING } else { INK },
            Some(355.0),
        );

        let mut said = if binding.sources.is_empty() {
            UNBOUND.said_by(&self.speech)
        } else {
            binding
                .sources
                .iter()
                .map(|source| called(&self.speech, &self.caps, *source))
                .collect::<Vec<_>>()
                .join(",  ")
        };

        if binding.stays {
            said = format!("{said}   ·   {}", PRESS_ONCE.said_by(&self.speech));
        }

        let button = self.button(
            row,
            &limited(&said, LONGEST_LIST_OF_KEYS),
            None,
            Does::Open(index),
        );

        self.calls(button, &title);

        if clashes {
            self.highlight(button, RAISED, WARNING);
        }
    }

    fn raised_row(&mut self, list: Entity) -> Entity {
        self.panel(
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
        )
    }

    fn heading(&mut self, list: Entity, says: &str, of: &str) {
        let row = self.row(list, 58.0);

        self.text(row, says, 34.0, INK, None);
        self.text(row, of, 22.0, BLUE, Some(260.0));
    }

    fn said_in_full(&mut self, list: Entity, says: &str, colour: [f32; 3]) -> Entity {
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
            ..words(says, TYPE_OF_WHAT_IS_SAID, colour, "left")
        });

        line
    }

    fn sources_of(&mut self, list: Entity, binding: &Binding, all: &[Binding]) {
        let speech = self.speech.clone();
        let title = title_in(&speech, binding);

        self.heading(list, &title, &title_of_a_context(binding.context, &speech));

        if binding.sources.is_empty() {
            self.said_in_full(list, &UNBOUND.said_by(&speech), SECONDARY);
        }

        for (slot, source) in binding.sources.iter().enumerate() {
            let row = self.raised_row(list);
            let others = also_does(binding, *source, all, &speech);
            let mut label = called(&speech, &self.caps, *source);

            if !others.is_empty() {
                label = format!("!  {label}   ·   {}", others.join(",  "));
            }

            let label = limited(&label, LONGEST_LIST_OF_KEYS);
            let colour = if others.is_empty() { INK } else { WARNING };

            self.text(row, &label, TYPE, colour, None);

            for (says, does) in [(REPLACE, Does::Listen(slot)), (REMOVE, Does::Remove(slot))] {
                let button = self.button(row, &says.said_by(&speech), Some(190.0), does);

                self.calls(button, &label);
            }
        }

        let row = self.raised_row(list);
        let adds = self.button(
            row,
            &ADD_ANOTHER.said_by(&speech),
            None,
            Does::Listen(binding.sources.len()),
        );

        self.highlight(adds, SELECTED, INK);
    }

    fn how_it_is_held(&mut self, list: Entity, binding: &Binding) {
        let row = self.raised_row(list);
        let said = if binding.stays { PRESS_ONCE } else { HOLD };

        let title = HOW_IT_IS_HELD.said_by(&self.speech);

        self.text(row, &title, TYPE, INK, Some(355.0));

        let button = self.button(row, &said.said_by(&self.speech), None, Does::PressOnce);

        self.calls(button, &title);
    }

    fn clash(&mut self, list: Entity, clash: &Clash) {
        let speech = self.speech.clone();
        let source = [(
            "source".to_owned(),
            Given::Text(called(&speech, &self.caps, clash.source)),
        )]
        .into();

        self.heading(
            list,
            &title_in(&speech, &clash.binding),
            &title_of_a_context(clash.binding.context, &speech),
        );

        let also_does = self.said_in_full(list, &ALSO_DOES.said_with(&speech, &source), INK);

        self.speaks_up(also_does);

        for other in &clash.others {
            let said = format!(
                "{}   ·   {}",
                title_in(&speech, other),
                title_of_a_context(other.context, &speech)
            );

            let other = self.said_in_full(list, &said, WARNING);

            self.speaks_up(other);
        }

        for (says, does) in [
            (USE_IT_HERE_ONLY, Does::UseItHereOnly),
            (KEEP_BOTH, Does::KeepBoth),
        ] {
            let row = self.raised_row(list);

            self.button(row, &says.said_by(&speech), None, does);
        }
    }

    fn listening(&mut self, list: Entity, capture: &Capture) -> Entity {
        let speech = self.speech.clone();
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

        self.text(
            room,
            &title_in(&speech, &capture.listening.binding),
            TYPE,
            SECONDARY,
            None,
        );

        let asks = self.text(room, &PRESS_ANYTHING.said_by(&speech), 42.0, INK, None);

        if let Some(mut asks) = self.world.get_mut::<Words>(asks) {
            asks.wraps = true;
        }

        self.speaks_up(asks);

        self.text(
            room,
            &capture.said_by(&speech, &self.caps),
            TYPE,
            BLUE,
            None,
        )
    }
}

fn also_does(binding: &Binding, source: Source, all: &[Binding], speech: &Speech) -> Vec<String> {
    binding
        .is_shared_with(source, all, are_heard_together)
        .map(|other| title_in(speech, other))
        .collect()
}

pub(crate) fn are_heard_together(one: &str, other: &str) -> bool {
    let is_played_in = |context: &str| [FLYING, ON_FOOT, DRIVING].contains(&context);
    let is_always_heard =
        |context: &str| [OF_THE_WINDOW, MAKING, TALKING, SCRIPTED].contains(&context);

    is_always_heard(one) && (is_played_in(other) || is_always_heard(other))
        || is_always_heard(other) && is_played_in(one)
}

pub(crate) fn may_be_pressed_once(binding: &Binding) -> bool {
    [FLYING, ON_FOOT, DRIVING, TALKING, SCRIPTED].contains(&binding.context)
        && !binding
            .sources
            .iter()
            .all(|source| source.is_a_turn_of_the_wheel())
}

pub(crate) fn title_of_a_context(context: &str, speech: &Speech) -> String {
    said_by_the_name(speech, "context", context).unwrap_or_else(|| context.to_uppercase())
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
            shows: Shows::default(),
            scrolled_to: Scrolls::default(),
            list: Entity::PLACEHOLDER,
            counts_down: Entity::PLACEHOLDER,
            capture: None,
            pads: Vec::new(),
            naming: None,
            pointing: Pointing::default(),
            going: Going::default(),
            controls,
            is_written_anew: false,
            times_built: 0,
            mods: stage.mods().filter(|mods| !mods.rows().is_empty()),
            talk: None,
        };

        if menu.mods.as_ref().is_some_and(ModsOfAGame::has_failed) {
            menu.shows = Shows::Mods;
        }

        menu.build(stage, false);

        menu
    }

    fn build(&mut self, stage: &Stage, keep: bool) {
        self.times_built += u32::from(!keep);

        let speech = stage.speech_as_asked().as_it_says(TITLE);
        let mut layout = Layout {
            speech: speech.clone(),
            caps: stage.caps().clone(),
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

        let is_asking = matches!(self.shows, Shows::OtherMods(..));

        for page in Page::ALL.into_iter().filter(|_| !is_asking) {
            let tab = layout.button(tabs, &page.title_by(&speech), None, Does::Show(page));

            if self.page == page && !matches!(self.shows, Shows::Mods | Shows::Voices) {
                layout.highlight(tab, SELECTED, INK);
            }
        }

        if self.mods.is_some() && !is_asking {
            let tab = layout.button(tabs, &mods::TITLE.said_by(&speech), None, Does::ShowMods);

            if matches!(self.shows, Shows::Mods) {
                layout.highlight(tab, SELECTED, INK);
            }
        }

        if stage.may_talk_with_others() && !is_asking {
            let tab = layout.button(
                tabs,
                &voices::TITLE.said_by(&speech),
                None,
                Does::ShowVoices,
            );

            if matches!(self.shows, Shows::Voices) {
                layout.highlight(tab, SELECTED, INK);
            }
        }

        let help = match self.page {
            _ if self.naming.is_some() => HELP_NAMING,
            _ if matches!(self.shows, Shows::Mods) => HELP_MODS,
            _ if matches!(self.shows, Shows::Voices) => voices::HELP,
            _ if is_asking => HELP_OTHER_MODS,
            _ if !matches!(self.shows, Shows::ThePage) => HELP_BINDING,
            Page::Graphics => HELP_GRAPHICS,
            Page::Audio => HELP_AUDIO,
            Page::Controls => HELP_CONTROLS,
            Page::Accessibility => HELP_ACCESSIBILITY,
        };
        let row = layout.row(root, 36.0);

        let help = layout.text(row, &help.said_by(&speech), 23.0, SECONDARY, None);

        if let Some(mut help) = layout.world.get_mut::<Words>(help) {
            help.wraps = true;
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
        } else if let Some(capture) = &self.capture {
            self.counts_down = layout.listening(self.list, capture);
        } else {
            self.lists(&mut layout, stage);
        }

        if self.naming.is_some() || self.capture.is_some() {
            self.layout = layout;

            return;
        }

        if !self.shows.is_a_page() {
            let bottom = layout.row(root, 64.0);

            if matches!(self.shows, Shows::Sources(_)) {
                layout.button(
                    bottom,
                    &PUT_BACK.said_by(&speech),
                    Some(268.0),
                    Does::PutBack,
                );
            }

            layout.text(bottom, "", TYPE, INK, None);

            let back = layout.button(bottom, &BACK.said_by(&speech), Some(192.0), Does::Back);

            layout.highlight(back, SELECTED, INK);
        } else {
            let bottom = layout.row(root, 64.0);

            if matches!(self.shows, Shows::ThePage) {
                layout.button(
                    bottom,
                    &RESTORE_DEFAULTS.said_by(&speech),
                    Some(268.0),
                    Does::Reset,
                );
            }

            layout.text(bottom, "", TYPE, INK, None);

            let done = layout.button(bottom, &DONE.said_by(&speech), Some(192.0), Does::Close);

            layout.highlight(done, SELECTED, INK);
        }

        self.layout = layout;
    }

    fn lists(&mut self, layout: &mut Layout, stage: &Stage) {
        self.bindings = stage.bindings();

        match &self.shows {
            Shows::ThePage => {}

            Shows::Sources(binding) => {
                layout.sources_of(self.list, binding, &self.bindings);

                if (binding.context, binding.action.as_ref()) == (ON_FOOT, CROUCHES) {
                    layout.setting(self.list, CROUCH, stage);
                } else if may_be_pressed_once(binding) {
                    layout.how_it_is_held(self.list, binding);
                }

                return;
            }

            Shows::Clash(clash) => {
                layout.clash(self.list, clash);

                return;
            }

            Shows::Mods => {
                if let Some(mods) = &self.mods {
                    layout.mods(self.list, mods, &stage.mods_played());
                }

                return;
            }

            Shows::Voices => {
                if let Some(talk) = &self.talk {
                    layout.voices(self.list, talk, stage);
                }

                return;
            }

            Shows::OtherMods(_, others) => {
                layout.others(self.list, others);

                return;
            }
        }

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
            if !stage.means_something_here(setting) {
                continue;
            }

            if let Some(reason) = stage.unavailable(setting) {
                layout.cannot_be_changed(
                    self.list,
                    setting,
                    &reason.said_by(&layout.speech),
                    stage,
                );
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

        let mut context = "";

        for (index, binding) in self.bindings.iter().enumerate() {
            if binding.context != context {
                context = binding.context;

                let heading = title_of_a_context(context, &layout.speech);
                let row = layout.row(self.list, 46.0);

                layout.text(row, &heading, 22.0, BLUE, None);
            }

            let clashes = binding.sources.iter().any(|source| {
                binding
                    .is_shared_with(*source, &self.bindings, are_heard_together)
                    .next()
                    .is_some()
            });

            layout.binding(self.list, binding, index, clashes);
        }
    }

    pub fn asks_whether_to_load(&mut self, stage: &Stage, wish: Wish, others: OthersThan) {
        self.shows_now(stage, Shows::OtherMods(wish, others));
    }

    fn is_not_loaded(&self, stage: &mut Stage) -> bool {
        let Shows::OtherMods(wish, _) = &self.shows else {
            return false;
        };

        stage.says_it_could_not(wish);

        true
    }

    fn builds_and_stands_on(&mut self, stage: &Stage, ways: &[Does]) {
        self.build(stage, true);

        let stands_on = ways
            .iter()
            .find_map(|way| self.layout.first_that(|does| does == way));

        self.stands_on(stands_on);
    }

    pub fn refresh(&mut self, stage: &Stage) {
        if self.capture.is_none() {
            self.follows_what_is_bound(stage);
            self.build(stage, true);
        }
    }

    fn follows_what_is_bound(&mut self, stage: &Stage) {
        let Shows::Sources(shown) = &self.shows else {
            return;
        };

        let now = stage
            .bindings()
            .into_iter()
            .find(|binding| binding.is_of_the_same(shown));

        self.shows = now.map_or(Shows::ThePage, Shows::Sources);
    }

    fn shows_now(&mut self, stage: &Stage, shows: Shows) {
        if matches!(self.shows, Shows::ThePage)
            && let Some(scrolls) = self.layout.world.get::<Scrolls>(self.list)
        {
            self.scrolled_to = scrolls.clone();
        }

        let left = mem::replace(&mut self.shows, shows);

        self.follows_what_is_bound(stage);
        self.build(stage, false);

        let of_the_row = match (&self.shows, left) {
            (Shows::ThePage, Shows::Sources(binding) | Shows::Clash(Clash { binding, .. })) => self
                .bindings
                .iter()
                .position(|one| one.is_of_the_same(&binding)),

            _ => None,
        };

        if matches!(self.shows, Shows::ThePage) {
            self.layout
                .world
                .entity_mut(self.list)
                .insert(self.scrolled_to.clone());
        }

        let stands_on = self.layout.first_that(|does| match of_the_row {
            Some(row) => matches!(does, Does::Open(index) if *index == row),
            None => !does.is_a_tab(),
        });

        self.stands_on(stands_on);
    }

    fn stands_on(&mut self, button: Option<Entity>) {
        self.layout
            .world
            .resource_mut::<Interface>()
            .stands_on(button);
        self.is_written_anew = true;
        self.controls.let_go();
        self.going = Going::default();
    }

    fn keeps_standing_on_a_button(&mut self) {
        let over = self.layout.world.resource::<Interface>().over();

        if over.is_none_or(|over| !self.layout.does.contains_key(&over)) {
            let first = self.layout.first_that(|does| !does.is_a_tab());

            self.stands_on(first);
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

    fn listens(&mut self, stage: &Stage, slot: usize) {
        let Shows::Sources(binding) = &self.shows else {
            return;
        };

        self.capture = Some(Capture {
            listening: Listening::to(binding.clone(), slot),
            left: LISTENS_FOR,
        });
        self.controls.let_go();
        self.controls.since_the_last_frame();
        self.going = Going::default();
        self.build(stage, false);
    }

    fn hears_what_is_bound(&mut self, stage: &mut Stage, events: &[Event], passed: Duration) {
        let Some(capture) = &mut self.capture else {
            return;
        };

        let heard = capture.listening.heard(events);

        capture.left = capture.left.saturating_sub(passed);

        if heard.is_none() && !capture.left.is_zero() {
            let left = capture.said_by(&self.layout.speech, &self.layout.caps);

            if let Some(mut words) = self.layout.world.get_mut::<Words>(self.counts_down)
                && words.says != left
            {
                words.says = left;
            }

            return;
        }

        self.capture = None;

        let Some(Some(Change::Bind(binding, Some(sources)))) = heard else {
            self.shows_now(stage, self.shows.clone());

            return;
        };

        let clash = sources
            .iter()
            .copied()
            .find(|source| !binding.sources.contains(source))
            .map(|source| {
                let others = binding
                    .is_shared_with(source, &self.bindings, are_heard_together)
                    .cloned()
                    .collect();

                Clash {
                    binding: binding.clone(),
                    source,
                    sources: sources.clone(),
                    others,
                }
            })
            .filter(|clash| !clash.others.is_empty());

        if let Some(clash) = clash {
            self.shows_now(stage, Shows::Clash(clash));
        } else {
            stage.adjust(Change::Bind(binding.clone(), Some(sources)));
            self.shows_now(stage, Shows::Sources(binding));
        }
    }

    fn settles(&mut self, stage: &mut Stage, is_used_here_only: bool) {
        let Shows::Clash(clash) = self.shows.clone() else {
            return;
        };

        for other in clash.others.iter().filter(|_| is_used_here_only) {
            let left = other
                .sources
                .iter()
                .copied()
                .filter(|source| *source != clash.source)
                .collect();

            stage.adjust(Change::Bind(other.clone(), Some(left)));
        }

        stage.adjust(Change::Bind(clash.binding.clone(), Some(clash.sources)));
        self.shows_now(stage, Shows::Sources(clash.binding));
    }

    fn goes_back(&mut self, stage: &Stage) {
        let to = match &self.shows {
            Shows::Clash(clash) => Shows::Sources(clash.binding.clone()),
            Shows::Sources(_) | Shows::ThePage | Shows::OtherMods(..) => Shows::ThePage,
            Shows::Mods => Shows::Mods,
            Shows::Voices => Shows::Voices,
        };

        self.shows_now(stage, to);
    }

    fn does_to_the_shown(&mut self, stage: &mut Stage, does: Does) {
        let Shows::Sources(binding) = self.shows.clone() else {
            return;
        };

        let change = match does {
            Does::Remove(slot) => {
                let mut sources = binding.sources.clone();

                if slot < sources.len() {
                    sources.remove(slot);
                }

                Change::Bind(binding, Some(sources))
            }

            Does::PressOnce => {
                let stays = !binding.stays;

                Change::PressOnce(binding, stays)
            }

            _ => Change::Bind(binding, None),
        };

        stage.adjust(change);
        self.refresh(stage);
        self.keeps_standing_on_a_button();
    }

    fn alter(&mut self, stage: &mut Stage, setting: Setting, entity: Entity) {
        let before = stage.setting(setting);

        let value = match setting.kind {
            Kind::Toggle => 1.0 - before,
            Kind::Choice(names) => stage.chosen_next(setting, names.len()),
            Kind::Screen => stage.chosen_next_screen(),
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

        if setting == MOTION_AIM || setting == MICROPHONE {
            self.build(stage, true);

            return;
        }

        if setting == VOICE_LANGUAGE {
            stage.follow_the_language();
        }

        for (&entity, does) in &self.layout.does {
            if matches!(does, Does::Alter(s) if *s == setting)
                && let Some(mut words) = self.layout.world.get_mut::<Words>(entity)
            {
                words.says = stage.shown_by(&self.layout.speech, setting, value);
            }
        }
    }

    fn hears_another(
        &mut self,
        stage: &mut Stage,
        index: usize,
        changed: impl Fn(HowLoud) -> HowLoud,
    ) {
        if let Some(one) = self.talk.as_ref().and_then(|talk| talk.others.get(index)) {
            stage.hears_another_as(one.key, changed(one.how));
        }

        self.follows_who_talks(stage);
    }

    fn follows_who_talks(&mut self, stage: &mut Stage) {
        if !matches!(self.shows, Shows::Voices) {
            return;
        }

        let now = stage.talk_shown();

        if self.talk.as_ref() == Some(&now) {
            return;
        }

        let only_louder = self
            .talk
            .as_ref()
            .is_some_and(|before| before.is_the_same_but_for_loudness(&now));

        self.talk = Some(now);

        if only_louder {
            self.says_how_loud_each_is();
        } else {
            self.build(stage, true);
        }
    }

    fn says_how_loud_each_is(&mut self) {
        let Some(talk) = &self.talk else {
            return;
        };

        for (slider, does) in &self.layout.does {
            if let Does::SetLoudOf(index) = does
                && let Some(one) = talk.others.get(*index)
                && let Some(shown) = self.layout.shown_of.get(slider)
                && let Some(mut words) = self.layout.world.get_mut::<Words>(*shown)
            {
                words.says = LOUD_OF_ANOTHER.shown_by(&self.layout.speech, one.how.loud);
            }
        }
    }

    fn goes_from_a_tab_into_the_page(&mut self, ways: &mut Vec<Way>) {
        let over = self.layout.world.resource::<Interface>().over();
        let is_a_tab = over
            .and_then(|over| self.layout.does.get(&over))
            .is_some_and(|does| does.is_a_tab());

        if is_a_tab && ways.first() == Some(&Way::Down) {
            let first = self.layout.first_that(|does| !does.is_a_tab());

            ways.remove(0);
            self.layout
                .world
                .resource_mut::<Interface>()
                .stands_on(first);
            self.is_written_anew = true;
        }
    }

    pub fn hear(
        &mut self,
        stage: &mut Stage,
        events: &[Event],
        area: Area,
        passed: Duration,
    ) -> bool {
        self.follows_who_talks(stage);
        self.pointing.has_moved = false;
        self.pointing.has_pressed_second = false;
        self.pointing.hears(events, area);

        if self.naming.is_some() {
            self.name(stage, events);

            return true;
        }

        if self.capture.is_some() {
            self.hears_what_is_bound(stage, events, passed);

            return true;
        }

        for event in events {
            match Source::struck(event) {
                Some(source) if opens(source) => {
                    self.is_not_loaded(stage);

                    return false;
                }

                Some(Source::Key(Key::Escape) | Source::Pad(PadButton::East)) => {
                    if self.is_not_loaded(stage) || self.shows.is_a_page() {
                        return false;
                    }

                    self.goes_back(stage);
                }

                _ => {}
            }

            self.controls.hear(event);
        }

        let asked = self.controls.since_the_last_frame();
        let is_written_anew = mem::take(&mut self.is_written_anew);
        let mut ways = goes(&mut self.going, &asked, passed);

        self.goes_from_a_tab_into_the_page(&mut ways);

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
                        pressed_twice: Vec::new(),
                        pressed_second: Vec::new(),
                    };

                    hearing.the_pointer(&asked, &self.pointing);
                    hearing.the_keys(&asked, ways);
                    hearing.the_wheel(&asked, &self.pointing, &|_| None);

                    hearing.chosen
                });

        chosen
            .last()
            .is_none_or(|entity| self.stays_after(stage, *entity))
    }

    pub fn reads(&self, stage: &Stage, title: String) -> Reading {
        let interface = self.layout.world.resource::<Interface>();
        let mut reading = interface.reads(&self.layout.world, title);

        let anew = |id: &mut ReadId| *id = self.told_as(*id);

        for part in &mut reading.parts {
            self.says_what_it_is(stage, part);
            anew(&mut part.id);
            part.holds.iter_mut().for_each(anew);
        }

        reading.tops.iter_mut().for_each(anew);
        reading.stands_on.iter_mut().for_each(anew);

        reading
    }

    const fn told_as(&self, id: ReadId) -> ReadId {
        ReadId(id.0 ^ ((OF_THE_MENU | self.times_built) as u64) << u32::BITS)
    }

    fn says_what_it_is(&self, stage: &Stage, part: &mut Read) {
        let Some(entity) = Entity::try_from_bits(part.id.0) else {
            return;
        };

        if let Some(shown) = self.layout.shown_of.get(&entity)
            && let Some(words) = self.layout.world.get::<Words>(*shown)
        {
            words.says.clone_into(&mut part.says);
        }

        match self.layout.does.get(&entity) {
            Some(Does::Show(page)) => {
                part.is = Is::Tab {
                    is_open: *page == self.page
                        && !matches!(self.shows, Shows::Mods | Shows::Voices),
                };
            }

            Some(Does::ShowMods) => {
                part.is = Is::Tab {
                    is_open: matches!(self.shows, Shows::Mods),
                };
            }

            Some(Does::ShowVoices) => {
                part.is = Is::Tab {
                    is_open: matches!(self.shows, Shows::Voices),
                };
            }

            Some(Does::Silence(index)) => {
                let is_ticked = self
                    .talk
                    .as_ref()
                    .and_then(|talk| talk.others.get(*index))
                    .is_some_and(|one| one.how.is_silenced);

                part.says.clear();
                part.is = Is::Tick { is_ticked };
            }

            Some(Does::TurnMod(row)) => {
                let is_ticked = self
                    .mods
                    .as_ref()
                    .and_then(|mods| mods.rows().get(*row))
                    .is_some_and(|row| row.is_on);

                part.says.clear();
                part.is = Is::Tick { is_ticked };
            }

            Some(Does::Alter(setting)) if matches!(setting.kind, Kind::Toggle) => {
                part.says.clear();
                part.is = Is::Tick {
                    is_ticked: stage.setting(*setting) > 0.5,
                };
            }

            _ => {}
        }
    }

    pub fn is_asked(&mut self, stage: &mut Stage, asking: &Asking) -> bool {
        if self.naming.is_some() || self.capture.is_some() {
            return true;
        }

        let Some(entity) = Entity::try_from_bits(self.told_as(asking.of).0) else {
            return true;
        };
        let chosen =
            self.layout
                .world
                .resource_scope(|world, mut interface: Mut<'_, Interface>| {
                    interface.is_asked(world, entity, &asking.what)
                });

        chosen
            .last()
            .is_none_or(|entity| self.stays_after(stage, *entity))
    }

    fn stays_after(&mut self, stage: &mut Stage, chosen: Entity) -> bool {
        if let Some(&does) = self.layout.does.get(&chosen) {
            match does {
                Does::Show(page) => {
                    self.page = page;
                    self.shows = Shows::ThePage;
                    self.build(stage, false);
                }

                Does::Alter(setting) => self.alter(stage, setting, chosen),

                Does::Open(index) => {
                    self.shows_now(stage, Shows::Sources(self.bindings[index].clone()));
                }

                Does::Listen(slot) => self.listens(stage, slot),

                Does::Remove(_) | Does::PressOnce | Does::PutBack => {
                    self.does_to_the_shown(stage, does);
                }

                Does::UseItHereOnly => self.settles(stage, true),
                Does::KeepBoth => self.settles(stage, false),
                Does::Back if self.is_not_loaded(stage) => return false,
                Does::Back => self.goes_back(stage),

                Does::ShowMods => {
                    self.shows = Shows::Mods;
                    self.build(stage, false);
                }

                Does::ShowVoices => {
                    stage.looks_for_microphones();
                    self.talk = Some(stage.talk_shown());
                    self.shows = Shows::Voices;
                    self.build(stage, false);
                }

                Does::NextMicrophone => {
                    stage.takes_the_next_microphone();
                    self.follows_who_talks(stage);
                }

                Does::HearOneself => {
                    let is_tried = self.talk.as_ref().is_some_and(|talk| talk.is_tried);

                    stage.hears_oneself(!is_tried);
                    self.follows_who_talks(stage);
                }

                Does::SetLoudOf(index) => {
                    if let Some(slider) = self.layout.world.get::<Slider>(chosen) {
                        let loud = slider.at;

                        self.hears_another(stage, index, |how| HowLoud { loud, ..how });
                    }
                }

                Does::Silence(index) => self.hears_another(stage, index, |how| HowLoud {
                    is_silenced: !how.is_silenced,
                    ..how
                }),

                Does::TurnMod(row) => {
                    if let Some(mods) = &mut self.mods {
                        mods.turns(row);
                    }

                    self.builds_and_stands_on(stage, &[does]);
                }

                Does::MoveMod(row, goes) => {
                    if let Some(mods) = &mut self.mods {
                        let to = mods.goes(row, goes);

                        self.builds_and_stands_on(
                            stage,
                            &[Does::MoveMod(to, goes), Does::TurnMod(to)],
                        );
                    }
                }

                Does::BeginAnew => {
                    is_wished(&mut stage.game.world, Wish::BeginAnew);

                    return false;
                }

                Does::LoadAllTheSame => {
                    if let Shows::OtherMods(Wish::Load { slot, by }, _) = self.shows.clone() {
                        is_wished(&mut stage.game.world, Wish::LoadAllTheSame { slot, by });
                    }

                    return false;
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
mod tests;
