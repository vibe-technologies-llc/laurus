mod agents;
mod asides;
mod crossings;
mod leading;
mod promised;
mod queues;
mod shown;
mod tiles;
mod verbs;

pub(crate) use self::{
    agents::turned_toward,
    verbs::{feet_of, reaches},
};
pub use self::{
    agents::{Headings, Navigates, agents_go},
    crossings::Crossing,
    shown::{Grounds, a_still_world_is_surveyed},
    tiles::{Navigation, REACH_OF_AN_AGENT, tiles_are_laid},
    verbs::VERBS,
};

#[cfg(test)]
mod tests;
