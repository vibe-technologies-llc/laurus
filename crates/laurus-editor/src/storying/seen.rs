use laurus_runtime::Story;
use laurus_scene::{Id, Written, story::Does};

use super::Tried;
use crate::{bench::Bench, panels::viewport::Sight};

const BY_SCRIPTS: &str = "nothing";

impl Bench {
    pub fn who_plays_it_in_the_scene(&self) -> Option<Id> {
        let file = self.storying.open.as_deref()?;
        let entities = &self.document.as_ref()?.scene().entities;

        entities
            .iter()
            .find(|(_, written)| {
                written
                    .part::<Story>()
                    .is_some_and(|story| story.file == file)
            })
            .map(|(id, _)| id.clone())
    }

    fn plays_it_in_the_scene(&self) -> Option<Story> {
        let file = self.storying.open.as_deref()?;

        self.document
            .as_ref()?
            .scene()
            .entities
            .values()
            .filter_map(Written::part::<Story>)
            .find(|story| story.file == file)
    }

    pub fn is_seen_of_the_story(&self) -> Option<Story> {
        if let Some(tried) = &self.storying.tried {
            return self.is_seen_of_what_is_tried(tried);
        }

        let told = self.what_was_told()?;
        let node = self.storying.picked.foremost.as_ref()?;

        let (line, offers) = match &told.story.nodes.get(node)?.does {
            Does::Talk { lines, .. } => {
                let last = lines.len().checked_sub(1)?;

                (self.storying.line.min(last), String::new())
            }

            Does::Question { answers, .. } => {
                let ids: Vec<&str> = answers.iter().map(|answer| answer.id.as_str()).collect();

                (0, ids.join("\n"))
            }

            _ => return None,
        };

        Some(Story {
            node: node.to_string(),
            line: u32::try_from(line).unwrap_or(u32::MAX),
            offers,
            ..self.is_shown_as_in_the_scene(&told.file)
        })
    }

    pub fn where_it_is_played(&self, sight: Option<&Sight<'_>>) -> Option<Id> {
        let sight = sight.filter(|_| self.plays)?;
        let story = sight
            .stage
            .story_played_in(&self.who_plays_it_in_the_scene()?)?;

        if self.storying.open.as_deref() != Some(story.is_in()) {
            return None;
        }

        Id::new(&story.node)
    }

    fn is_seen_of_what_is_tried(&self, tried: &Tried) -> Option<Story> {
        if tried.has_ended || tried.stand.enters {
            return None;
        }

        let mut story = self.is_shown_as_in_the_scene(&tried.stand.file);

        story.stands_at(&tried.stand);

        Some(story)
    }

    fn is_shown_as_in_the_scene(&self, file: &str) -> Story {
        let usual = Story::default();
        let shown_as = self
            .plays_it_in_the_scene()
            .map(|story| story.shown_as)
            .filter(|shown_as| shown_as != BY_SCRIPTS)
            .unwrap_or_else(|| usual.shown_as.clone());

        Story {
            file: file.to_owned(),
            plays: true,
            shown_as,
            ..usual
        }
    }
}
