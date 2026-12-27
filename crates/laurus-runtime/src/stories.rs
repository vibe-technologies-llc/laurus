mod files;
mod going;
mod machine;
mod parts;
mod picked;
mod shown;
#[cfg(test)]
pub mod tests;
mod verbs;
mod voiced;

pub use self::{
    files::{StoryDrafts, StoryFiles},
    going::{
        Come, STORY, Stories, in_a_story, seconds_to_read, stories_are_heard, stories_are_known,
        stories_go_on, stories_hear,
    },
    machine::{
        Asks as AsksOfAStory, Comes as StoryComes, Hands as StoryHands, Stand as StoryStand,
        goes_on as a_story_goes_on,
    },
    parts::Story,
    shown::{Shown, stories_are_shown},
    verbs::VERBS,
    voiced::{A_SPEAKERS_GROUP, VoiceOfAStory, Voiced, stories_are_voiced},
};
pub(crate) use self::{
    picked::{Picked, Picks},
    shown::{Chooses, Pressed, ShownOfAStory, is_shown_as_it_stands, lines_said, lines_shown},
    voiced::heard_as_it_stands,
};
