use std::{
    collections::VecDeque,
    env,
    fmt::{self, Write as _},
    io::{self, IsTerminal as _},
    sync::Arc,
    time::Duration,
};

use laurus_runtime::{Lately, RunLog};
use parking_lot::Mutex;
use tracing::{
    Event, Level, Subscriber,
    field::{Field, Visit},
};
use tracing_subscriber::{
    Layer,
    filter::{FilterExt as _, LevelFilter, Targets},
    fmt as printed,
    layer::{Context, SubscriberExt as _},
    registry,
    util::SubscriberInitExt as _,
};

use crate::{
    error::{Error, Result},
    testing::Spot,
};

pub const WHAT_IS_WRONG: &str = "warn";
pub const WHAT_SCRIPTS_SAY_TOO: &str = "warn,laurus_script::says=info";

const WHAT_TO_LOG: &str = "LAURUS_LOG";
const MESSAGE: &str = "message";
const MOST_KEPT: usize = 1000;
const MOST_BYTES_OF_ONE: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub level: Level,
    pub said: String,
    pub times: u32,
    pub at: Option<Duration>,
    pub spot: Option<Spot>,
    pub by: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct Messages {
    kept: Arc<Mutex<VecDeque<Message>>>,
    now: Arc<Mutex<Option<Duration>>>,
    by: Arc<Mutex<Option<usize>>>,
}

#[derive(Default)]
struct Said {
    message: String,
    with: String,
}

impl Visit for Said {
    fn record_error(&mut self, _: &Field, value: &(dyn std::error::Error + 'static)) {
        write!(self.with, ": {value}").ok();

        let mut cause = value.source();

        while let Some(because) = cause {
            write!(self.with, ", because {because}").ok();
            cause = because.source();
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        if field.name() == MESSAGE {
            write!(self.message, "{value:?}").ok();
        } else {
            write!(self.with, " {field}={value:?}").ok();
        }
    }
}

pub fn with_its_causes(error: &dyn std::error::Error) -> String {
    let mut said = error.to_string();
    let mut cause = error.source();

    while let Some(because) = cause {
        write!(said, ", because {because}").ok();
        cause = because.source();
    }

    said
}

impl Messages {
    pub fn is_at(&self, now: Option<Duration>) {
        *self.now.lock() = now;
    }

    pub fn is_by(&self, joiner: Option<usize>) {
        *self.by.lock() = joiner;
    }

    pub fn say(&self, level: Level, said: String) {
        self.say_of(level, said, None);
    }

    pub fn say_of(&self, level: Level, mut said: String, spot: Option<Spot>) {
        said.truncate(said.floor_char_boundary(MOST_BYTES_OF_ONE));

        let by = *self.by.lock();
        let mut kept = self.kept.lock();

        if let Some(last) = kept.back_mut()
            && last.level == level
            && last.said == said
            && last.spot == spot
            && last.by == by
        {
            last.times = last.times.saturating_add(1);

            return;
        }

        if kept.len() == MOST_KEPT {
            kept.pop_front();
        }

        kept.push_back(Message {
            level,
            said,
            times: 1,
            at: *self.now.lock(),
            spot,
            by,
        });
    }

    pub fn complain(&self, error: &Error) {
        self.say(Level::ERROR, with_its_causes(error));
    }

    pub fn are_of_no_run(&self) {
        for message in self.kept.lock().iter_mut() {
            message.at = None;
        }
    }

    pub fn clear(&self) {
        self.kept.lock().clear();
    }

    pub fn count(&self) -> usize {
        self.kept.lock().len()
    }

    pub fn among(&self, rows: std::ops::Range<usize>) -> Vec<Message> {
        self.kept
            .lock()
            .iter()
            .skip(rows.start)
            .take(rows.len())
            .cloned()
            .collect()
    }

    pub fn looked_over<Found>(&self, looks: impl FnOnce(&VecDeque<Message>) -> Found) -> Found {
        looks(&self.kept.lock())
    }

    pub fn last(&self) -> Option<Message> {
        self.kept.lock().back().cloned()
    }
}

impl<S: Subscriber> Layer<S> for Messages {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let mut said = Said::default();

        event.record(&mut said);
        self.say(
            *event.metadata().level(),
            format!("{}{}", said.message, said.with),
        );
    }
}

fn wanted(said: Option<String>, unsaid: &str) -> Result<Targets> {
    said.as_deref()
        .filter(|word| !word.trim().is_empty())
        .unwrap_or(unsaid)
        .parse()
        .map_err(|source| Error::Logging { source })
}

pub fn heard(unsaid: &str) -> Result<Messages> {
    let wanted = wanted(env::var(WHAT_TO_LOG).ok(), unsaid)?;
    let messages = Messages::default();

    registry()
        .with(
            printed::layer()
                .with_writer(io::stderr)
                .with_ansi(io::stderr().is_terminal())
                .without_time()
                .with_filter(wanted.clone()),
        )
        .with(messages.clone().with_filter(wanted.clone()))
        .with(Lately.with_filter(wanted.clone()))
        .with(RunLog.with_filter(wanted.or(LevelFilter::WARN)))
        .init();

    Ok(messages)
}

#[cfg(test)]
mod tests {
    use tracing::{Level, subscriber::with_default};
    use tracing_subscriber::{layer::SubscriberExt as _, registry};

    use super::{MOST_KEPT, Messages};

    #[test]
    fn what_is_logged_is_kept_with_what_it_was_about() {
        let messages = Messages::default();

        with_default(registry().with(messages.clone()), || {
            tracing::warn!(file = "a.gltf", "a model is missing");
        });

        let last = messages.last().expect("a message");

        assert_eq!(last.level, Level::WARN);
        assert_eq!(last.said, "a model is missing file=\"a.gltf\"");
    }

    #[test]
    fn the_same_said_again_is_counted_and_the_oldest_are_let_go() {
        let messages = Messages::default();

        messages.say(Level::INFO, "once more".to_owned());
        messages.say(Level::INFO, "once more".to_owned());

        assert_eq!(messages.count(), 1);
        assert_eq!(messages.last().expect("a message").times, 2);

        for turn in 0..2 * MOST_KEPT {
            messages.say(Level::INFO, turn.to_string());
        }

        assert_eq!(messages.count(), MOST_KEPT);
    }
}
