use std::{
    collections::BTreeMap,
    error,
    ffi::OsString,
    fs,
    io::{self, ErrorKind},
    mem,
    ops::RangeInclusive,
    os::unix::fs::DirEntryExt as _,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use evdev::{Device, EventType, FFEffectCode, KeyCode};
use laurus_platform::{Event, Gamepads, PadModel, Rumble, WiredPad, Wiring, Wirings};

use crate::{
    layout::{Layout, Maker, Reach},
    shaker::Shaker,
    state::State,
    wires::Wires,
};

const DEVICES: &str = "/dev/input";
const DESCRIBED: &str = "/sys/class/input";
const AN_EVENT_DEVICE: &str = "event";
const LOOKS_FOR_PADS_EVERY: Duration = Duration::from_secs(1);
const MOST_TRIES: u32 = 10;
const MOST_READS_A_FRAME: usize = 16;
const OF_A_JOYSTICK: RangeInclusive<u16> = KeyCode::BTN_TRIGGER.0..=KeyCode::BTN_DEAD.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Plugged(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Pad,
    Joystick,
}

enum Laid {
    Known(Layout),
    Wired(Wires),
}

struct Pad {
    device: Device,
    laid: Laid,
    about: WiredPad,
    rumbles: bool,
    shaker: Option<Shaker>,
    is_played_with: bool,
}

#[derive(Default)]
pub struct Pads {
    pads: BTreeMap<OsString, Pad>,
    states: BTreeMap<OsString, State>,
    passed_over: BTreeMap<OsString, Plugged>,
    tried: BTreeMap<OsString, u32>,
    looked: Option<Instant>,
    said: State,
    wirings: Wirings,
    wired: Vec<WiredPad>,
}

fn has_bit(words: &str, bit: usize) -> bool {
    let a_word = usize::BITS as usize;

    words
        .split_whitespace()
        .rev()
        .nth(bit / a_word)
        .and_then(|word| usize::from_str_radix(word, 16).ok())
        .is_some_and(|word| word >> (bit % a_word) & 1 == 1)
}

fn described(name: &OsString) -> PathBuf {
    Path::new(DESCRIBED).join(name).join("device")
}

fn kind_said_by(keys: &str) -> Option<Kind> {
    if has_bit(keys, KeyCode::BTN_SOUTH.0.into()) {
        Some(Kind::Pad)
    } else if OF_A_JOYSTICK
        .into_iter()
        .any(|key| has_bit(keys, key.into()))
    {
        Some(Kind::Joystick)
    } else {
        None
    }
}

fn kind_of(name: &OsString) -> io::Result<Option<Kind>> {
    fs::read_to_string(described(name).join("capabilities/key")).map(|keys| kind_said_by(&keys))
}

fn driver_of(name: &OsString) -> String {
    fs::read_link(described(name).join("device/driver"))
        .ok()
        .and_then(|driver| {
            driver
                .file_name()
                .map(|driver| driver.to_string_lossy().into_owned())
        })
        .unwrap_or_default()
}

fn there_are() -> BTreeMap<OsString, Plugged> {
    fs::read_dir(DEVICES)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| (entry.file_name(), Plugged(entry.ino())))
        .filter(|(name, _)| name.to_string_lossy().starts_with(AN_EVENT_DEVICE))
        .collect()
}

impl Pad {
    fn open(name: &OsString, kind: Kind, wirings: &Wirings) -> io::Result<(Self, State)> {
        let device = Device::open(Path::new(DEVICES).join(name))?;

        device.set_nonblocking(true)?;

        let called = device.name().unwrap_or_default().to_owned();
        let driver = driver_of(name);
        let leans: BTreeMap<u16, (Reach, i32)> = if device.supported_absolute_axes().is_some() {
            device
                .get_absinfo()?
                .map(|(axis, about)| {
                    let reach = Reach {
                        least: about.minimum(),
                        most: about.maximum(),
                    };

                    (axis.0, (reach, about.value()))
                })
                .collect()
        } else {
            BTreeMap::new()
        };

        let numbers = device.input_id();
        let model = PadModel {
            vendor: numbers.vendor(),
            product: numbers.product(),
            version: numbers.version(),
        };

        let held: Vec<u16> = device.get_key_state()?.iter().map(|code| code.0).collect();

        let wiring = wirings.get(&model).cloned();
        let mut state = State::default();

        let laid = if kind == Kind::Pad && wiring.is_none() {
            let layout = Layout::of(
                Maker {
                    vendor: model.vendor,
                    driver: &driver,
                    name: &called,
                },
                &leans
                    .iter()
                    .map(|(axis, (reach, _))| (*axis, *reach))
                    .collect(),
            );

            for (axis, (_, value)) in &leans {
                layout.lean(*axis, *value, &mut state);
            }

            for code in held {
                layout.press(code, true, &mut state);
            }

            Laid::Known(layout)
        } else {
            let is_named = wiring.is_some();

            tracing::info!(name = called, %model, is_named, "a pad's buttons are a person's to name");

            Laid::Wired(Wires::of(model, wiring.unwrap_or_default(), &leans, held))
        };
        let rumbles = device
            .supported_ff()
            .is_some_and(|effects| effects.contains(FFEffectCode::FF_RUMBLE));

        tracing::info!(name = called, driver, rumbles, "a pad is there");

        Ok((
            Self {
                device,
                laid,
                about: WiredPad {
                    model,
                    name: called,
                },
                rumbles,
                shaker: None,
                is_played_with: false,
            },
            state,
        ))
    }

    fn reads(&mut self, mut state: State, wired: &mut Vec<Event>) -> io::Result<Vec<State>> {
        let mut states = Vec::new();

        for _ in 0..MOST_READS_A_FRAME {
            let events = match self.device.fetch_events() {
                Ok(events) => events,
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            };

            for event in events {
                let (code, value) = (event.code(), event.value());

                match (event.event_type(), &mut self.laid) {
                    (EventType::KEY, Laid::Known(layout)) => {
                        layout.press(code, value != 0, &mut state);
                    }

                    (EventType::ABSOLUTE, Laid::Known(layout)) => {
                        layout.lean(code, value, &mut state);
                    }

                    (EventType::KEY, Laid::Wired(wires)) => {
                        wires.press(code, value != 0, wired);
                        state = wires.state();
                    }

                    (EventType::ABSOLUTE, Laid::Wired(wires)) => {
                        wires.lean(code, value, wired);
                        state = wires.state();
                    }

                    _ => continue,
                }

                states.push(state.clone());
            }
        }

        Ok(states)
    }

    fn rumble(&mut self, name: &OsString, rumble: Rumble) {
        if rumble.is_nothing() {
            if let Some(shaker) = &self.shaker {
                shaker.shake(rumble);
            }

            return;
        }

        if !self.rumbles || !self.is_played_with {
            return;
        }

        if self.shaker.is_none() {
            match Shaker::of(Path::new(DEVICES).join(name)) {
                Ok(shaker) => self.shaker = Some(shaker),

                Err(error) => {
                    self.rumbles = false;
                    tracing::warn!(
                        error = &error as &dyn error::Error,
                        "no pad can be made to rumble"
                    );
                }
            }
        }

        if let Some(shaker) = &self.shaker {
            shaker.shake(rumble);
        }
    }
}

impl Pads {
    fn looks_for_pads(&mut self) -> bool {
        let is_soon = self
            .looked
            .is_some_and(|looked| looked.elapsed() < LOOKS_FOR_PADS_EVERY);

        if is_soon {
            return false;
        }

        self.looked = Some(Instant::now());

        let there_are = there_are();

        self.passed_over
            .retain(|name, plugged| there_are.get(name) == Some(plugged));
        self.tried.retain(|name, _| there_are.contains_key(name));

        for (name, plugged) in there_are {
            if self.pads.contains_key(&name) || self.passed_over.contains_key(&name) {
                continue;
            }

            let kind = match kind_of(&name) {
                Ok(Some(kind)) => kind,

                Ok(None) => {
                    self.passed_over.insert(name, plugged);

                    continue;
                }

                Err(_) => continue,
            };

            match Pad::open(&name, kind, &self.wirings) {
                Ok((pad, state)) => {
                    self.tried.remove(&name);
                    self.states.insert(name.clone(), state);
                    self.pads.insert(name, pad);
                }

                Err(error) => self.was_not_opened(name, plugged, &error),
            }
        }

        true
    }

    fn was_not_opened(&mut self, name: OsString, plugged: Plugged, error: &io::Error) {
        let tries = self.tried.entry(name.clone()).or_default();

        *tries += 1;

        if *tries >= MOST_TRIES {
            tracing::warn!(
                error = error as &dyn error::Error,
                device = %name.to_string_lossy(),
                "a pad cannot be read"
            );
            self.tried.remove(&name);
            self.passed_over.insert(name, plugged);
        }
    }

    fn says_which_are_wired(&mut self) {
        let wired = self
            .pads
            .values()
            .filter(|pad| matches!(pad.laid, Laid::Wired(_)))
            .map(|pad| &pad.about);
        let mut each_once: Vec<WiredPad> = Vec::new();

        for pad in wired {
            if !each_once.iter().any(|other| other.model == pad.model) {
                each_once.push(pad.clone());
            }
        }

        self.wired = each_once;
    }
}

impl Gamepads for Pads {
    fn pump(&mut self, is_listened_to: bool, events: &mut Vec<Event>) {
        let has_looked = self.looks_for_pads();
        let mut gone = Vec::new();

        for (name, pad) in &mut self.pads {
            let state = self.states.get(name).cloned().unwrap_or_default();

            let mut wired = Vec::new();

            match pad.reads(state, &mut wired) {
                Ok(states) => {
                    if is_listened_to {
                        pad.is_played_with |= states.iter().any(State::is_played_with);
                        events.append(&mut wired);
                    }

                    for state in states {
                        self.states.insert(name.clone(), state);

                        if is_listened_to {
                            says(&self.states, &mut self.said, events);
                        }
                    }
                }

                Err(error) => {
                    tracing::info!(
                        error = &error as &dyn error::Error,
                        device = %name.to_string_lossy(),
                        "a pad is gone"
                    );
                    gone.push(name.clone());
                }
            }
        }

        if has_looked || !gone.is_empty() {
            self.pads.retain(|name, _| !gone.contains(name));
            self.states.retain(|name, _| !gone.contains(name));
            self.says_which_are_wired();
        }

        if is_listened_to {
            says(&self.states, &mut self.said, events);
        } else {
            self.said = State::default();
        }
    }

    fn are_put_down(&mut self) {
        for pad in self.pads.values_mut() {
            pad.is_played_with = false;
        }
    }

    fn rumble(&mut self, rumble: Rumble) {
        for (name, pad) in &mut self.pads {
            pad.rumble(name, rumble);
        }
    }

    fn wired(&self) -> &[WiredPad] {
        &self.wired
    }

    fn are_wired_as(&mut self, wirings: Wirings) {
        let before = mem::replace(&mut self.wirings, wirings);

        let of = |wirings: &Wirings, pad: &Pad| -> Option<Wiring> {
            wirings.get(&pad.about.model).cloned()
        };

        self.pads
            .retain(|_, pad| of(&before, pad) == of(&self.wirings, pad));
        self.states.retain(|name, _| self.pads.contains_key(name));
        self.looked = None;
    }
}

fn says(states: &BTreeMap<OsString, State>, said: &mut State, events: &mut Vec<Event>) {
    let all = State::of_all(states.values());

    all.says_since(said, events);
    *said = all;
}

#[cfg(test)]
mod tests {
    use laurus_platform::Gamepads as _;

    use super::{Kind, Pads, has_bit, kind_said_by};

    #[test]
    fn a_key_is_found_among_the_words_the_kernel_writes() {
        let of_a_pad = "7cdb000000000000 0 0 0 0";
        let of_a_mouse = "1f0000 0 0 0 0";

        assert!(has_bit(of_a_pad, 0x130));
        assert!(!has_bit(of_a_pad, 0x132));
        assert!(!has_bit(of_a_mouse, 0x130));
        assert!(has_bit(of_a_mouse, 0x110));
        assert!(!has_bit("", 0x130));
        assert!(!has_bit("this is text", 0x130));
    }

    #[test]
    fn what_has_a_joysticks_buttons_and_no_gamepads_is_one_to_ask_about() {
        assert_eq!(kind_said_by("7cdb000000000000 0 0 0 0"), Some(Kind::Pad));
        assert_eq!(kind_said_by("fff00000000 0 0 0 0"), Some(Kind::Joystick));
        assert_eq!(
            kind_said_by("7fff0fff00000000 0 0 0 0"),
            Some(Kind::Pad),
            "a pad the kernel knows is never asked about"
        );
        assert_eq!(kind_said_by("1f0000 0 0 0 0"), None);
        assert_eq!(
            kind_said_by("2a000000000 0 0 1000002000007 ff9f387ad94157ff 0 0"),
            None
        );
    }

    #[test]
    fn looking_for_pads_where_there_may_be_none_is_no_failure() {
        let mut pads = Pads::default();
        let mut events = Vec::new();

        pads.pump(false, &mut events);
        pads.pump(false, &mut events);

        assert_eq!(events, []);
    }
}
