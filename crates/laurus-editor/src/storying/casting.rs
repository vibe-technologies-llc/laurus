use laurus_scene::{
    CastFile, Id, StoryFile,
    story::{NotTold, Person},
};
use tracing::Level;

use crate::bench::Bench;

const ADDS_A_PERSON: &str = "add a person";
const CHANGES_A_PERSON: &str = "change a person";
const RENAMES_A_PERSON: &str = "rename a person";
const RENAMES_A_MOOD: &str = "rename a mood";
const DELETES_A_PERSON: &str = "delete a person";
const A_PERSON: &str = "person";

impl Bench {
    pub fn cast_shown(&self) -> Option<String> {
        let document = self.document.as_ref()?;
        let of_the_story = || {
            let story = document.story(self.storying.open.as_deref()?)?;

            Some(story.cast.clone())
        };

        self.storying
            .cast
            .clone()
            .or_else(of_the_story)
            .filter(|cast| document.cast(cast).is_some())
    }

    pub fn opens_a_cast(&mut self, file: &str) {
        if !self.takes_in_a_cast(file) {
            return;
        }

        if self.cast_shown().as_deref() != Some(file) {
            self.storying.closes();
            self.storying.cast = Some(file.to_owned());
        }

        let first = self
            .document
            .as_ref()
            .and_then(|document| document.cast(file)?.people.keys().next().cloned());

        self.storying.sidebar = Some(true);
        self.storying.picked.chooses_nothing();
        self.storying.person = first;
    }

    fn has_the_cast<Done>(
        &mut self,
        (named, file): (&'static str, &str),
        does: impl FnOnce(&mut CastFile, &mut [(String, StoryFile)]) -> Result<Done, NotTold>,
        mut told_by_it: Vec<(String, StoryFile)>,
    ) -> Option<Done> {
        let document = self.document.as_mut()?;
        let mut cast = document.cast(file)?.clone();

        match does(&mut cast, &mut told_by_it) {
            Ok(done) => {
                document.has_a_cast_say((named, None), file, &cast, &told_by_it);

                Some(done)
            }

            Err(why) => {
                self.messages.say(Level::WARN, why.to_string());

                None
            }
        }
    }

    fn stories_told_by(&mut self, cast: &str) -> Vec<(String, StoryFile)> {
        self.looks_over_the_stories();

        let files: Vec<String> = self
            .storying
            .shelf
            .stories()
            .filter(|(_, of)| of.cast == cast && !of.is_misread)
            .map(|(file, _)| file.to_owned())
            .collect();

        files
            .into_iter()
            .filter_map(|file| {
                let is_held = |bench: &Self| {
                    bench
                        .document
                        .as_ref()
                        .is_some_and(|document| document.story(&file).is_some())
                };

                if !is_held(self) {
                    let stands = self.stands_of(&file)?;
                    let taken_in = self.document.as_mut()?.takes_in_a_story(&stands);

                    self.tried(taken_in)?;
                }

                let story = self.document.as_ref()?.story(&file)?.clone();

                Some((file, story))
            })
            .collect()
    }

    pub fn adds_a_person(&mut self, file: &str) {
        let added = self.has_the_cast(
            (ADDS_A_PERSON, file),
            |cast, _| cast.adds(Person::default(), A_PERSON),
            Vec::new(),
        );

        if let Some(id) = added {
            self.storying.picked.chooses_nothing();
            self.storying.person = Some(id);
        }
    }

    pub fn has_a_person_be(&mut self, file: &str, id: &Id, person: Person) {
        self.has_the_cast(
            (CHANGES_A_PERSON, file),
            |cast, _| {
                *cast.people.get_mut(id).ok_or(NotTold::IsNotThere)? = person;
                Ok(())
            },
            Vec::new(),
        );
    }

    pub fn calls_a_person(&mut self, file: &str, id: &Id, anew: &str) {
        let told_by_it = self.stories_told_by(file);

        let called = self.has_the_cast(
            (RENAMES_A_PERSON, file),
            |cast, stories| {
                let anew = cast.calls(id, anew)?;

                for (_, story) in stories {
                    story.has_a_person_called(id, &anew);
                }

                Ok(anew)
            },
            told_by_it,
        );

        if let Some(anew) = called {
            self.storying.person = Some(anew);
        }
    }

    pub fn calls_a_mood(&mut self, file: &str, (who, mood): (&Id, &Id), anew: &str) {
        let told_by_it = self.stories_told_by(file);

        self.has_the_cast(
            (RENAMES_A_MOOD, file),
            |cast, stories| {
                let person = cast.people.get_mut(who).ok_or(NotTold::IsNotThere)?;
                let anew = person.calls_a_mood(mood, anew)?;

                for (_, story) in stories {
                    story.has_a_mood_called((who, mood), &anew);
                }

                Ok(())
            },
            told_by_it,
        );
    }

    pub fn deletes_a_person(&mut self, file: &str, id: &Id) {
        self.has_the_cast(
            (DELETES_A_PERSON, file),
            |cast, _| {
                cast.people.remove(id);
                Ok(())
            },
            Vec::new(),
        );
        self.storying.person = None;
    }
}
