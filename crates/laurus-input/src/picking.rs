use laurus_platform::Event;

use crate::{listening::Listening, source::Source};

const IS_LET_GO_UNDER: f32 = 0.4;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picking {
    held: Vec<Source>,
}

impl Picking {
    pub fn held(&self) -> Option<Source> {
        self.held.last().copied()
    }

    pub fn hears(&mut self, event: &Event) -> Option<Source> {
        let struck = Source::struck(event).filter(|struck| !self.held.contains(struck));

        if let Some(struck) = struck {
            let together = self.held().and_then(|held| held.held_with(struck));

            if together.is_some() {
                self.held.clear();

                return together;
            }

            if !struck.may_be_held() {
                return Some(struck);
            }

            self.held.push(struck);

            return None;
        }

        let news = Listening::default().to(event);
        let leaned = news
            .leans
            .iter()
            .filter(|(_, by)| *by < IS_LET_GO_UNDER)
            .map(|(source, _)| *source);

        let let_go = news
            .let_go
            .iter()
            .copied()
            .chain(leaned)
            .find(|let_go| self.held.contains(let_go))?;

        self.held.clear();

        Some(let_go)
    }
}
