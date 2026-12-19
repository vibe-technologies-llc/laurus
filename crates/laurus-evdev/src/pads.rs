use std::{
    collections::{BTreeMap, BTreeSet},
    error,
    ffi::OsString,
    fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use evdev::{Device, EventType, KeyCode};
use laurus_platform::Event;

use crate::{
    layout::{Layout, Maker, Reach},
    state::State,
};

const DEVICES: &str = "/dev/input";
const DESCRIBED: &str = "/sys/class/input";
const AN_EVENT_DEVICE: &str = "event";
const LOOKS_FOR_PADS_EVERY: Duration = Duration::from_secs(1);
const MOST_TRIES: u32 = 10;
const MOST_READS_A_FRAME: usize = 16;

struct Pad {
    device: Device,
    layout: Layout,
}

#[derive(Default)]
pub struct Pads {
    pads: BTreeMap<OsString, Pad>,
    states: BTreeMap<OsString, State>,
    passed_over: BTreeSet<OsString>,
    tried: BTreeMap<OsString, u32>,
    looked: Option<Instant>,
    said: State,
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

fn is_a_pad(name: &OsString) -> bool {
    fs::read_to_string(described(name).join("capabilities/key"))
        .is_ok_and(|keys| has_bit(&keys, KeyCode::BTN_SOUTH.0.into()))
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

fn there_are() -> BTreeSet<OsString> {
    fs::read_dir(DEVICES)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok().map(|entry| entry.file_name()))
        .filter(|name| name.to_string_lossy().starts_with(AN_EVENT_DEVICE))
        .collect()
}

impl Pad {
    fn open(name: &OsString) -> io::Result<(Self, State)> {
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

        let layout = Layout::of(
            Maker {
                vendor: device.input_id().vendor(),
                driver: &driver,
                name: &called,
            },
            &leans
                .iter()
                .map(|(axis, (reach, _))| (*axis, *reach))
                .collect(),
        );
        let mut state = State::default();

        for (axis, (_, value)) in &leans {
            layout.lean(*axis, *value, &mut state);
        }

        for code in device.get_key_state()?.iter() {
            layout.press(code.0, true, &mut state);
        }

        tracing::info!(name = called, driver, "a pad is there");

        Ok((Self { device, layout }, state))
    }

    fn reads(&mut self, mut state: State) -> io::Result<Vec<State>> {
        let mut states = Vec::new();

        for _ in 0..MOST_READS_A_FRAME {
            let events = match self.device.fetch_events() {
                Ok(events) => events,
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            };

            for event in events {
                match event.event_type() {
                    EventType::KEY => {
                        self.layout
                            .press(event.code(), event.value() != 0, &mut state);
                    }

                    EventType::ABSOLUTE => {
                        self.layout.lean(event.code(), event.value(), &mut state);
                    }

                    _ => continue,
                }

                states.push(state.clone());
            }
        }

        Ok(states)
    }
}

impl Pads {
    fn looks_for_pads(&mut self) {
        let is_soon = self
            .looked
            .is_some_and(|looked| looked.elapsed() < LOOKS_FOR_PADS_EVERY);

        if is_soon {
            return;
        }

        self.looked = Some(Instant::now());

        let there_are = there_are();

        self.passed_over.retain(|name| there_are.contains(name));
        self.tried.retain(|name, _| there_are.contains(name));

        for name in there_are {
            if self.pads.contains_key(&name) || self.passed_over.contains(&name) {
                continue;
            }

            if !is_a_pad(&name) {
                self.passed_over.insert(name);

                continue;
            }

            match Pad::open(&name) {
                Ok((pad, state)) => {
                    self.tried.remove(&name);
                    self.states.insert(name.clone(), state);
                    self.pads.insert(name, pad);
                }

                Err(error) => self.was_not_opened(name, &error),
            }
        }
    }

    fn was_not_opened(&mut self, name: OsString, error: &io::Error) {
        let tries = self.tried.entry(name.clone()).or_default();

        *tries += 1;

        if *tries >= MOST_TRIES {
            tracing::warn!(
                error = error as &dyn error::Error,
                device = %name.to_string_lossy(),
                "a pad cannot be read"
            );
            self.tried.remove(&name);
            self.passed_over.insert(name);
        }
    }

    pub fn pump(&mut self, is_listened_to: bool, events: &mut Vec<Event>) {
        self.looks_for_pads();

        let mut gone = Vec::new();

        for (name, pad) in &mut self.pads {
            let state = self.states.get(name).cloned().unwrap_or_default();

            match pad.reads(state) {
                Ok(states) => {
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

        for name in gone {
            self.pads.remove(&name);
            self.states.remove(&name);
        }

        if is_listened_to {
            says(&self.states, &mut self.said, events);
        } else {
            self.said = State::default();
        }
    }
}

fn says(states: &BTreeMap<OsString, State>, said: &mut State, events: &mut Vec<Event>) {
    let all = State::of_all(states.values());

    all.says_since(said, events);
    *said = all;
}

#[cfg(test)]
mod tests {
    use super::{Pads, has_bit};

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
    fn looking_for_pads_where_there_may_be_none_is_no_failure() {
        let mut pads = Pads::default();
        let mut events = Vec::new();

        pads.pump(false, &mut events);
        pads.pump(false, &mut events);

        assert_eq!(events, []);
    }
}
