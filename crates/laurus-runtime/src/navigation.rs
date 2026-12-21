mod agents;
mod tiles;
mod verbs;

pub use self::{
    agents::{Headings, Navigates, agents_go},
    tiles::{Navigation, REACH_OF_AN_AGENT, tiles_are_laid},
    verbs::VERBS,
};

#[cfg(test)]
mod tests;
