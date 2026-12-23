use laurus_runtime::Stage;
use laurus_scene::{EffectFile, Id, Particles, Written};
use tracing::Level;

use crate::{
    bench::{Ask, Bench},
    document::Forgone,
    filing::Shelves,
};

impl Bench {
    pub fn particles_that_may_be_an_effect(&self) -> Option<&Id> {
        let only = self.chosen.first().filter(|_| self.chosen.len() == 1)?;

        self.document
            .as_ref()
            .is_some_and(|document| document.may_play_an_effect_instead(only))
            .then_some(only)
    }

    pub fn forgone_by_an_effect_of(&self, of: &Id, stage: Option<&Stage>) -> Vec<Forgone> {
        let texts = self.texts_of_the_scripts(stage);

        self.document
            .as_ref()
            .map(|document| document.forgone_by_an_effect(of, &texts))
            .unwrap_or_default()
    }

    pub fn plays_an_effect_instead(&mut self, of: &Id) {
        let particles = self
            .document
            .as_ref()
            .filter(|document| document.may_play_an_effect_instead(of))
            .and_then(|document| document.scene().entities.get(of))
            .and_then(Written::part::<Particles>);
        let Some(particles) = particles else {
            return;
        };

        let like = of.as_str().rsplit('/').next().unwrap_or(of.as_str());
        let place = self
            .shelves()
            .and_then(|shelves| Ok((shelves.effect_in(None, like)?, shelves)));
        let path = place.as_ref().ok().map(|(path, _)| path.clone());

        let Some(file) = self.makes_a_file_of_its_own(place, &EffectFile::of_particles(&particles))
        else {
            return;
        };

        let is_the_one_found = self
            .shelves()
            .is_ok_and(|shelves: Shelves| shelves.path_of(&file) == path);

        if !is_the_one_found {
            self.messages.say(
                Level::WARN,
                format!(
                    "{of} stays as it is, since the scene would read another file by that name"
                ),
            );

            return;
        }

        if let Some(document) = &mut self.document {
            document.plays_an_effect_instead(of, &file);
        }

        self.messages.say(
            Level::INFO,
            format!("{of} plays {file} in place of its particles"),
        );
        self.asks.push(Ask::OpenNodes(file));
    }
}
