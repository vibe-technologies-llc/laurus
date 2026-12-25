use std::{ops::RangeInclusive, time::Duration};

use laurus_runtime::{Happened, Happening, Keeper, Stage, Strayed, WhyNoRun};

use crate::{glyph::Icon, in_the_game::Wait};

const SECONDS_IN_A_MINUTE: f64 = 60.0;
const HUNDREDTHS: f64 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whither {
    At(Duration),
    AFrameBack,
    AFrameOn,
    AStepBack,
    AStepOn,
    ToTheLastThatHappened,
    ToTheNextThatHappened,
    ToTheBeginning,
    ToTheRun,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Scene,
    Failure,
    Mark,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Marked {
    pub at: Duration,
    pub is: Sort,
    pub says: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RunKept {
    pub between: RangeInclusive<Duration>,
    pub stands: Duration,
    pub heads_for: Option<Duration>,
    pub is_back: bool,
    pub marks: Vec<Marked>,
    pub strayed: Option<String>,
}

#[derive(Default)]
pub struct LookingBack {
    kept: Option<Result<RunKept, WhyNoRun>>,
    is_back: bool,
}

impl Sort {
    pub const fn icon(self) -> Icon {
        match self {
            Self::Scene => Icon::Scene,
            Self::Failure => Icon::Failure,
            Self::Mark => Icon::Flag,
        }
    }
}

pub fn told(at: Duration) -> String {
    let hundredths = (at.as_secs_f64() * HUNDREDTHS).round() as u64;
    let [minutes, seconds, hundredths] =
        [hundredths / 6000, hundredths / 100 % 60, hundredths % 100];

    format!("{minutes}:{seconds:02}.{hundredths:02}")
}

pub fn typed(text: &str) -> Option<Duration> {
    let mut parts = text.trim().trim_end_matches('s').trim().rsplit(':');

    let seconds: f64 = parts.next()?.trim().parse().ok()?;
    let minutes: f64 = match parts.next() {
        Some(minutes) => minutes.trim().parse::<u32>().ok()?.into(),
        None => 0.0,
    };

    if parts.next().is_some() || seconds.is_sign_negative() {
        return None;
    }

    Duration::try_from_secs_f64(minutes * SECONDS_IN_A_MINUTE + seconds).ok()
}

pub fn why_there_is_none(why: WhyNoRun) -> Option<&'static str> {
    match why {
        WhyNoRun::IsNotKept => None,

        WhyNoRun::IsOfWhoJoined => {
            Some("The run of whoever joined a game is not kept, only the host's")
        }

        WhyNoRun::HasNothingYet => Some("Nothing of the run is kept yet"),
    }
}

fn said_of(what: &Happening) -> (Sort, String) {
    match what {
        Happening::WentTo { scene } => (Sort::Scene, format!("Went to {scene}")),
        Happening::CameBack => (Sort::Scene, "Came back to a save".to_owned()),
        Happening::StartedOver => (Sort::Scene, "Started over".to_owned()),
        Happening::ScriptFailed { says } => (Sort::Failure, says.clone()),

        Happening::StoppedAt { file, line } => (Sort::Mark, format!("Stopped at {file}:{line}")),
    }
}

fn said_of_the_stray(strayed: &Strayed) -> String {
    format!(
        "Not quite what was played, since {}: {}",
        told(strayed.at),
        strayed.how
    )
}

fn marked(keeper: &Keeper, Happened { frame, what }: &Happened) -> Option<Marked> {
    let (is, says) = said_of(what);

    Some(Marked {
        at: keeper.moment(*frame)?.at,
        is,
        says,
    })
}

impl RunKept {
    fn of(stage: &Stage) -> Option<Result<Self, WhyNoRun>> {
        let keeper = match stage.run_kept() {
            Ok(keeper) => keeper,
            Err(why) => return Some(Err(why)),
        };
        let frames = keeper.frames()?;
        let at = |frame: u64| Some(keeper.moment(frame)?.at);
        let stands_on = stage.looks_back_on().unwrap_or(*frames.end());

        Some(Ok(Self {
            between: at(*frames.start())?..=at(*frames.end())?,
            stands: at(stands_on)?,
            heads_for: stage.heads_back_for().and_then(at),
            is_back: stage.looks_back(),
            marks: keeper
                .happened()
                .iter()
                .filter_map(|happened| marked(keeper, happened))
                .collect(),
            strayed: stage.strayed().map(said_of_the_stray),
        }))
    }

    pub fn shown(&self) -> Duration {
        self.heads_for.unwrap_or(self.stands)
    }

    pub fn mark_near(&self, at: Duration, within: Duration) -> Option<&Marked> {
        self.marks
            .iter()
            .filter(|mark| mark.at.abs_diff(at) <= within)
            .min_by_key(|mark| mark.at.abs_diff(at))
    }

    pub fn told(&self) -> String {
        let shown = self.shown();
        let mut said = format!("{} of {}", told(shown), told(*self.between.end()));

        if !self.is_back && self.heads_for.is_none() {
            said.push_str(", where the game stands");
        }

        for mark in self.marks.iter().filter(|mark| mark.at == shown) {
            said.push_str(", ");
            said.push_str(&mark.says);
        }

        said
    }
}

impl LookingBack {
    pub fn follows(&mut self, stage: Option<&Stage>) {
        self.is_back = stage.is_some_and(Stage::looks_back);
        self.kept = stage
            .filter(|stage| stage.is_held() || stage.stands_still().is_some())
            .and_then(RunKept::of);
    }

    pub const fn is_back(&self) -> bool {
        self.is_back
    }

    pub fn is_back_or_goes_there(&self) -> bool {
        self.is_back || self.kept().is_some_and(|kept| kept.heads_for.is_some())
    }

    pub const fn wait(&self) -> Option<Wait> {
        if self.is_back {
            Some(Wait::LooksBack)
        } else {
            None
        }
    }

    pub const fn kept(&self) -> Option<&RunKept> {
        match &self.kept {
            Some(Ok(kept)) => Some(kept),
            _ => None,
        }
    }

    pub fn why_not(&self) -> Option<&'static str> {
        match &self.kept {
            Some(Err(why)) => why_there_is_none(*why),
            _ => None,
        }
    }

    pub fn shown_to(&self) -> Option<Duration> {
        self.kept()
            .filter(|kept| kept.is_back)
            .map(|kept| kept.stands)
    }

    #[cfg(test)]
    pub fn stands_on(kept: Result<RunKept, WhyNoRun>) -> Self {
        Self {
            is_back: kept.as_ref().is_ok_and(|kept| kept.is_back),
            kept: Some(kept),
        }
    }
}

pub fn frame_for(stage: &Stage, whither: Whither) -> Option<u64> {
    let keeper = stage.run_kept().ok()?;
    let frames = keeper.frames()?;
    let [first, last] = [*frames.start(), *frames.end()];
    let now = stage
        .heads_back_for()
        .or_else(|| stage.looks_back_on())
        .unwrap_or(last);
    let happened = |happened: Option<&Happened>| happened.map(|happened| happened.frame);

    Some(match whither {
        Whither::At(at) => keeper.frame_at(at)?,
        Whither::AFrameBack => now.saturating_sub(1).max(first),
        Whither::AFrameOn => (now + 1).min(last),
        Whither::AStepBack => keeper.a_step_back_from(now).unwrap_or(first),
        Whither::AStepOn => keeper.a_step_on_from(now).unwrap_or(last),

        Whither::ToTheLastThatHappened => happened(keeper.happened_before(now)).unwrap_or(first),

        Whither::ToTheNextThatHappened => happened(keeper.happened_after(now)).unwrap_or(last),
        Whither::ToTheBeginning => first,
        Whither::ToTheRun => last,
    })
}

#[cfg(test)]
pub mod tests;
