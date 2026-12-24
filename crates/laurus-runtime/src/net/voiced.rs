use std::collections::BTreeSet;

use bevy_ecs::world::World;
use laurus_interface::Language;
use laurus_net::{Channel, PeerId};

use super::{Net, Side, VOICED, moves::Garbled};
use crate::{
    cutscenes::AtTheScreen,
    settings::languages,
    voices::{AlsoHeardIn, HeardIn, known},
};

const BETWEEN: char = '\n';
const AS_IT_IS_MADE: &str = "";
const LONGEST_CODE: usize = 8;

pub(super) type HeardBy = BTreeSet<Option<Language>>;

pub fn voiced_written(heard_by: &HeardBy) -> Vec<u8> {
    let codes: Vec<&str> = heard_by
        .iter()
        .map(|language| language.unwrap_or(AS_IT_IS_MADE))
        .collect();

    codes.join(&BETWEEN.to_string()).into_bytes()
}

pub fn voiced_read(bytes: &[u8]) -> Result<HeardBy, Garbled> {
    let too_long = Garbled::TooLong { bytes: bytes.len() };

    if bytes.len() > (languages().len() + 1) * LONGEST_CODE {
        return Err(too_long);
    }

    str::from_utf8(bytes)
        .map_err(|_| Garbled::NoSuchLanguage)?
        .split(BETWEEN)
        .map(|code| {
            if code == AS_IT_IS_MADE {
                Ok(None)
            } else {
                known(code).map(Some).ok_or(Garbled::NoSuchLanguage)
            }
        })
        .collect()
}

impl Net {
    fn languages_of_who_joined(&self) -> HeardBy {
        match &self.side {
            Side::Hosts { peers, .. } => peers.values().filter_map(|peer| peer.voiced).collect(),
            Side::Joins(joined) => joined.voices.clone(),
            Side::Seeking | Side::Alone { .. } => HeardBy::new(),
        }
    }

    pub(super) fn knows_in_what_languages_it_is_heard(&self, world: &mut World) {
        let also = AlsoHeardIn {
            others: self.languages_of_who_joined(),
            nobody_hears_it_here: world
                .get_resource::<AtTheScreen>()
                .is_some_and(|there| there.is_nobody),
        };

        if world.get_resource::<AlsoHeardIn>() != Some(&also) {
            world.insert_resource(also);
        }
    }

    pub(super) fn tells_in_what_languages_it_is_heard(&mut self, world: &World) {
        let here = world
            .get_resource::<HeardIn>()
            .copied()
            .unwrap_or_default()
            .asked;
        let is_nobody_here = world
            .get_resource::<AtTheScreen>()
            .is_some_and(|there| there.is_nobody);

        let heard_by: HeardBy = if self.hosts() {
            self.languages_of_who_joined()
                .into_iter()
                .chain((!is_nobody_here).then_some(here))
                .collect()
        } else {
            HeardBy::from([here])
        };

        for id in self.peers() {
            let is_told = self.told_voices_of(id).as_ref() == Some(&heard_by);

            if !is_told
                && self.sends(id, Channel::Reliable, VOICED, &voiced_written(&heard_by))
                && let Some(told) = self.voices_told_to(id)
            {
                *told = Some(heard_by.clone());
            }
        }
    }

    fn told_voices_of(&mut self, id: PeerId) -> Option<HeardBy> {
        self.voices_told_to(id)?.clone()
    }

    fn voices_told_to(&mut self, id: PeerId) -> Option<&mut Option<HeardBy>> {
        match &mut self.side {
            Side::Hosts { peers, .. } => peers.get_mut(&id).map(|peer| &mut peer.voices_told),
            Side::Joins(joined) => Some(&mut joined.voices_told),
            Side::Seeking | Side::Alone { .. } => None,
        }
    }

    pub(super) fn hears_in_what_languages_it_is_heard(&mut self, from: PeerId, bytes: &[u8]) {
        let heard_by = match voiced_read(bytes) {
            Ok(heard_by) => heard_by,

            Err(garbled) => {
                tracing::warn!(
                    ?from,
                    ?garbled,
                    "in what language voices are heard was not read"
                );

                return;
            }
        };

        match &mut self.side {
            Side::Hosts { peers, .. } => {
                if let Some(peer) = peers.get_mut(&from) {
                    peer.voiced = heard_by.first().copied();
                }
            }

            Side::Joins(joined) => joined.voices = heard_by,
            Side::Seeking | Side::Alone { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{HeardBy, voiced_read, voiced_written};
    use crate::net::moves::Garbled;

    #[test]
    fn the_languages_voices_are_heard_in_are_read_as_they_were_written() {
        for heard_by in [
            HeardBy::from([None]),
            HeardBy::from([Some("de")]),
            HeardBy::from([None, Some("de"), Some("fr")]),
        ] {
            assert_eq!(voiced_read(&voiced_written(&heard_by)), Ok(heard_by));
        }
    }

    #[test]
    fn what_names_no_language_is_refused_and_so_is_more_than_there_are() {
        assert_eq!(voiced_read(b"klingon"), Err(Garbled::NoSuchLanguage));
        assert_eq!(voiced_read(&[0xff, 0xfe]), Err(Garbled::NoSuchLanguage));
        assert_eq!(
            voiced_read(&[b'\n'; 4096]),
            Err(Garbled::TooLong { bytes: 4096 })
        );
    }
}
