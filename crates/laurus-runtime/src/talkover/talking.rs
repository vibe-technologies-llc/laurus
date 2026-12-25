use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        mpsc::{Receiver, TryRecvError, channel},
    },
    thread::Builder,
    time::Duration,
};

use bevy_ecs::{entity::Entity, world::World};
use glam::DVec3;
use laurus_audio::{
    Bands, Desk, Ears, Heard, Live, LiveMouthing, MOST_REFLECTIONS, Microphone, MicrophoneNamed,
    MicrophoneStands, Microphones, Mouth, Packed, RATE, Sends, Sounding, Speaking, TalkerId,
    Talkers, VoiceId,
};
use laurus_input::{Binding, Controls, Player};
use laurus_interface::Interface;
use laurus_platform::Event;
use laurus_scene::Standing;

use super::{HeardByOthers, SPEAKS, TALKING, Talkover, how_voices_are_heard, while_one_talks};
use crate::{
    game::Bound,
    lips::{faces_below, faces_say},
    net::{
        Net,
        leading::{eyes_of, person_of},
    },
    preferences::{HowLoud, Volumes},
    sound::{
        OnASheet, Sound, VOICES,
        ways::{group_of, is_well_heard},
    },
};

const LOOKS_FOR_MICROPHONES: &str = "laurus-mics";
const TRIES_AGAIN_AFTER: Duration = Duration::from_secs(5);
const ONE_HEARS_ONESELF_FOR: Duration = Duration::from_secs(10);
const IS_OVER_AFTER: Duration = Duration::from_secs(3);
const FADES_OVER_THE_LAST_SHARE: f64 = 0.15;
const ACROSS_A_HEAD: f32 = 0.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    Microphone(MicrophoneStands),
    CannotBePacked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MicrophoneShown {
    Open,
    HeardByOthers,
    Tried,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Asked<'a> {
    pub is_allowed: bool,
    pub sends_what_sounds: bool,
    pub loud: f32,
    pub named: Option<&'a str>,
    pub may_be_open: bool,
}

struct Open {
    microphone: Box<dyn Microphone>,
    speaking: Speaking,
    named: Option<String>,
    mouthing: Option<Box<LiveMouthing>>,
}

struct Held {
    controls: Controls,
    bound_as: Vec<Binding>,
}

struct Voice {
    id: TalkerId,
    voice: Option<VoiceId>,
    unheard_for: Duration,
    is_over: bool,
}

struct Looking {
    found: Receiver<Vec<MicrophoneNamed>>,
}

#[derive(Default)]
pub struct Talking {
    microphones: Option<Arc<dyn Microphones>>,
    open: Option<Open>,
    trouble: Option<Trouble>,
    again_in: Duration,
    held: Option<Held>,
    own_mouth: Option<Mouth>,
    tries_for: Duration,
    own: Vec<Packed>,
    talkers: Option<Talkers>,
    is_turned_by_hand: bool,
    voices: BTreeMap<Option<Player>, Voice>,
    there: Vec<MicrophoneNamed>,
    looking: Option<Looking>,
}

fn evenly(at: DVec3) -> Sounding {
    Sounding {
        at,
        decibels: 0.0,
        pitch: 1.0,
        across: 0.0,
        is_everywhere: true,
        comes_nearer: 0.0,
        passes: Bands::OPEN,
        bent: None,
        sent: 0.0,
        mirrored: [None; MOST_REFLECTIONS],
        parted: None,
        faces: None,
        spread: 0.0,
        falls: None,
    }
}

fn from_a_head(at: DVec3) -> Sounding {
    Sounding {
        across: ACROSS_A_HEAD,
        is_everywhere: false,
        ..evenly(at)
    }
}

fn share_so_far_off(how: &HeardByOthers, away: f64) -> f32 {
    let within = f64::from(how.within);

    ((within - away) / (within * FADES_OVER_THE_LAST_SHARE)).clamp(0.0, 1.0) as f32
}

fn head_of(world: &mut World, player: Player) -> Option<(Entity, DVec3)> {
    let person = person_of(world, player)?;
    let head = eyes_of(world, person).unwrap_or(person);

    world
        .get::<Standing>(head)
        .map(|standing| (head, standing.at))
}

fn faces_of(world: &mut World, player: Player) -> Vec<Entity> {
    person_of(world, player)
        .map(|figure| faces_below(world, figure))
        .unwrap_or_default()
}

fn faces_of_oneself(world: &mut World) -> Vec<Entity> {
    world
        .get_resource::<Net>()
        .and_then(Net::plays_as)
        .map(|player| faces_of(world, player))
        .unwrap_or_default()
}

fn has_a_face_here(world: &mut World) -> bool {
    !faces_of_oneself(world).is_empty()
}

fn is_typing(world: &World) -> bool {
    world
        .get_resource::<Interface>()
        .is_some_and(Interface::takes_the_keys)
}

impl Held {
    fn new() -> Self {
        let mut controls = Controls::default();

        controls.declare(TALKING, while_one_talks()).enter(TALKING);

        Self {
            controls,
            bound_as: Vec::new(),
        }
    }

    fn is_bound_as_in(&mut self, world: &World) {
        let mut bound = world.resource::<Bound>().0.bindings();

        bound.retain(|binding| binding.context == TALKING);

        if bound == self.bound_as {
            return;
        }

        for binding in &bound {
            self.controls.rebind(binding, Some(&binding.sources));
            self.controls.is_pressed_once(binding, binding.stays);
        }

        self.bound_as = bound;
    }

    fn hears(&mut self, world: &World, events: Option<&[Event]>) -> bool {
        self.is_bound_as_in(world);

        match events.filter(|_| !is_typing(world)) {
            Some(events) => {
                for event in events {
                    self.controls.hear(event);
                }
            }

            None => self.controls.let_go(),
        }

        let now = self.controls.since_the_last_frame().now(SPEAKS);

        now.held || now.pressed
    }
}

impl Talking {
    pub fn through(&mut self, microphones: Option<Arc<dyn Microphones>>) {
        self.closes();
        self.trouble = None;
        self.again_in = Duration::ZERO;
        self.there.clear();
        self.microphones = microphones;
    }

    #[cfg(test)]
    pub fn turned_by_hand(&mut self) {
        self.is_turned_by_hand = true;
    }

    #[cfg(test)]
    pub fn holds_a_voice(&self) -> bool {
        self.talkers.is_some() || !self.voices.is_empty()
    }

    pub const fn has_microphones(&self) -> bool {
        self.microphones.is_some()
    }

    pub const fn trouble(&self) -> Option<Trouble> {
        self.trouble
    }

    pub fn shown(&self) -> Option<MicrophoneShown> {
        let open = self.open.as_ref()?;

        Some(if self.is_tried() {
            MicrophoneShown::Tried
        } else if open.speaking.is_sending() {
            MicrophoneShown::HeardByOthers
        } else {
            MicrophoneShown::Open
        })
    }

    pub fn is_tried(&self) -> bool {
        !self.tries_for.is_zero()
    }

    pub const fn tries(&mut self, tries: bool) {
        self.tries_for = if tries {
            ONE_HEARS_ONESELF_FOR
        } else {
            Duration::ZERO
        };
        self.again_in = Duration::ZERO;
    }

    pub const fn tries_again_at_once(&mut self) {
        self.again_in = Duration::ZERO;
    }

    pub fn closes(&mut self) {
        self.open = None;
        self.held = None;
        self.own_mouth = None;
        self.tries_for = Duration::ZERO;
        self.own.clear();
    }

    pub fn looks_for_microphones(&mut self) {
        let Some(microphones) = self.microphones.clone().filter(|_| self.looking.is_none()) else {
            return;
        };
        let (says, found) = channel();

        let looks = Builder::new()
            .name(LOOKS_FOR_MICROPHONES.to_owned())
            .spawn(move || says.send(microphones.there()).ok());

        match looks {
            Ok(_) => self.looking = Some(Looking { found }),

            Err(error) => tracing::warn!(
                error = &error as &dyn std::error::Error,
                "which microphones there are is not looked for"
            ),
        }
    }

    pub fn microphones_there(&mut self) -> &[MicrophoneNamed] {
        if let Some(looking) = &self.looking {
            match looking.found.try_recv() {
                Ok(there) => {
                    self.there = there;
                    self.looking = None;
                }

                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.looking = None,
            }
        }

        &self.there
    }

    fn opens_or_closes(&mut self, asked: &Asked<'_>, has_someone: bool, passed: Duration) {
        let is_wanted = asked.is_allowed && asked.may_be_open && (has_someone || self.is_tried());

        if !is_wanted {
            self.open = None;
            self.held = None;
            self.own_mouth = None;

            if !asked.is_allowed {
                self.closes();
                self.trouble = None;
                self.again_in = Duration::ZERO;
            }

            return;
        }

        if self
            .open
            .as_ref()
            .is_some_and(|open| open.named.as_deref() != asked.named)
        {
            self.open = None;
            self.again_in = Duration::ZERO;
        }

        self.again_in = self.again_in.saturating_sub(passed);

        if self.open.is_some() || !self.again_in.is_zero() {
            return;
        }

        let Some(microphones) = &self.microphones else {
            return;
        };

        match Speaking::new() {
            Ok(speaking) => {
                self.open = Some(Open {
                    microphone: microphones.opens(asked.named),
                    speaking,
                    named: asked.named.map(str::to_owned),
                    mouthing: None,
                });
            }

            Err(error) => self.fails(Trouble::CannotBePacked, Some(&error)),
        }
    }

    fn fails(&mut self, trouble: Trouble, error: Option<&laurus_audio::Error>) {
        if self.trouble != Some(trouble) {
            tracing::warn!(
                ?trouble,
                error = error.map(|error| error as &dyn std::error::Error),
                "the microphone is not heard"
            );
        }

        self.open = None;
        self.trouble = Some(trouble);
        self.again_in = TRIES_AGAIN_AFTER;
    }

    fn sends(&mut self, world: &World, events: Option<&[Event]>, asked: &Asked<'_>) -> Sends {
        if self.is_tried() {
            return Sends::WhileHeld { is_held: true };
        }

        if asked.sends_what_sounds {
            self.held = None;

            return Sends::WhatSounds;
        }

        Sends::WhileHeld {
            is_held: self.held.get_or_insert_with(Held::new).hears(world, events),
        }
    }

    pub fn listens(
        &mut self,
        world: &mut World,
        events: Option<&[Event]>,
        asked: &Asked<'_>,
        passed: Duration,
    ) {
        let has_someone = world
            .get_resource::<Net>()
            .is_some_and(Net::has_someone_to_talk_to);

        if world.resource::<Talkover>().is_on != asked.is_allowed {
            world.resource_mut::<Talkover>().is_on = asked.is_allowed;
        }

        self.opens_or_closes(asked, has_someone, passed);

        if self.open.is_none() {
            self.tries_for = self.tries_for.saturating_sub(passed);

            return;
        }

        let is_tried = self.is_tried();
        let sends = self.sends(world, events, asked);

        self.tries_for = self.tries_for.saturating_sub(passed);

        let Some(open) = &mut self.open else {
            return;
        };

        let stands = open.microphone.stands();

        if stands.is_amiss() {
            self.fails(Trouble::Microphone(stands), None);

            return;
        }

        if stands == MicrophoneStands::IsOpen {
            self.trouble = None;
        }

        let mut samples = Vec::new();

        open.microphone.hears(passed, &mut samples);

        let said = open
            .speaking
            .hears(&samples, asked.loud * asked.loud, sends);

        self.own_mouth = if open.speaking.is_sending() && !is_tried && has_a_face_here(world) {
            open.mouthing
                .get_or_insert_with(|| Box::new(LiveMouthing::at(RATE)))
                .hears(&samples)
                .last()
                .copied()
                .or(self.own_mouth)
        } else {
            open.mouthing = None;

            None
        };

        match said {
            Ok(said) if is_tried => self.own.extend(said),

            Ok(said) if !said.is_empty() && has_someone => {
                world.resource_mut::<Talkover>().said.extend(said);
            }

            Ok(_) => {}
            Err(error) => self.fails(Trouble::CannotBePacked, Some(&error)),
        }
    }

    pub fn heads_heard(&self, world: &mut World) -> Vec<OnASheet> {
        if self.voices.is_empty() {
            return Vec::new();
        }

        if !how_voices_are_heard(world).in_the_world {
            return Vec::new();
        }

        self.voices
            .keys()
            .filter_map(|player| head_of(world, (*player)?))
            .map(|(of, at)| OnASheet {
                of,
                sound: Sound {
                    group: VOICES.to_owned(),
                    across: ACROSS_A_HEAD,
                    ..Sound::default()
                },
                at,
            })
            .collect()
    }

    fn takes_what_is_heard(
        &mut self,
        world: &mut World,
        how_loud: &impl Fn(Player) -> HowLoud,
        passed: Duration,
    ) -> Vec<(Option<Player>, Live)> {
        let heard = std::mem::take(&mut world.resource_mut::<Talkover>().heard);
        let own = self.own.drain(..).map(|frame| (None, frame));

        let heard: Vec<(Option<Player>, Packed)> = heard
            .into_iter()
            .filter(|(player, _)| !how_loud(*player).is_silenced)
            .map(|(player, frame)| (Some(player), frame))
            .chain(own)
            .collect();
        let mut begun = Vec::new();

        for voice in self.voices.values_mut() {
            voice.unheard_for += passed;
        }

        for (player, frame) in heard {
            if self.voices.get(&player).is_none_or(|voice| voice.is_over)
                && let Some((voice, live)) = self.begins()
            {
                self.is_over(&player);
                self.voices.insert(player, voice);
                begun.push((player, live));
            }

            if let Some(voice) = self.voices.get_mut(&player)
                && let Some(talkers) = &self.talkers
            {
                voice.unheard_for = Duration::ZERO;
                talkers.says(voice.id, frame);
            }
        }

        begun
    }

    fn begins(&mut self) -> Option<(Voice, Live)> {
        if self.talkers.is_none() {
            self.talkers = if self.is_turned_by_hand {
                Some(Talkers::turned_by_hand())
            } else {
                Talkers::new()
                    .inspect_err(|error| {
                        tracing::warn!(
                            error = error as &dyn std::error::Error,
                            "the voices of others are not heard"
                        );
                    })
                    .ok()
            };
        }

        let (id, live) = self
            .talkers
            .as_mut()?
            .begins()
            .inspect_err(|error| {
                tracing::warn!(
                    error = error as &dyn std::error::Error,
                    "the voice of another is not heard"
                );
            })
            .ok()?;

        let voice = Voice {
            id,
            voice: None,
            unheard_for: Duration::ZERO,
            is_over: false,
        };

        Some((voice, live))
    }

    fn is_over(&mut self, player: &Option<Player>) -> Option<VoiceId> {
        let voice = self.voices.remove(player)?;

        if let Some(talkers) = &mut self.talkers {
            talkers.is_over(voice.id);
        }

        voice.voice
    }

    pub fn is_heard_no_more(&mut self, mut desk: Option<&mut Desk>) {
        let players: Vec<Option<Player>> = self.voices.keys().copied().collect();

        for player in players {
            if let Some(voice) = self.is_over(&player)
                && let Some(desk) = &mut desk
            {
                desk.leave(voice);
            }
        }

        self.talkers = None;
    }

    fn heard_from(
        world: &mut World,
        how: &HeardByOthers,
        player: Option<Player>,
        (ears, arrives): (&Ears, &[(Entity, Sounding)]),
    ) -> (Heard, f32) {
        let head = player
            .filter(|_| how.in_the_world)
            .and_then(|player| head_of(world, player));

        let Some((head, at)) = head else {
            return (ears.hear(&evenly(ears.at)), 1.0);
        };

        let sounding = arrives
            .iter()
            .find(|(of, _)| *of == head)
            .map_or_else(|| from_a_head(at), |(_, sounding)| *sounding);

        (
            ears.hear(&sounding),
            share_so_far_off(how, at.distance(ears.at)),
        )
    }

    pub fn hears_others(
        &mut self,
        world: &mut World,
        desk: Option<&mut Desk>,
        (ears, volume): (&Ears, f32),
        arrives: &[(Entity, Sounding)],
        how_loud: impl Fn(Player) -> HowLoud,
        passed: Duration,
    ) {
        world.resource_mut::<Talkover>().is_listening = desk.is_some();

        let Some(desk) = desk else {
            world.resource_mut::<Talkover>().heard.clear();
            self.own.clear();

            if !self.voices.is_empty() {
                self.is_heard_no_more(None);
            }

            return;
        };

        let mut begun: BTreeMap<Option<Player>, Live> = self
            .takes_what_is_heard(world, &how_loud, passed)
            .into_iter()
            .collect();

        if self.voices.is_empty() {
            self.talkers = None;
            self.moves_the_lips(world);

            return;
        }

        if let Some(talkers) = &mut self.talkers {
            talkers.turns(passed);
        }

        let how = how_voices_are_heard(world);
        let share_of_voices = world.resource::<Volumes>().share(VOICES) * volume * volume;

        for (player, voice) in &mut self.voices {
            let loud = player.map_or(HowLoud::AS_THEY_ARE, &how_loud);

            voice.is_over = loud.is_silenced || voice.unheard_for > IS_OVER_AFTER;

            if voice.is_over {
                continue;
            }

            let (near_by, share) = Self::heard_from(world, &how, *player, (ears, arrives));
            let share = share * share_of_voices * loud.loud * loud.loud;

            let heard = near_by
                .quieted(share)
                .of_group(group_of(VOICES), is_well_heard(near_by.loudness(), share));

            if let Some(live) = begun.remove(player) {
                voice.voice = desk.begins_live(live, heard);
                voice.is_over = voice.voice.is_none();
            } else if let Some(voice) = voice.voice {
                desk.hear(voice, heard);
            }
        }

        let over: Vec<Option<Player>> = self
            .voices
            .iter()
            .filter(|(_, voice)| voice.is_over)
            .map(|(player, _)| *player)
            .collect();

        for player in over {
            if let Some(voice) = self.is_over(&player) {
                desk.leave(voice);
            }
        }

        self.moves_the_lips(world);
    }

    fn moves_the_lips(&mut self, world: &mut World) {
        let mut mouths: Vec<(Entity, Mouth)> = self
            .own_mouth
            .into_iter()
            .flat_map(|mouth| {
                faces_of_oneself(world)
                    .into_iter()
                    .map(move |face| (face, mouth))
            })
            .collect();

        for (player, voice) in &self.voices {
            let (Some(player), Some(talkers)) = (player, &self.talkers) else {
                continue;
            };
            let faces = faces_of(world, *player);

            talkers.shows_lips_of(voice.id, !faces.is_empty());

            let mouth = talkers.mouth_of(voice.id);

            mouths.extend(faces.into_iter().map(|face| (face, mouth)));
        }

        faces_say(world, mouths);
    }
}
