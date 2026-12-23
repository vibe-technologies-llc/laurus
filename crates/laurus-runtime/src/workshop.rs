use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    io::Read as _,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, Weak},
};

use laurus_asset::{Library, Made, SurfaceWorked, files};
use laurus_core::{Property, span};
use laurus_render::{CodeId, SurfaceCode, VOCABULARY};
use laurus_scene::{ByNodes, Resolved};
use laurus_shader::{Desk, Message, Severity, Sources, Vocabulary, version_of, worked_out};
use parking_lot::Mutex;

use crate::{
    error::{Error, Result},
    roots::Roots,
    shared_values::{SharedValues, as_shared_in},
};

pub const COMPILER: &str = "slangc";
const SCRATCH: &str = "desk";
const MOST_BYTES_OF_A_TEXT: u64 = 1 << 20;
const AT_ONCE: usize = 4;

type Digest = [u8; 32];
pub type CodeDrafts = BTreeMap<String, String>;

#[derive(Debug)]
pub struct Worked {
    pub code: CodeId,
    pub properties: Vec<Property>,
    pub made: Made,
    pub sources: Digest,
    pub warnings: Vec<Message>,
}

pub struct Looked {
    pub at: BTreeSet<String>,
    pub found: Result<Arc<Worked>>,
    pub messages: Vec<Message>,
}

#[derive(Clone, Copy)]
pub struct Texts<'a> {
    pub roots: &'a Roots,
    pub drafts: &'a CodeDrafts,
    pub shared: &'a SharedValues,
}

struct Shelves<'a> {
    own: &'a Library,
    of_its_pack: Option<Library>,
}

pub struct Workshop {
    compiler: Option<PathBuf>,
    version: Mutex<Option<String>>,
    known: Mutex<BTreeMap<Digest, Weak<Worked>>>,
    desks: [Mutex<()>; AT_ONCE],
    said: Mutex<BTreeMap<String, Vec<Message>>>,
}

pub const fn the_vocabulary() -> Vocabulary<'static> {
    Vocabulary {
        module: VOCABULARY.module,
        worked: VOCABULARY.worked,
    }
}

fn text_at(path: &Path) -> Option<Vec<u8>> {
    let mut text = Vec::new();

    files::opened(path)
        .ok()?
        .take(MOST_BYTES_OF_A_TEXT + 1)
        .read_to_end(&mut text)
        .ok()?;

    Some(text)
}

pub fn drafts_by_nodes(resolved: &Resolved) -> Result<CodeDrafts> {
    let Some(ByNodes { file, told }) = &resolved.by_nodes else {
        return Ok(CodeDrafts::new());
    };

    match told {
        Ok(told) => Ok(CodeDrafts::from([(file.clone(), told.text.clone())])),

        Err(fault) => Err(Error::NodesDoNotWork {
            file: file.clone(),
            fault: Box::new(fault.clone()),
        }),
    }
}

impl Looked {
    pub fn that_does_not_work(file: &str, error: Error) -> Self {
        Self {
            at: BTreeSet::from([file.to_owned()]),
            messages: error.messages_of_code(),
            found: Err(error),
        }
    }
}

impl Texts<'_> {
    pub fn gathered(self, file: &str) -> (BTreeSet<String>, Result<Sources>) {
        let at = RefCell::new(BTreeSet::from([file.to_owned()]));

        let sources = Sources::gathered(Path::new(file), &|path| {
            let named = path.to_str()?;

            at.borrow_mut().insert(named.to_owned());

            if let Some(draft) = self.drafts.get(named) {
                return Some(draft.clone().into_bytes());
            }

            text_at(&self.roots.found(named).ok()?)
        });

        (
            at.into_inner(),
            sources.map_err(|source| Error::Code {
                source: Box::new(source),
            }),
        )
    }
}

impl Texts<'_> {
    fn shares_what_there_is(
        self,
        (file, sources): (&str, &Sources),
        worked: &Worked,
    ) -> Result<()> {
        let kind_of = |name: &str| {
            self.shared
                .get(&as_shared_in(file, name))
                .map(|shared| shared.is.kind())
        };

        sources
            .shares_what_there_is(&worked.properties, &kind_of)
            .map_err(|source| Error::Code {
                source: Box::new(source),
            })
    }
}

impl Shelves<'_> {
    fn finds(&self, sources: &Digest) -> Option<SurfaceWorked> {
        self.of_its_pack
            .iter()
            .chain([self.own])
            .find_map(|library| {
                library
                    .worked_surface(sources)
                    .inspect_err(|error| {
                        if !matches!(error, laurus_asset::Error::Reading { .. }) {
                            tracing::warn!(
                                error = error as &dyn std::error::Error,
                                "a surface cooked from code is not read and is worked out anew"
                            );
                        }
                    })
                    .ok()
            })
    }
}

impl Default for Workshop {
    fn default() -> Self {
        Self::with(Some(COMPILER.into()))
    }
}

impl Workshop {
    pub fn of_this_process() -> Arc<Self> {
        static OF_THIS_PROCESS: LazyLock<Arc<Workshop>> = LazyLock::new(Arc::default);

        Arc::clone(&OF_THIS_PROCESS)
    }

    pub fn with(compiler: Option<PathBuf>) -> Self {
        Self {
            compiler,
            version: Mutex::default(),
            known: Mutex::default(),
            desks: Default::default(),
            said: Mutex::default(),
        }
    }

    fn version(&self) -> laurus_shader::Result<String> {
        let compiler = self
            .compiler
            .as_ref()
            .ok_or(laurus_shader::Error::CompilerMissing)?;
        let mut version = self.version.lock();

        if let Some(version) = &*version {
            return Ok(version.clone());
        }

        let said = version_of(compiler)?;

        *version = Some(said.clone());

        Ok(said)
    }

    pub fn said_of(&self, file: &str) -> Vec<Message> {
        self.said.lock().get(file).cloned().unwrap_or_default()
    }

    fn says(&self, file: &str, messages: &[Message]) {
        let mut said = self.said.lock();

        if said.get(file).is_some_and(|before| before == messages) {
            return;
        }

        for message in messages {
            match message.severity {
                Severity::Error => tracing::error!("{message}"),
                Severity::Warning => tracing::warn!("{message}"),
            }
        }

        if messages.is_empty() {
            said.remove(file);
        } else {
            said.insert(file.to_owned(), messages.to_vec());
        }
    }

    fn is_known(&self, sources: &Digest) -> Option<Arc<Worked>> {
        self.known.lock().get(sources).and_then(Weak::upgrade)
    }

    fn knows(&self, worked: &Arc<Worked>) {
        let mut known = self.known.lock();

        known.retain(|_, known| known.strong_count() > 0);
        known.insert(worked.sources, Arc::downgrade(worked));
    }

    fn is_of_today(&self, cooked: &SurfaceWorked) -> bool {
        cooked.vocabulary == the_vocabulary().digest()
            && self
                .version()
                .is_ok_and(|version| version == cooked.compiler)
    }

    fn compiled(&self, sources: &Sources, scratch: &Path) -> Result<(SurfaceWorked, Vec<Message>)> {
        let _works = span("work a surface out of code");
        let code = |source| Error::Code {
            source: Box::new(source),
        };

        let compiler = self.version().map_err(code)?;
        let desk = Desk {
            compiler: self.compiler.as_deref().unwrap_or(Path::new(COMPILER)),
            ..Desk::new(the_vocabulary(), scratch)
        };
        let worked = worked_out(&desk, sources).map_err(code)?;

        Ok((
            SurfaceWorked {
                vocabulary: the_vocabulary().digest(),
                compiler,
                properties: worked.properties,
                words: worked.words,
            },
            worked.warnings,
        ))
    }

    fn taken(
        file: &str,
        (cooked, made): (SurfaceWorked, Made),
        sources: Digest,
        warnings: Vec<Message>,
    ) -> Result<Arc<Worked>> {
        let code = SurfaceCode::read(&cooked.words).map_err(|source| Error::CodeNotTaken {
            file: file.to_owned(),
            source,
        })?;

        Ok(Arc::new(Worked {
            code: CodeId::of(&code),
            properties: cooked.properties,
            made,
            sources,
            warnings,
        }))
    }

    fn made_of(
        &self,
        file: &str,
        sources: &Sources,
        library: &Library,
        at: Option<&Path>,
    ) -> (Vec<Message>, Result<Arc<Worked>>) {
        let digest = sources.digest();
        let _at_a_desk = self.desks[usize::from(digest[0]) % AT_ONCE].lock();

        if let Some(known) = self.is_known(&digest) {
            return (known.warnings.clone(), Ok(known));
        }

        let shelves = Shelves {
            own: library,
            of_its_pack: at.and_then(|at| library.of_the_pack_around(at)),
        };
        let before = shelves.finds(&digest).and_then(|cooked| {
            let is_of_today = self.is_of_today(&cooked);

            Some((
                Self::taken(file, (cooked, Made::Before), digest, Vec::new()).ok()?,
                is_of_today,
            ))
        });

        if let Some((before, true)) = before {
            self.knows(&before);

            return (Vec::new(), Ok(before));
        }

        let made = self
            .compiled(sources, &library.folder().join(SCRATCH))
            .and_then(|(cooked, warnings)| {
                let kept = cooked.clone();
                let worked = Self::taken(file, (cooked, Made::JustNow), digest, warnings)?;

                if let Err(error) = library.keeps_a_worked_surface(&digest, &kept) {
                    tracing::warn!(
                        error = &error as &dyn std::error::Error,
                        file,
                        "a surface worked out of code was not kept"
                    );
                }

                Ok(worked)
            });

        let (messages, found) = match (made, before) {
            (Ok(worked), _) => (worked.warnings.clone(), Ok(worked)),

            (Err(error), Some((before, _))) => {
                let messages = if error.is_for_want_of_a_compiler() {
                    Vec::new()
                } else {
                    error.messages_of_code()
                };

                (messages, Ok(before))
            }

            (Err(error), None) => (error.messages_of_code(), Err(error)),
        };

        if let Ok(worked) = &found {
            self.knows(worked);
        }

        (messages, found)
    }

    pub fn tries(&self, file: &str, texts: Texts<'_>, library: &Library) -> Looked {
        let (at, sources) = texts.gathered(file);

        let (messages, found) = match sources {
            Ok(sources) => {
                let lies_at = texts.roots.found(file).ok();

                match self.made_of(file, &sources, library, lies_at.as_deref()) {
                    (messages, Ok(worked)) => {
                        match texts.shares_what_there_is((file, &sources), &worked) {
                            Ok(()) => (messages, Ok(worked)),
                            Err(error) => (error.messages_of_code(), Err(error)),
                        }
                    }

                    refused => refused,
                }
            }

            Err(error) => (error.messages_of_code(), Err(error)),
        };

        Looked {
            at,
            found,
            messages,
        }
    }

    pub fn works_out(&self, file: &str, texts: Texts<'_>, library: &Library) -> Looked {
        let looked = self.tries(file, texts, library);

        self.says(file, &looked.messages);

        looked
    }
}
