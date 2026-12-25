use std::{
    env,
    io::{self, IsTerminal as _},
};

use tracing::level_filters::LevelFilter;
use tracing_subscriber::{
    Layer as _,
    filter::{FilterExt as _, Targets},
    fmt,
    layer::SubscriberExt as _,
    registry,
    util::SubscriberInitExt as _,
};

use crate::error::{Error, Result};

const WHAT_TO_LOG: &str = "LAURUS_LOG";

fn wanted(said: Option<String>) -> Result<Targets> {
    let Some(word) = said.filter(|word| !word.trim().is_empty()) else {
        return Ok(Targets::new().with_default(LevelFilter::WARN));
    };

    word.parse()
        .map_err(|source| Error::NotWhatToLog { word, source })
}

pub fn heard() -> Result<()> {
    let wanted = wanted(env::var(WHAT_TO_LOG).ok())?;

    let logged = registry().with(
        fmt::layer()
            .with_writer(io::stderr)
            .with_ansi(io::stderr().is_terminal())
            .without_time()
            .with_filter(wanted.clone()),
    );

    #[cfg(target_os = "linux")]
    let logged = logged
        .with(laurus_runtime::Lately.with_filter(wanted.clone()))
        .with(laurus_runtime::RunLog.with_filter(wanted.or(LevelFilter::WARN)));

    logged.init();

    Ok(())
}

#[cfg(test)]
mod tests {
    use tracing::Level;

    use super::wanted;
    use crate::error::Error;

    #[test]
    fn warnings_are_logged_until_something_else_is_asked_for() {
        for said in [None, Some(String::new())] {
            let targets = wanted(said).expect("a filter");

            assert!(targets.would_enable("laurus_vk", &Level::WARN));
            assert!(!targets.would_enable("laurus_vk", &Level::INFO));
        }

        let targets = wanted(Some("laurus_runtime=debug".to_owned())).expect("a filter");

        assert!(targets.would_enable("laurus_runtime::session", &Level::DEBUG));
        assert!(!targets.would_enable("laurus_vk", &Level::ERROR));
    }

    #[test]
    fn a_filter_that_says_nothing_is_refused() {
        assert!(matches!(
            wanted(Some("laurus_runtime=loudly".to_owned())),
            Err(Error::NotWhatToLog { word, .. }) if word == "laurus_runtime=loudly"
        ));
    }
}
