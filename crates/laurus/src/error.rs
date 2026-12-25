use std::time::Duration;

use tracing_subscriber::filter::ParseError;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("no scene was named")]
    NoScene,
    #[error(
        "--for is how long {} is played for its costs, and no --costs was asked for", scene.display()
    )]
    PlayedForNoCosts { scene: std::path::PathBuf },
    #[error(
        "a walk that is scored against the truth is not timed; ask {} for --costs or --scored",
        scene.display()
    )]
    CostsOfAScoredWalk { scene: std::path::PathBuf },
    #[error("the window closed with {left} frames still to show")]
    ClosedEarly { left: u32 },
    #[error("a film is of a cutscene or of a tape, and both were asked for")]
    FilmOfTwoThings,
    #[error("{word} is not how many pictures a second a film has: 24, 30 or 60")]
    NotARate { word: String },
    #[error("nothing could be made to hear Ctrl+C")]
    DeafToStops {
        #[source]
        source: std::io::Error,
    },
    #[error("the film was stopped, and nothing of it is left")]
    FilmStopped,
    #[error("no folder was named to begin a project in")]
    NoFolder,
    #[error("no folder was named to make a pack of")]
    NothingToPack,
    #[error("no folder was named that holds the libraries of {brand}")]
    NothingToTakeIn { brand: laurus_runtime::Brand },
    #[error("no file was named to write hills to")]
    NoPicture,
    #[error("a plant is asked for as what and into which file, as laurus plant grass grass.glb")]
    NoPlant,
    #[error("{word} is no plant that can be grown; there are {}", known.join(", "))]
    NoSuchPlant {
        word: String,
        known: Vec<&'static str>,
    },
    #[error("{word} is no sample; laurus samples takes the pictures of all there are")]
    NoSuchSample { word: String },
    #[error("a plain model is asked for as what and into which file, as laurus plain box box.glb")]
    NoPlain,
    #[error("{word} is no plain model; there are {}", known.join(", "))]
    NoSuchPlain {
        word: String,
        known: Vec<&'static str>,
    },
    #[error("a block is asked for by its size and into which file, as laurus block 4x1x4 slab.glb")]
    NoBlock,
    #[error("{word} is not a size in metres such as 4x0.5x2")]
    NotMetres { word: String },
    #[error("{word} is not a colour of six digits such as ff5a36")]
    NotAColour { word: String },
    #[error("{word} is not how many times as bright, from 0 to a million")]
    NotTimes { word: String },
    #[error("{word} is not a number of samples from 65 to 8193")]
    NotSamples { word: String },
    #[error("{word} is not a whole number")]
    NotANumber { word: String },
    #[error("{word} is not a port, a whole number from 0 to 65535")]
    NotAPort { word: String },
    #[error("{word} is not an address and a port, as 192.0.2.4:7337")]
    NotAnAddress { word: String },
    #[error(
        "{word} is neither an address and a port, as 192.0.2.4:7337, nor a code of six letters"
    )]
    NotAnAddressOrACode { word: String },
    #[error(
        "{code} is a code, and no rendezvous is set to ask for who has it; --rendezvous says one, or rendezvous in preferences.toml"
    )]
    NoRendezvous { code: laurus_runtime::MeetingCode },
    #[error(
        "{word} is no network; there are none, good, poor and far, and numbers as delay=80,jitter=15,lost=2.5,twice=1,outage=150,every=4000"
    )]
    NoSuchNetwork { word: String },
    #[error("{word} is not a delay in whole milliseconds, from 0 to 2000")]
    NotADelay { word: String },
    #[error("{word} is not a share in percent from 0 to 100, to a tenth at the finest")]
    NotAShareOfANetwork { word: String },
    #[error(
        "a jitter of {} ms about a delay of {} ms would have some come before they were sent", jitter.as_millis(), delay.as_millis()
    )]
    JitterPastItsDelay { jitter: Duration, delay: Duration },
    #[error("{word} is not a whole number of milliseconds")]
    NotMilliseconds { word: String },
    #[error(
        "an outage of {} ms every {} ms is none there can be: say both, as outage=150,every=4000, the outage the shorter and no longer than a minute, and no more than an hour apart", each_lasts.as_millis(), every.as_millis()
    )]
    NoSuchOutages {
        each_lasts: Duration,
        every: Duration,
    },
    #[error("--network is for a game played with others; --hosts or --join makes it one")]
    NetworkOfNobody,
    #[error("{option} is not an option")]
    UnknownOption { option: String },
    #[error("{option} needs a value after it")]
    WithoutItsValue { option: String },
    #[error("{word} is not a whole number above zero")]
    NotACount { word: String },
    #[error("{word} is not a pace in metres a second")]
    NotAPace { word: String },
    #[error("{word} is not a share from 1 to 100")]
    NotAPercent { word: String },
    #[error("{word} is not a number of megabytes")]
    NotMegabytes { word: String },
    #[error("{word} is not a time in seconds, of an hour at most")]
    NotSeconds { word: String },
    #[error("{word} is not a number of days from 1 to 36500")]
    NotDays { word: String },
    #[error("{word} is not a size such as 1920x1080")]
    NotASize { word: String },
    #[error("{word} is not an aspect of the picture; laurus aspects lists them")]
    NoSuchAspect { word: String },
    #[error("{word} is no upscaler; there are dlss, fsr, xess and laurus")]
    NoSuchUpscaler { word: String },
    #[error("{word} is no latency; there are low and usual")]
    NoSuchLatency { word: String },
    #[error("{word} is no language laurus knows; one is said by its code, as en or ar")]
    NoSuchLanguage { word: String },
    #[error("{language} is a made-up language, which no table is of")]
    MadeUpLanguage { language: laurus_runtime::Language },
    #[error("{word} is no lighting; there are traced and rasterized")]
    NoSuchLighting { word: String },
    #[error("{word} is one word too many")]
    OneWordTooMany { word: String },
    #[error("{word} does not say what to log")]
    NotWhatToLog {
        word: String,
        #[source]
        source: ParseError,
    },
    #[cfg(target_os = "linux")]
    #[error("where this program itself is could not be found")]
    NotKnown {
        #[source]
        source: std::io::Error,
    },
    #[cfg(target_os = "linux")]
    #[error("the editor is not at {}, beside this program, and it is what answers", path.display())]
    NoEditor { path: std::path::PathBuf },
    #[cfg(target_os = "linux")]
    #[error("the editor at {} could not be started", path.display())]
    EditorNotStarted {
        path: std::path::PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[cfg(target_os = "linux")]
    #[error("{failed} of what the project needs could not be cooked")]
    NotAllCooked { failed: usize },
    #[cfg(target_os = "linux")]
    #[error("{failed} of {of} tests failed")]
    TestsFailed { failed: usize, of: usize },
    #[cfg(target_os = "linux")]
    #[error("{count} lacking or wrong in the tables of words")]
    WordsLacking { count: usize },
    #[cfg(target_os = "linux")]
    #[error("{keys} of the keys translated were left out")]
    NotAllBroughtIn { keys: usize },
    #[cfg(target_os = "linux")]
    #[error("{broken} of what was found is broken: named and not there, or not to be read")]
    FoundBroken { broken: usize },
    #[cfg(target_os = "linux")]
    #[error("{amiss} of what the mod changes is not as it was written for")]
    ChangesAmiss { amiss: usize },
    #[cfg(target_os = "linux")]
    #[error(transparent)]
    Runtime(#[from] laurus_runtime::Error),
    #[cfg(not(target_os = "linux"))]
    #[error("no window can be opened on this system yet")]
    NotOnThisSystem,
}

pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn error_stays_small_enough_for_result_large_err() {
        assert!(size_of::<Error>() <= 128);
    }
}
