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
use laurus_platform::{
    Event, Gamepads, MOST_PADS, PadId, PadLight, PadModel, PadState, Rumble, WiredPad, Wiring,
    Wirings,
};

use crate::{
    feeler::{Feeler, Lies},
    kin::{Kin, has_bit, is_of_motion},
    lamp::Lamp,
    layout::{Layout, Maker, Reach},
    numbers::{KnownBy, Numbers},
    shaker::Shaker,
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
    Known(Layout, Wires),
    Wired(Wires),
}

struct Nodes {
    devices: PathBuf,
    described: PathBuf,
}

struct Pad {
    id: PadId,
    node: PathBuf,
    device: Device,
    laid: Laid,
    state: PadState,
    about: WiredPad,
    rumbles: bool,
    shaker: Option<Shaker>,
    kin: Kin,
    lies: Lies,
    feeler: Option<Feeler>,
    may_be_lit: bool,
    lamp: Option<Lamp>,
}

#[derive(Default)]
struct Refused {
    motion: bool,
    light: bool,
}

#[derive(Default)]
pub struct Pads {
    nodes: Nodes,
    pads: BTreeMap<OsString, Pad>,
    passed_over: BTreeMap<OsString, Plugged>,
    tried: BTreeMap<OsString, u32>,
    looked: Option<Instant>,
    numbers: Numbers,
    said: BTreeMap<PadId, PadState>,
    there: Vec<PadId>,
    wirings: Wirings,
    wired: Vec<WiredPad>,
    motions: BTreeMap<OsString, Kin>,
    wants_motion: bool,
    lights: BTreeMap<PadId, PadLight>,
    refused: Refused,
}

impl Default for Nodes {
    fn default() -> Self {
        Self {
            devices: DEVICES.into(),
            described: DESCRIBED.into(),
        }
    }
}

impl Nodes {
    fn device(&self, name: &OsString) -> PathBuf {
        self.devices.join(name)
    }

    fn described(&self, name: &OsString) -> PathBuf {
        self.described.join(name).join("device")
    }

    fn there_are(&self) -> BTreeMap<OsString, Plugged> {
        fs::read_dir(&self.devices)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| (entry.file_name(), Plugged(entry.ino())))
            .filter(|(name, _)| name.to_string_lossy().starts_with(AN_EVENT_DEVICE))
            .collect()
    }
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

fn kind_of(described: &Path) -> io::Result<Option<Kind>> {
    fs::read_to_string(described.join("capabilities/key")).map(|keys| kind_said_by(&keys))
}

fn driver_of(described: &Path) -> String {
    fs::read_link(described.join("device/driver"))
        .ok()
        .and_then(|driver| {
            driver
                .file_name()
                .map(|driver| driver.to_string_lossy().into_owned())
        })
        .unwrap_or_default()
}

impl Pad {
    fn open(
        (node, described): (PathBuf, &Path),
        kind: Kind,
        wirings: &Wirings,
        numbered: impl FnOnce(&KnownBy) -> PadId,
    ) -> io::Result<Self> {
        let device = Device::open(&node)?;

        device.set_nonblocking(true)?;

        let called = device.name().unwrap_or_default().to_owned();
        let driver = driver_of(described);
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

        let id = numbered(&KnownBy::of(
            model,
            device.unique_name(),
            device.physical_path(),
        ));
        let wiring = wirings.get(&model).cloned();
        let is_known = kind == Kind::Pad;
        let mut state = PadState::default();

        let laid = if is_known && wiring.is_none() {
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

            for code in &held {
                layout.press(*code, true, &mut state);
            }

            Laid::Known(layout, Wires::of((id, model), Wiring::new(), &leans, held))
        } else {
            let is_named = wiring.is_some();

            tracing::info!(name = called, %model, is_named, "a pad's buttons are a person's to name");

            Laid::Wired(Wires::of(
                (id, model),
                wiring.unwrap_or_default(),
                &leans,
                held,
            ))
        };
        let rumbles = device
            .supported_ff()
            .is_some_and(|effects| effects.contains(FFEffectCode::FF_RUMBLE));

        tracing::info!(name = called, driver, rumbles, "a pad is there");

        Ok(Self {
            id,
            node,
            device,
            laid,
            state,
            about: WiredPad {
                model,
                name: called,
                is_known,
            },
            rumbles,
            shaker: None,
            kin: Kin::of(described),
            lies: Lies::of(model.vendor, &driver),
            feeler: None,
            may_be_lit: true,
            lamp: None,
        })
    }

    fn says_since(&self, said: &mut PadState, events: &mut Vec<Event>) {
        self.state.says_since(said, self.id, events);
        said.clone_from(&self.state);
    }

    fn reads(&mut self, said: &mut PadState, events: &mut Vec<Event>) -> io::Result<()> {
        self.says_since(said, events);

        for _ in 0..MOST_READS_A_FRAME {
            let read: Vec<_> = match self.device.fetch_events() {
                Ok(read) => read.collect(),
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            };

            for event in read {
                let (code, value) = (event.code(), event.value());

                match (event.event_type(), &mut self.laid) {
                    (EventType::KEY, Laid::Known(layout, wires)) => {
                        layout.press(code, value != 0, &mut self.state);
                        wires.press(code, value != 0, events);
                    }

                    (EventType::ABSOLUTE, Laid::Known(layout, wires)) => {
                        layout.lean(code, value, &mut self.state);
                        wires.lean(code, value, events);
                    }

                    (EventType::KEY, Laid::Wired(wires)) => {
                        wires.press(code, value != 0, events);
                        self.state = wires.state();
                    }

                    (EventType::ABSOLUTE, Laid::Wired(wires)) => {
                        wires.lean(code, value, events);
                        self.state = wires.state();
                    }

                    _ => continue,
                }

                self.says_since(said, events);
            }
        }

        Ok(())
    }

    fn rumble(&mut self, rumble: Rumble) {
        if rumble.is_nothing() {
            if let Some(shaker) = &self.shaker {
                shaker.shake(rumble);
            }

            return;
        }

        if !self.rumbles {
            return;
        }

        if self.shaker.is_none() {
            match Shaker::of(self.node.clone()) {
                Ok(shaker) => self.shaker = Some(shaker),

                Err(error) => {
                    self.rumbles = false;
                    tracing::warn!(
                        error = &error as &dyn error::Error,
                        "a pad cannot be made to rumble"
                    );
                }
            }
        }

        if let Some(shaker) = &self.shaker {
            shaker.shake(rumble);
        }
    }
}

impl Refused {
    fn hears(has_been_told: &mut bool, error: &io::Error, what: &'static str) {
        if error.kind() != ErrorKind::PermissionDenied {
            tracing::debug!(error = error as &dyn error::Error, what, "it is done with");
        } else if !*has_been_told {
            *has_been_told = true;
            tracing::warn!(
                error = error as &dyn error::Error,
                what,
                "this person is not let at a part of a pad, and the README says how they are"
            );
        }
    }
}

impl Pad {
    fn feels_its_motion(&mut self, nodes: &Nodes, motions: &BTreeMap<OsString, Kin>) {
        if self.feeler.is_some() {
            return;
        }

        let its_own = motions
            .iter()
            .find(|(_, kin)| kin.is_one_pad_with(&self.kin));

        if let Some((name, _)) = its_own {
            self.feeler = Feeler::of(nodes.device(name), self.lies)
                .inspect_err(|error| {
                    tracing::warn!(
                        error = error as &dyn error::Error,
                        "how a pad is turned cannot be felt"
                    );
                })
                .ok();
        }
    }

    fn says_how_it_moved(&self, events: &mut Vec<Event>) -> io::Result<()> {
        self.feeler.as_ref().map_or(Ok(()), |feeler| {
            feeler.tells(|motion| {
                events.push(Event::PadMoved {
                    pad: self.id,
                    motion,
                });
            })
        })
    }

    fn shines(&mut self, light: Option<PadLight>) {
        if self.lamp.is_none() && self.may_be_lit && light.is_some() {
            self.lamp = self.kin.parent().and_then(|parent| {
                Lamp::of(parent)
                    .inspect_err(|error| {
                        tracing::warn!(error = error as &dyn error::Error, "a pad cannot be lit");
                    })
                    .ok()
            });
            self.may_be_lit = self.lamp.is_some();
        }

        if let Some(lamp) = &self.lamp {
            lamp.shines(light);
        }
    }
}

impl Pads {
    pub fn looked_for_in(devices: PathBuf, described: PathBuf) -> Self {
        let mut pads = Self::default();

        pads.nodes = Nodes { devices, described };
        pads
    }

    fn looks_for_pads(&mut self) -> bool {
        let is_soon = self
            .looked
            .is_some_and(|looked| looked.elapsed() < LOOKS_FOR_PADS_EVERY);

        if is_soon {
            return false;
        }

        self.looked = Some(Instant::now());

        let there_are = self.nodes.there_are();

        self.passed_over
            .retain(|name, plugged| there_are.get(name) == Some(plugged));
        self.tried.retain(|name, _| there_are.contains_key(name));
        self.motions
            .retain(|name, _| self.passed_over.contains_key(name));

        for (name, plugged) in there_are {
            if self.pads.len() >= MOST_PADS {
                break;
            }

            if self.pads.contains_key(&name) || self.passed_over.contains_key(&name) {
                continue;
            }

            let described = self.nodes.described(&name);
            let kind = match kind_of(&described) {
                Ok(Some(kind)) => kind,

                Ok(None) => {
                    if is_of_motion(&described) {
                        self.motions.insert(name.clone(), Kin::of(&described));
                    }

                    self.passed_over.insert(name, plugged);

                    continue;
                }

                Err(_) => continue,
            };

            let there = &self.pads;
            let numbers = &mut self.numbers;
            let is_there = |id| there.values().any(|pad| pad.id == id);

            match Pad::open(
                (self.nodes.device(&name), &described),
                kind,
                &self.wirings,
                |known_by| numbers.number_of(known_by, is_there),
            ) {
                Ok(mut pad) => {
                    self.tried.remove(&name);

                    if let Some(light) = self.lights.get(&pad.id) {
                        pad.shines(Some(*light));
                    }

                    self.pads.insert(name, pad);
                }

                Err(error) => self.was_not_opened(name, plugged, &error),
            }
        }

        if self.wants_motion {
            for pad in self.pads.values_mut() {
                pad.feels_its_motion(&self.nodes, &self.motions);
            }
        }

        true
    }

    fn motion_ended(&mut self, name: &OsString, error: &io::Error) {
        Refused::hears(&mut self.refused.motion, error, "how it is turned");

        if let Some(pad) = self.pads.get_mut(name) {
            pad.feeler = None;

            self.motions.retain(|_, kin| !kin.is_one_pad_with(&pad.kin));
        }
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

    fn says_which_may_be_named(&mut self) {
        let wired = self.pads.values().map(|pad| &pad.about);
        let mut each_once: Vec<WiredPad> = Vec::new();

        for pad in wired {
            if !each_once.iter().any(|other| other.model == pad.model) {
                each_once.push(pad.clone());
            }
        }

        self.wired = each_once;
    }
}

impl Pads {
    fn says_who_came(&mut self, events: &mut Vec<Event>) {
        for pad in self.pads.values() {
            self.said.entry(pad.id).or_insert_with(|| {
                events.push(Event::PadCame { pad: pad.id });

                PadState::default()
            });
        }
    }

    fn says_who_went(&mut self, events: &mut Vec<Event>) {
        self.there = self.pads.values().map(|pad| pad.id).collect();

        self.said.retain(|pad, said| {
            let is_there = self.there.contains(pad);

            if !is_there {
                self.lights.remove(pad);
                PadState::default().says_since(said, *pad, events);
                events.push(Event::PadGone { pad: *pad });
            }

            is_there
        });
    }
}

impl Drop for Pads {
    fn drop(&mut self) {
        for lamp in self.pads.values_mut().filter_map(|pad| pad.lamp.take()) {
            lamp.gives_the_light_back();
        }
    }
}

impl Gamepads for Pads {
    fn pump(&mut self, is_listened_to: bool, events: &mut Vec<Event>) {
        let has_looked = self.looks_for_pads();
        let mut gone = Vec::new();
        let mut felt_no_more = Vec::new();

        self.says_who_came(events);

        for (name, pad) in &mut self.pads {
            let said = self.said.entry(pad.id).or_default();
            let mut unheard = Vec::new();

            let heard = if is_listened_to {
                &mut *events
            } else {
                &mut unheard
            };

            if let Err(error) = pad.reads(said, heard) {
                tracing::info!(
                    error = &error as &dyn error::Error,
                    device = %name.to_string_lossy(),
                    "a pad is gone"
                );
                gone.push(name.clone());
            }

            if let Err(error) = pad.says_how_it_moved(heard) {
                felt_no_more.push((name.clone(), error));
            }

            if let Some(error) = pad.lamp.as_ref().and_then(Lamp::why_it_ended) {
                Refused::hears(&mut self.refused.light, &error, "its light");
                pad.lamp = None;
                pad.may_be_lit = false;
            }

            if !is_listened_to {
                *said = PadState::default();
            }
        }

        for (name, error) in &felt_no_more {
            self.motion_ended(name, error);
        }

        if has_looked || !gone.is_empty() {
            self.pads.retain(|name, _| !gone.contains(name));
            self.says_which_may_be_named();
            self.says_who_went(events);
        }
    }

    fn there(&self) -> &[PadId] {
        &self.there
    }

    fn rumble(&mut self, id: PadId, rumble: Rumble) {
        for pad in self.pads.values_mut().filter(|pad| pad.id == id) {
            pad.rumble(rumble);
        }
    }

    fn feel_motion(&mut self, is_wanted: bool) {
        if mem::replace(&mut self.wants_motion, is_wanted) == is_wanted {
            return;
        }

        if is_wanted {
            self.passed_over.clear();
            self.looked = None;
        } else {
            for pad in self.pads.values_mut() {
                pad.feeler = None;
            }
        }
    }

    fn light(&mut self, id: PadId, light: Option<PadLight>) {
        match light {
            Some(light) => self.lights.insert(id, light),
            None => self.lights.remove(&id),
        };

        for pad in self.pads.values_mut().filter(|pad| pad.id == id) {
            pad.shines(light);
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
        self.looked = None;
    }
}

#[cfg(test)]
mod tests {
    use laurus_platform::{Event, Gamepads as _};

    use super::{Kind, Pads, kind_said_by};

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

        assert!(
            events
                .iter()
                .all(|event| matches!(event, Event::PadCame { .. } | Event::PadGone { .. })),
            "{events:?}"
        );
    }
}
