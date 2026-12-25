use std::sync::Arc;

use bevy_ecs::world::World;
use laurus_net::Channel;
use laurus_script::Said;

use super::{Net, RECORDED, Side};
use crate::record::{Contents, Record, recorded_written};

const NAMES_IN_A_MESSAGE: usize = 32;
const MOST_BYTES_OF_A_MESSAGE: usize = 200 << 10;

pub(super) fn what_differs(told: &Contents, now: &Contents) -> Vec<Contents> {
    let changed = now
        .iter()
        .filter(|(name, said)| told.get(*name) != Some(said))
        .map(|(name, said)| (name.clone(), said.clone()));
    let forgotten = told
        .keys()
        .filter(|name| !now.contains_key(*name))
        .map(|name| (name.clone(), Said::Nothing));

    let differs: Vec<(String, Said)> = changed.chain(forgotten).collect();

    differs
        .chunks(NAMES_IN_A_MESSAGE)
        .map(|some| some.iter().cloned().collect())
        .collect()
}

fn messages_of(contents: &Contents) -> Vec<String> {
    let whole = recorded_written(contents).to_string();

    if whole.len() <= MOST_BYTES_OF_A_MESSAGE {
        return vec![whole];
    }

    contents
        .iter()
        .map(|(name, said)| {
            recorded_written(&Contents::from([(name.clone(), said.clone())])).to_string()
        })
        .filter(|one| {
            let fits = one.len() <= MOST_BYTES_OF_A_MESSAGE;

            if !fits {
                tracing::warn!("something recorded is too long to be told to who joined");
            }

            fits
        })
        .collect()
}

impl Net {
    pub(super) fn tells_what_is_recorded(&mut self, world: &World) {
        let now = world.resource::<Record>().holds();

        for id in self.peers() {
            if !self.stands_here(id) {
                continue;
            }

            let Side::Hosts { peers, .. } = &self.side else {
                return;
            };
            let Some(peer) = peers
                .get(&id)
                .filter(|peer| !Arc::ptr_eq(&peer.recorded, now))
            else {
                continue;
            };

            let messages: Vec<String> = what_differs(&peer.recorded, now)
                .iter()
                .flat_map(messages_of)
                .collect();
            let is_told = messages
                .iter()
                .all(|message| self.sends(id, Channel::Reliable, RECORDED, message.as_bytes()));

            if is_told
                && let Side::Hosts { peers, .. } = &mut self.side
                && let Some(peer) = peers.get_mut(&id)
            {
                peer.recorded = Arc::clone(now);
            }
        }
    }
}
