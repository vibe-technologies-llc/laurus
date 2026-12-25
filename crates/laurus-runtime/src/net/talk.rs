use std::{collections::BTreeMap, time::Duration};

use bevy_ecs::world::World;
use laurus_audio::{FRAMES_OF_TALK_A_SECOND, MOST_BYTES_OF_A_FRAME, Packed, is_a_frame};
use laurus_input::Player;
use laurus_net::{Channel, Event, KEY_BYTES, PeerId, PublicKey};
use laurus_scene::Unpacked;

use super::{
    Net, Side, TALK, WHO_PLAYS,
    moves::{Garbled, ROOM},
};
use crate::talkover::{Talkover, hears, how_voices_are_heard};

pub const MOST_FRAMES_OF_A_MESSAGE: usize = 8;
const ENDS: u16 = 1 << 15;
const FRAMES_A_SECOND_LET_THROUGH: f32 = FRAMES_OF_TALK_A_SECOND as f32 * 1.2;
const BYTES_A_SECOND_LET_THROUGH: f32 = (FRAMES_OF_TALK_A_SECOND * MOST_BYTES_OF_A_FRAME) as f32;
const SECONDS_LET_THROUGH_AT_ONCE: f32 = 1.5;

pub type KnownBy = BTreeMap<Player, PublicKey>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Talk {
    pub of: Player,
    pub frames: Vec<Packed>,
}

#[derive(Clone, Copy, Debug)]
pub struct Allowance {
    seconds_of_frames: f32,
    seconds_of_bytes: f32,
    at: Duration,
    is_said: bool,
}

impl Allowance {
    pub const fn from(at: Duration) -> Self {
        Self {
            seconds_of_frames: SECONDS_LET_THROUGH_AT_ONCE,
            seconds_of_bytes: SECONDS_LET_THROUGH_AT_ONCE,
            at,
            is_said: false,
        }
    }

    pub fn lets_through(&mut self, now: Duration, of: Player, frames: &[Packed]) -> bool {
        let passed = now.saturating_sub(self.at).as_secs_f32();
        let bytes: usize = frames.iter().map(|frame| frame.bytes.len()).sum();
        let grown = |left: f32| (left + passed).min(SECONDS_LET_THROUGH_AT_ONCE);

        self.at = now;
        self.seconds_of_frames = grown(self.seconds_of_frames);
        self.seconds_of_bytes = grown(self.seconds_of_bytes);

        let takes = frames.len() as f32 / FRAMES_A_SECOND_LET_THROUGH;
        let weighs = bytes as f32 / BYTES_A_SECOND_LET_THROUGH;

        if takes > self.seconds_of_frames || weighs > self.seconds_of_bytes {
            if !self.is_said {
                tracing::warn!(
                    player = of.number(),
                    "one says more than anyone can, and what is past that is dropped"
                );
                self.is_said = true;
            }

            return false;
        }

        self.seconds_of_frames -= takes;
        self.seconds_of_bytes -= weighs;

        true
    }
}

fn goes_on_from(before: &Packed, after: &Packed) -> bool {
    before.number.wrapping_add(1) == after.number
}

pub fn talk_written(of: Player, frames: &[Packed]) -> Vec<Vec<u8>> {
    let mut messages: Vec<Vec<u8>> = Vec::new();

    for run in frames.chunk_by(goes_on_from) {
        let mut held = 0;

        for frame in run {
            let has_room = messages.last().is_some_and(|message| {
                (1..MOST_FRAMES_OF_A_MESSAGE).contains(&held)
                    && message.len() + size_of::<u16>() + frame.bytes.len() <= ROOM
            });

            if !has_room {
                let mut message = vec![of.number()];

                message.extend_from_slice(&frame.number.to_le_bytes());
                messages.push(message);
                held = 0;
            }

            if let Some(message) = messages.last_mut() {
                let ends = if frame.ends { ENDS } else { 0 };

                message.extend_from_slice(&(frame.bytes.len() as u16 | ends).to_le_bytes());
                message.extend_from_slice(&frame.bytes);
                held += 1;
            }
        }
    }

    messages
}

pub fn talk_read(bytes: &[u8]) -> Result<Talk, Garbled> {
    if bytes.len() > ROOM {
        return Err(Garbled::TooLong { bytes: bytes.len() });
    }

    let mut bytes = Unpacked(bytes);
    let mut frames = Vec::new();

    let number = bytes.byte()?;
    let of = Player::numbered(number).ok_or(Garbled::NoSuchPlayer(number))?;
    let mut next = bytes.whole()?;

    while !bytes.is_over() {
        if frames.len() == MOST_FRAMES_OF_A_MESSAGE {
            return Err(Garbled::TooManyFrames);
        }

        let long = bytes.short()?;
        let packed = bytes.taken((long & !ENDS).into())?;

        if !is_a_frame(packed) {
            return Err(Garbled::NotAVoice);
        }

        frames.push(Packed {
            number: next,
            ends: long & ENDS != 0,
            bytes: packed.to_vec(),
        });
        next = next.wrapping_add(1);
    }

    Ok(Talk { of, frames })
}

pub fn who_plays_written(known_by: &KnownBy) -> Vec<u8> {
    let mut bytes = Vec::new();

    for (player, PublicKey(key)) in known_by {
        bytes.push(player.number());
        bytes.extend_from_slice(key);
    }

    bytes
}

pub fn who_plays_read(bytes: &[u8]) -> Result<KnownBy, Garbled> {
    if bytes.len() > (KEY_BYTES + 1) * usize::from(Player::LAST.number()) {
        return Err(Garbled::TooLong { bytes: bytes.len() });
    }

    let mut bytes = Unpacked(bytes);
    let mut known_by = KnownBy::new();

    while !bytes.is_over() {
        let number = bytes.byte()?;
        let player = Player::numbered(number).ok_or(Garbled::NoSuchPlayer(number))?;
        let mut key = [0; KEY_BYTES];

        key.copy_from_slice(bytes.taken(KEY_BYTES)?);
        known_by.insert(player, PublicKey(key));
    }

    Ok(known_by)
}

impl Net {
    fn all_who_play(&self) -> KnownBy {
        match &self.side {
            Side::Hosts { peers, .. } => peers
                .values()
                .filter(|peer| peer.is_greeted)
                .filter_map(|peer| Some((peer.plays?, peer.key)))
                .chain([(Player::FIRST, self.key())])
                .collect(),
            Side::Joins(joined) => joined.known_by.clone(),
            Side::Seeking | Side::Alone => KnownBy::new(),
        }
    }

    pub fn others_who_play(&self) -> KnownBy {
        let mut others = self.all_who_play();

        if let Some(own) = self.plays_as() {
            others.remove(&own);
        }

        others
    }

    pub(crate) fn has_someone_to_talk_to(&self) -> bool {
        self.plays_as().is_some() && !self.peers().is_empty()
    }

    pub(super) fn tells_who_plays(&mut self) {
        if !self.hosts() {
            return;
        }

        let all = self.all_who_play();
        let written = who_plays_written(&all);

        for id in self.peers() {
            let is_told = match &self.side {
                Side::Hosts { peers, .. } => peers
                    .get(&id)
                    .is_none_or(|peer| peer.who_plays_told.as_ref() == Some(&all)),
                Side::Joins(_) | Side::Seeking | Side::Alone => true,
            };

            if !is_told
                && self.sends(id, Channel::Reliable, WHO_PLAYS, &written)
                && let Side::Hosts { peers, .. } = &mut self.side
                && let Some(peer) = peers.get_mut(&id)
            {
                peer.who_plays_told = Some(all.clone());
            }
        }
    }

    pub(super) fn hears_who_plays(&mut self, bytes: &[u8]) {
        let Side::Joins(joined) = &mut self.side else {
            return;
        };

        match who_plays_read(bytes) {
            Ok(known_by) => joined.known_by = known_by,
            Err(garbled) => tracing::warn!(?garbled, "who plays was not read"),
        }
    }

    fn lets_through(&mut self, from: PeerId, talk: &Talk) -> Option<Player> {
        let now = self.line.passed();

        let (of, allowance) = match &mut self.side {
            Side::Hosts { peers, .. } => {
                let peer = peers.get_mut(&from)?;

                (peer.plays?, &mut peer.talks)
            }

            Side::Joins(joined) => {
                let of = Some(talk.of).filter(|of| joined.plays != Some(*of))?;

                (
                    of,
                    joined
                        .talks
                        .entry(of)
                        .or_insert_with(|| Allowance::from(now)),
                )
            }

            Side::Seeking | Side::Alone => return None,
        };

        allowance.lets_through(now, of, &talk.frames).then_some(of)
    }

    fn who_hears(&self, world: &mut World, of: Player) -> Vec<PeerId> {
        if !self.hosts() {
            return self.peers();
        }

        let how = how_voices_are_heard(world);

        self.peers()
            .into_iter()
            .filter(|peer| hears(world, &how, self.player_of(*peer), of))
            .collect()
    }

    pub(super) fn hears_talk(&mut self, from: PeerId, bytes: &[u8], world: &mut World) {
        let talk = match talk_read(bytes) {
            Ok(talk) => talk,

            Err(garbled) => {
                tracing::debug!(?from, ?garbled, "what one says was not read");

                return;
            }
        };
        let Some(of) = self.lets_through(from, &talk) else {
            return;
        };

        if self.hosts() {
            let passed_on = [&[of.number()], &bytes[1..]].concat();

            for peer in self.who_hears(world, of) {
                self.sends(peer, Channel::Unreliable, TALK, &passed_on);
            }
        }

        let how = how_voices_are_heard(world);
        let is_heard = !self.hosts() || hears(world, &how, self.plays_as(), of);
        let mut talkover = world.resource_mut::<Talkover>();

        talkover.speaks(of, &talk.frames);

        if is_heard {
            talkover.is_heard_here(of, talk.frames);
        }
    }

    pub(super) fn says_what_was_said(&mut self, world: &mut World) {
        let said = world.resource_mut::<Talkover>().takes_what_was_said();

        if said.is_empty() {
            return;
        }

        let Some(of) = self.plays_as() else {
            return;
        };

        world.resource_mut::<Talkover>().speaks(of, &said);

        let messages = talk_written(of, &said);

        for peer in self.who_hears(world, of) {
            for message in &messages {
                self.sends(peer, Channel::Unreliable, TALK, message);
            }
        }
    }
}

pub fn talk_goes_on_while_the_game_stands(world: &mut World, passed: Duration) {
    let Some(mut net) = world.remove_resource::<Net>() else {
        return;
    };

    net.line.passes(passed);
    world.resource_mut::<Talkover>().passes(passed);

    if net.line.has_room() {
        for event in net.line.turns() {
            match &event {
                Event::Heard { peer, bytes, .. }
                    if bytes.first() == Some(&TALK) && net.peers().contains(peer) =>
                {
                    net.hears_talk(*peer, &bytes[1..], world);
                }

                _ => net.line.awaits_what_must_arrive(event),
            }
        }
    }

    net.says_what_was_said(world);

    for event in net.line.turns() {
        net.line.awaits_what_must_arrive(event);
    }

    world.insert_resource(net);
}
