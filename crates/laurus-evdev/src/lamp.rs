use std::{
    fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, TryRecvError, channel},
    },
    thread::{Builder, JoinHandle},
};

use laurus_platform::PadLight;

use crate::patient::tried_for_a_while;

const LIGHTS_A_PAD: &str = "laurus-light";
const LAMPS: &str = "leds";
const BRIGHTNESS: &str = "brightness";
const MOST: &str = "max_brightness";
const PARTS: &str = "multi_index";
const PARTS_LIT: &str = "multi_intensity";
const COLOURS: [&str; 3] = ["red", "green", "blue"];
const WHOLE: &str = "global";
const NAMED_AFTER: char = ':';

#[derive(Clone, Debug, PartialEq, Eq)]
struct Written {
    file: PathBuf,
    says: String,
}

#[derive(Debug, PartialEq, Eq)]
enum Bulb {
    InOne {
        lamp: PathBuf,
        order: Vec<Option<usize>>,
        most: u32,
    },
    Apart {
        colours: [(PathBuf, u32); 3],
        whole: Option<(PathBuf, u32)>,
    },
}

pub struct Lamp {
    tells: Option<Sender<Option<PadLight>>>,
    ended: Receiver<io::Error>,
    is_let_go: Arc<AtomicBool>,
    lights: Option<JoinHandle<()>>,
}

pub fn order_of(parts: &str) -> Option<Vec<Option<usize>>> {
    let order: Vec<Option<usize>> = parts
        .split_whitespace()
        .map(|part| COLOURS.iter().position(|colour| *colour == part))
        .collect();

    (0..COLOURS.len())
        .all(|colour| order.contains(&Some(colour)))
        .then_some(order)
}

pub fn most_of(says: &str) -> u32 {
    says.trim().parse().unwrap_or_default()
}

pub fn share_of(part: u8, most: u32) -> u32 {
    let whole = u64::from(u8::MAX);

    ((u64::from(part) * u64::from(most) + whole / 2) / whole) as u32
}

fn most_in(lamp: &Path) -> u32 {
    fs::read_to_string(lamp.join(MOST))
        .map(|says| most_of(&says))
        .unwrap_or_default()
}

fn is_there_to_change(is: &Written) -> bool {
    fs::read_to_string(&is.file).map_or(true, |says| says.trim() != is.says)
}

impl Bulb {
    fn among(lamps: &Path) -> io::Result<Self> {
        let mut there: Vec<PathBuf> = fs::read_dir(lamps)?
            .flatten()
            .map(|entry| entry.path())
            .collect();

        there.sort();

        let in_one = there.iter().find_map(|lamp| {
            let order = order_of(&fs::read_to_string(lamp.join(PARTS)).ok()?)?;

            Some(Self::InOne {
                lamp: lamp.clone(),
                order,
                most: most_in(lamp),
            })
        });
        let called = |colour: &str| {
            there
                .iter()
                .find(|lamp| {
                    lamp.file_name()
                        .and_then(|name| name.to_str()?.rsplit(NAMED_AFTER).next())
                        == Some(colour)
                })
                .map(|lamp| (lamp.clone(), most_in(lamp)))
        };

        in_one
            .or_else(|| {
                let [red, green, blue] = COLOURS.map(called);

                Some(Self::Apart {
                    colours: [red?, green?, blue?],
                    whole: called(WHOLE),
                })
            })
            .ok_or_else(|| ErrorKind::NotFound.into())
    }

    fn lit(&self, light: PadLight) -> Vec<Written> {
        let light = light.red_green_blue();

        match self {
            Self::InOne { lamp, order, most } => {
                let parts: Vec<String> = order
                    .iter()
                    .map(|colour| {
                        colour
                            .map_or(0, |colour| share_of(light[colour], *most))
                            .to_string()
                    })
                    .collect();

                vec![
                    Written {
                        file: lamp.join(PARTS_LIT),
                        says: parts.join(" "),
                    },
                    Written {
                        file: lamp.join(BRIGHTNESS),
                        says: most.to_string(),
                    },
                ]
            }

            Self::Apart { colours, whole } => colours
                .iter()
                .zip(light)
                .map(|((lamp, most), part)| Written {
                    file: lamp.join(BRIGHTNESS),
                    says: share_of(part, *most).to_string(),
                })
                .chain(whole.iter().map(|(lamp, most)| Written {
                    file: lamp.join(BRIGHTNESS),
                    says: most.to_string(),
                }))
                .collect(),
        }
    }

    fn as_it_is(&self) -> io::Result<Vec<Written>> {
        self.lit(PadLight::of([0.0; 3]))
            .into_iter()
            .map(|is| {
                let says = fs::read_to_string(&is.file)?.trim().to_owned();

                Ok(Written { says, ..is })
            })
            .collect()
    }
}

fn writes(all: &[Written]) -> io::Result<()> {
    all.iter()
        .filter(|is| is_there_to_change(is))
        .try_for_each(|is| fs::write(&is.file, &is.says))
}

fn lights(
    lamps: &Path,
    told: &Receiver<Option<PadLight>>,
    is_let_go: &AtomicBool,
) -> io::Result<()> {
    let bulb = tried_for_a_while(is_let_go, || Bulb::among(lamps))?;
    let as_found = bulb.as_it_is()?;
    let mut shines = None;

    let shows = |light: Option<PadLight>| match light {
        Some(light) => writes(&bulb.lit(light)),
        None => writes(&as_found),
    };

    while let Ok(first) = told.recv() {
        let mut light = first;

        let is_over = loop {
            match told.try_recv() {
                Ok(newer) => light = newer,
                Err(TryRecvError::Empty) => break false,
                Err(TryRecvError::Disconnected) => break true,
            }
        };

        if is_over {
            break;
        }

        if light != shines {
            tried_for_a_while(is_let_go, || shows(light))?;
            shines = light;
        }
    }

    if shines.is_some() {
        shows(None)?;
    }

    Ok(())
}

impl Lamp {
    pub fn of(parent: &Path) -> io::Result<Self> {
        let lamps = parent.join(LAMPS);
        let (tells, told) = channel();
        let (ends, ended) = channel();
        let is_let_go = Arc::new(AtomicBool::new(false));
        let is_done_with = Arc::clone(&is_let_go);

        let lighting = move || {
            if let Err(error) = lights(&lamps, &told, &is_done_with) {
                ends.send(error).ok();
            }
        };

        let lights = Builder::new()
            .name(LIGHTS_A_PAD.to_owned())
            .spawn(lighting)?;

        Ok(Self {
            tells: Some(tells),
            ended,
            is_let_go,
            lights: Some(lights),
        })
    }

    pub fn shines(&self, light: Option<PadLight>) {
        if let Some(tells) = &self.tells {
            tells.send(light).ok();
        }
    }

    pub fn gives_the_light_back(mut self) {
        let lights = self.lights.take();

        drop(self);

        if let Some(lights) = lights {
            lights.join().ok();
        }
    }

    pub fn why_it_ended(&self) -> Option<io::Error> {
        self.ended.try_recv().ok()
    }
}

impl Drop for Lamp {
    fn drop(&mut self) {
        self.is_let_go.store(true, Ordering::Relaxed);
        self.tells = None;
    }
}

#[cfg(test)]
mod tests;
