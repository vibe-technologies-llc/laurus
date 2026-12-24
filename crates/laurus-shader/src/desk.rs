use std::{
    fmt, fs,
    io::{self, Read},
    path::{Component, Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU32, Ordering},
    thread,
    time::{Duration, Instant},
};

use laurus_core::Property;

use crate::{
    error::{Error, Op, Result},
    gathered::{Sources, VOCABULARY},
    property::properties_in,
    slangc, spirv,
};

const LONGEST_A_COMPILE_TAKES: Duration = Duration::from_secs(10);
const LONGEST_IT_TAKES_TO_SAY_ITS_VERSION: Duration = Duration::from_secs(30);
const MOST_SAID: u64 = 256 << 10;
const MOST_WRITTEN: u64 = 16 << 20;
pub(crate) const MOST_MESSAGES: usize = 64;
const LOOKED_AFTER_EVERY: Duration = Duration::from_millis(3);
const STAGED_UNDER: &str = "project";
const WORKED: &str = "worked.slang";
const SPIRV: &str = "worked.spv";
const REFLECTION: &str = "worked.json";
const WHAT_WAS_READ: &str = "worked.d";
const ESCAPED_IN_WHAT_WAS_READ: [char; 6] = [' ', '#', '[', ']', ':', '\\'];
const TEXT: &str = "TEXT_OF_THE_MATERIAL";
const SAYS_ALPHA: &str = "alpha";
const SAYS_WHAT_IT_LETS_THROUGH: &str = "letsThrough";
const SAYS_ITS_SHEEN: &str = "sheen";
const SAYS_HOW_MUCH_SEEPS: &str = "seeps";
const SAYS_ITS_COAT: &str = "coat";
const SAYS_ITS_GRAIN: &str = "grain";
const HEEDS_THE_CLOCK: &str = "seconds";
const CUTS: &str = "-DCUTS_BY_ITS_ALPHA";
const CUTS_IN_TIME: &str = "-DCUTS_AS_TIME_GOES";
const LETS_THROUGH: &str = "-DLETS_LIGHT_THROUGH";
const GIVES_A_SHEEN: &str = "-DGIVES_A_SHEEN";
const LETS_LIGHT_SEEP: &str = "-DLETS_LIGHT_SEEP";
const GIVES_A_COAT: &str = "-DGIVES_A_COAT";
const GIVES_A_GRAIN: &str = "-DGIVES_A_GRAIN";
#[cfg(target_os = "linux")]
const MOST_MEMORY: u64 = 4 << 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Vocabulary<'a> {
    pub module: &'a str,
    pub worked: &'a str,
}

impl Vocabulary<'_> {
    pub fn digest(&self) -> [u8; 32] {
        let mut digest = blake3::Hasher::new();

        for text in [self.module, self.worked] {
            digest.update(&(text.len() as u64).to_le_bytes());
            digest.update(text.as_bytes());
        }

        *digest.finalize().as_bytes()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Desk<'a> {
    pub compiler: &'a Path,
    pub vocabulary: Vocabulary<'a>,
    pub scratch: &'a Path,
    pub longest: Duration,
}

impl<'a> Desk<'a> {
    pub fn new(vocabulary: Vocabulary<'a>, scratch: &'a Path) -> Self {
        Self {
            compiler: Path::new(slangc::ON_PATH),
            vocabulary,
            scratch,
            longest: LONGEST_A_COMPILE_TAKES,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct At {
    pub file: PathBuf,
    pub line: u32,
    pub column: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub severity: Severity,
    pub at: Option<At>,
    pub says: String,
}

impl fmt::Display for Message {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(At { file, line, column }) = &self.at {
            write!(formatter, "{}:{line}:{column}: ", file.display())?;
        }

        formatter.write_str(&self.says)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WorkedOut {
    pub words: Vec<u32>,
    pub properties: Vec<Property>,
    pub warnings: Vec<Message>,
}

struct Stage(PathBuf);

impl Stage {
    fn under(scratch: &Path) -> Result<Self> {
        static STAGED: AtomicU32 = AtomicU32::new(0);

        let number = STAGED.fetch_add(1, Ordering::Relaxed);
        let folder = scratch.join(format!("slang-{}-{number}", std::process::id()));

        fs::create_dir_all(&folder).map_err(Op::Writing.failed_on(&folder))?;

        folder
            .canonicalize()
            .map(Self)
            .map_err(Op::Reading.failed_on(folder))
    }

    fn holds(&self, name: &Path, text: &str) -> Result<()> {
        let path = self.0.join(name);

        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(Op::Writing.failed_on(folder))?;
        }

        fs::write(&path, text).map_err(Op::Writing.failed_on(path))
    }

    fn written(&self, name: &str) -> Result<Vec<u8>> {
        let path = self.0.join(name);
        let mut bytes = Vec::new();

        fs::File::open(&path)
            .and_then(|file| file.take(MOST_WRITTEN).read_to_end(&mut bytes))
            .map_err(Op::Reading.failed_on(path))?;

        Ok(bytes)
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

#[cfg(target_os = "linux")]
fn holds_back(child: &Child) {
    use rustix::process::{Pid, Resource, Rlimit, prlimit};

    let Some(process) = Pid::from_raw(child.id().cast_signed()) else {
        return;
    };

    for (what, most) in [
        (Resource::As, MOST_MEMORY),
        (Resource::Fsize, MOST_WRITTEN),
        (Resource::Core, 0),
    ] {
        prlimit(
            Some(process),
            what,
            Rlimit {
                current: Some(most),
                maximum: Some(most),
            },
        )
        .ok();
    }
}

#[cfg(not(target_os = "linux"))]
const fn holds_back(_child: &Child) {}

struct Ran {
    is_well: bool,
    said: String,
}

fn heard(from: Option<impl Read + Send + 'static>) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut said = Vec::new();

        if let Some(from) = from {
            from.take(MOST_SAID).read_to_end(&mut said).ok();
        }

        said
    })
}

fn ran(command: &mut Command, longest: Duration) -> Result<Ran> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|source| match source.kind() {
            io::ErrorKind::NotFound => Error::CompilerMissing,
            _ => Error::Spawn { source },
        })?;

    holds_back(&child);

    let heard = [heard(child.stdout.take()), heard(child.stderr.take())];
    let begun = Instant::now();

    let status = loop {
        if let Some(status) = child.try_wait().map_err(|source| Error::Spawn { source })? {
            break status;
        }

        if begun.elapsed() > longest {
            child.kill().ok();
            child.wait().ok();

            return Err(Error::CompiledTooLong { after: longest });
        }

        thread::sleep(LOOKED_AFTER_EVERY);
    };

    let said: Vec<u8> = heard
        .into_iter()
        .flat_map(|heard| heard.join().unwrap_or_default())
        .collect();

    Ok(Ran {
        is_well: status.success(),
        said: String::from_utf8_lossy(&said).into_owned(),
    })
}

pub fn version_of(compiler: &Path) -> Result<String> {
    let ran = ran(
        Command::new(compiler).arg("-v"),
        LONGEST_IT_TAKES_TO_SAY_ITS_VERSION,
    )?;

    Ok(ran.said.trim().to_owned())
}

fn place(stage: &Path, file: &str, line: &str, column: &str) -> Option<At> {
    let file = Path::new(file);
    let own = file
        .strip_prefix(stage)
        .unwrap_or(file)
        .strip_prefix(STAGED_UNDER)
        .ok()?;

    Some(At {
        file: own.to_owned(),
        line: line.parse().ok()?,
        column: column.parse().ok()?,
    })
}

pub(crate) fn messages_in(said: &str, stage: &Path) -> Vec<Message> {
    let mut messages: Vec<Message> = Vec::new();
    let mut is_headed_alone = false;

    for line in said.lines() {
        let parts: Vec<&str> = line.splitn(8, '\t').collect();
        let [_, kind, file, line, column, _, _, says] = parts[..] else {
            continue;
        };

        let severity = match kind {
            "error" | "fatal" | "internal" | "fatal error" | "internal error" => Severity::Error,
            "warning" => Severity::Warning,

            "span" if is_headed_alone => {
                if let Some(headed) = messages.last_mut() {
                    says.clone_into(&mut headed.says);
                }

                is_headed_alone = false;

                continue;
            }

            _ => continue,
        };

        if messages.len() == MOST_MESSAGES {
            break;
        }

        messages.push(Message {
            severity,
            at: place(stage, file, line, column),
            says: says.to_owned(),
        });
        is_headed_alone = true;
    }

    messages
}

fn read_from_elsewhere(told: &[u8], stage: &Path) -> Option<PathBuf> {
    let told = String::from_utf8_lossy(told);
    let mut letters = told.chars().peekable();
    let mut paths = vec![String::new()];

    while let Some(letter) = letters.next() {
        let is_escaped = match letter {
            '\\' => letters.next_if(|next| ESCAPED_IN_WHAT_WAS_READ.contains(next)),
            '$' => letters.next_if_eq(&'$'),
            _ => None,
        };

        match (is_escaped, paths.last_mut()) {
            (Some(escaped), Some(path)) => path.push(escaped),
            (None, Some(path)) if !letter.is_whitespace() => path.push(letter),
            _ => paths.push(String::new()),
        }
    }

    paths
        .into_iter()
        .filter(|path| !path.is_empty() && !path.ends_with(':'))
        .map(PathBuf::from)
        .find(|path| {
            path.components().any(|part| part == Component::ParentDir)
                || (path.is_absolute() && !path.starts_with(stage))
        })
}

fn what_is_heeded_of(sources: &Sources) -> Vec<&'static str> {
    let cuts = sources.speaks_of(SAYS_ALPHA).then(|| {
        if sources.speaks_of(HEEDS_THE_CLOCK) {
            CUTS_IN_TIME
        } else {
            CUTS
        }
    });
    let lets_through = sources
        .speaks_of(SAYS_WHAT_IT_LETS_THROUGH)
        .then_some(LETS_THROUGH);
    let sheens = sources.speaks_of(SAYS_ITS_SHEEN).then_some(GIVES_A_SHEEN);

    let seeps = sources
        .speaks_of(SAYS_HOW_MUCH_SEEPS)
        .then_some(LETS_LIGHT_SEEP);
    let coats = sources.speaks_of(SAYS_ITS_COAT).then_some(GIVES_A_COAT);
    let grains = sources.speaks_of(SAYS_ITS_GRAIN).then_some(GIVES_A_GRAIN);

    cuts.into_iter()
        .chain(lets_through)
        .chain(sheens)
        .chain(seeps)
        .chain(coats)
        .chain(grains)
        .collect()
}

pub fn worked_out(desk: &Desk<'_>, sources: &Sources) -> Result<WorkedOut> {
    if !sources.declares(&["Surface", "surfaceAt"]) {
        return Err(Error::WorksOutNoSurface {
            file: sources.main.clone(),
        });
    }

    if !sources.declares(&["struct", "Properties"]) {
        return Err(Error::DeclaresNoProperties {
            file: sources.main.clone(),
        });
    }

    let staged = Path::new(STAGED_UNDER);
    let main = staged.join(&sources.main);
    let quoted = main
        .to_str()
        .filter(|path| !path.contains(['"', '\\', '\n']))
        .ok_or_else(|| Error::NotAText {
            file: sources.main.clone(),
        })?;
    let stage = Stage::under(desk.scratch)?;

    stage.holds(
        &Path::new(VOCABULARY).with_extension("slang"),
        desk.vocabulary.module,
    )?;
    stage.holds(
        Path::new(WORKED),
        &desk
            .vocabulary
            .worked
            .replace(TEXT, &format!("\"{quoted}\"")),
    )?;

    for (path, text) in &sources.files {
        stage.holds(&staged.join(path), text)?;
    }

    let ran = ran(
        Command::new(desk.compiler)
            .current_dir(&stage.0)
            .arg(WORKED)
            .args(slangc::FOR_VULKAN)
            .args(what_is_heeded_of(sources))
            .args(["-enable-machine-readable-diagnostics"])
            .args(["-I", ".", "-I", STAGED_UNDER])
            .args(["-o", SPIRV])
            .args(["-reflection-json", REFLECTION])
            .args(["-depfile", WHAT_WAS_READ]),
        desk.longest,
    )?;

    let messages = messages_in(&ran.said, &stage.0);

    if !ran.is_well || messages.iter().any(|said| said.severity == Severity::Error) {
        return Err(Error::DoesNotWorkOut {
            file: sources.main.clone(),
            messages: messages
                .into_iter()
                .filter(|said| said.severity == Severity::Error)
                .collect(),
        });
    }

    if let Some(read) = read_from_elsewhere(&stage.written(WHAT_WAS_READ)?, &stage.0) {
        return Err(Error::ReadsWhatIsElsewhere {
            file: sources.main.clone(),
            read,
        });
    }

    let words = spirv::words(&stage.written(SPIRV)?).ok_or_else(|| Error::NotSpirv {
        path: sources.main.clone(),
    })?;
    let properties = properties_in(&stage.written(REFLECTION)?, &sources.main)?;

    Ok(WorkedOut {
        words,
        properties,
        warnings: messages,
    })
}
