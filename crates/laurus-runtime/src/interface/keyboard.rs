mod alphabets;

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
    Button, Given, Interface, Language, Panel, Speech, Stroke, Taken, Toward, Way, Words, read_as,
};
use laurus_platform::{Event, PadButton, Press, Side, Way as Leaning};

use self::alphabets::{Alphabet, Shifted, marked};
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
const SHOWS_MARKED: &str = "show-marked-letters";
const KEY_WAYS: [(&str, Way); 4] = [
    ("key-left", Way::Left),
    ("key-right", Way::Right),
    ("key-up", Way::Up),
    ("key-down", Way::Down),
];
const DROPS_WHAT_IS_WAITED_ON: [&str; 11] = [
    TYPES_THE_KEY,
    DELETES,
    CARET_LEFT,
    CARET_RIGHT,
    FINISHES,
    GIVES_BACK,
    SHOWS_MARKED,
    KEY_WAYS[0].0,
    KEY_WAYS[1].0,
    KEY_WAYS[2].0,
    KEY_WAYS[3].0,
];
const HELD_UNTIL_MARKED: Duration = Duration::from_millis(400);

const LAYER_OF_SIGNS: &str = "?123";
const OF_THE_KEYBOARD: u64 = 1 << 63 | 1 << 62;
const DIGITS: &str = "1234567890";
const SYMBOL_ROWS: [&str; 3] = ["!@#$%^&*()", "-_=+[];:?", "`'\",./\\"];
const FIRST_SYMBOL: char = '~';
const THE_ROW_STOOD_ON_FIRST: usize = 2;
const PLACE_OF_WHAT_IS_OFFERED: i32 = -1;
const PLACE_OF_THE_LAST_ROW: i32 = 16;
const RANKS_A_ROW: i32 = 32;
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
        .with(SHOWS_MARKED, Reads::button([PadButton::West]))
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
    Alphabets,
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

struct Row {
    entity: Entity,
    caps: Vec<Cap>,
}

struct Offer {
    row: Row,
    picked: Option<usize>,
}

struct HeldKey {
    by: &'static str,
    of: Entity,
    forms: Vec<char>,
    held_for: Duration,
    text_before: Option<String>,
    is_typed: bool,
    offer: Option<Offer>,
}

struct Up {
    world: World,
    root: Entity,
    rows: Vec<Row>,
    round: Vec<Alphabet>,
    at: usize,
    spoken: Language,
    asked: Option<Language>,
    layer: Layer,
    is_shifted: bool,
    is_of_lines: bool,
    going: Going,
    holding: Option<HeldKey>,
    screen: [u32; 2],
    larger: f32,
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
const LETTERS_SHOWN: &str = "letters";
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

fn called(key: &Key, next: Alphabet, speech: &Speech) -> String {
    match key.does {
        Does::Letter(letter) => SIGNS
            .iter()
            .find(|(sign, _)| *sign == letter)
            .map_or_else(|| key.label.clone(), |(_, said)| said.said_by(speech)),

        Does::Delete => TAKES_BACK.said_by(speech),
        Does::Layers if key.label == LAYER_OF_SIGNS => TO_THE_SIGNS.said_by(speech),
        Does::Layers => TO_THE_LETTERS.said_by(speech),
        Does::Alphabets => next.named().said_by(speech),
        Does::Space | Does::Shift | Does::Break | Does::Done => key.label.clone(),
    }
}

fn key_of(does: Does, speech: &Speech) -> Key {
    let label = match does {
        Does::Letter(letter) => letter.to_string(),
        Does::Space => SPACE.said_by(speech),
        Does::Delete => DELETE.said_by(speech),
        Does::Shift => SHIFT.said_by(speech),
        Does::Layers => LAYER_OF_SIGNS.to_owned(),
        Does::Alphabets => String::new(),
        Does::Break => BREAK.said_by(speech),
        Does::Done => EngineWords::by(DONE).said_by(speech),
    };

    Key { does, label }
}

fn labelled(does: Does, label: &str) -> Key {
    Key {
        does,
        label: label.to_owned(),
    }
}

fn keys_of(letters: &str, speech: &Speech) -> Vec<Key> {
    letters
        .chars()
        .map(|letter| key_of(Does::Letter(letter), speech))
        .collect()
}

fn wide_of(does: Does, is_crowded: bool) -> Option<f32> {
    match does {
        Does::Layers | Does::Alphabets | Does::Break | Does::Done => Some(BROAD_KEY_WIDE),
        Does::Space => None,
        Does::Letter(_) | Does::Shift | Does::Delete => (!is_crowded).then_some(KEY_WIDE),
    }
}

fn colour_of(key: &Key, is_shifted: bool) -> [f32; 3] {
    if key.does == Does::Shift && is_shifted {
        SELECTED
    } else {
        RAISED
    }
}

struct Builder<'a> {
    world: &'a mut World,
    rank: i32,
}

impl Builder<'_> {
    fn panel(&mut self, above: Entity, mut panel: Panel) -> Entity {
        self.rank += 1;
        panel.rank = self.rank;

        self.world.spawn((panel, ChildOf(above))).id()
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

    fn cap(&mut self, above: Entity, key: Key, is_crowded: bool, called: String) -> Cap {
        let wide = wide_of(key.does, is_crowded);

        let entity = self.panel(
            above,
            Panel {
                wide,
                fills: wide.is_none(),
                colour: RAISED,
                round: KEY_ROUND,
                opacity: 1.0,
                called,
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

    fn row(
        &mut self,
        above: Entity,
        place: i32,
        keys: Vec<Key>,
        next: Alphabet,
        speech: &Speech,
    ) -> Row {
        self.rank = place * RANKS_A_ROW;

        let entity = self.panel(
            above,
            Panel {
                holds: "across".into(),
                high: Some(KEY_HIGH),
                gap: KEY_GAP,
                ..Panel::default()
            },
        );
        let is_crowded = keys.len() > KEYS_ACROSS;
        let is_centred = keys.len() < KEYS_ACROSS && keys.iter().all(|key| key.does != Does::Space);

        if is_centred {
            self.spacer(entity);
        }

        let caps = keys
            .into_iter()
            .map(|key| {
                let called = called(&key, next, speech);

                self.cap(entity, key, is_crowded, called)
            })
            .collect();

        if is_centred {
            self.spacer(entity);
        }

        Row { entity, caps }
    }
}

impl Up {
    fn new(is_of_lines: bool, pointing: &Pointing, speech: &Speech) -> Self {
        let is_shown =
            |alphabet: Alphabet| alphabet.can_be_shown(|letter| speech.has_a_font_for(letter));
        let spoken = Some(Alphabet::of(speech.language()))
            .filter(|alphabet| is_shown(*alphabet))
            .unwrap_or(Alphabet::Latin);
        let mut world = World::new();

        world.insert_resource(Interface::default());
        world.insert_resource(speech.as_it_says(DONE));

        let root = world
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
                speaks_up: true,
                ..Panel::default()
            })
            .id();

        let mut up = Self {
            world,
            root,
            rows: Vec::new(),
            round: Alphabet::round(spoken, is_shown),
            at: 0,
            spoken: speech.language(),
            asked: speech.asked(),
            layer: Layer::Letters,
            is_shifted: false,
            is_of_lines,
            going: Going::default(),
            holding: None,
            screen: pointing.screen,
            larger: pointing.words_are_larger_by,
        };

        up.lays_every_row();
        up.starts_over();

        up
    }

    fn alphabet(&self) -> Alphabet {
        self.round[self.at]
    }

    fn next_alphabet(&self) -> Alphabet {
        self.round[(self.at + 1) % self.round.len()]
    }

    fn layout(&self) -> alphabets::Layout {
        let alphabet = self.alphabet();
        let language = self
            .asked
            .into_iter()
            .chain([self.spoken])
            .find(|language| Alphabet::of(language) == alphabet);

        alphabet.layout(language)
    }

    fn speech(&mut self) -> Speech {
        self.world.get_resource_or_init::<Speech>().clone()
    }

    fn letter_rows(&self, speech: &Speech) -> Vec<Vec<Key>> {
        let layout = self.layout();
        let page = match layout.shifted {
            Shifted::AnotherPage(page) if self.is_shifted => page,
            _ => layout.rows,
        };
        let is_capital = self.is_shifted && layout.shifted == Shifted::Capitals;

        let mut rows: Vec<Vec<Key>> = page
            .iter()
            .map(|row| {
                let mut shown: Vec<char> = row
                    .chars()
                    .map(|letter| {
                        is_capital
                            .then(|| alphabets::capital(letter))
                            .flatten()
                            .unwrap_or(letter)
                    })
                    .collect();

                if self.alphabet().runs_left() {
                    shown.reverse();
                }

                keys_of(&shown.into_iter().collect::<String>(), speech)
            })
            .collect();

        if let Some(last) = rows.last_mut() {
            if layout.shifted != Shifted::Nothing {
                last.insert(0, key_of(Does::Shift, speech));
            }

            last.push(key_of(Does::Delete, speech));
        }

        rows
    }

    fn symbol_rows(&self, speech: &Speech) -> Vec<Vec<Key>> {
        let mut rows: Vec<Vec<Key>> = SYMBOL_ROWS.iter().map(|row| keys_of(row, speech)).collect();

        if let Some(last) = rows.last_mut() {
            last.insert(0, key_of(Does::Letter(FIRST_SYMBOL), speech));
            last.push(key_of(Does::Delete, speech));
        }

        rows
    }

    fn keys(&self, speech: &Speech) -> Vec<Vec<Key>> {
        let mut rows = vec![keys_of(DIGITS, speech)];
        let mut last = Vec::new();

        match self.layer {
            Layer::Letters => {
                rows.extend(self.letter_rows(speech));
                last.push(key_of(Does::Layers, speech));
            }

            Layer::Symbols => {
                rows.extend(self.symbol_rows(speech));
                last.push(labelled(Does::Layers, self.alphabet().sample()));
            }
        }

        if self.round.len() > 1 {
            last.push(labelled(Does::Alphabets, self.next_alphabet().sample()));
        }

        last.extend([
            key_of(Does::Letter(','), speech),
            key_of(Does::Space, speech),
            key_of(Does::Letter('.'), speech),
        ]);
        last.extend(self.is_of_lines.then(|| key_of(Does::Break, speech)));
        last.push(key_of(Does::Done, speech));
        rows.push(last);

        rows
    }

    fn says_which_letters_are_shown(&mut self, speech: &Speech) {
        let letters = match self.layer {
            Layer::Letters => self.alphabet().named(),
            Layer::Symbols => TO_THE_SIGNS,
        };
        let shown = [(
            LETTERS_SHOWN.to_owned(),
            Given::Text(letters.said_by(speech)),
        )];
        let called = ITSELF.said_with(speech, &shown.into());

        if let Some(mut panel) = self.world.get_mut::<Panel>(self.root) {
            panel.called = called;
        }
    }

    fn built(&mut self, place: i32, keys: Vec<Key>, speech: &Speech) -> Row {
        let next = self.next_alphabet();
        let mut builder = Builder {
            world: &mut self.world,
            rank: 0,
        };

        builder.row(self.root, place, keys, next, speech)
    }

    fn lays_every_row(&mut self) {
        let speech = self.speech();
        let keys = self.keys(&speech);
        let last = keys.len() - 1;

        for (at, keys) in keys.into_iter().enumerate() {
            let place = if at == last {
                PLACE_OF_THE_LAST_ROW
            } else {
                at as i32
            };
            let row = self.built(place, keys, &speech);

            self.rows.push(row);
        }

        self.says_which_letters_are_shown(&speech);
        self.lays_out();
    }

    fn changes_the_letters(&mut self) {
        let speech = self.speech();
        let mut keys = self.keys(&speech);

        let (Some(_), Some(last)) = (keys.pop(), self.rows.pop()) else {
            return;
        };

        for row in self.rows.split_off(1) {
            self.world.despawn(row.entity);
        }

        for (place, keys) in (0..).zip(keys).skip(1) {
            let row = self.built(place, keys, &speech);

            self.rows.push(row);
        }

        self.rows.push(last);
        self.written_anew();
        self.says_which_letters_are_shown(&speech);
        self.lays_out();
    }

    fn caps(&self) -> impl Iterator<Item = &Cap> {
        self.rows.iter().flat_map(|row| &row.caps)
    }

    fn written_anew(&mut self) {
        let speech = self.speech();
        let keys = self.keys(&speech);
        let next = self.next_alphabet();
        let caps = self.rows.iter_mut().flat_map(|row| &mut row.caps);

        for (cap, key) in caps.zip(keys.into_iter().flatten()) {
            cap.key = key;

            if let Some(mut words) = self.world.get_mut::<Words>(cap.entity) {
                words.says.clone_from(&cap.key.label);
            }

            if let Some(mut panel) = self.world.get_mut::<Panel>(cap.entity) {
                panel.colour = colour_of(&cap.key, self.is_shifted);
                panel.called = called(&cap.key, next, &speech);
            }
        }
    }

    fn lays_out(&mut self) {
        let (screen, larger) = (self.screen, self.larger);

        self.world
            .resource_scope(|world, mut interface: Mut<'_, Interface>| {
                interface.writes_larger(larger);
                interface.lays_out(world, screen, &|_| None);
            });
    }

    fn stands_on(&mut self, key: Entity) {
        self.world.resource_mut::<Interface>().stands_on(Some(key));
    }

    fn starts_over(&mut self) {
        let middle = self
            .rows
            .get(THE_ROW_STOOD_ON_FIRST)
            .and_then(|row| row.caps.get(row.caps.len().saturating_sub(1) / 2))
            .map(|cap| cap.entity);

        if let Some(middle) = middle {
            self.stands_on(middle);
        }
    }

    fn unshifts(&mut self) {
        if mem::take(&mut self.is_shifted) {
            self.written_anew();
        }
    }

    fn does(&mut self, does: Does) -> Option<Stroke> {
        match does {
            Does::Letter(letter) => {
                self.unshifts();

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
                self.changes_the_letters();

                None
            }

            Does::Alphabets => {
                self.at = (self.at + 1) % self.round.len();
                self.layer = Layer::Letters;
                self.is_shifted = false;
                self.changes_the_letters();

                None
            }
        }
    }

    fn marked_forms_of(&mut self, does: Does) -> Vec<char> {
        let Does::Letter(shown) = does else {
            return Vec::new();
        };

        let speech = self.speech();
        let mut forms = marked(shown, self.layout().shifted, self.is_shifted);

        forms.retain(|form| speech.has_a_font_for(*form));

        forms
    }

    fn holds_on_to(&mut self, by: &'static str, of: Entity, does: Does, text_before: Option<&str>) {
        let forms = self.marked_forms_of(does);

        self.holding = (!forms.is_empty()).then(|| HeldKey {
            by,
            of,
            forms,
            held_for: Duration::ZERO,
            text_before: text_before.map(str::to_owned),
            is_typed: false,
            offer: None,
        });
    }

    fn is_offering(&self) -> bool {
        self.holding
            .as_ref()
            .is_some_and(|holding| holding.offer.is_some())
    }

    fn waits_on_what_is_held(&mut self, asked: &Input, passed: Duration, says: &str) {
        let Some(holding) = self
            .holding
            .as_mut()
            .filter(|holding| holding.offer.is_none())
        else {
            return;
        };

        let is_dropped = !asked.held(holding.by)
            || DROPS_WHAT_IS_WAITED_ON
                .iter()
                .any(|action| asked.pressed(action));

        if is_dropped {
            self.holding = None;

            return;
        }

        holding.held_for += passed;

        if holding.held_for >= HELD_UNTIL_MARKED {
            self.offers(says);
        }
    }

    fn offers(&mut self, says: &str) {
        let speech = self.speech();
        let next = self.next_alphabet();
        let runs_left = self.alphabet().runs_left();
        let Some(holding) = self.holding.as_mut() else {
            return;
        };

        let mut forms: String = holding.forms.iter().collect();

        if runs_left {
            forms = forms.chars().rev().collect();
        }

        let mut builder = Builder {
            world: &mut self.world,
            rank: 0,
        };

        let row = builder.row(
            self.root,
            PLACE_OF_WHAT_IS_OFFERED,
            keys_of(&forms, &speech),
            next,
            &speech,
        );

        holding.is_typed = holding
            .text_before
            .as_ref()
            .is_some_and(|before| before != says);
        holding.offer = Some(Offer { row, picked: None });

        self.shows_the_figures(false);
        self.lays_out();
    }

    fn shows_the_figures(&mut self, is_shown: bool) {
        if let Some(mut panel) = self
            .rows
            .first()
            .and_then(|row| self.world.get_mut::<Panel>(row.entity))
        {
            panel.shown = is_shown;
        }
    }

    fn picks_toward(&mut self, way: Way) {
        let Some(holding) = self.holding.as_mut() else {
            return;
        };
        let Some(offer) = holding.offer.as_mut() else {
            return;
        };

        let places = offer.row.caps.len() + 1;
        let at = offer.picked.map_or(0, |picked| picked + 1);

        let at = match way {
            Way::Left => (at + places - 1) % places,
            Way::Right => (at + 1) % places,
            Way::Up | Way::Down => return,
        };

        offer.picked = at.checked_sub(1);

        let stood_on = offer
            .picked
            .map_or(holding.of, |picked| offer.row.caps[picked].entity);

        self.stands_on(stood_on);
    }

    fn puts_the_offer_away(&mut self) -> Option<HeldKey> {
        let holding = self.holding.take()?;

        if let Some(offer) = &holding.offer {
            self.world.despawn(offer.row.entity);
            self.shows_the_figures(true);
            self.lays_out();
            self.stands_on(holding.of);
        }

        Some(holding)
    }

    fn types_what_is_picked(&mut self) -> Vec<Stroke> {
        let Some(holding) = self.puts_the_offer_away() else {
            return Vec::new();
        };
        let picked = holding
            .offer
            .as_ref()
            .and_then(|offer| Some(offer.row.caps[offer.picked?].key.does));

        let Some(Does::Letter(letter)) = picked else {
            return Vec::new();
        };

        self.unshifts();

        let takes_back = holding.is_typed.then_some(Stroke::TakesBack {
            before: 1,
            after: 0,
        });

        takes_back
            .into_iter()
            .chain([Stroke::Letter(letter)])
            .collect()
    }

    fn hears_while_offering(&mut self, asked: &Input, passed: Duration) -> Vec<Stroke> {
        if asked.pressed(DELETES) || asked.pressed(GIVES_BACK) {
            self.puts_the_offer_away();

            return Vec::new();
        }

        for way in goes_by(&mut self.going, asked, passed, KEY_WAYS) {
            self.picks_toward(way);
        }

        let is_held = self
            .holding
            .as_ref()
            .is_some_and(|holding| asked.held(holding.by));

        if is_held {
            Vec::new()
        } else {
            self.types_what_is_picked()
        }
    }

    fn stood_on(&self) -> Option<(Entity, Does)> {
        let over = self.world.resource::<Interface>().over()?;

        self.caps()
            .find(|cap| cap.entity == over)
            .map(|cap| (cap.entity, cap.key.does))
    }

    fn hears(
        &mut self,
        asked: &Input,
        passed: Duration,
        says: &str,
        pointing: &Pointing,
    ) -> Vec<Stroke> {
        self.screen = pointing.screen;
        self.larger = pointing.words_are_larger_by;
        self.lays_out();
        self.waits_on_what_is_held(asked, passed, says);

        if self.is_offering() {
            return self.hears_while_offering(asked, passed);
        }

        let mut chosen = None;

        self.world
            .resource_scope(|world, mut interface: Mut<'_, Interface>| {
                for way in goes_by(&mut self.going, asked, passed, KEY_WAYS) {
                    interface.moves(world, way);
                }

                if asked.pressed(TYPES_THE_KEY) {
                    chosen = interface.chooses(world);
                }
            });

        let mut strokes = Vec::new();

        let chosen = chosen.and_then(|entity| {
            self.caps()
                .find(|cap| cap.entity == entity)
                .map(|cap| (entity, cap.key.does))
        });

        if let Some((entity, does)) = chosen {
            self.holds_on_to(TYPES_THE_KEY, entity, does, Some(says));
            strokes.extend(self.does(does));
        }

        if asked.pressed(SHOWS_MARKED)
            && let Some((entity, does)) = self.stood_on()
        {
            self.holds_on_to(SHOWS_MARKED, entity, does, None);
            self.offers(says);
        }

        if asked.pressed(DELETES) {
            strokes.push(if says.is_empty() {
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

    fn offered(&self) -> impl Iterator<Item = &Cap> {
        self.holding
            .iter()
            .filter_map(|holding| holding.offer.as_ref())
            .flat_map(|offer| &offer.row.caps)
    }

    fn reads(&self) -> Reading {
        let mut reading = self
            .world
            .resource::<Interface>()
            .reads(&self.world, String::new());

        for part in &mut reading.parts {
            let key = self
                .caps()
                .chain(self.offered())
                .find(|cap| read_as(cap.entity) == part.id);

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

    fn is_asked(&mut self, asking: &Asking) -> Option<Vec<Stroke>> {
        let is_the_one = |cap: &Cap| told_as(read_as(cap.entity)) == asking.of;
        let form = self.offered().position(is_the_one);

        if let Some(form) = form
            && let Some(offer) = self
                .holding
                .as_mut()
                .and_then(|holding| holding.offer.as_mut())
        {
            offer.picked = Some(form);

            let entity = offer.row.caps[form].entity;

            self.stands_on(entity);

            return Some(if asking.what == Asks::ChoosesIt {
                self.types_what_is_picked()
            } else {
                Vec::new()
            });
        }

        let cap = self.caps().find(|cap| is_the_one(cap))?;
        let (entity, does) = (cap.entity, cap.key.does);

        self.puts_the_offer_away();
        self.world
            .resource_scope(|world, mut interface: Mut<'_, Interface>| {
                interface.is_asked(world, entity, &Asks::StandsOnIt);
            });

        Some(
            (asking.what == Asks::ChoosesIt)
                .then(|| self.does(does))
                .flatten()
                .into_iter()
                .collect(),
        )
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

    pub fn is_asked(&mut self, asking: &Asking) -> Option<Vec<Stroke>> {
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
        says: &str,
        pointing: &Pointing,
    ) -> Vec<Stroke> {
        self.up
            .as_mut()
            .map(|up| up.hears(asked, passed, says, pointing))
            .unwrap_or_default()
    }

    pub fn room_below(&self, screen: [u32; 2]) -> Option<f32> {
        self.up.as_ref().map(|up| up.room_below(screen))
    }

    pub fn shows(
        &mut self,
        screen: [u32; 2],
        larger: f32,
        brings_a_font: &dyn Fn(&str, &mut Interface),
        ink: &dyn Fn([f32; 3], f32) -> [f32; 4],
    ) -> Option<&Interface> {
        let up = self.up.as_mut()?;

        (up.screen, up.larger) = (screen, larger);
        up.lays_out();
        up.world
            .resource_scope(|world, mut interface: Mut<'_, Interface>| {
                let lacking = interface.fonts_lacking();

                if !lacking.is_empty() {
                    for file in &lacking {
                        brings_a_font(file, &mut interface);
                    }

                    interface.lays_out(world, screen, &|_| None);
                }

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

        let target = up
            .caps()
            .chain(up.offered())
            .find(|cap| cap.key.label == label)?
            .entity;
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

    pub(super) fn is_offering(&self) -> bool {
        self.up.as_ref().is_some_and(Up::is_offering)
    }

    pub(super) fn offered(&self) -> Vec<String> {
        self.up
            .iter()
            .flat_map(Up::offered)
            .map(|cap| cap.key.label.clone())
            .collect()
    }

    pub(super) fn rows_shown(&self) -> Vec<String> {
        self.up
            .iter()
            .flat_map(|up| &up.rows)
            .map(|row| {
                row.caps
                    .iter()
                    .filter_map(|cap| match cap.key.does {
                        Does::Letter(letter) => Some(letter),
                        _ => None,
                    })
                    .collect()
            })
            .collect()
    }
}
