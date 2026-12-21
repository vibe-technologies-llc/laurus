mod agents;
mod tiles;
mod verbs;

pub(crate) use self::{
    agents::turned_toward,
    verbs::{feet_of, reaches},
};
pub use self::{
    agents::{Headings, Navigates, agents_go},
    tiles::{Navigation, REACH_OF_AN_AGENT, tiles_are_laid},
    verbs::VERBS,
};

#[cfg(test)]
mod tests;
