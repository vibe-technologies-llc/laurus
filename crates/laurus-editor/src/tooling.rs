use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{Receiver, RecvTimeoutError, SyncSender, TryRecvError, sync_channel},
    },
    thread::Builder,
    time::Duration,
};

use laurus_runtime::{Opened, OwnTools, ToolFile, Unusable};
use laurus_scene::{Id, Value};
use laurus_script::{Kind, OwnTool, a_tool_begun};
use tracing::Level;

use crate::{
    bench::{Ask, Bench},
    dock::Pane,
    filing,
    log::{Messages, with_its_causes},
    mcp::{Ground, Halt, Ran, Refusal, Run},
    shortcuts::Chord,
    testing::Spot,
};

const READER: &str = "laurus-tools";
const LOOKS_EVERY: Duration = Duration::from_millis(500);
const A_NEW_ONE: &str = "New tool";
const A_NEW_FILE: &str = "tool.rhai";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Went {
    Changed { made: usize },
    ChangedNothing,
    Fell { said: String, spot: Option<Spot> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CameOfIt {
    pub went: Went,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Unkeyed {
    #[error("{key} is no key chord the editor knows")]
    Unread { key: String },
    #[error("{key} needs Ctrl or Alt so it is not typed by mistake")]
    NeedsModifier { key: String },
    #[error("{key} is already used by the editor")]
    UsedByTheEditor { key: String },
    #[error("{first} already uses {key}")]
    UsedByAnother { key: String, first: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyRemark {
    pub said: String,
    pub spot: Spot,
    pub why: Unkeyed,
}

struct Following {
    folder: PathBuf,
    asks: SyncSender<()>,
    came: Receiver<Arc<OwnTools>>,
    is_awaited: bool,
}

#[derive(Default)]
pub struct Tooling {
    tools: Arc<OwnTools>,
    keys: BTreeMap<String, (Chord, String)>,
    unkeyed: Vec<KeyRemark>,
    following: Option<Following>,
    folder: PathBuf,
    set: BTreeMap<(PathBuf, String), BTreeMap<String, Value>>,
    went: BTreeMap<String, CameOfIt>,
    told_amiss: BTreeSet<String>,
    shown: Option<String>,
}

fn follows(
    (project, sources): (&Opened, &Path),
    asked: &Receiver<()>,
    tells: &SyncSender<Arc<OwnTools>>,
) {
    loop {
        let tools = Arc::new(OwnTools::of(project, sources));

        if tells.send(Arc::clone(&tools)).is_err() {
            return;
        }

        loop {
            match asked.recv_timeout(LOOKS_EVERY) {
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) if tools.are_as_read() => {}
                Ok(()) | Err(RecvTimeoutError::Timeout) => break,
            }
        }
    }
}

impl Following {
    fn begins(project: &Opened, sources: &Path) -> Option<Self> {
        let (asks, asked) = sync_channel(1);
        let (tells, came) = sync_channel(1);
        let of = (project.clone(), sources.to_owned());

        let begun = Builder::new()
            .name(READER.to_owned())
            .spawn(move || follows((&of.0, &of.1), &asked, &tells));

        if let Err(error) = begun {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "the project's own tools could not be followed"
            );

            return None;
        }

        Some(Self {
            folder: project.folder.clone(),
            asks,
            came,
            is_awaited: true,
        })
    }
}

pub fn of_what_is_amiss(tools: &OwnTools, found: &ToolFile) -> Option<(String, Spot)> {
    let unusable = found.is.as_ref().err()?;
    let begins = |said: String| {
        let spot = Spot {
            path: found.path.clone(),
            line: 1,
        };

        (format!("{}: {said}", found.file), spot)
    };

    Some(match unusable {
        Unusable::NotRead { source } => match source.as_ref() {
            laurus_runtime::Error::Script { source } => said_of(tools, source),
            source => begins(with_its_causes(source)),
        },

        unusable => begins(unusable.to_string()),
    })
}

fn said_of(tools: &OwnTools, error: &laurus_script::Error) -> (String, Spot) {
    let line = error.at().line.max(1);
    let file = error.file();

    (
        format!("{file}:{line}: {}", error.words()),
        Spot {
            path: tools.path_of(file),
            line,
        },
    )
}

fn fell(tools: &OwnTools, refusal: &Refusal) -> Went {
    match refusal {
        Refusal::ToolWentWrong { source, .. } => {
            let (said, spot) = said_of(tools, source);

            Went::Fell {
                said,
                spot: Some(spot),
            }
        }

        refusal => Went::Fell {
            said: with_its_causes(refusal),
            spot: None,
        },
    }
}

impl Tooling {
    pub fn is_of(&mut self, project: Option<&Opened>, sources: &Path) {
        let Some(project) = project else {
            *self = Self {
                set: mem::take(&mut self.set),
                ..Self::default()
            };

            return;
        };

        if self
            .following
            .as_ref()
            .is_some_and(|following| following.folder == project.folder)
        {
            return;
        }

        *self = Self {
            following: Following::begins(project, sources),
            folder: project.folder.clone(),
            set: mem::take(&mut self.set),
            ..Self::default()
        };
    }

    pub fn follow(&mut self, messages: &Messages) {
        let Some(following) = &mut self.following else {
            return;
        };

        match following.came.try_recv() {
            Ok(tools) => {
                following.is_awaited = false;
                self.tools = tools;
                self.resolves_keys();
            }

            Err(TryRecvError::Empty) => return,

            Err(TryRecvError::Disconnected) => {
                following.is_awaited = false;

                return;
            }
        }

        let mut told = BTreeSet::new();

        for found in &self.tools.all {
            if let Some((said, spot)) = of_what_is_amiss(&self.tools, found) {
                if !self.told_amiss.contains(&said) {
                    let message = format!("A tool cannot be run: {said}");

                    messages.say_of(Level::WARN, message, Some(spot));
                }

                told.insert(said);
            }
        }

        for remark in &self.unkeyed {
            if !self.told_amiss.contains(&remark.said) {
                let message = format!("A tool's key is not used: {}", remark.said);

                messages.say_of(Level::WARN, message, Some(remark.spot.clone()));
            }

            told.insert(remark.said.clone());
        }

        self.told_amiss = told;
    }

    fn resolves_keys(&mut self) {
        self.keys.clear();
        self.unkeyed.clear();

        let mut claimed: BTreeMap<Chord, String> = BTreeMap::new();

        for (found, tool) in self.tools.usable() {
            let Some(raw) = &tool.about.key else {
                continue;
            };
            let line = tool.described_at().line.max(1);
            let spot = Spot {
                path: found.path.clone(),
                line,
            };
            let remark = |why: Unkeyed| KeyRemark {
                said: format!("{}:{line}: {why}", found.file),
                spot,
                why,
            };

            let Some(chord) = Chord::parse(raw) else {
                self.unkeyed
                    .push(remark(Unkeyed::Unread { key: raw.clone() }));

                continue;
            };

            if chord.needs_modifier() {
                self.unkeyed.push(remark(Unkeyed::NeedsModifier {
                    key: chord.to_string(),
                }));

                continue;
            }

            if chord.is_used_by_the_editor() {
                self.unkeyed.push(remark(Unkeyed::UsedByTheEditor {
                    key: chord.to_string(),
                }));

                continue;
            }

            if let Some(first) = claimed.get(&chord) {
                self.unkeyed.push(remark(Unkeyed::UsedByAnother {
                    key: chord.to_string(),
                    first: first.clone(),
                }));

                continue;
            }

            claimed.insert(chord, found.file.clone());
            self.keys
                .insert(tool.about.name.clone(), (chord, chord.to_string()));
        }
    }

    pub fn key_text(&self, name: &str) -> Option<&str> {
        self.keys.get(name).map(|(_, text)| text.as_str())
    }

    pub fn keyed(&self) -> impl Iterator<Item = (&str, Chord)> {
        self.keys
            .iter()
            .map(|(name, (chord, _))| (name.as_str(), *chord))
    }

    pub fn key_remarks(&self) -> &[KeyRemark] {
        &self.unkeyed
    }

    pub fn look_again(&mut self) {
        if let Some(following) = &mut self.following {
            following.is_awaited |= following.asks.try_send(()).is_ok();
        }
    }

    pub fn is_awaited(&self) -> bool {
        self.following
            .as_ref()
            .is_some_and(|following| following.is_awaited)
    }

    pub fn tools(&self) -> Arc<OwnTools> {
        Arc::clone(&self.tools)
    }

    pub fn each(&self) -> impl Iterator<Item = &OwnTool> {
        self.tools.usable().map(|(_, tool)| tool)
    }

    pub fn shown(&self) -> Option<&OwnTool> {
        self.shown
            .as_ref()
            .and_then(|name| self.tools.named(name))
            .or_else(|| self.each().next())
    }

    pub fn shows(&mut self, name: &str) {
        self.shown = Some(name.to_owned());
    }

    pub fn went(&self, name: &str) -> Option<&CameOfIt> {
        self.went.get(name)
    }

    fn key_of(&self, tool: &OwnTool) -> (PathBuf, String) {
        (self.folder.clone(), tool.about.name.clone())
    }

    pub fn given_to(&self, tool: &OwnTool) -> BTreeMap<String, Value> {
        let set = self.set.get(&self.key_of(tool));

        tool.about
            .takes
            .iter()
            .filter(|row| row.kind != Kind::Chosen)
            .map(|row| {
                let value = set
                    .and_then(|set| set.get(&row.name))
                    .filter(|value| row.is_fit(value))
                    .unwrap_or(&row.first);

                (row.name.clone(), value.clone())
            })
            .collect()
    }

    pub fn is_given(&mut self, tool: &OwnTool, row: &str, value: Value) {
        self.set
            .entry(self.key_of(tool))
            .or_default()
            .insert(row.to_owned(), value);
    }

    pub fn is_given_as_at_first(&mut self, tool: &OwnTool) {
        self.set.remove(&self.key_of(tool));
    }
}

impl Bench {
    pub fn follows_the_tools(&mut self) {
        let is_edited = self.document.is_some();

        self.tooling.is_of(
            self.project.as_ref().filter(|_| is_edited),
            &self.folders.sources,
        );
        self.tooling.follow(&self.messages);
    }

    pub fn asks_for_a_tool(&mut self, name: &str) {
        let tools = self.tooling.tools();
        let Some(tool) = tools.named(name) else {
            return;
        };

        self.tooling.shows(name);

        if tool.about.asks_for_anything() {
            self.asks.push(Ask::Show(Pane::Tools));
        } else {
            self.runs_a_tool(name);
        }
    }

    pub fn runs_a_tool(&mut self, name: &str) {
        let tools = self.tooling.tools();
        let (Some(tool), Some(project)) = (tools.named(name), &self.project) else {
            return;
        };
        let given = self.tooling.given_to(tool);

        let ground = Ground {
            folder: project
                .folder
                .canonicalize()
                .unwrap_or_else(|_| project.folder.clone()),
            messages: self.messages.clone(),
        };
        let Some(document) = &mut self.document else {
            return;
        };

        let scene = ground.name_of(document.path());

        let chosen: BTreeSet<Id> = self
            .chosen
            .iter()
            .filter(|id| document.scene().entities.contains_key(*id))
            .cloned()
            .collect();
        let deed_before = document.last_deed();

        let mut warnings = Vec::new();

        let ran = Run {
            tool,
            given: &given,
            chosen: &chosen,
            halt: &Halt::default(),
            folders: &self.folders,
        }
        .as_one_deed((&ground, &scene), document, &mut warnings);
        let has_changed = document.last_deed() != deed_before;

        let went = match ran {
            Ok(Ran { made, picked, .. }) => {
                if let Some(picked) = picked {
                    self.choose_all(picked);
                }

                if has_changed {
                    Went::Changed { made: made.len() }
                } else {
                    Went::ChangedNothing
                }
            }

            Err(refusal) => fell(&tools, &refusal),
        };

        if let Went::Fell { said, spot } = &went {
            self.messages
                .say_of(Level::ERROR, format!("{name}: {said}"), spot.clone());
            self.asks.push(Ask::Show(Pane::Tools));
        }

        self.tooling
            .went
            .insert(name.to_owned(), CameOfIt { went, warnings });
    }

    pub fn makes_a_tool(&mut self) {
        let Some(project) = &self.project else {
            return;
        };

        let path = match filing::free_beside(&project.tools(), A_NEW_FILE) {
            Ok(path) => path,

            Err(refused) => {
                self.messages.say(Level::WARN, refused.to_string());

                return;
            }
        };
        let name = self.tooling.a_free_name();

        if self
            .tried(filing::makes_code(&path, &a_tool_begun(&name)))
            .is_none()
        {
            return;
        }

        self.files.look_again();
        self.versions.looks_again();
        self.tooling.look_again();
        self.tooling.shows(&name);
        self.messages
            .say(Level::INFO, format!("Made the tool {name}"));
        self.asks.push(Ask::GoToLine { path, line: 1 });
    }
}

impl Tooling {
    fn a_free_name(&self) -> String {
        let is_free = |name: &String| self.tools.named(name).is_none();

        Some(A_NEW_ONE.to_owned())
            .into_iter()
            .chain((2_u32..).map(|turn| format!("{A_NEW_ONE} {turn}")))
            .find(is_free)
            .unwrap_or_else(|| A_NEW_ONE.to_owned())
    }
}

#[cfg(test)]
mod tests;
