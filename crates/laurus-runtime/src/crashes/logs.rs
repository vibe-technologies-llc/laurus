use std::{
    collections::VecDeque,
    fs::{self, File, OpenOptions},
    io::{self, BufWriter, Seek as _, SeekFrom, Write as _},
    path::{Path, PathBuf},
    sync::{
        Arc, LazyLock,
        atomic::{AtomicU64, Ordering},
        mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use parking_lot::Mutex;
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::{Layer, layer::Context};

use super::{ENGINE, Line, Moment, Private, WAITS_FOR_ANOTHER_THREAD, cut, flattened};
use crate::error::{Error, Result};

const LOGGED_AS: &str = "log";
const MOST_LOGS: usize = 10;
const MOST_BYTES_OF_A_LOG: u64 = 8 << 20;
const MOST_BYTES_OF_A_LOGGED_LINE: usize = 4096;
const MOST_LINES_QUEUED: usize = 4096;
const MOST_LINES_BEFORE_A_RUN: usize = 256;
const MOST_NAMES_TRIED: u32 = 64;
const WRITTEN_OUT_EVERY: Duration = Duration::from_secs(1);
const WAITS_FOR_THE_DISK: Duration = Duration::from_millis(500);
const ASKS_AGAIN_AFTER: Duration = Duration::from_millis(5);
const WRITES_ON: &str = "write a log on";

static STARTED: LazyLock<Instant> = LazyLock::new(Instant::now);
static GOING: Mutex<Going> = Mutex::new(Going::Before(VecDeque::new()));

#[derive(Clone, Copy, Debug, Default)]
pub struct RunLog;

#[derive(Debug)]
struct Logged {
    at: Duration,
    level: Level,
    said: String,
}

#[derive(Debug)]
enum Told {
    Line(Logged),
    WrittenOut(SyncSender<()>),
}

#[derive(Clone)]
struct Teller {
    queue: SyncSender<Told>,
    lost: Arc<AtomicU64>,
}

enum Going {
    Before(VecDeque<Logged>),
    Run { number: u64, teller: Teller },
}

struct Bounded {
    file: BufWriter<File>,
    most: u64,
    head: u64,
    head_is_full: bool,
    tail: u64,
    recent: VecDeque<String>,
    recent_bytes: u64,
    lines_past_the_head: u64,
    bytes_past_the_head: u64,
}

struct Writer {
    kept: Bounded,
    private: Private,
    lost: Arc<AtomicU64>,
    path: PathBuf,
    has_failed: bool,
}

pub(super) struct Log {
    number: u64,
    path: PathBuf,
    ended: Receiver<()>,
}

impl<S: Subscriber> Layer<S> for RunLog {
    fn on_layer(&mut self, _: &mut S) {
        LazyLock::force(&STARTED);
    }

    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let mut line = Line::default();

        event.record(&mut line);

        let metadata = event.metadata();

        told(
            *metadata.level(),
            format!("{}: {}{}", metadata.target(), line.message, line.with),
        );
    }
}

impl Teller {
    fn over(most_queued: usize) -> (Self, Receiver<Told>) {
        let (queue, told) = sync_channel(most_queued);
        let lost = Arc::new(AtomicU64::new(0));

        (Self { queue, lost }, told)
    }

    fn tells(&self, line: Logged) {
        if self.queue.try_send(Told::Line(line)).is_err() {
            self.lost.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn waits_until_written_out(&self) {
        let (done, is_done) = sync_channel(1);
        let until = Instant::now() + WAITS_FOR_THE_DISK;

        let mut asks = Told::WrittenOut(done);

        while let Err(refused) = self.queue.try_send(asks) {
            let TrySendError::Full(again) = refused else {
                return;
            };

            if Instant::now() >= until {
                return;
            }

            asks = again;
            thread::sleep(ASKS_AGAIN_AFTER);
        }

        is_done
            .recv_timeout(until.saturating_duration_since(Instant::now()))
            .ok();
    }
}

impl Bounded {
    fn over(file: File, most: u64) -> Self {
        Self {
            file: BufWriter::new(file),
            most,
            head: 0,
            head_is_full: false,
            tail: 0,
            recent: VecDeque::new(),
            recent_bytes: 0,
            lines_past_the_head: 0,
            bytes_past_the_head: 0,
        }
    }

    fn writes(&mut self, line: &str) -> io::Result<()> {
        let bytes = line.len() as u64;
        let most_of_the_head = self.most / 2;

        if !self.head_is_full && self.head + bytes <= most_of_the_head {
            self.head += bytes;

            return self.file.write_all(line.as_bytes());
        }

        self.head_is_full = true;
        self.lines_past_the_head += 1;
        self.bytes_past_the_head += bytes;
        self.recent.push_back(line.to_owned());
        self.recent_bytes += bytes;

        while self.recent_bytes > self.most / 4 {
            let Some(oldest) = self.recent.pop_front() else {
                break;
            };

            self.recent_bytes -= oldest.len() as u64;
        }

        if self.tail + bytes <= self.most - self.head {
            self.tail += bytes;

            return self.file.write_all(line.as_bytes());
        }

        self.drops_the_middle()
    }

    fn drops_the_middle(&mut self) -> io::Result<()> {
        let missing = format!(
            "... {} lines of {} bytes are missing here\n",
            self.lines_past_the_head - self.recent.len() as u64,
            self.bytes_past_the_head - self.recent_bytes
        );

        self.file.flush()?;
        self.file.get_ref().set_len(self.head)?;
        self.file.seek(SeekFrom::Start(self.head))?;
        self.file.write_all(missing.as_bytes())?;

        for line in &self.recent {
            self.file.write_all(line.as_bytes())?;
        }

        self.tail = missing.len() as u64 + self.recent_bytes;

        Ok(())
    }
}

impl Writer {
    fn of(file: File, most: u64, private: Private, lost: Arc<AtomicU64>, path: PathBuf) -> Self {
        Self {
            kept: Bounded::over(file, most),
            private,
            lost,
            path,
            has_failed: false,
        }
    }

    fn does(&mut self, doing: impl FnOnce(&mut Bounded) -> io::Result<()>) {
        if self.has_failed {
            return;
        }

        if let Err(error) = doing(&mut self.kept) {
            self.has_failed = true;
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                log = %self.path.display(),
                "nothing more of this run is kept in its log"
            );
        }
    }

    fn writes_a_line(&mut self, line: &Logged) {
        let said = cut(
            self.private.hidden(&flattened(&line.said)),
            MOST_BYTES_OF_A_LOGGED_LINE,
        );
        let written = format!(
            "{:9.3} {:>5} {said}\n",
            line.at.as_secs_f64(),
            line.level.as_str()
        );

        self.does(|kept| kept.writes(&written));
    }

    fn tells_what_was_lost(&mut self) {
        let lost = self.lost.swap(0, Ordering::Relaxed);

        if lost > 0 {
            self.does(|kept| {
                kept.writes(&format!(
                    "... {lost} lines did not fit the queue and are lost\n"
                ))
            });
        }
    }

    fn writes_out(&mut self) {
        self.tells_what_was_lost();
        self.does(|kept| kept.file.flush());
    }

    fn works(mut self, told: &Receiver<Told>) {
        let mut due = Instant::now() + WRITTEN_OUT_EVERY;

        loop {
            match told.recv_timeout(due.saturating_duration_since(Instant::now())) {
                Ok(Told::Line(line)) => {
                    self.tells_what_was_lost();
                    self.writes_a_line(&line);

                    if line.level == Level::ERROR {
                        self.writes_out();
                    }
                }

                Ok(Told::WrittenOut(done)) => {
                    self.writes_out();
                    done.try_send(()).ok();
                }

                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }

            if Instant::now() >= due {
                self.writes_out();
                due = Instant::now() + WRITTEN_OUT_EVERY;
            }
        }

        self.writes_out();
    }
}

impl Log {
    pub(super) fn begun(folder: &Path, game: &str, private: Private, number: u64) -> Result<Self> {
        fs::create_dir_all(folder).map_err(|source| Error::LogsFolder {
            path: folder.to_owned(),
            source,
        })?;

        let at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let moment = Moment::of(at);
        let (path, file) = a_new_log(folder, &moment.named())?;
        let header = format!("{ENGINE}, {game}, begun {}\n", moment.said());

        drops_the_oldest(folder, &path);

        let (teller, told) = Teller::over(MOST_LINES_QUEUED);
        let (ends, ended) = sync_channel(0);
        let mut writer = Writer::of(
            file,
            MOST_BYTES_OF_A_LOG,
            private,
            Arc::clone(&teller.lost),
            path.clone(),
        );

        writer.does(|kept| kept.writes(&header));
        thread::Builder::new()
            .name(WRITES_ON.to_owned())
            .spawn(move || {
                let _ends: SyncSender<()> = ends;

                writer.works(&told);
            })
            .map_err(|source| Error::NoThreadToLogOn { source })?;

        let mut going = GOING.lock();

        if let Going::Before(early) = &mut *going {
            for line in early.drain(..) {
                teller.tells(line);
            }
        }

        *going = Going::Run { number, teller };
        drop(going);

        Ok(Self {
            number,
            path,
            ended,
        })
    }

    pub(super) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for Log {
    fn drop(&mut self) {
        let mut going = GOING.lock();

        if matches!(&*going, Going::Run { number, .. } if *number == self.number) {
            *going = Going::Before(VecDeque::new());
        }

        drop(going);

        self.ended.recv_timeout(WAITS_FOR_THE_DISK).ok();
    }
}

pub(super) fn told(level: Level, said: String) {
    let line = Logged {
        at: STARTED.elapsed(),
        level,
        said: cut(said, MOST_BYTES_OF_A_LOGGED_LINE),
    };

    let Some(mut going) = GOING.try_lock_for(WAITS_FOR_ANOTHER_THREAD) else {
        return;
    };

    match &mut *going {
        Going::Before(early) => {
            if early.len() >= MOST_LINES_BEFORE_A_RUN {
                early.pop_front();
            }

            early.push_back(line);
        }

        Going::Run { teller, .. } => teller.tells(line),
    }
}

pub(super) fn written_out() {
    let teller = match GOING.try_lock_for(WAITS_FOR_ANOTHER_THREAD).as_deref() {
        Some(Going::Run { teller, .. }) => teller.clone(),
        _ => return,
    };

    teller.waits_until_written_out();
}

fn a_new_log(folder: &Path, moment: &str) -> Result<(PathBuf, File)> {
    let mut tried = 1;

    loop {
        let name = if tried == 1 {
            format!("{moment}.{LOGGED_AS}")
        } else {
            format!("{moment}.{tried}.{LOGGED_AS}")
        };
        let path = folder.join(name);

        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((path, file)),

            Err(source)
                if source.kind() == io::ErrorKind::AlreadyExists && tried < MOST_NAMES_TRIED =>
            {
                tried += 1;
            }

            Err(source) => return Err(Error::LogFile { path, source }),
        }
    }
}

fn drops_the_oldest(folder: &Path, kept: &Path) {
    let Ok(found) = fs::read_dir(folder) else {
        return;
    };

    let mut logs: Vec<PathBuf> = found
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ending| ending == LOGGED_AS) && path != kept)
        .collect();

    logs.sort();

    let over = logs.len().saturating_sub(MOST_LOGS - 1);

    for old in logs.drain(..over) {
        if let Err(error) = fs::remove_file(&old) {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                log = %old.display(),
                "an old log could not be taken away"
            );
        }
    }
}

#[cfg(test)]
mod tests;
