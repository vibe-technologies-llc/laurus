use tracing::Level;

use crate::{
    bench::Bench,
    document::Taken,
    filing,
    rooms::{Cuts, stretching::Stretching, wall_of},
};

impl Bench {
    pub fn blocks_that_may_be_a_model(&self) -> Option<Taken> {
        self.document
            .as_ref()
            .filter(|_| !self.plays && !self.chosen.is_empty())?
            .blocks_among(&self.chosen, self.foremost.as_ref())
    }

    pub fn has_a_wall_chosen(&self) -> bool {
        !self.plays
            && self
                .document
                .as_ref()
                .zip(self.foremost.as_ref())
                .is_some_and(|(document, id)| wall_of(document, id).is_some())
    }

    pub fn cuts_a_doorway(&mut self) {
        self.another_gesture();

        let hand = self.hand();
        let metres = self.steps.metres;
        let Some((document, id)) = self.document.as_mut().zip(self.foremost.as_ref()) else {
            return;
        };

        let Some(wall) = wall_of(document, id) else {
            return;
        };

        if let Some(stays) = self.kept_back.why_it_stays(document, &wall.id) {
            self.messages.say(Level::WARN, stays.to_string());

            return;
        }

        let cut = Stretching::cut(
            document,
            (hand, metres),
            (Cuts::Doorway, &wall),
            (wall.middle(), None),
        );

        document.lets_go();

        if let Some(cut) = cut {
            self.choose(cut.id(), false);
            self.scrolls_to_the_foremost = true;
        }
    }

    pub fn makes_a_model_of_its_blocks(&mut self) {
        let Some(taken) = self.blocks_that_may_be_a_model() else {
            return;
        };
        let into = &taken.into;
        let like = into.as_str().rsplit('/').next().unwrap_or(into.as_str());
        let place = self
            .shelves()
            .and_then(|shelves| Ok((shelves.model_in(like)?, shelves)));

        let (path, shelves) = match place {
            Ok(place) => place,

            Err(refused) => {
                self.messages.say(Level::WARN, refused.to_string());

                return;
            }
        };
        let Some(bytes) = self
            .document
            .as_ref()
            .map(|document| document.as_a_model(&taken))
        else {
            return;
        };

        if self.tried(filing::makes_a_model(&path, &bytes)).is_none() {
            return;
        }

        self.files.look_again();
        self.versions.looks_again();

        let file = shelves
            .named_by_the_scene(&path)
            .filter(|file| shelves.path_of(file).as_ref() == Some(&path));
        let Some((file, document)) = file.zip(self.document.as_mut()) else {
            self.messages.say(
                Level::WARN,
                format!(
                    "{into} stays as it is, since the scene would read another file by that name"
                ),
            );

            return;
        };

        document.is_a_model_instead(&taken, &file);

        let made_of = match taken.blocks() {
            1 => "its block".to_owned(),
            blocks => format!("{blocks} blocks"),
        };

        self.messages.say(
            Level::INFO,
            format!("{into} is the model {file}, in place of {made_of}"),
        );
        self.choose(into, false);
    }
}
