use std::{collections::BTreeSet, fmt::Write};

use crate::{
    error::{Error, Result},
    parts::Flipbook,
};

pub const MOST_CLIPS: usize = 256;
pub const MOST_FRAMES: u32 = 1024;
pub const MOST_FRAMES_A_SECOND: f32 = 1000.0;
pub const LEAST_FRAMES_A_SECOND: f32 = 0.01;
const ONCE: &str = "once";
const THROUGH: char = '-';
pub const SHARE_OF_A_FRAME_FORGIVEN: f64 = 1e-3;

#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub name: String,
    pub from: u32,
    pub to: u32,
    pub rate: f32,
    pub loops: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Clips(Vec<Clip>);

fn frames_of(line: usize, word: &str) -> Result<[u32; 2]> {
    let not_frames = || Error::NotFrames {
        line,
        word: word.to_owned(),
        most: MOST_FRAMES,
    };
    let frame = |said: &str| {
        said.parse::<u32>()
            .ok()
            .filter(|frame| *frame < MOST_FRAMES)
            .ok_or_else(not_frames)
    };

    match word.split_once(THROUGH) {
        Some((from, to)) => Ok([frame(from)?, frame(to)?]),

        None => {
            let alone = frame(word)?;

            Ok([alone, alone])
        }
    }
}

fn rate_of(line: usize, word: &str) -> Result<f32> {
    word.parse::<f32>()
        .ok()
        .filter(|rate| (LEAST_FRAMES_A_SECOND..=MOST_FRAMES_A_SECOND).contains(rate))
        .ok_or_else(|| Error::NotARate {
            line,
            word: word.to_owned(),
            least: LEAST_FRAMES_A_SECOND,
            most: MOST_FRAMES_A_SECOND,
        })
}

impl Clip {
    fn read(line: usize, text: &str) -> Result<Self> {
        let words: Vec<&str> = text.split_whitespace().collect();

        let (name, frames, rate, loops) = match words.as_slice() {
            [name, frames, rate] => (name, frames, rate, true),
            [name, frames, rate, ONCE] => (name, frames, rate, false),

            [_, _, _, word] => {
                return Err(Error::NotOnce {
                    line,
                    word: (*word).to_owned(),
                });
            }

            _ => return Err(Error::NotAClip { line }),
        };
        let [from, to] = frames_of(line, frames)?;

        Ok(Self {
            name: (*name).to_owned(),
            from,
            to,
            rate: rate_of(line, rate)?,
            loops,
        })
    }

    pub const fn frames(&self) -> u32 {
        self.from.abs_diff(self.to) + 1
    }

    fn frames_reached(&self, seconds: f32) -> u64 {
        let reached = f64::from(seconds.max(0.0)) * f64::from(self.rate);

        (reached + SHARE_OF_A_FRAME_FORGIVEN) as u64
    }

    pub fn frame_at(&self, seconds: f32) -> u32 {
        let frames = u64::from(self.frames());
        let reached = self.frames_reached(seconds);

        let along = if self.loops {
            reached % frames
        } else {
            reached.min(frames - 1)
        } as u32;

        if self.from <= self.to {
            self.from + along
        } else {
            self.from - along
        }
    }

    pub fn has_ended_at(&self, seconds: f32) -> bool {
        !self.loops && self.frames_reached(seconds) >= u64::from(self.frames())
    }

    pub fn seconds(&self) -> f32 {
        self.frames() as f32 / self.rate
    }
}

impl Clips {
    pub fn read(text: &str) -> Result<Self> {
        let mut clips = Vec::new();
        let mut names = BTreeSet::new();

        for (line, said) in text.lines().enumerate() {
            if said.trim().is_empty() {
                continue;
            }

            if clips.len() == MOST_CLIPS {
                return Err(Error::TooManyClips { most: MOST_CLIPS });
            }

            let clip = Clip::read(line + 1, said)?;

            if !names.insert(clip.name.clone()) {
                return Err(Error::ClipTwice { name: clip.name });
            }

            clips.push(clip);
        }

        Ok(Self(clips))
    }

    pub fn of(flipbook: &Flipbook) -> Result<Self> {
        Self::read(&flipbook.clips)
    }

    pub fn named(&self, name: &str) -> Option<&Clip> {
        self.0.iter().find(|clip| clip.name == name)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Clip> {
        self.0.iter()
    }

    pub fn written(&self) -> String {
        let mut text = String::new();

        for clip in &self.0 {
            write!(
                text,
                "{} {}{THROUGH}{} {}",
                clip.name, clip.from, clip.to, clip.rate
            )
            .ok();

            if !clip.loops {
                write!(text, " {ONCE}").ok();
            }

            text.push('\n');
        }

        text
    }
}

#[cfg(test)]
mod tests {
    use super::{Clips, MOST_CLIPS};
    use crate::error::Error;

    const WALKS_AND_JUMPS: &str = "\nwalk 0-7 12\n\nidle 8 2\njump 11-9 10 once\n";

    #[test]
    fn clips_are_read_a_line_each_with_their_frames_rate_and_whether_they_loop() {
        let clips = Clips::read(WALKS_AND_JUMPS).expect("clips");

        let walk = clips.named("walk").expect("a walk");
        let idle = clips.named("idle").expect("an idle");
        let jump = clips.named("jump").expect("a jump");

        assert_eq!(
            (walk.from, walk.to, walk.rate, walk.loops),
            (0, 7, 12.0, true)
        );
        assert_eq!((idle.from, idle.to, idle.frames()), (8, 8, 1));
        assert_eq!((jump.from, jump.to, jump.loops), (11, 9, false));
        assert!(clips.named("run").is_none());
        assert_eq!(Clips::read(&clips.written()).expect("clips"), clips);
    }

    #[test]
    fn a_clip_goes_round_at_its_rate_and_one_played_once_stops_on_its_last_frame() {
        let clips = Clips::read(WALKS_AND_JUMPS).expect("clips");

        let walk = clips.named("walk").expect("a walk");
        let jump = clips.named("jump").expect("a jump");

        assert_eq!(walk.frame_at(0.0), 0);
        assert_eq!(walk.frame_at(1.0 / 12.0), 1);
        assert_eq!(walk.frame_at(7.5 / 12.0), 7);
        assert_eq!(walk.frame_at(8.0 / 12.0), 0);
        assert_eq!(walk.frame_at(1.0), 4);
        assert!(!walk.has_ended_at(1e5));
        assert_eq!(jump.frame_at(0.0), 11);
        assert_eq!(jump.frame_at(0.15), 10);
        assert_eq!(jump.frame_at(0.29), 9);
        assert!(!jump.has_ended_at(0.29));
        assert!(jump.has_ended_at(0.3));
        assert_eq!(jump.frame_at(5.0), 9);
    }

    #[test]
    fn what_is_no_clip_is_refused_with_the_line_it_is_on() {
        let refused = |text: &str| Clips::read(text).expect_err("a refusal");

        assert!(matches!(refused("walk 0-7"), Error::NotAClip { line: 1 }));
        assert!(matches!(
            refused("walk 0-7 12\nrun 0-x 3"),
            Error::NotFrames { line: 2, word, .. } if word == "0-x"
        ));
        assert!(matches!(refused("walk 0-1024 12"), Error::NotFrames { .. }));
        assert!(matches!(refused("walk 0-7 0"), Error::NotARate { .. }));
        assert!(matches!(refused("walk 0-7 NaN"), Error::NotARate { .. }));
        assert!(matches!(
            refused("walk 0-7 12 twice"),
            Error::NotOnce { line: 1, word } if word == "twice"
        ));
        assert!(matches!(
            refused("walk 0 1\nwalk 1 1"),
            Error::ClipTwice { name } if name == "walk"
        ));
        assert!(matches!(
            refused(&"a 0 1\n".repeat(MOST_CLIPS + 1)),
            Error::ClipTwice { .. }
        ));

        let many: String = (0..=MOST_CLIPS)
            .map(|clip| format!("c{clip} 0 1\n"))
            .collect();

        assert!(matches!(refused(&many), Error::TooManyClips { .. }));
    }
}
