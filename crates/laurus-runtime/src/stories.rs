mod files;
mod going;
mod machine;
mod parts;
mod shown;
#[cfg(test)]
pub mod tests;
mod verbs;
mod voiced;

pub(crate) use self::shown::{ShownOfAStory, is_shown_as_it_stands, lines_said};
pub use self::{
    files::{StoryDrafts, StoryFiles},
    going::{
        Come, STORY, Stories, in_a_story, seconds_to_read, stories_are_heard, stories_are_known,
        stories_go_on, stories_hear,
    },
    parts::Story,
    shown::{Shown, stories_are_shown},
    verbs::VERBS,
    voiced::{VoiceOfAStory, Voiced, stories_are_voiced},
};
