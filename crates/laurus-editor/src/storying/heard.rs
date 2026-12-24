use std::{sync::Arc, time::Duration};

use laurus_runtime::{Recording, Story};
use laurus_scene::{
    Id,
    story::{Does, Spoken},
};

use super::Tried;
use crate::bench::Bench;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    file: String,
    node: Id,
    line: usize,
    pub voice: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Playing {
    said: Said,
    is_tried: bool,
    pub seconds: f64,
}

#[derive(Default)]
pub struct Read {
    pub file: String,
    pub recording: Option<Arc<Recording>>,
    pub is_whole: bool,
    pub is_awaited: bool,
}

fn spoken_at(does: &Does, line: usize) -> Option<(usize, &Spoken)> {
    match does {
        Does::Talk { lines, .. } => {
            let line = line.min(lines.len().checked_sub(1)?);

            Some((line, &lines[line].spoken))
        }

        Does::Question { asks, .. } => Some((0, asks)),
        _ => None,
    }
}

impl Read {
    pub fn comes(&mut self, file: String, recording: Option<Arc<Recording>>, is_whole: bool) {
        let is_as_it_was = self.file == file
            && self.is_whole == is_whole
            && self.recording.as_ref().map(Arc::as_ptr) == recording.as_ref().map(Arc::as_ptr);

        *self = Self {
            file,
            recording,
            is_whole,
            is_awaited: !is_whole || !is_as_it_was,
        };
    }
}

impl Said {
    fn of(file: &str, node: &Id, does: &Does, line: usize) -> Option<Self> {
        let (line, spoken) = spoken_at(does, line)?;

        (!spoken.voice.is_empty()).then(|| Self {
            file: file.to_owned(),
            node: node.clone(),
            line,
            voice: spoken.voice.clone(),
        })
    }
}

impl Bench {
    fn is_said_where_it_is_tried(&self, tried: &Tried) -> Option<Said> {
        let stand = &tried.stand;

        if tried.has_ended || stand.enters {
            return None;
        }

        let node = stand.node.as_ref()?;
        let story = self.document.as_ref()?.story(&stand.file)?;

        Said::of(&stand.file, node, &story.nodes.get(node)?.does, stand.line)
    }

    pub fn is_said_with_a_voice(&self) -> Option<Said> {
        if self.plays {
            return None;
        }

        if let Some(tried) = &self.storying.tried {
            return self.is_said_where_it_is_tried(tried);
        }

        let told = self.what_was_told()?;
        let node = self.storying.picked.foremost.as_ref()?;

        Said::of(
            &told.file,
            node,
            &told.story.nodes.get(node)?.does,
            self.storying.line,
        )
    }

    pub fn recording_of_the_voice(&self, voice: &str) -> Option<&Arc<Recording>> {
        let read = &self.storying.voice;

        read.recording.as_ref().filter(|_| read.file == voice)
    }

    pub fn says_the_line_from(&mut self, seconds: f64) {
        let is_tried = self.storying.tried.is_some();

        self.storying.playing = self.is_said_with_a_voice().map(|said| Playing {
            said,
            is_tried,
            seconds,
        });
    }

    pub fn goes_on_saying(&mut self, passed: Duration) {
        let said = self.is_said_with_a_voice();
        let is_tried = self.storying.tried.is_some();

        let playing = self
            .storying
            .playing
            .take()
            .filter(|playing| Some(&playing.said) == said.as_ref())
            .filter(|playing| playing.is_tried == is_tried);

        let Some(mut playing) = playing else {
            if is_tried {
                self.says_the_line_from(0.0);
            }

            return;
        };

        let lasts = self
            .recording_of_the_voice(&playing.said.voice)
            .map(|recording| recording.lasts);

        if lasts.is_some() {
            playing.seconds += passed.as_secs_f64();
        }

        let is_over = lasts.is_some_and(|lasts| playing.seconds >= lasts);

        self.storying.playing = (is_tried || !is_over).then_some(playing);
    }

    pub fn is_heard_of_the_story(&self) -> Option<(Story, f64)> {
        let playing = self.storying.playing.as_ref()?;

        Some((self.is_seen_of_the_story()?, playing.seconds))
    }
}
