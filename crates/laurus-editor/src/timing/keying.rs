use laurus_runtime::{Lane, Moment};
use laurus_scene::{Id, Key, Keyed, Keys, Onward, Part, Place, Written};

use super::{KEYS, SETS_A_KEY, exact, found};
use crate::{
    document::{Document, Hand, Stood, tidied},
    handles::Grip,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Side {
    At,
    Bearing,
    Pitch,
    Roll,
    Scale,
}

#[derive(Clone, Debug)]
struct Led {
    side: Side,
    lane: Id,
    written: Written,
    keys: Keys,
}

#[derive(Clone, Debug)]
struct Thing {
    id: Id,
    written: Written,
    said: Place,
    base: Place,
    was: Place,
    led: Vec<Led>,
}

#[derive(Clone, Debug)]
pub struct Keying {
    deed: &'static str,
    at: f64,
    things: Vec<Thing>,
}

fn shortest(number: f32) -> Keyed {
    if number == 0.0 {
        return Keyed::Number(0.0);
    }

    let digits_before_the_point = number.abs().log10().floor() as i32 + 1;
    let step = 10.0_f64.powi(f32::DIGITS as i32 + 1 - digits_before_the_point);

    Keyed::Number((f64::from(number) * step).round() / step)
}

fn nearest_turn(from: f32, to: f32) -> f32 {
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}

impl Side {
    const ALL: [Self; 5] = [
        Self::At,
        Self::Bearing,
        Self::Pitch,
        Self::Roll,
        Self::Scale,
    ];

    const fn field(self) -> &'static str {
        match self {
            Self::At => "at",
            Self::Bearing => "bearing",
            Self::Pitch => "pitch",
            Self::Roll => "roll",
            Self::Scale => "scale",
        }
    }

    fn led_by(sets: &str) -> Option<Self> {
        let (part, field) = sets.split_once('.')?;

        Self::ALL
            .into_iter()
            .find(|side| part == Place::NAME && side.field() == field)
    }

    const fn is_moved_by(self, grip: Grip, together: usize) -> bool {
        match self {
            Self::At => !matches!(grip, Grip::Around(_) | Grip::Whole) || together > 1,
            Self::Bearing | Self::Pitch | Self::Roll => matches!(grip, Grip::Around(_)),
            Self::Scale => matches!(grip, Grip::Whole),
        }
    }

    fn of(self, place: &Place) -> Keyed {
        match self {
            Self::At => Keyed::Three(place.at),
            Self::Bearing => shortest(place.bearing),
            Self::Pitch => shortest(place.pitch),
            Self::Roll => shortest(place.roll),
            Self::Scale => shortest(place.scale),
        }
    }

    const fn puts(self, place: &mut Place, is: Keyed) {
        match (self, is) {
            (Self::At, Keyed::Three(at)) => place.at = at,
            (Self::Bearing, Keyed::Number(bearing)) => place.bearing = bearing as f32,
            (Self::Pitch, Keyed::Number(pitch)) => place.pitch = pitch as f32,
            (Self::Roll, Keyed::Number(roll)) => place.roll = roll as f32,
            (Self::Scale, Keyed::Number(scale)) => place.scale = scale as f32,
            _ => {}
        }
    }
}

fn moved_as_far(base: &Place, was: &Place, now: &Place) -> Place {
    let moved = Place {
        at: [0, 1, 2].map(|axis| base.at[axis] + now.at[axis] - was.at[axis]),
        bearing: base.bearing + nearest_turn(was.bearing, now.bearing),
        pitch: base.pitch + nearest_turn(was.pitch, now.pitch),
        roll: base.roll + nearest_turn(was.roll, now.roll),
        scale: base.scale * now.scale / was.scale,
    };

    tidied(base, &moved)
}

fn led_in(document: &Document, cutscene: &Id, of: &Id) -> Vec<Led> {
    let entities = &document.scene().entities;
    let mut led: Vec<Led> = Vec::new();

    for (lane, written) in entities {
        if written.parent.as_ref() != Some(cutscene) {
            continue;
        }

        let read = written.part::<Lane>().and_then(|said| {
            let (whose, _) = found(document, lane, &said.of)?;

            (whose == *of)
                .then(|| Side::led_by(&said.sets).zip(Keys::read(&said.keys).ok()))
                .flatten()
        });

        if let Some((side, keys)) = read {
            led.retain(|led| led.side != side);
            led.push(Led {
                side,
                lane: lane.clone(),
                written: written.clone(),
                keys,
            });
        }
    }

    led
}

pub(super) fn with_a_key(written: &Written, keys: &Keys, at: f64, is: Keyed) -> Option<Written> {
    let mut keys = keys.clone();

    let goes = keys
        .iter()
        .take_while(|key| key.at <= at)
        .last()
        .map_or_else(Onward::default, |key| key.goes);

    keys.put(Key { at, is, goes })?;

    let mut written = written.clone();

    written
        .parts
        .get_mut(Lane::NAME)?
        .insert(KEYS.to_owned(), keys.written().into());

    Some(written)
}

impl Keying {
    pub fn begins(document: &Document, moment: &Moment, grip: Grip, stood: &[Stood]) -> Self {
        let at = exact(moment.seconds);

        let things: Vec<Thing> = stood
            .iter()
            .filter_map(|stood| {
                let written = document.scene().entities.get(&stood.id)?;
                let said = written.part::<Place>().unwrap_or_default();
                let led = led_in(document, &moment.cutscene, &stood.id);

                let mut base = said.clone();

                for led in &led {
                    if let Some(is) = led.keys.at(at) {
                        led.side.puts(&mut base, is);
                    }
                }

                Some(Thing {
                    id: stood.id.clone(),
                    written: written.clone(),
                    said,
                    base,
                    was: stood.under.place_of(&stood.at),
                    led,
                })
            })
            .collect();
        let has_a_led_side_moved = things.iter().any(|thing| {
            thing
                .led
                .iter()
                .any(|led| led.side.is_moved_by(grip, things.len()))
        });

        Self {
            deed: if has_a_led_side_moved {
                SETS_A_KEY
            } else {
                grip.named()
            },
            at,
            things,
        }
    }

    pub fn stands(&self, document: &mut Document, hand: Hand, stood: &[Stood]) {
        let mut puts = Vec::new();

        for thing in &self.things {
            let Some(stood) = stood.iter().find(|stood| stood.id == thing.id) else {
                continue;
            };
            let moved = moved_as_far(&thing.base, &thing.was, &stood.under.place_of(&stood.at));

            let mut place = thing.said.clone();

            for side in Side::ALL {
                let is = side.of(&moved);
                let has_moved = is != side.of(&thing.base);
                let led = thing.led.iter().find(|led| led.side == side);

                match led {
                    Some(led) => {
                        let keyed = has_moved
                            .then(|| with_a_key(&led.written, &led.keys, self.at, is))
                            .flatten();

                        puts.push((
                            led.lane.clone(),
                            keyed.unwrap_or_else(|| led.written.clone()),
                        ));
                    }

                    None if has_moved => side.puts(&mut place, is),
                    None => {}
                }
            }

            let is_written_anew = place != thing.said;

            puts.push((
                thing.id.clone(),
                if is_written_anew {
                    thing.written.clone().with(&place)
                } else {
                    thing.written.clone()
                },
            ));
        }

        super::puts(document, self.deed, Some(hand), puts);
    }
}

#[cfg(test)]
mod tests;
