mod logs;

use std::{
    backtrace::Backtrace,
    collections::VecDeque,
    env,
    fmt::{self, Write as _},
    fs::{self, File, OpenOptions},
    io::{self, Read as _, Seek as _, SeekFrom, Write as _},
    iter,
    panic::{self, PanicHookInfo},
    path::{self, Path, PathBuf},
    process,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use laurus_asset::write_whole;
use laurus_render::Description;
use laurus_scene::{Step, headed};
pub use logs::RunLog;
use parking_lot::{Mutex, Once};
use toml::{Table, Value};
use tracing::{
    Event, Level, Subscriber,
    field::{Field, Visit},
};
use tracing_subscriber::{Layer, layer::Context};

use crate::{
    error::{Error, Result},
    project::Opened,
    saves::game_named,
    stage::Folders,
};

const KIND: &str = "crash";
const STEPS: &[Step] = &[];
const ENGINE: &str = concat!("laurus ", env!("CARGO_PKG_VERSION"));
const OF_THE_EDITOR: &str = "laurus-editor";
const REPORTED_AS: &str = "toml";
const MARKED_AS: &str = "playing";
const MESSAGE: &str = "message";
const WORDLESS: &str = "a panic without words";
const UNNAMED: &str = "unnamed";
const HOME: &str = "~";
const SOMEONE: &str = "someone";
const THIS_MACHINE: &str = "this-machine";
const DESCRIBES_THE_SYSTEM: &str = "/etc/os-release";
const NAMES_THE_KERNEL: &str = "/proc/sys/kernel/osrelease";
const NAMES_THE_MACHINE: &str = "/etc/hostname";
const PRETTY_NAME: &str = "PRETTY_NAME=";
const NAMES_THE_DESKTOP: &str = "XDG_CURRENT_DESKTOP";
const NAMES_THE_HOME: [&str; 2] = ["HOME", "USERPROFILE"];
const NAMES_THE_PERSON: [&str; 3] = ["USER", "LOGNAME", "USERNAME"];
const NAMES_THE_MACHINE_INSTEAD: [&str; 2] = ["HOSTNAME", "COMPUTERNAME"];

const MOST_REPORTS: usize = 16;
const MOST_LINES: usize = 100;
const MOST_BYTES_OF_A_LINE: usize = 512;
const MOST_BYTES_OF_THE_MESSAGE: usize = 4096;
const MOST_BYTES_OF_THE_BACKTRACE: usize = 64 << 10;
const MOST_CAUSES: usize = 16;
const MOST_BYTES_OF_A_MARK: u64 = 256;
const MOST_BYTES_THE_SYSTEM_SAYS: u64 = 16 << 10;
const WAITS_FOR_ANOTHER_THREAD: Duration = Duration::from_secs(1);
const SECONDS_A_DAY: u64 = 86_400;
const DAYS_BEFORE_THE_EPOCH: u64 = 719_468;
const DAYS_OF_AN_ERA: u64 = 146_097;

static RUN: Mutex<Option<Run>> = Mutex::new(None);
static NOTED: Mutex<Noted> = Mutex::new(Noted {
    scene: None,
    device: None,
});
static LATELY: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
static FRAMES: AtomicU64 = AtomicU64::new(0);
static RUNS: AtomicU64 = AtomicU64::new(0);
static HOOKED: Once = Once::new();

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crashes {
    folder: PathBuf,
    logs: PathBuf,
    game: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    Reported { game: String, report: PathBuf },
    Unreported { game: String },
}

pub struct Lookout {
    number: u64,
    mark: PathBuf,
    _held: File,
    _log: Option<logs::Log>,
    heard: Arc<AtomicBool>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Lately;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Device {
    name: String,
    kind: String,
    driver: String,
    vulkan: String,
}

struct Noted {
    scene: Option<String>,
    device: Option<Device>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Private {
    home: Option<String>,
    name: Option<String>,
    machine: Option<String>,
}

struct Run {
    number: u64,
    game: String,
    folder: PathBuf,
    mark: PathBuf,
    held: Option<File>,
    began: Instant,
    private: Private,
    system: String,
    compositor: Option<String>,
    log: Option<PathBuf>,
    heard: Arc<AtomicBool>,
}

#[derive(Clone, Debug)]
enum End {
    Panicked {
        place: Option<String>,
        backtrace: String,
    },
    Failed {
        causes: Vec<String>,
    },
}

struct LostCard<'a> {
    report: Option<&'a Path>,
}

#[derive(Clone, Debug)]
struct Report {
    game: String,
    scene: Option<String>,
    at: Duration,
    played: Duration,
    frames: u64,
    system: String,
    compositor: Option<String>,
    device: Option<Device>,
    thread: String,
    message: String,
    end: End,
    log: Vec<String>,
    log_file: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Moment {
    year: u64,
    month: u64,
    day: u64,
    hour: u64,
    minute: u64,
    second: u64,
    millisecond: u32,
}

#[derive(Default)]
struct Line {
    message: String,
    with: String,
}

impl Folders {
    pub fn crashes(&self) -> PathBuf {
        self.saves.with_file_name("crashes")
    }

    pub fn logs(&self) -> PathBuf {
        self.saves.with_file_name("logs")
    }
}

impl Crashes {
    pub fn of_the_game_of(scene: &Path, folders: &Folders) -> Self {
        Self::named(game_named(scene, Opened::around(scene).as_ref()), folders)
    }

    pub fn of_the_editor(folders: &Folders) -> Self {
        Self::named(OF_THE_EDITOR.to_owned(), folders)
    }

    fn named(game: String, folders: &Folders) -> Self {
        Self {
            folder: folders.crashes().join(&game),
            logs: folders.logs().join(&game),
            game,
        }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn watched(self) -> Result<(Lookout, Vec<Ended>)> {
        fs::create_dir_all(&self.folder).map_err(|source| Error::CrashesFolder {
            path: self.folder.clone(),
            source,
        })?;

        let ended = self.ended_before()?;
        let mark = self.folder.join(format!("{}.{MARKED_AS}", process::id()));
        let marking = |source| Error::MarkingARun {
            path: mark.clone(),
            source,
        };

        let held = File::create(&mark).map_err(marking)?;

        held.try_lock().map_err(|refused| marking(refused.into()))?;

        let number = RUNS.fetch_add(1, Ordering::Relaxed);
        let private = Private::of_this_machine();

        let log = logs::Log::begun(&self.logs, &self.game, private.clone(), number)
            .inspect_err(|error| {
                tracing::warn!(
                    error = error as &dyn std::error::Error,
                    "nothing of this run is kept in a log"
                );
            })
            .ok();

        let is_heard = Arc::new(AtomicBool::new(false));

        FRAMES.store(0, Ordering::Relaxed);
        *RUN.lock() = Some(Run {
            number,
            game: self.game,
            folder: self.folder,
            mark: mark.clone(),
            held: held.try_clone().ok(),
            began: Instant::now(),
            private,
            system: system_named(),
            compositor: env::var(NAMES_THE_DESKTOP)
                .ok()
                .filter(|named| !named.is_empty()),
            log: log.as_ref().map(|log| log.path().to_owned()),
            heard: Arc::clone(&is_heard),
        });
        HOOKED.call_once(|| {
            let before = panic::take_hook();

            panic::set_hook(Box::new(move |panic| {
                heard(panic);
                before(panic);
            }));
        });

        Ok((
            Lookout {
                number,
                mark,
                _held: held,
                _log: log,
                heard: is_heard,
            },
            ended,
        ))
    }

    fn ended_before(&self) -> Result<Vec<Ended>> {
        let found = fs::read_dir(&self.folder).map_err(|source| Error::CrashesFolder {
            path: self.folder.clone(),
            source,
        })?;

        let mut marks: Vec<PathBuf> = found
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ending| ending == MARKED_AS))
            .collect();

        marks.sort();

        Ok(marks.iter().filter_map(|mark| self.left_by(mark)).collect())
    }

    pub(crate) fn left_by(&self, mark: &Path) -> Option<Ended> {
        let file = OpenOptions::new().read(true).write(true).open(mark).ok()?;

        file.try_lock().ok()?;

        let mut named = String::new();

        (&file)
            .take(MOST_BYTES_OF_A_MARK)
            .read_to_string(&mut named)
            .ok();

        if let Err(error) = fs::remove_file(mark) {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                mark = %mark.display(),
                "the mark of a run that has ended is left"
            );
        }

        let game = self.game.clone();

        Some(match self.report_named(named.trim()) {
            Some(report) => Ended::Reported { game, report },
            None => Ended::Unreported { game },
        })
    }

    fn report_named(&self, name: &str) -> Option<PathBuf> {
        let named = Path::new(name);
        let is_a_report_here = named.file_name() == Some(named.as_os_str())
            && named
                .extension()
                .is_some_and(|ending| ending == REPORTED_AS);

        let report = self.folder.join(named);

        (is_a_report_here && report.is_file()).then_some(report)
    }
}

impl Lookout {
    fn keeps_what_ended_it(&self, error: &Error) -> Option<PathBuf> {
        let run = RUN.try_lock_for(WAITS_FOR_ANOTHER_THREAD)?;
        let run = run.as_ref().filter(|run| run.number == self.number)?;

        if run.heard.swap(true, Ordering::SeqCst) {
            return None;
        }

        let causes = causes_of(error).map(ToString::to_string).collect();

        logs::written_out();

        run.keeps(&run.reports(error.to_string(), End::Failed { causes }))
            .inspect_err(|error| {
                tracing::warn!(
                    error = error as &dyn std::error::Error,
                    "what ended the run could not be written down"
                );
            })
            .ok()
    }
}

impl fmt::Display for LostCard<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(
            "the graphics card stopped answering: try a newer driver, close other programs that use the card, or ask less of it, as a smaller window or lower settings",
        )?;

        match self.report {
            Some(report) => write!(
                formatter,
                "; what was being done is written in {}, and is sent nowhere unless it is sent by hand",
                report.display()
            ),
            None => Ok(()),
        }
    }
}

impl fmt::Display for Ended {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Reported { game, report } => write!(
                formatter,
                "{game} crashed the last time it ran: what it was doing is written in {}, and is sent nowhere unless it is sent by hand",
                report.display()
            ),
            Self::Unreported { game } => write!(
                formatter,
                "{game} stopped the last time it ran without being left and without a report: it was ended from outside, or crashed where no panic is heard"
            ),
        }
    }
}

impl Drop for Lookout {
    fn drop(&mut self) {
        let mut run = RUN.lock();

        if run.as_ref().is_some_and(|run| run.number == self.number) {
            *run = None;
        }

        drop(run);

        if self.heard.load(Ordering::SeqCst) {
            return;
        }

        if let Err(error) = fs::remove_file(&self.mark) {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                mark = %self.mark.display(),
                "the mark of this run is left, so the next will think it crashed"
            );
        }
    }
}

impl Visit for Line {
    fn record_error(&mut self, field: &Field, value: &(dyn std::error::Error + 'static)) {
        write!(self.with, " {field}={value}").ok();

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

impl<S: Subscriber> Layer<S> for Lately {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let mut line = Line::default();

        event.record(&mut line);

        let metadata = event.metadata();
        let said = cut(
            format!(
                "{} {}: {}{}",
                metadata.level(),
                metadata.target(),
                line.message,
                line.with
            ),
            MOST_BYTES_OF_A_LINE,
        );

        let Some(mut lately) = LATELY.try_lock_for(WAITS_FOR_ANOTHER_THREAD) else {
            return;
        };

        while lately.len() >= MOST_LINES {
            lately.pop_front();
        }

        lately.push_back(said);
    }
}

impl Device {
    fn of(description: &Description) -> Self {
        Self {
            name: description.name.clone(),
            kind: format!("{:?}", description.kind).to_lowercase(),
            driver: description.driver.clone(),
            vulkan: description.vulkan.to_string(),
        }
    }
}

impl Private {
    fn of_this_machine() -> Self {
        let said = |names: &[&str]| {
            names
                .iter()
                .find_map(|name| env::var(name).ok())
                .map(|said| said.trim().to_owned())
                .filter(|said| !said.is_empty())
        };

        Self {
            home: said(&NAMES_THE_HOME)
                .map(|home| home.trim_end_matches(['/', '\\']).to_owned())
                .filter(|home| !home.is_empty()),
            name: said(&NAMES_THE_PERSON),
            machine: read_at_most(Path::new(NAMES_THE_MACHINE))
                .map(|named| named.trim().to_owned())
                .filter(|named| !named.is_empty())
                .or_else(|| said(&NAMES_THE_MACHINE_INSTEAD)),
        }
    }

    fn hidden(&self, text: &str) -> String {
        let mut hidden = match &self.home {
            Some(home) => text.replace(home.as_str(), HOME),
            None => text.to_owned(),
        };

        for (word, instead) in [(&self.name, SOMEONE), (&self.machine, THIS_MACHINE)] {
            if let Some(word) = word {
                hidden = replaced_as_a_word(&hidden, word, instead);
            }
        }

        hidden
    }
}

impl Run {
    fn keeps(&self, report: &Report) -> Result<PathBuf> {
        let report = kept(&self.folder, &report.written(&self.private), report.at)?;

        if let Some(held) = &self.held {
            self.tells_the_mark(held, &report)
                .map_err(|source| Error::MarkingARun {
                    path: self.mark.clone(),
                    source,
                })?;
        }

        Ok(report)
    }

    fn tells_the_mark(&self, mut held: &File, report: &Path) -> io::Result<()> {
        let named = report.file_name().unwrap_or_default().to_string_lossy();

        held.set_len(0)?;
        held.seek(SeekFrom::Start(0))?;
        held.write_all(named.as_bytes())?;
        held.sync_data()
    }

    fn reports(&self, message: String, end: End) -> Report {
        let (scene, device) = NOTED
            .try_lock_for(WAITS_FOR_ANOTHER_THREAD)
            .map(|noted| (noted.scene.clone(), noted.device.clone()))
            .unwrap_or_default();
        let log = LATELY
            .try_lock_for(WAITS_FOR_ANOTHER_THREAD)
            .map(|lately| lately.iter().cloned().collect())
            .unwrap_or_default();

        Report {
            game: self.game.clone(),
            scene,
            at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default(),
            played: self.began.elapsed(),
            frames: FRAMES.load(Ordering::Relaxed),
            system: self.system.clone(),
            compositor: self.compositor.clone(),
            device,
            thread: thread::current().name().unwrap_or(UNNAMED).to_owned(),
            message,
            end,
            log,
            log_file: self.log.as_ref().map(|log| log.display().to_string()),
        }
    }
}

impl Report {
    fn written(&self, private: &Private) -> String {
        let line = |text: &str| cut(private.hidden(&flattened(text)), MOST_BYTES_OF_A_LINE);
        let log: Vec<Value> = self
            .log
            .iter()
            .skip(self.log.len().saturating_sub(MOST_LINES))
            .map(|said| Value::String(line(said)))
            .collect();
        let mut written = headed(KIND, STEPS);

        written.push('\n');
        written.push_str(&said("engine", ENGINE));
        written.push_str(&said("game", line(&self.game)));

        if let Some(scene) = &self.scene {
            written.push_str(&said("scene", line(scene)));
        }

        written.push_str(&said("at", Moment::of(self.at).said()));
        written.push_str(&said(
            "played_seconds",
            (self.played.as_secs_f64() * 1e3).round() / 1e3,
        ));
        written.push_str(&said(
            "frames",
            i64::try_from(self.frames).unwrap_or(i64::MAX),
        ));
        written.push_str(&said("system", line(&self.system)));

        if let Some(compositor) = &self.compositor {
            written.push_str(&said("compositor", line(compositor)));
        }

        written.push_str(match &self.end {
            End::Panicked { .. } => "\n[panic]\n",
            End::Failed { .. } => "\n[error]\n",
        });
        written.push_str(&said(
            "message",
            cut(
                private.hidden(&flattened(&self.message)),
                MOST_BYTES_OF_THE_MESSAGE,
            ),
        ));

        match &self.end {
            End::Panicked {
                place: Some(place), ..
            } => written.push_str(&said("place", line(place))),
            End::Panicked { place: None, .. } => {}

            End::Failed { causes } => {
                let causes: Vec<Value> = causes
                    .iter()
                    .take(MOST_CAUSES)
                    .map(|cause| Value::String(line(cause)))
                    .collect();

                written.push_str(&said("causes", causes));
            }
        }

        written.push_str(&said("thread", line(&self.thread)));

        if let Some(device) = &self.device {
            written.push_str("\n[device]\n");
            written.push_str(&said("name", line(&device.name)));
            written.push_str(&said("kind", line(&device.kind)));
            written.push_str(&said("driver", line(&device.driver)));
            written.push_str(&said("vulkan", line(&device.vulkan)));
        }

        written.push_str("\n[log]\n");

        if let Some(file) = &self.log_file {
            written.push_str(&said("file", line(file)));
        }

        written.push_str(&said("lines", log));

        if let End::Panicked { backtrace, .. } = &self.end {
            let backtrace = cut(
                private.hidden(
                    &backtrace.replace(|letter: char| letter.is_control() && letter != '\n', " "),
                ),
                MOST_BYTES_OF_THE_BACKTRACE,
            );

            written.push_str("\n[backtrace]\n");
            written.push_str(&said("calls", backtrace));
        }

        written
    }
}

impl Moment {
    fn of(since_the_epoch: Duration) -> Self {
        let seconds = since_the_epoch.as_secs();
        let of_the_day = seconds % SECONDS_A_DAY;

        let shifted = seconds / SECONDS_A_DAY + DAYS_BEFORE_THE_EPOCH;
        let era = shifted / DAYS_OF_AN_ERA;
        let of_the_era = shifted % DAYS_OF_AN_ERA;
        let year_of_the_era =
            (of_the_era - of_the_era / 1460 + of_the_era / 36_524 - of_the_era / 146_096) / 365;

        let day_of_the_year =
            of_the_era - (365 * year_of_the_era + year_of_the_era / 4 - year_of_the_era / 100);
        let month_from_march = (5 * day_of_the_year + 2) / 153;

        let month = if month_from_march < 10 {
            month_from_march + 3
        } else {
            month_from_march - 9
        };

        Self {
            year: year_of_the_era + era * 400 + u64::from(month <= 2),
            month,
            day: day_of_the_year - (153 * month_from_march + 2) / 5 + 1,
            hour: of_the_day / 3600,
            minute: of_the_day % 3600 / 60,
            second: of_the_day % 60,
            millisecond: since_the_epoch.subsec_millis(),
        }
    }

    fn named(self) -> String {
        let Self {
            year,
            month,
            day,
            hour,
            minute,
            second,
            millisecond,
        } = self;

        format!("{year:04}-{month:02}-{day:02}T{hour:02}-{minute:02}-{second:02}.{millisecond:03}")
    }

    fn said(self) -> String {
        let Self {
            year,
            month,
            day,
            hour,
            minute,
            second,
            millisecond: _,
        } = self;

        format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC")
    }
}

pub(crate) fn looked_out_for(crashes: Crashes) -> Option<Lookout> {
    match crashes.watched() {
        Ok((lookout, ended)) => {
            for ended in ended {
                tracing::warn!("{ended}");
            }

            Some(lookout)
        }

        Err(error) => {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "a crash would not be written down"
            );

            None
        }
    }
}

pub(crate) fn notes_the_scene(scene: &Path, project: Option<&Opened>) {
    let within = project.and_then(|opened| {
        let scene = path::absolute(scene).ok()?;
        let folder = path::absolute(&opened.folder).ok()?;

        Some(scene.strip_prefix(folder).ok()?.to_owned())
    });

    NOTED.lock().scene = Some(
        within
            .as_deref()
            .unwrap_or(scene)
            .to_string_lossy()
            .into_owned(),
    );
}

pub(crate) fn notes_the_device(description: &Description) {
    NOTED.lock().device = Some(Device::of(description));
}

pub(crate) fn a_frame_passed() {
    FRAMES.fetch_add(1, Ordering::Relaxed);
}

pub fn ends_the_run(lookout: Option<&Lookout>, error: &Error) {
    let said = iter::once(error.to_string())
        .chain(causes_of(error).map(ToString::to_string))
        .collect::<Vec<_>>()
        .join(", because ");

    logs::told(Level::ERROR, format!("the run ends: {said}"));

    if error.ends_a_run() {
        let report = lookout.and_then(|lookout| lookout.keeps_what_ended_it(error));

        if error.is_device_lost() {
            tracing::error!(
                "{}",
                LostCard {
                    report: report.as_deref()
                }
            );
        } else if let Some(report) = report {
            tracing::error!(
                "what was being done as the run ended is written in {}, and is sent nowhere unless it is sent by hand",
                report.display()
            );
        }
    }

    logs::written_out();
}

fn causes_of(
    error: &dyn std::error::Error,
) -> impl Iterator<Item = &(dyn std::error::Error + 'static)> {
    iter::successors(error.source(), |&cause| cause.source())
}

fn heard(panic: &PanicHookInfo<'_>) {
    let message = panic.payload_as_str().unwrap_or(WORDLESS);

    logs::told(Level::ERROR, format!("panic: {message}"));
    keeps_what_panicked(panic, message);
    logs::written_out();
}

fn keeps_what_panicked(panic: &PanicHookInfo<'_>, message: &str) {
    let Some(run) = RUN.try_lock_for(WAITS_FOR_ANOTHER_THREAD) else {
        return;
    };
    let Some(run) = run.as_ref() else {
        return;
    };

    if run.heard.swap(true, Ordering::SeqCst) {
        return;
    }

    let end = End::Panicked {
        place: panic.location().map(ToString::to_string),
        backtrace: Backtrace::force_capture().to_string(),
    };

    match run.keeps(&run.reports(message.to_owned(), end)) {
        Ok(report) => tracing::error!(
            "what {} was doing as it crashed is written in {}, and is sent nowhere unless it is sent by hand",
            run.game,
            report.display()
        ),

        Err(error) => tracing::warn!(
            error = &error as &dyn std::error::Error,
            "the crash could not be written down"
        ),
    }
}

fn kept(folder: &Path, written: &str, at: Duration) -> Result<PathBuf> {
    let report = folder.join(format!("{}.{REPORTED_AS}", Moment::of(at).named()));

    write_whole(&report, &[written.as_bytes()])
        .map_err(|source| Error::WritingACrashReport { source })?;

    let mut reports = reports_in(folder)?;

    let over = reports.len().saturating_sub(MOST_REPORTS);

    for old in reports.drain(..over) {
        fs::remove_file(&old)
            .map_err(|source| Error::DroppingAnOldCrashReport { path: old, source })?;
    }

    Ok(report)
}

fn reports_in(folder: &Path) -> Result<Vec<PathBuf>> {
    let found = fs::read_dir(folder).map_err(|source| Error::CrashesFolder {
        path: folder.to_owned(),
        source,
    })?;

    let mut reports: Vec<PathBuf> = found
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension().is_some_and(|ending| ending == REPORTED_AS) && path.is_file()
        })
        .collect();

    reports.sort();

    Ok(reports)
}

fn said(key: &str, value: impl Into<Value>) -> String {
    let table = Table::from_iter([(key.to_owned(), value.into())]);

    toml::to_string_pretty(&table).unwrap_or_default()
}

fn flattened(text: &str) -> String {
    text.replace(char::is_control, " ")
}

fn cut(mut text: String, most: usize) -> String {
    text.truncate(text.floor_char_boundary(most));

    text
}

fn replaced_as_a_word(text: &str, word: &str, instead: &str) -> String {
    let is_of_a_word = |letter: char| letter.is_alphanumeric();
    let mut replaced = String::with_capacity(text.len());
    let mut from = 0;

    for (at, _) in text.match_indices(word) {
        let (before, after) = (&text[..at], &text[at + word.len()..]);

        if before.chars().next_back().is_some_and(is_of_a_word)
            || after.chars().next().is_some_and(is_of_a_word)
        {
            continue;
        }

        replaced.push_str(&text[from..at]);
        replaced.push_str(instead);
        from = at + word.len();
    }

    replaced.push_str(&text[from..]);

    replaced
}

fn read_at_most(path: &Path) -> Option<String> {
    let mut read = String::new();

    File::open(path)
        .ok()?
        .take(MOST_BYTES_THE_SYSTEM_SAYS)
        .read_to_string(&mut read)
        .ok()?;

    Some(read)
}

fn system_named() -> String {
    let pretty = read_at_most(Path::new(DESCRIBES_THE_SYSTEM)).and_then(|described| {
        described.lines().find_map(|line| {
            Some(
                line.strip_prefix(PRETTY_NAME)?
                    .trim_matches(['"', '\''])
                    .to_owned(),
            )
        })
    });
    let kernel = read_at_most(Path::new(NAMES_THE_KERNEL)).map(|named| named.trim().to_owned());

    let named = pretty.unwrap_or_else(|| env::consts::OS.to_owned());

    match kernel.filter(|kernel| !kernel.is_empty()) {
        Some(kernel) => format!("{named} ({kernel}, {})", env::consts::ARCH),
        None => format!("{named} ({})", env::consts::ARCH),
    }
}

#[cfg(test)]
mod tests;
