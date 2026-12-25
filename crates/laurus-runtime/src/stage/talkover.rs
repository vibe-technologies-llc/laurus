use std::{
    path::{self, PathBuf},
    sync::Arc,
    time::Duration,
};

use bevy_ecs::entity::Entity;
use laurus_audio::{Desk, Ears, MicrophoneNamed, Microphones, Sounding};
use laurus_core::Reading;
use laurus_input::Player;
use laurus_net::PublicKey;
use laurus_platform::Event;
use laurus_render::{Area, Gpu, Overlay, View};

use super::Stage;
use crate::{
    error::Result,
    net::Net,
    preferences::HowLoud,
    settings::{MICROPHONE_CLOSES, MICROPHONE_LOUD, MICROPHONE_SENDS, SILENCES_EVERYONE},
    talkover::{
        indicator::Indicator,
        talking::{Asked, Talking, Trouble},
    },
};

#[derive(Default)]
pub(super) struct Talked {
    pub talking: Talking,
    pub indicator: Option<Indicator>,
    is_allowed_while_made: bool,
    is_made_up: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OneWhoPlays {
    pub player: Player,
    pub key: PublicKey,
    pub how: HowLoud,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TalkShown {
    pub is_allowed: bool,
    pub is_open: bool,
    pub is_tried: bool,
    pub trouble: Option<Trouble>,
    pub microphone: Option<String>,
    pub there: Vec<MicrophoneNamed>,
    pub others: Vec<OneWhoPlays>,
}

impl TalkShown {
    pub fn is_the_same_but_for_loudness(&self, other: &Self) -> bool {
        let without_how_loud = |shown: &Self| {
            let mut shown = shown.clone();

            for one in &mut shown.others {
                one.how.loud = HowLoud::AS_THEY_ARE.loud;
            }

            shown
        };

        without_how_loud(self) == without_how_loud(other)
    }
}

impl Stage {
    pub fn speaks_through(&mut self, microphones: Option<Arc<dyn Microphones>>) {
        self.talked.is_made_up = false;
        self.talked.talking.through(microphones);
    }

    pub fn speaks_with_a_made_up_voice(&mut self, voice: Option<Arc<dyn Microphones>>) {
        self.talked.is_made_up = voice.is_some();
        self.talked.talking.through(voice);
    }

    pub const fn has_a_made_up_voice(&self) -> bool {
        self.talked.is_made_up
    }

    pub const fn allows_the_microphone_while_made(&mut self, allows: bool) {
        self.talked.is_allowed_while_made = allows;
    }

    pub(super) fn game_talked_in(&self) -> PathBuf {
        let folder = self.project.as_ref().map_or_else(
            || {
                self.played
                    .path
                    .parent()
                    .map(|folder| folder.to_owned())
                    .unwrap_or_default()
            },
            |project| project.folder.clone(),
        );

        folder
            .canonicalize()
            .or_else(|_| path::absolute(&folder))
            .unwrap_or(folder)
    }

    pub fn is_the_microphone_allowed(&self) -> bool {
        if self.talked.is_made_up {
            return true;
        }

        if self.edited.is_some() {
            return self.talked.is_allowed_while_made;
        }

        self.preferences
            .is_the_microphone_allowed_in(&self.game_talked_in())
    }

    pub(crate) fn hears_who_speaks_here(
        &mut self,
        events: Option<&[Event]>,
        is_focused: bool,
        passed: Duration,
    ) {
        if !self.talked.talking.has_microphones() {
            return;
        }

        let is_made_up = self.talked.is_made_up;
        let asked = Asked {
            is_allowed: !self.is_still() && self.is_the_microphone_allowed(),
            sends_what_sounds: is_made_up || self.setting(MICROPHONE_SENDS) != 0.0,
            loud: if is_made_up {
                1.0
            } else {
                self.setting(MICROPHONE_LOUD)
            },
            named: self.preferences.microphone(),
            may_be_open: is_made_up || is_focused || self.setting(MICROPHONE_CLOSES) == 0.0,
        };

        let events = events.filter(|_| is_focused && !self.is_its_console_open());

        self.talked
            .talking
            .listens(&mut self.game.world, events, &asked, passed);
    }

    pub(crate) fn hears_others_speak(
        &mut self,
        desk: Option<&mut Desk>,
        ears: &Ears,
        arrives: &[(Entity, Sounding)],
        passed: Duration,
    ) {
        let volume = self.preview.map_or(1.0, |preview| preview.volume);
        let silences_everyone = self.setting(SILENCES_EVERYONE) != 0.0;

        let Self {
            game,
            preferences,
            talked,
            ..
        } = self;
        let known_by = game
            .world
            .get_resource::<Net>()
            .map(Net::others_who_play)
            .unwrap_or_default();

        talked.talking.hears_others(
            &mut game.world,
            desk,
            (ears, volume),
            arrives,
            |player| {
                let how = known_by
                    .get(&player)
                    .map_or(HowLoud::AS_THEY_ARE, |key| preferences.how_loud_is(*key));

                HowLoud {
                    is_silenced: how.is_silenced || silences_everyone,
                    ..how
                }
            },
            passed,
        );
    }

    pub(crate) fn may_talk_with_others(&self) -> bool {
        self.talked.talking.has_microphones()
            && (self.game.world.contains_resource::<Net>()
                || self.is_the_microphone_allowed()
                || self.is_for_several())
    }

    pub(crate) fn looks_for_microphones(&mut self) {
        self.talked.talking.looks_for_microphones();
    }

    pub(crate) fn talk_shown(&mut self) -> TalkShown {
        let others = self
            .game
            .world
            .get_resource::<Net>()
            .map(Net::others_who_play)
            .unwrap_or_default()
            .into_iter()
            .map(|(player, key)| OneWhoPlays {
                player,
                key,
                how: self.preferences.how_loud_is(key),
            })
            .collect();

        TalkShown {
            is_allowed: self.is_the_microphone_allowed(),
            is_open: self.talked.talking.shown().is_some(),
            is_tried: self.talked.talking.is_tried(),
            trouble: self.talked.talking.trouble(),
            microphone: self.preferences.microphone().map(str::to_owned),
            there: self.talked.talking.microphones_there().to_vec(),
            others,
        }
    }

    pub(crate) fn takes_the_next_microphone(&mut self) {
        let shown = self.talk_shown();
        let at = shown.microphone.as_ref().map(|named| {
            shown
                .there
                .iter()
                .position(|one| one.name == *named)
                .map_or(shown.there.len(), |at| at + 1)
        });

        let next = shown.there.get(at.unwrap_or_default());

        self.preferences
            .speaks_into(next.map(|next| next.name.as_str()));
        self.talked.talking.tries_again_at_once();
    }

    pub(crate) fn hears_oneself(&mut self, tries: bool) {
        self.talked.talking.tries(tries);
    }

    pub(crate) fn hears_another_as(&mut self, key: PublicKey, how: HowLoud) {
        self.preferences.is_heard_as(key, how);
    }

    pub(crate) fn shows_its_microphone(
        &mut self,
        gpu: &Gpu,
        window: Area,
        view: &View,
    ) -> Result<()> {
        let shown = self
            .talked
            .talking
            .shown()
            .filter(|_| !self.talked.is_made_up);

        if shown.is_none() && self.talked.indicator.is_none() {
            return Ok(());
        }

        let larger = self.times_words_are_larger();

        if self.talked.indicator.is_none() {
            self.talked.indicator = Some(Indicator::new(self.screen_for_settings(gpu)));
        }

        match &mut self.talked.indicator {
            Some(indicator) => indicator.follow(shown, (window, view), larger),
            None => Ok(()),
        }
    }

    pub(crate) fn overlay_of_its_microphone(&self) -> Option<Overlay<'_>> {
        self.talked.indicator.as_ref()?.overlay()
    }

    pub(crate) fn is_told_with_its_microphone(&self, reading: &mut Reading) {
        if let Some(indicator) = &self.talked.indicator {
            indicator.is_told_with(reading);
        }
    }
}
