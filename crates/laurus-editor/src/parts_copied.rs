use egui::Context;
use laurus_scene::{CopiedPart, Id};
use tracing::Level;

use crate::{
    bench::{Ask, Bench},
    document::Pasted,
};

pub const COPIES_THE_PART: &str = "Copy part";
pub const PASTES_A_PART: &str = "Paste part";
pub const PUTS_IT_BACK: &str = "Put back as made";
const THE_SCENE: &str = "the scene";
const HOLDS_NO_PART: &str = "what was copied is no part";

impl Bench {
    pub fn whose_part_is_copied(&self) -> Option<&Id> {
        self.foremost
            .as_ref()
            .filter(|foremost| self.chosen.contains(*foremost))
            .or_else(|| self.chosen.first())
    }

    pub fn copies_a_part(&self, context: &Context, part: &str) {
        let copied = self
            .document
            .as_ref()
            .and_then(|document| document.copied_part(self.whose_part_is_copied(), part));

        if let Some(text) = copied {
            context.copy_text(text);
            self.messages
                .say(Level::INFO, format!("copied the {part} part"));
        }
    }

    pub fn asks_to_paste_a_part(&mut self) {
        if self.refuses_at_an_earlier_moment() {
            return;
        }

        self.awaits_a_part = true;
        self.asks.push(Ask::PasteAPart);
    }

    pub fn takes_the_part_awaited(&mut self, text: &str) {
        self.awaits_a_part = false;

        if CopiedPart::is_one(text) {
            self.pastes_a_part(text);
        } else {
            self.messages.say(Level::WARN, HOLDS_NO_PART.to_owned());
        }
    }

    pub fn pastes_a_part(&mut self, text: &str) {
        if self.refuses_at_an_earlier_moment() {
            return;
        }

        let pasted = self
            .document
            .as_mut()
            .map(|document| document.pastes_part(&self.chosen, text));

        if let Some(pasted) = pasted.and_then(|pasted| self.tried(pasted)) {
            self.says_what_was_pasted(&pasted);
        }
    }

    pub fn puts_back_as_made(&mut self, part: &str) {
        if self.refuses_at_an_earlier_moment() {
            return;
        }

        let put_back = self
            .document
            .as_mut()
            .map(|document| document.puts_back_as_made(&self.chosen, part));

        if let Some(put_back) = put_back.and_then(|put_back| self.tried(put_back)) {
            let of = match put_back {
                0 => {
                    self.messages
                        .say(Level::INFO, format!("the {part} part is as it was made"));
                    return;
                }

                1 if self.chosen.is_empty() => THE_SCENE.to_owned(),
                1 => "one entity".to_owned(),
                many => format!("{many} entities"),
            };

            self.messages.say(
                Level::INFO,
                format!("put the {part} part of {of} back as made"),
            );
        }
    }

    fn says_what_was_pasted(&self, pasted: &Pasted) {
        let part = pasted.part;

        let onto = match pasted.onto {
            0 => None,
            1 if self.chosen.is_empty() => Some(THE_SCENE.to_owned()),
            1 => Some("one entity".to_owned()),
            many => Some(format!("{many} entities")),
        };

        if let Some(onto) = onto {
            self.messages
                .say(Level::INFO, format!("pasted the {part} part onto {onto}"));
        }

        for id in &pasted.left_out {
            self.messages.say(
                Level::WARN,
                format!("{id} cannot take the {part} part, which only the scene has"),
            );
        }

        if !pasted.unsaid.is_empty() {
            let unsaid: Vec<&str> = pasted.unsaid.iter().map(Id::as_str).collect();

            self.messages.say(
                Level::WARN,
                format!(
                    "left unsaid what the {part} part said of {}, not in this scene",
                    unsaid.join(", ")
                ),
            );
        }
    }
}
