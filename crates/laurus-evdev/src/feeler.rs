use std::{
    collections::BTreeMap,
    f32::consts::PI,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, SyncSender, TryRecvError, sync_channel},
    },
    thread::Builder,
    time::{Duration, SystemTime},
};

use evdev::{
    AbsoluteAxisCode as Axis, Device, EventType, InputEvent, MiscCode, SynchronizationCode,
};
use laurus_platform::Motion;
use rustix::event::{PollFd, PollFlags, Timespec, poll};

use crate::patient::tried_for_a_while;

const FEELS_A_PAD: &str = "laurus-motion";
const NINTENDO: u16 = 0x057e;
const DRIVER_OF_NINTENDOS: &str = "nintendo";
const LOOKS_UP_EVERY: Timespec = Timespec {
    tv_sec: 0,
    tv_nsec: 100_000_000,
};
const MOST_UNREAD: usize = 1024;
const A_DEGREE: f32 = PI / 180.0;
const AXES: [Axis; 6] = [
    Axis::ABS_X,
    Axis::ABS_Y,
    Axis::ABS_Z,
    Axis::ABS_RX,
    Axis::ABS_RY,
    Axis::ABS_RZ,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lies {
    AlongTheSeam,
    AsNintendosDo,
}

enum Heard {
    Moved(Motion),
    Ended(io::Error),
}

#[derive(Debug)]
pub struct Sensing {
    lies: Lies,
    units: [f32; 6],
    values: [i32; 6],
    stamp: Option<u32>,
    stamped_last: Option<u32>,
    heard_last: Option<SystemTime>,
}

pub struct Feeler {
    heard: Receiver<Heard>,
    is_let_go: Arc<AtomicBool>,
}

impl Lies {
    pub fn of(vendor: u16, driver: &str) -> Self {
        if vendor == NINTENDO || driver == DRIVER_OF_NINTENDOS {
            Self::AsNintendosDo
        } else {
            Self::AlongTheSeam
        }
    }

    const fn right_up_back(self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        match self {
            Self::AlongTheSeam => [x, y, z],
            Self::AsNintendosDo => [-y, z, -x],
        }
    }
}

impl Sensing {
    pub fn of(lies: Lies, axes: &BTreeMap<u16, (i32, i32)>) -> io::Result<Self> {
        let told = AXES.map(|axis| axes.get(&axis.0).copied().unwrap_or_default());
        let units = told.map(|(in_one, _)| if in_one > 0 { 1.0 / in_one as f32 } else { 0.0 });

        if units[3..].contains(&0.0) {
            return Err(ErrorKind::Unsupported.into());
        }

        Ok(Self {
            lies,
            units,
            values: told.map(|(_, value)| value),
            stamp: None,
            stamped_last: None,
            heard_last: None,
        })
    }

    pub fn hears(&mut self, event: InputEvent) -> Option<Motion> {
        match event.event_type() {
            EventType::ABSOLUTE => {
                if let Some(at) = AXES.iter().position(|axis| axis.0 == event.code()) {
                    self.values[at] = event.value();
                }

                None
            }

            EventType::MISC if event.code() == MiscCode::MSC_TIMESTAMP.0 => {
                self.stamp = Some(event.value().cast_unsigned());

                None
            }

            EventType::SYNCHRONIZATION if event.code() == SynchronizationCode::SYN_REPORT.0 => {
                Some(self.told(event.timestamp()))
            }

            _ => None,
        }
    }

    fn told(&mut self, at: SystemTime) -> Motion {
        let [x, y, z, about_x, about_y, about_z] = {
            let mut told = [0.0; 6];

            for ((told, value), unit) in told.iter_mut().zip(self.values).zip(self.units) {
                *told = value as f32 * unit;
            }

            told
        };
        let lasts = self.since_the_last(at).min(Motion::LONGEST);

        Motion {
            radians_a_second: self
                .lies
                .right_up_back([about_x, about_y, about_z].map(|degrees| degrees * A_DEGREE)),
            gravity: self.lies.right_up_back([x, y, z]).map(|pushed| -pushed),
            lasts,
        }
    }

    fn since_the_last(&mut self, at: SystemTime) -> Duration {
        let stamp = self.stamp.take();
        let stamped_last = self.stamped_last;
        let heard_last = self.heard_last.replace(at);

        self.stamped_last = stamp;

        if let (Some(stamp), Some(last)) = (stamp, stamped_last) {
            Duration::from_micros(stamp.wrapping_sub(last).into())
        } else {
            heard_last
                .and_then(|last| at.duration_since(last).ok())
                .unwrap_or_default()
        }
    }
}

fn feels(
    path: &Path,
    lies: Lies,
    tells: &SyncSender<Heard>,
    is_let_go: &AtomicBool,
) -> io::Result<()> {
    let mut device = tried_for_a_while(is_let_go, || Device::open(path))?;

    device.set_nonblocking(true)?;

    let axes = device
        .get_absinfo()?
        .map(|(axis, about)| (axis.0, (about.resolution(), about.value())))
        .collect();
    let mut sensing = Sensing::of(lies, &axes)?;

    while !is_let_go.load(Ordering::Relaxed) {
        match poll(
            &mut [PollFd::new(&device, PollFlags::IN)],
            Some(&LOOKS_UP_EVERY),
        ) {
            Ok(0) | Err(rustix::io::Errno::INTR) => continue,
            Ok(_) => {}
            Err(error) => return Err(error.into()),
        }

        match device.fetch_events() {
            Ok(events) => {
                for motion in events.filter_map(|event| sensing.hears(event)) {
                    tells.try_send(Heard::Moved(motion)).ok();
                }
            }

            Err(error)
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => {}

            Err(error) => return Err(error),
        }
    }

    Ok(())
}

impl Feeler {
    pub fn of(path: PathBuf, lies: Lies) -> io::Result<Self> {
        let (tells, heard) = sync_channel(MOST_UNREAD);
        let is_let_go = Arc::new(AtomicBool::new(false));
        let is_done_with = Arc::clone(&is_let_go);

        let feeling = move || {
            if let Err(error) = feels(&path, lies, &tells, &is_done_with) {
                tells.send(Heard::Ended(error)).ok();
            }
        };

        Builder::new().name(FEELS_A_PAD.to_owned()).spawn(feeling)?;

        Ok(Self { heard, is_let_go })
    }

    pub fn tells(&self, mut moved: impl FnMut(Motion)) -> io::Result<()> {
        loop {
            match self.heard.try_recv() {
                Ok(Heard::Moved(motion)) => moved(motion),
                Ok(Heard::Ended(error)) => return Err(error),
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => return Ok(()),
            }
        }
    }
}

impl Drop for Feeler {
    fn drop(&mut self) {
        self.is_let_go.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests;
