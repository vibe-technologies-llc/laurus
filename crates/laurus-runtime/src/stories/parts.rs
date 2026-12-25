use laurus_scene::{Id, Kind, story::LONGEST_LINE};

use super::machine::{Asks, Stand};

pub const IN_A_BOX: &str = "box";
pub const IN_SUBTITLES: &str = "subtitles";
pub const BY_SCRIPTS: &str = "nothing";
const SHOWN_AS: [&str; 3] = [IN_A_BOX, IN_SUBTITLES, BY_SCRIPTS];

pub const BY_THE_HOST: &str = "host";
pub const BY_ANYONE: &str = "anyone";
const CHOSEN_BY: [&str; 2] = [BY_THE_HOST, BY_ANYONE];

pub const NOTHING: &str = "nothing";
pub const TO_GO_ON: &str = "on";
pub const TO_SKIP: &str = "skip";
const ASKED: [&str; 3] = [NOTHING, TO_GO_ON, TO_SKIP];

laurus_scene::part! {
    "story" => Story says "Plays a story, a file of talks, questions and turns between them, one node after another." {
        file: String = String::new(), Kind::Text, "The story's file.";
        plays: bool = false, Kind::Flag, "Whether it is playing. Turned off it stays where it stands and goes on from there.";
        shown_as: String = IN_A_BOX.to_owned(), Kind::OneOf(&SHOWN_AS), "How its lines are shown: in a box with who speaks, as subtitles, or as nothing, for a script to show. What can be answered is shown with both of the first.";
        skips: bool = true, Kind::Flag, "Whether whoever plays may skip to the next question or the end.";
        holds: bool = true, Kind::Flag, "Whether whoever plays stands still while it plays.";
        chosen_by: String = BY_THE_HOST.to_owned(), Kind::OneOf(&CHOSEN_BY), "Who may choose its answers when it is played together: whoever hosts, or anyone who plays. Going on and skipping stay the host's.";
        now: String = String::new(), Kind::Text, "The story it is in, where it has jumped to another.";
        node: String = String::new(), Kind::Text, "The node it is at. Nothing begins at the story's beginning.";
        enters: bool = false, Kind::Flag, "Whether it is still to come into that node, as when it is sent there by hand.";
        line: u32 = 0, Kind::number(0.0, 1e6, ""), "Which line of a talk it is at, counted from 0.";
        seconds: f64 = 0.0, Kind::number(0.0, LONGEST_LINE, "s"), "How long that line has been said, no further than it lasts.";
        offers: String = String::new(), Kind::Text, "The answers that can be given now, by their ids, one a line.";
        questions: u32 = 0, Kind::number(0.0, 4_294_967_295.0, ""), "How many questions it has come into, so an answer is taken only for the one it was given to.";
        answered: String = String::new(), Kind::Text, "The answer that was given, which its next step hears.";
        answered_by: u32 = 0, Kind::number(0.0, 255.0, ""), "The number of the player who gave the last answer, and 0 where a script gave it or none has.";
        asked: String = NOTHING.to_owned(), Kind::OneOf(&ASKED), "What it was asked to do, which its next step hears: to go on, or to skip.";
    },
    shown: {
        "" [
            file,
            plays as "Playing",
            shown_as as "Shown as",
            skips as "Can be skipped",
            holds as "Held still",
            chosen_by as "Answered by",
        ]
        "Where it stands" folded [
            now as "In the story",
            node,
            enters as "Comes into it",
            line,
            seconds,
            offers as "Answers open",
            questions,
            answered,
            answered_by as "Given by player",
            asked as "Asked to",
        ]
    }
}

impl Story {
    pub fn is_in(&self) -> &str {
        if self.now.is_empty() {
            &self.file
        } else {
            &self.now
        }
    }

    pub fn offered(&self) -> impl Iterator<Item = &str> {
        self.offers.lines().filter(|offer| !offer.is_empty())
    }

    pub fn is_offered(&self, answer: &Id) -> bool {
        self.offered().any(|offer| offer == answer.as_str())
    }

    pub fn asks(&self) -> Asks {
        match self.asked.as_str() {
            TO_SKIP => Asks::ToSkip,
            TO_GO_ON => Asks::ToGoOn,
            _ => Id::new(&self.answered).map_or(Asks::Nothing, Asks::Answers),
        }
    }

    pub fn stand(&self) -> Stand {
        Stand {
            file: self.is_in().to_owned(),
            node: Id::new(&self.node),
            enters: self.enters,
            line: self.line as usize,
            seconds: self.seconds,
            offers: self.offered().filter_map(Id::new).collect(),
            questions: self.questions,
        }
    }

    pub fn stands_at(&mut self, stand: &Stand) {
        let offers: Vec<&str> = stand.offers.iter().map(Id::as_str).collect();

        self.now = if stand.file == self.file {
            String::new()
        } else {
            stand.file.clone()
        };
        self.node = stand.node.as_ref().map(Id::to_string).unwrap_or_default();
        self.enters = stand.enters;
        self.line = u32::try_from(stand.line).unwrap_or(u32::MAX);
        self.seconds = stand.seconds;
        self.offers = offers.join("\n");
        self.questions = stand.questions;
        self.hears_nothing_more();
    }

    pub fn hears_nothing_more(&mut self) {
        self.answered.clear();
        NOTHING.clone_into(&mut self.asked);
    }

    pub fn is_put_back(&mut self) {
        self.plays = false;
        self.stands_at(&Stand {
            file: self.file.clone(),
            questions: self.questions,
            ..Stand::default()
        });
    }
}
