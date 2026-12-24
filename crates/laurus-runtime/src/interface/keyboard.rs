use std::{mem, time::Duration};

use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    resource::Resource,
    world::{Mut, World},
};
use laurus_core::{Asking, Asks, Is, ReadId, Reading};
use laurus_input::{Context, Input, Reads, Source};
use laurus_interface::{
    Button, Interface, Panel, Speech, Stroke, Taken, Toward, Way, Words, read_as,
};
use laurus_platform::{Event, PadButton, Press, Side, Way as Leaning};

use super::{
    Going, Pointing, goes_by,
    menu::{INK, OVER, RAISED, SELECTED, WINDOW, words},
};
use crate::speech::engine::EngineWords;

pub const KEYBOARD: &str = "keyboard";

const TYPES_THE_KEY: &str = "type-the-key";
const DELETES: &str = "delete-a-letter";
const CARET_LEFT: &str = "caret-left";
const CARET_RIGHT: &str = "caret-right";
const FINISHES: &str = "finish-typing";
const GIVES_BACK: &str = "give-back";
const KEY_WAYS: [(&str, Way); 4] = [
    ("key-left", Way::Left),
    ("key-right", Way::Right),
    ("key-up", Way::Up),
    ("key-down", Way::Down),
];

const LAYER_OF_SIGNS: &str = "?123";
const OF_THE_KEYBOARD: u64 = 1 << 63 | 1 << 62;
const DIGITS: &str = "1234567890";
const LETTER_ROWS: [&str; 3] = ["qwertyuiop", "asdfghjkl", "zxcvbnm"];
const SYMBOL_ROWS: [&str; 3] = ["!@#$%^&*()", "-_=+[];:?", "`'\",./\\"];
const FIRST_SYMBOL: char = '~';
const THE_FIRST_KEY_OVER: char = 'g';
const KEYS_ACROSS: usize = 10;

const TYPE: f32 = 30.0;
const KEY_WIDE: f32 = 96.0;
const KEY_HIGH: f32 = 64.0;
const KEY_GAP: f32 = 8.0;
const KEY_ROUND: f32 = 10.0;
const BOARD_WITHIN: f32 = 14.0;
const BOARD_APART: f32 = 12.0;
const BOARD_ROUND: f32 = 16.0;
const BOARD_OPACITY: f32 = 0.96;
const KEYS_WIDE: f32 = KEYS_ACROSS as f32 * KEY_WIDE + (KEYS_ACROSS - 1) as f32 * KEY_GAP;
const BOARD_WIDE: f32 = KEYS_WIDE + 2.0 * BOARD_WITHIN;
const BROAD_KEY_WIDE: f32 = 1.5 * KEY_WIDE + 0.5 * KEY_GAP;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Resource)]
pub enum LastPress {
    #[default]
    Keys,
    Pad,
}

impl LastPress {
    pub fn hears(&mut self, events: &[Event]) {
        for event in events {
            match event {
                Event::PadButton {
                    press: Press::Pressed,
                    ..
                } => *self = Self::Pad,

                Event::Key {
                    press: Press::Pressed,
                    ..
                }
                | Event::PointerButton {
                    press: Press::Pressed,
                    ..
                } => *self = Self::Keys,

                _ => {}
            }
        }
    }
}

pub fn on_the_keyboard() -> Context {
    let leans = |way| Source::Stick {
        side: Side::Left,
        way,
    };
    let goes = |button: PadButton, way| Reads::button([button.into(), leans(way)]);

    let [(left, _), (right, _), (up, _), (down, _)] = KEY_WAYS;

    Context::default()
        .with(TYPES_THE_KEY, Reads::button([PadButton::South]))
        .with(DELETES, Reads::button([PadButton::East]))
        .with(CARET_LEFT, Reads::button([PadButton::LeftShoulder]))
        .with(CARET_RIGHT, Reads::button([PadButton::RightShoulder]))
        .with(FINISHES, Reads::button([PadButton::Start]))
        .with(GIVES_BACK, Reads::button([PadButton::Back]))
        .with(left, goes(PadButton::Left, Leaning::Left))
        .with(right, goes(PadButton::Right, Leaning::Right))
        .with(up, goes(PadButton::Up, Leaning::Up))
        .with(down, goes(PadButton::Down, Leaning::Down))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Layer {
    Letters,
    Symbols,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Does {
    Letter(char),
    Space,
    Delete,
    Shift,
    Layers,
    Break,
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Key {
    does: Does,
    label: String,
}

struct Cap {
    entity: Entity,
    key: Key,
}

struct Up {
    world: World,
    root: Entity,
    caps: Vec<Cap>,
    layer: Layer,
    is_shifted: bool,
    is_of_lines: bool,
    going: Going,
}

#[derive(Default, Resource)]
pub struct Keyboard {
    typing: Option<Entity>,
    up: Option<Up>,
}

const SPACE: EngineWords = EngineWords::by("engine.keyboard.space");
const DELETE: EngineWords = EngineWords::by("engine.keyboard.delete");
const SHIFT: EngineWords = EngineWords::by("engine.keyboard.shift");
const BREAK: EngineWords = EngineWords::by("engine.keyboard.break");
const DONE: &str = "engine.keyboard.done";

const ITSELF: EngineWords = EngineWords::by("engine.keyboard.itself");
const TAKES_BACK: EngineWords = EngineWords::by("engine.keyboard.takes-back");
const TO_THE_SIGNS: EngineWords = EngineWords::by("engine.keyboard.to-the-signs");
const TO_THE_LETTERS: EngineWords = EngineWords::by("engine.keyboard.to-the-letters");
const SIGNS: [(char, EngineWords); 27] = [
    ('~', EngineWords::by("engine.sign.tilde")),
    ('!', EngineWords::by("engine.sign.exclamation")),
    ('@', EngineWords::by("engine.sign.at")),
    ('#', EngineWords::by("engine.sign.hash")),
    ('$', EngineWords::by("engine.sign.dollar")),
    ('%', EngineWords::by("engine.sign.percent")),
    ('^', EngineWords::by("engine.sign.caret")),
    ('&', EngineWords::by("engine.sign.ampersand")),
    ('*', EngineWords::by("engine.sign.asterisk")),
    ('(', EngineWords::by("engine.sign.opens")),
    (')', EngineWords::by("engine.sign.closes")),
    ('-', EngineWords::by("engine.sign.hyphen")),
    ('_', EngineWords::by("engine.sign.underscore")),
    ('=', EngineWords::by("engine.sign.equals")),
    ('+', EngineWords::by("engine.sign.plus")),
    ('[', EngineWords::by("engine.sign.opens-square")),
    (']', EngineWords::by("engine.sign.closes-square")),
    (';', EngineWords::by("engine.sign.semicolon")),
    (':', EngineWords::by("engine.sign.colon")),
    ('?', EngineWords::by("engine.sign.question")),
    ('`', EngineWords::by("engine.sign.backtick")),
    ('\'', EngineWords::by("engine.sign.apostrophe")),
    ('"', EngineWords::by("engine.sign.quotation")),
    (',', EngineWords::by("engine.sign.comma")),
    ('.', EngineWords::by("engine.sign.full-stop")),
    ('/', EngineWords::by("engine.sign.slash")),
    ('\\', EngineWords::by("engine.sign.backslash")),
];

fn called(key: &Key, speech: &Speech) -> String {
    match key.does {
        Does::Letter(letter) => SIGNS
            .iter()
            .find(|(sign, _)| *sign == letter)
            .map_or_else(|| key.label.clone(), |(_, said)| said.said_by(speech)),

        Does::Delete => TAKES_BACK.said_by(speech),
        Does::Layers if key.label == LAYER_OF_SIGNS => TO_THE_SIGNS.said_by(speech),
        Does::Layers => TO_THE_LETTERS.said_by(speech),
        Does::Space | Does::Shift | Does::Break | Does::Done => key.label.clone(),
    }
}

fn key_of(does: Does, layer: Layer, is_shifted: bool, speech: &Speech) -> Key {
    let label = match does {
        Does::Letter(letter) if is_shifted => letter.to_ascii_uppercase().to_string(),
        Does::Letter(letter) => letter.to_string(),
        Does::Space => SPACE.said_by(speech),
        Does::Delete => DELETE.said_by(speech),
        Does::Shift => SHIFT.said_by(speech),
        Does::Layers if layer == Layer::Letters => LAYER_OF_SIGNS.to_owned(),
        Does::Layers => "ABC".to_owned(),
        Does::Break => BREAK.said_by(speech),
        Does::Done => EngineWords::by(DONE).said_by(speech),
    };

    Key { does, label }
}

fn rows_of(layer: Layer, is_shifted: bool, is_of_lines: bool, speech: &Speech) -> Vec<Vec<Key>> {
    let key = |does| key_of(does, layer, is_shifted, speech);
    let letters = |letters: &str| -> Vec<Key> {
        letters
            .chars()
            .map(|letter| key(Does::Letter(letter)))
            .collect()
    };
    let [first, second, third] = match layer {
        Layer::Letters => LETTER_ROWS,
        Layer::Symbols => SYMBOL_ROWS,
    };

    let mut last_but_one = vec![key(match layer {
        Layer::Letters => Does::Shift,
        Layer::Symbols => Does::Letter(FIRST_SYMBOL),
    })];

    last_but_one.extend(letters(third));
    last_but_one.push(key(Does::Delete));

    let mut last = vec![
        key(Does::Layers),
        key(Does::Letter(',')),
        key(Does::Space),
        key(Does::Letter('.')),
    ];

    last.extend(is_of_lines.then(|| key(Does::Break)));
    last.push(key(Does::Done));

    vec![
        letters(DIGITS),
        letters(first),
        letters(second),
        last_but_one,
        last,
    ]
}

fn wide_of(does: Does) -> Option<f32> {
    match does {
        Does::Layers | Does::Break | Does::Done => Some(BROAD_KEY_WIDE),
        Does::Space => None,
        Does::Letter(_) | Does::Shift | Does::Delete => Some(KEY_WIDE),
    }
}

fn colour_of(key: &Key, is_shifted: bool) -> [f32; 3] {
    if key.does == Does::Shift && is_shifted {
        SELECTED
    } else {
        RAISED
    }
}

struct Builder {
    world: World,
    rank: i32,
}

impl Builder {
    fn panel(&mut self, above: Entity, mut panel: Panel) -> Entity {
        self.rank += 1;
        panel.rank = self.rank;

        self.world.spawn((panel, ChildOf(above))).id()
    }

    fn row(&mut self, above: Entity) -> Entity {
        self.panel(
            above,
            Panel {
                holds: "across".into(),
                high: Some(KEY_HIGH),
                gap: KEY_GAP,
                ..Panel::default()
            },
        )
    }

    fn spacer(&mut self, above: Entity) {
        self.panel(
            above,
            Panel {
                fills: true,
                ..Panel::default()
            },
        );
    }

    fn cap(&mut self, above: Entity, key: Key, is_shifted: bool, speech: &Speech) -> Cap {
        let wide = wide_of(key.does);
        let colour = colour_of(&key, is_shifted);

        let entity = self.panel(
            above,
            Panel {
                wide,
                fills: wide.is_none(),
                colour,
                round: KEY_ROUND,
                opacity: 1.0,
                called: called(&key, speech),
                ..Panel::default()
            },
        );

        self.world.entity_mut(entity).insert((
            Button {
                over: OVER,
                ..Button::default()
            },
            words(&key.label, TYPE, INK, "middle"),
        ));

        Cap { entity, key }
    }
}

impl Up {
    fn new(is_of_lines: bool, pointing: &Pointing, speech: &Speech) -> Self {
        let layer = Layer::Letters;
        let mut builder = Builder {
            world: World::new(),
            rank: 0,
        };

        builder.world.insert_resource(Interface::default());
        builder.world.insert_resource(speech.as_it_says(DONE));

        let root = builder
            .world
            .spawn(Panel {
                stands: "bottom".into(),
                mirrors: false,
                wide: Some(BOARD_WIDE),
                within: BOARD_WITHIN,
                gap: KEY_GAP,
                apart: BOARD_APART,
                round: BOARD_ROUND,
                opacity: BOARD_OPACITY,
                colour: WINDOW,
                called: ITSELF.said_by(speech),
                speaks_up: true,
                ..Panel::default()
            })
            .id();

        let mut caps = Vec::new();

        for row in rows_of(layer, false, is_of_lines, speech) {
            let above = builder.row(root);
            let is_centred = row.len() == KEYS_ACROSS - 1;

            if is_centred {
                builder.spacer(above);
            }

            for key in row {
                caps.push(builder.cap(above, key, false, speech));
            }

            if is_centred {
                builder.spacer(above);
            }
        }

        let mut up = Self {
            world: builder.world,
            root,
            caps,
            layer,
            is_shifted: false,
            is_of_lines,
            going: Going::default(),
        };

        up.starts_over(pointing);

        up
    }

    fn starts_over(&mut self, pointing: &Pointing) {
        let first = self
            .caps
            .iter()
            .find(|cap| cap.key.does == Does::Letter(THE_FIRST_KEY_OVER))
            .map(|cap| cap.entity);

        self.world
            .resource_scope(|world, mut interface: Mut<'_, Interface>| {
                interface.writes_larger(pointing.words_are_larger_by);
                interface.lays_out(world, pointing.screen, &|_| None);

                if let Some(first) = first
                    && let Some(rect) = interface.is_laid_in(first)
                {
                    interface.points_at(Some(rect.middle()));
                }
            });
    }

    fn written_anew(&mut self) {
        let speech = self.world.get_resource_or_init::<Speech>().clone();
        let rows = rows_of(self.layer, self.is_shifted, self.is_of_lines, &speech);

        for (cap, key) in self.caps.iter_mut().zip(rows.into_iter().flatten()) {
            cap.key = key;

            if let Some(mut words) = self.world.get_mut::<Words>(cap.entity) {
                words.says.clone_from(&cap.key.label);
            }

            if let Some(mut panel) = self.world.get_mut::<Panel>(cap.entity) {
                panel.colour = colour_of(&cap.key, self.is_shifted);
                panel.called = called(&cap.key, &speech);
            }
        }
    }

    fn does(&mut self, does: Does) -> Option<Stroke> {
        match does {
            Does::Letter(letter) => {
                let was_shifted = mem::take(&mut self.is_shifted);

                if was_shifted {
                    self.written_anew();
                }

                let letter = if was_shifted {
                    letter.to_ascii_uppercase()
                } else {
                    letter
                };

                Some(Stroke::Letter(letter))
            }

            Does::Space => Some(Stroke::Letter(' ')),
            Does::Delete => Some(Stroke::Takes(Taken::Back)),
            Does::Break => Some(Stroke::Breaks),
            Does::Done => Some(Stroke::Done),

            Does::Shift => {
                self.is_shifted = !self.is_shifted;
                self.written_anew();

                None
            }

            Does::Layers => {
                self.layer = match self.layer {
                    Layer::Letters => Layer::Symbols,
                    Layer::Symbols => Layer::Letters,
                };
                self.is_shifted = false;
                self.written_anew();

                None
            }
        }
    }

    fn hears(
        &mut self,
        asked: &Input,
        passed: Duration,
        is_empty: bool,
        pointing: &Pointing,
    ) -> Vec<Stroke> {
        let mut chosen = None;

        self.world
            .resource_scope(|world, mut interface: Mut<'_, Interface>| {
                interface.writes_larger(pointing.words_are_larger_by);
                interface.lays_out(world, pointing.screen, &|_| None);

                for way in goes_by(&mut self.going, asked, passed, KEY_WAYS) {
                    interface.moves(world, way);
                }

                if asked.pressed(TYPES_THE_KEY) {
                    chosen = interface.chooses(world);
                }
            });

        let mut strokes = Vec::new();

        if let Some(entity) = chosen
            && let Some(does) = self
                .caps
                .iter()
                .find(|cap| cap.entity == entity)
                .map(|cap| cap.key.does)
        {
            strokes.extend(self.does(does));
        }

        if asked.pressed(DELETES) {
            strokes.push(if is_empty {
                Stroke::GivesUp
            } else {
                Stroke::Takes(Taken::Back)
            });
        }

        for (action, toward) in [(CARET_LEFT, Toward::Left), (CARET_RIGHT, Toward::Right)] {
            if asked.pressed(action) {
                strokes.push(Stroke::Goes {
                    toward,
                    chooses: false,
                });
            }
        }

        if asked.pressed(FINISHES) {
            strokes.push(Stroke::Done);
        }

        if asked.pressed(GIVES_BACK) {
            strokes.push(Stroke::GivesUp);
        }

        strokes
    }

    fn reads(&self) -> Reading {
        let mut reading = self
            .world
            .resource::<Interface>()
            .reads(&self.world, String::new());

        for part in &mut reading.parts {
            let key = self.caps.iter().find(|cap| read_as(cap.entity) == part.id);

            if key.is_some() {
                part.says.clear();
            }

            if key.is_some_and(|cap| cap.key.does == Does::Shift) {
                part.is = Is::Tick {
                    is_ticked: self.is_shifted,
                };
            }

            part.id = told_as(part.id);
            part.holds
                .iter_mut()
                .for_each(|held| *held = told_as(*held));
        }

        reading.tops.iter_mut().for_each(|top| *top = told_as(*top));
        reading.stands_on = reading.stands_on.map(told_as);

        reading
    }

    fn is_asked(&mut self, asking: &Asking) -> Option<Stroke> {
        let cap = self
            .caps
            .iter()
            .find(|cap| told_as(read_as(cap.entity)) == asking.of)?;
        let (entity, does) = (cap.entity, cap.key.does);

        self.world
            .resource_scope(|world, mut interface: Mut<'_, Interface>| {
                interface.is_asked(world, entity, &Asks::StandsOnIt);
            });

        (asking.what == Asks::ChoosesIt)
            .then(|| self.does(does))
            .flatten()
    }

    fn room_below(&self, screen: [u32; 2]) -> f32 {
        self.world
            .resource::<Interface>()
            .is_laid_in(self.root)
            .map_or(0.0, |rect| (screen[1] as f32 - rect.at[1]).max(0.0))
    }
}

const fn told_as(id: ReadId) -> ReadId {
    ReadId(id.0 ^ OF_THE_KEYBOARD)
}

impl Keyboard {
    pub fn reads(&self) -> Option<Reading> {
        self.up.as_ref().map(Up::reads)
    }

    pub fn is_asked(&mut self, asking: &Asking) -> Option<Stroke> {
        self.up.as_mut()?.is_asked(asking)
    }

    pub fn closes(&mut self) {
        self.typing = None;
        self.up = None;
    }

    pub fn follows(
        &mut self,
        typing: Option<Entity>,
        is_of_lines: bool,
        by_a_pad: bool,
        pointing: &Pointing,
        speech: &Speech,
    ) {
        if typing == self.typing {
            return;
        }

        self.typing = typing;
        self.up = (typing.is_some() && by_a_pad).then(|| Up::new(is_of_lines, pointing, speech));
    }

    pub fn hears(
        &mut self,
        asked: &Input,
        passed: Duration,
        is_empty: bool,
        pointing: &Pointing,
    ) -> Vec<Stroke> {
        self.up
            .as_mut()
            .map(|up| up.hears(asked, passed, is_empty, pointing))
            .unwrap_or_default()
    }

    pub fn room_below(&self, screen: [u32; 2]) -> Option<f32> {
        self.up.as_ref().map(|up| up.room_below(screen))
    }

    pub fn shows(
        &mut self,
        screen: [u32; 2],
        larger: f32,
        ink: &dyn Fn([f32; 3], f32) -> [f32; 4],
    ) -> Option<&Interface> {
        let up = self.up.as_mut()?;

        up.world
            .resource_scope(|world, mut interface: Mut<'_, Interface>| {
                interface.writes_larger(larger);
                interface.lays_out(world, screen, &|_| None);
                interface.draws(ink);
            });

        Some(up.world.resource::<Interface>())
    }
}

#[cfg(test)]
impl Keyboard {
    pub(super) fn button_toward(&self, label: &str) -> Option<PadButton> {
        let up = self.up.as_ref()?;
        let interface = up.world.resource::<Interface>();

        let target = up.caps.iter().find(|cap| cap.key.label == label)?.entity;
        let over = interface.over().filter(|over| *over != target)?;

        let [at_x, at_y] = interface.is_laid_in(over)?.middle();
        let [to_x, to_y] = interface.is_laid_in(target)?.middle();

        Some(if (to_y - at_y).abs() > KEY_HIGH / 2.0 {
            if to_y < at_y {
                PadButton::Up
            } else {
                PadButton::Down
            }
        } else if to_x < at_x {
            PadButton::Left
        } else {
            PadButton::Right
        })
    }

    pub(super) fn is_up(&self) -> bool {
        self.up.is_some()
    }
}
