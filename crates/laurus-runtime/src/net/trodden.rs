use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_physics::{LaidBy, LaidTrack, Track, Tracks};
use laurus_scene::{Packs, Unpacked};

use crate::net::moves::{FARTHEST, Garbled, ROOM};

const PARTS_OF_A_METRE: f64 = 1024.0;
const MOST_BYTES_OF_A_TRACK: usize = 60;
const MOST_TOLD_AT_ONCE: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToldTrack {
    pub number: u64,
    pub track: Track,
}

#[derive(Debug, Default)]
pub struct TracksToldTo {
    changes: u64,
    laid_before_they_came: Option<u64>,
}

pub struct TracksToTell {
    pub all: Vec<ToldTrack>,
    changes: u64,
}

fn in_parts(metres: DVec3) -> [i64; 3] {
    metres
        .to_array()
        .map(|metres| (metres * PARTS_OF_A_METRE).round() as i64)
}

fn in_metres(bytes: &mut Unpacked<'_>) -> Result<DVec3, Garbled> {
    let mut one = || {
        bytes
            .whole_number()
            .map(|parts| parts as f64 / PARTS_OF_A_METRE)
    };

    Ok(DVec3::new(one()?, one()?, one()?))
}

impl TracksToldTo {
    pub fn tells(
        &mut self,
        tracks: &Tracks,
        shows: impl Fn(Entity) -> bool,
        moves: impl Fn(Entity) -> bool,
    ) -> TracksToTell {
        let before_they_came = *self
            .laid_before_they_came
            .get_or_insert_with(|| tracks.next());

        let lay_it_themselves = |laid: &LaidTrack| {
            laid.number >= before_they_came
                && match laid.by {
                    LaidBy::Foot(by) | LaidBy::Wheel(by) => shows(by),
                    LaidBy::Body(by) => moves(by),
                    LaidBy::Another => false,
                }
        };

        let mut changed: Vec<&LaidTrack> = if tracks.changes() == self.changes {
            Vec::new()
        } else {
            tracks.changed_since(self.changes).collect()
        };

        changed.sort_unstable_by_key(|laid| laid.changed);

        let changes = changed
            .get(MOST_TOLD_AT_ONCE)
            .map_or_else(|| tracks.changes(), |next| next.changed - 1);

        TracksToTell {
            all: changed
                .into_iter()
                .take(MOST_TOLD_AT_ONCE)
                .filter(|laid| !lay_it_themselves(laid))
                .filter(|laid| laid.track.from.abs().max_element() <= FARTHEST)
                .map(|laid| ToldTrack {
                    number: laid.number,
                    track: laid.track,
                })
                .collect(),
            changes,
        }
    }

    pub fn were_told(&mut self, told: &TracksToTell) {
        self.changes = told.changes;
    }
}

impl ToldTrack {
    fn packed(&self, into: &mut Vec<u8>) {
        let from = in_parts(self.track.from);
        let to = in_parts(self.track.to);

        into.pack_count(self.number);
        from.into_iter()
            .for_each(|parts| into.pack_whole_number(parts));
        to.into_iter()
            .zip(from)
            .for_each(|(to, from)| into.pack_whole_number(to - from));
        into.extend_from_slice(&(self.track.radius as f32).to_le_bytes());
        into.extend_from_slice(&self.track.pressed.to_le_bytes());
    }

    fn unpacked(bytes: &mut Unpacked<'_>) -> Result<Self, Garbled> {
        let number = bytes.count()?;
        let from = in_metres(bytes)?;
        let to = from + in_metres(bytes)?;

        let track = Track {
            from,
            to,
            radius: f64::from(bytes.single()?),
            pressed: bytes.single()?,
        };

        if from.abs().max_element() > FARTHEST || !track.is_sound() {
            return Err(Garbled::TooFar);
        }

        Ok(Self { number, track })
    }
}

pub fn tracks_written(at: u32, tracks: &[ToldTrack]) -> Vec<Vec<u8>> {
    let begun = || {
        let mut bytes = Vec::new();

        bytes.pack_count(at.into());
        bytes
    };

    let mut messages = Vec::new();
    let mut message = begun();

    for track in tracks {
        if message.len() + MOST_BYTES_OF_A_TRACK > ROOM {
            messages.push(std::mem::replace(&mut message, begun()));
        }

        track.packed(&mut message);
    }

    if !tracks.is_empty() {
        messages.push(message);
    }

    messages
}

pub fn tracks_read(bytes: &[u8]) -> Result<(u32, Vec<ToldTrack>), Garbled> {
    if bytes.len() > ROOM {
        return Err(Garbled::TooLong { bytes: bytes.len() });
    }

    let mut bytes = Unpacked(bytes);
    let mut tracks = Vec::new();

    let at = bytes.small_count()?;

    while !bytes.is_over() {
        tracks.push(ToldTrack::unpacked(&mut bytes)?);
    }

    Ok((at, tracks))
}

#[cfg(test)]
mod tests {
    use bevy_ecs::entity::Entity;
    use glam::DVec3;
    use laurus_physics::{MOST_TRACKS, Track, Tracks};

    use super::{MOST_BYTES_OF_A_TRACK, ToldTrack, TracksToldTo, tracks_read, tracks_written};
    use crate::net::moves::{FARTHEST, Garbled, ROOM};

    fn track(along: f64) -> Track {
        Track {
            from: DVec3::new(along, 0.25, -3.0),
            to: DVec3::new(along + 1.5, 0.25, -3.5),
            radius: 0.25,
            pressed: 0.1,
        }
    }

    #[test]
    fn a_track_takes_no_more_bytes_than_there_is_room_for_and_is_read_back() {
        let farthest = ToldTrack {
            number: u64::MAX,
            track: Track {
                from: DVec3::splat(-FARTHEST),
                to: DVec3::splat(-FARTHEST) + DVec3::splat(3.0),
                ..track(0.0)
            },
        };
        let many = vec![farthest; 100];
        let written = tracks_written(9, &many);

        assert!(written.iter().all(|message| message.len() <= ROOM));
        assert!(tracks_written(u32::MAX, &[farthest])[0].len() <= MOST_BYTES_OF_A_TRACK);

        let read: Vec<ToldTrack> = written
            .iter()
            .flat_map(|message| tracks_read(message).expect("tracks").1)
            .collect();

        assert_eq!(read, many);

        let near = ToldTrack {
            number: 900,
            track: track(150.0),
        };

        assert!(tracks_written(72_000, &[near])[0].len() < 30);
    }

    #[test]
    fn a_track_no_snow_would_bear_is_refused() {
        let refused = [
            Track {
                from: DVec3::X * FARTHEST * 2.0,
                to: DVec3::X * FARTHEST * 2.0,
                ..track(0.0)
            },
            Track {
                to: DVec3::X * 500.0,
                ..track(0.0)
            },
            Track {
                pressed: 1e4,
                ..track(0.0)
            },
            Track {
                radius: 1e9,
                ..track(0.0)
            },
        ];

        for track in refused {
            let written = tracks_written(9, &[ToldTrack { number: 0, track }]);

            assert_eq!(tracks_read(&written[0]), Err(Garbled::TooFar), "{track:?}");
        }
    }

    #[test]
    fn a_great_many_tracks_are_told_a_share_at_a_time_and_each_once_unless_it_was_lost() {
        let mut tracks = Tracks::default();

        tracks.comes_back((0..MOST_TRACKS).map(|at| track(at as f64 * 2.0)));

        let mut to = TracksToldTo::default();
        let mut heard = Vec::new();
        let mut tellings = 0;

        loop {
            let everything = |_: Entity| true;
            let lost = to.tells(&tracks, everything, everything);
            let told = to.tells(&tracks, everything, everything);

            assert_eq!(lost.all, told.all);

            if told.all.is_empty() {
                break;
            }

            to.were_told(&told);
            heard.extend(told.all.iter().map(|told| told.number));
            tellings += 1;
        }

        assert_eq!(heard, (0..MOST_TRACKS as u64).collect::<Vec<_>>());
        assert_eq!(tellings, 16);
    }
}
