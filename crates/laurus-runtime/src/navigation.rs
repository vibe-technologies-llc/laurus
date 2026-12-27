mod agents;
mod asides;
mod comers;
mod costs;
mod crossings;
mod footings;
mod leading;
mod lifts;
mod passage;
mod passing;
mod promised;
mod queues;
mod resting;
mod riding;
mod roping;
mod shown;
mod tiles;
mod verbs;
mod yielding;

#[cfg(test)]
pub(crate) use self::costs::{Costs, LEAST_COST, MOST_COST, NEVER};
pub(crate) use self::{
    agents::turned_toward,
    verbs::{feet_of, reaches},
};
pub use self::{
    agents::{Headings, Navigates, agents_go},
    crossings::Crossing,
    footings::{Covers, Footing, Footings, Land, OUTLINE, corner_of_its_place, laid_in_its_place},
    promised::Promised,
    resting::{RestingRopes, ropes_at_rest_are_known},
    shown::{
        Grounds, a_still_world_is_surveyed, what_stands_still_is_placed,
        what_was_walked_on_is_laid_again,
    },
    tiles::{Navigation, REACH_OF_AN_AGENT, tiles_are_laid},
    verbs::VERBS,
};

#[cfg(test)]
mod tests;
