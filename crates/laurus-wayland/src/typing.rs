use std::{
    fs::File,
    io,
    os::{fd::OwnedFd, unix::fs::FileExt},
    time::{Duration, Instant},
};

use kbvm::{
    Components, GroupIndex, Keycode, Keysym, ModifierMask,
    lookup::LookupTable,
    xkb::{
        Context,
        compose::{ComposeTable, FeedResult, State as Composing},
        diagnostic::Diagnostic,
    },
};
use laurus_platform::{Caps, Event, Modifiers, Press, Writes};

use crate::keys::{code_of, key_at};

const MOST_BYTES_OF_A_KEYMAP: u32 = 4 << 20;
const MOST_REPEATS_AT_ONCE: usize = 8;
const MOST_A_SECOND: u32 = 1000;

pub struct Composer {
    table: ComposeTable,
    composing: Composing,
}

#[derive(Clone, Copy)]
struct Pace {
    begins_after: Duration,
    every: Duration,
}

struct Repeating {
    code: u32,
    next: Instant,
}

#[derive(Default)]
pub struct Typing {
    layout: Option<LookupTable>,
    composer: Option<Composer>,
    caps: Caps,
    held: Components,
    pace: Option<Pace>,
    repeating: Option<Repeating>,
}

#[derive(Debug, thiserror::Error)]
pub enum NoLayout {
    #[error("it is {bytes} bytes long, which no keymap is")]
    TooLarge { bytes: u32 },
    #[error("it could not be read")]
    Read {
        #[source]
        source: io::Error,
    },
    #[error("it makes no sense")]
    Keymap {
        #[source]
        source: Box<Diagnostic>,
    },
}

fn read(keymap: OwnedFd, bytes: u32) -> Result<Vec<u8>, NoLayout> {
    if bytes > MOST_BYTES_OF_A_KEYMAP {
        return Err(NoLayout::TooLarge { bytes });
    }

    let mut text = vec![0; bytes as usize];

    File::from(keymap)
        .read_exact_at(&mut text, 0)
        .map_err(|source| NoLayout::Read { source })?;

    while text.last() == Some(&0) {
        text.pop();
    }

    Ok(text)
}

pub fn layout_in(keymap: &[u8]) -> Result<LookupTable, NoLayout> {
    let mut nothing_is_included = Context::builder();

    nothing_is_included.clear();
    nothing_is_included.enable_default_includes(false);
    nothing_is_included.enable_environment(false);

    let mut noted = Vec::new();

    nothing_is_included
        .build()
        .keymap_from_bytes(&mut noted, None, keymap)
        .map(|keymap| keymap.to_builder().build_lookup_table())
        .map_err(|source| NoLayout::Keymap {
            source: Box::new(source),
        })
}

fn composer() -> Option<Composer> {
    let table = Context::default()
        .compose_table_builder()
        .build(&mut Vec::new())?;

    Some(Composer {
        composing: table.create_state(),
        table,
    })
}

const fn modifiers_in(held: ModifierMask) -> Modifiers {
    Modifiers {
        shift: held.contains(ModifierMask::SHIFT),
        control: held.contains(ModifierMask::CONTROL),
        alt: held.contains(ModifierMask::ALT),
        logo: held.contains(ModifierMask::SUPER),
    }
}

impl Composer {
    fn made_of(&mut self, symbol: Keysym) -> Option<Vec<char>> {
        match self.table.feed(&mut self.composing, symbol) {
            None => Some(symbol.char().into_iter().collect()),
            Some(FeedResult::Pending | FeedResult::Aborted) => None,

            Some(FeedResult::Composed { string, keysym }) => Some(match string {
                Some(string) => string.chars().collect(),
                None => keysym.and_then(Keysym::char).into_iter().collect(),
            }),
        }
    }

    fn made_by_striking_twice(&self, dead: Keysym) -> Option<char> {
        let mut composing = self.table.create_state();

        self.table.feed(&mut composing, dead)?;

        match self.table.feed(&mut composing, dead)? {
            FeedResult::Composed {
                string: Some(string),
                ..
            } => string.chars().next(),
            FeedResult::Composed { keysym, .. } => keysym?.char(),
            FeedResult::Pending | FeedResult::Aborted => None,
        }
    }
}

impl Typing {
    pub fn lay_out(&mut self, keymap: OwnedFd, bytes: u32) {
        match read(keymap, bytes).and_then(|text| layout_in(&text)) {
            Ok(layout) => self.speak(layout, composer()),

            Err(error) => tracing::warn!(
                error = &error as &dyn std::error::Error,
                "the keyboard's layout is not known, so nothing can be typed"
            ),
        }
    }

    pub fn speak(&mut self, layout: LookupTable, composer: Option<Composer>) {
        self.layout = Some(layout);
        self.composer = composer;
        self.repeating = None;
        self.caps = self.caps_of_the_layout();
    }

    pub fn modify(&mut self, held: [u32; 3], group: u32) {
        let [pressed, latched, locked] = held.map(ModifierMask);
        let group_before = self.held.group;

        self.held.mods_pressed = pressed;
        self.held.mods_latched = latched;
        self.held.mods_locked = locked;
        self.held.group_locked = GroupIndex(group);
        self.held.update_effective();

        if self.held.group != group_before {
            self.caps = self.caps_of_the_layout();
        }
    }

    pub const fn modifiers(&self) -> Modifiers {
        modifiers_in(self.held.mods)
    }

    pub fn repeats(&mut self, rate: i32, delay: i32) {
        self.pace = u32::try_from(rate)
            .ok()
            .filter(|rate| *rate > 0)
            .map(|rate| Pace {
                begins_after: Duration::from_millis(u64::try_from(delay).unwrap_or_default()),
                every: Duration::from_secs(1) / rate.min(MOST_A_SECOND),
            });
        self.repeating = self.repeating.take().filter(|_| self.pace.is_some());
    }

    pub fn press(&mut self, code: u32, press: Press, events: &mut Vec<Event>) {
        if press == Press::Released {
            self.repeating = self.repeating.take().filter(|held| held.code != code);

            return;
        }

        self.write(code, events);

        let repeats = self
            .layout
            .as_ref()
            .is_some_and(|layout| layout.repeats(Keycode::from_evdev(code)));

        if let (true, Some(pace)) = (repeats, self.pace) {
            self.repeating = Some(Repeating {
                code,
                next: Instant::now() + pace.begins_after,
            });
        }
    }

    fn write(&mut self, code: u32, events: &mut Vec<Event>) {
        let modifiers = self.modifiers();

        if modifiers.control || modifiers.alt || modifiers.logo {
            return;
        }

        let Some(layout) = &self.layout else {
            return;
        };

        for symbol in layout.lookup(self.held.group, self.held.mods, Keycode::from_evdev(code)) {
            let symbol = symbol.keysym();
            let made = match &mut self.composer {
                Some(composer) => composer.made_of(symbol),
                None => Some(symbol.char().into_iter().collect()),
            };

            events.extend(
                made.into_iter()
                    .flatten()
                    .filter(|what| !what.is_control())
                    .map(|what| Event::Typed { what }),
            );
        }
    }

    pub fn repeat(&mut self, now: Instant, events: &mut Vec<Event>) {
        let Some(pace) = self.pace else {
            return;
        };

        for _ in 0..MOST_REPEATS_AT_ONCE {
            let Some(held) = self.repeating.as_mut().filter(|held| held.next <= now) else {
                return;
            };
            let code = held.code;

            held.next += pace.every;
            events.push(Event::KeyRepeated { key: key_at(code) });
            self.write(code, events);
        }

        if let Some(held) = &mut self.repeating {
            held.next = held.next.max(now);
        }
    }

    pub fn repeats_at(&self) -> Option<Instant> {
        self.repeating.as_ref().map(|held| held.next)
    }

    pub fn let_go(&mut self) {
        self.repeating = None;
        self.modify([0; 3], self.held.group_locked.0);

        if let Some(composer) = &mut self.composer {
            composer.composing = composer.table.create_state();
        }
    }

    fn symbol_of(&self, code: u32, held: ModifierMask) -> Option<Keysym> {
        self.layout
            .as_ref()?
            .lookup(self.held.group, held, Keycode::from_evdev(code))
            .into_iter()
            .next()
            .map(|symbol| symbol.keysym())
    }

    pub fn typed_by(&self, code: u32) -> Option<char> {
        self.symbol_of(code, ModifierMask::NONE)?.char()
    }

    fn writes(&self, code: u32) -> Option<Writes> {
        let symbol = self.symbol_of(code, ModifierMask::NONE)?;
        let alone = symbol.char().or_else(|| {
            self.composer
                .as_ref()
                .and_then(|composer| composer.made_by_striking_twice(symbol))
        })?;

        Some(Writes {
            alone,
            with_shift: self
                .symbol_of(code, ModifierMask::SHIFT)
                .and_then(Keysym::char),
        })
    }

    fn caps_of_the_layout(&self) -> Caps {
        Caps::of_a_board_that(|key| self.writes(code_of(key)?))
    }

    pub const fn caps(&self) -> &Caps {
        &self.caps
    }
}

#[cfg(test)]
pub mod tests;
