mod asking;
mod brought;
mod finding;
#[cfg(test)]
mod fuzzed;
mod hung;
mod lines;
mod made;
mod pictures;
mod placed;
mod read;
mod sought;
#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs, mem,
    path::{self, Path, PathBuf},
    sync::Arc,
};

use laurus_asset::{Library, files, size_of_a_picture, slots_once_cooked};
use laurus_audio::RATE;
use laurus_core::{is_named_as_a_model, span};
use laurus_interface::{NamedColours, Saying, marks_not_understood};
use laurus_scene::{Id, Registry, Scene, altered_by, folder_of_the_clips_of, name_of_a_made_clip};
use laurus_script::{Script, calls, used_in};
use rayon::prelude::*;

pub(crate) use self::{
    asking::{Asking, scenes_and_scripts_of},
    read::{PLACES_OF_WORDS, PlaceOfWords, is_a_table_at},
};
use self::{
    brought::what_rules_are_amiss,
    lines::Lines,
    made::what_made_clips_lack,
    pictures::pictures_out_of_range,
    placed::{
        ClipsOfModels, EntitiesSeen, OfScenes, naming_the_clip_in, naming_the_part_in,
        what_scenes_lack,
    },
    read::{Colouring, Is, Names, Naming, Read, read},
    sought::what_scripts_seek,
};
pub use self::{
    finding::{Finding, Found, Namer, SaidIn, Tie, Unread, Where},
    placed::{NamedPart, Said},
};
use crate::{
    beheld::WHAT_IS_HEARD,
    error::{Error, Result},
    game::Game,
    gathered::{files_in, is_of_a_test, named_within},
    lamps::MOST_ACROSS_A_THROWN_PICTURE,
    mods::{Note, is_made_over_a_game, notes_of_the_mod},
    named::{
        scripts::{How, looks_like_a_file},
        tables::named_in_a_table,
    },
    own_tools::{OwnTools, ToolFile, Unusable, is_of_a_tool},
    packs::{MANIFEST, PACKS, packs_in},
    prefabs::PrefabFiles,
    project::{FILE, Opened},
    project_tables::table_at,
    roots::{Roots, roots_around},
    sound::groups::SoundGroups,
    speech::speech_within,
    stage::Folders,
    subtitles::{may_be_subtitled, names_beside},
    voices::beside_each,
};

const FEWEST_BYTES_WORTH_TELLING: u64 = 1 << 16;
const SCRIPT: &str = "rhai";
const TEXT: &str = "toml";
const SOUND: &str = "sound";
const GROUPS: &str = "groups";

#[derive(Clone, Debug, Default)]
pub struct Uses {
    pub found: Vec<Found>,
    named_by: BTreeMap<String, BTreeSet<Namer>>,
}

struct Over<'a> {
    folder: &'a Path,
    opened: Option<&'a Opened>,
    sources: &'a Path,
    registry: &'a Registry,
    scenes: BTreeMap<String, Arc<Scene>>,
}

enum Resolved {
    Within(String),
    Outside,
    Nowhere,
}

struct Looking<'a> {
    folder: &'a Path,
    opened: Option<&'a Opened>,
    sources: &'a Path,
    also_beside: BTreeSet<PathBuf>,
    library: &'a Library,
}

#[derive(Default)]
struct Sorted {
    found: Vec<Found>,
    named_by: BTreeMap<String, BTreeSet<Namer>>,
    are_named_surely: BTreeSet<String>,
    are_only_thrown: BTreeMap<String, bool>,
    linked: BTreeSet<String>,
    brought_in_by_scripts: BTreeSet<String>,
    models: BTreeSet<String>,
    tables: BTreeSet<String>,
    followed: BTreeSet<String>,
}

type Reads = BTreeMap<String, Read>;

fn is_in_a_project_of_its_own(file: &str, others: &[String]) -> bool {
    others.iter().any(|other| {
        file.strip_prefix(other.as_str())
            .is_some_and(|rest| rest.starts_with('/'))
    })
}

fn files_of(folder: &Path, opened: Option<&Opened>) -> Result<BTreeMap<String, PathBuf>> {
    let mut found = Vec::new();

    files_in(folder, None, 0, &mut found)?;

    let definitions = opened.map(Opened::definitions);
    let named: BTreeMap<String, PathBuf> = found
        .into_iter()
        .filter(|path| {
            !definitions
                .as_ref()
                .is_some_and(|are| path.starts_with(are))
        })
        .filter(|path| !opened.is_some_and(|opened| opened.is_of_its_program(path)))
        .filter_map(|path| Some((named_within(folder, &path)?, path)))
        .collect();
    let is_a_mod = is_made_over_a_game(folder);
    let others: Vec<String> = named
        .keys()
        .filter_map(|file| file.strip_suffix(FILE)?.strip_suffix('/'))
        .map(str::to_owned)
        .collect();

    Ok(named
        .into_iter()
        .filter(|(file, _)| !is_in_a_project_of_its_own(file, &others))
        .filter_map(|found| {
            if is_a_mod {
                as_a_mod_leaves_it(folder, found)
            } else {
                Some(found)
            }
        })
        .collect())
}

fn as_a_mod_leaves_it(folder: &Path, (file, path): (String, PathBuf)) -> Option<(String, PathBuf)> {
    if file == MANIFEST {
        return None;
    }

    match altered_by(&file) {
        Some(changed) => {
            let path = folder.join(&changed);

            files::is_file(&path).then_some((changed, path))
        }

        None => Some((file, path)),
    }
}

fn amiss_in_a_mod(folder: &Path, reads: &Reads) -> Vec<Found> {
    if !is_made_over_a_game(folder) {
        return Vec::new();
    }

    let not_let_in = reads
        .keys()
        .filter_map(|file| Some((Where::of(file), Note::of_what_is_not_let_in(file)?)));

    notes_of_the_mod(folder)
        .into_iter()
        .map(|note| (Where::of(note.file().unwrap_or(MANIFEST)), note))
        .chain(not_let_in)
        .map(|(at, note)| Found {
            at,
            is: Finding::OfAMod { note },
        })
        .collect()
}

fn folder_above(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(folder, _)| folder)
}

impl Looking<'_> {
    fn found(&self, by: &Path, file: &str) -> Option<PathBuf> {
        let is_there = |roots: &Roots| roots.found(file).ok();

        roots_around(by, self.folder, self.opened, self.sources)
            .iter()
            .find_map(is_there)
            .or_else(|| {
                self.also_beside.iter().find_map(|folder| {
                    is_there(&Roots::of(&folder.join(FILE), self.opened, self.sources))
                })
            })
    }

    fn resolved(&self, by: &Path, file: &str) -> Resolved {
        match self.found(by, file) {
            Some(path) => match named_within(self.folder, &path) {
                Some(named) if files::pack_around(&path).is_none() => Resolved::Within(named),
                _ => Resolved::Outside,
            },

            None => Resolved::Nowhere,
        }
    }
}

impl Sorted {
    fn lacks(&mut self, by: &str, naming: &Naming, file: String) {
        let is = match &naming.key {
            Some(key) => Finding::NoSuchFileInATable {
                key: key.clone(),
                file,
            },

            None => Finding::NoSuchFile { file },
        };

        self.found.push(Found {
            at: where_it_is(by, naming),
            is,
        });
    }

    fn takes_what_is_named(&mut self, looking: &Looking<'_>, by: &str, read: &Read) {
        let path = looking.folder.join(by);
        let is_a_script = self.tables.contains(by)
            || Path::new(by)
                .extension()
                .is_some_and(|extension| extension == SCRIPT);
        let mut known: HashMap<&str, Option<String>> = HashMap::new();

        for file in &read.tables {
            if let Resolved::Within(named) = looking.resolved(&path, file) {
                self.tables.insert(named);
            }
        }

        for naming in &read.names {
            match &naming.names {
                Names::AFile(file) => match looking.resolved(&path, file) {
                    Resolved::Within(named) => {
                        if is_a_script {
                            self.brought_in_by_scripts.insert(named.clone());
                        }

                        self.are_named_surely.insert(named.clone());
                        self.is_named(by, naming, named);
                    }

                    Resolved::Outside => {}
                    Resolved::Nowhere => self.lacks(by, naming, file.clone()),
                },

                Names::OneOf { said, may_be } => {
                    let found = may_be.iter().find_map(|file| looking.found(&path, file));

                    match found {
                        Some(found) => {
                            if let Some(named) = named_within(looking.folder, &found) {
                                self.is_named(by, naming, named);
                            }
                        }

                        None => self.lacks(by, naming, said.clone()),
                    }
                }

                Names::Linked(link) => match named_within(looking.folder, link) {
                    Some(named) if files::is_file(link) => {
                        self.linked.insert(named.clone());
                        self.is_named(by, naming, named);
                    }

                    Some(named) => self.lacks(by, naming, named),
                    None => {}
                },

                Names::Maybe(text) if looks_like_a_file(text) => {
                    let named = known
                        .entry(text)
                        .or_insert_with(|| match looking.resolved(&path, text) {
                            Resolved::Within(named) => Some(named),
                            Resolved::Outside | Resolved::Nowhere => None,
                        })
                        .clone();

                    if let Some(named) = named {
                        if is_a_script {
                            self.brought_in_by_scripts.insert(named.clone());
                        }

                        self.is_named(by, naming, named);
                    }
                }

                Names::Maybe(_) => {}
            }

            if let Names::AFile(file) | Names::Maybe(file) = &naming.names
                && is_named_as_a_model(Path::new(file))
            {
                self.models.insert(file.clone());
            }
        }
    }

    fn is_named(&mut self, by: &str, naming: &Naming, named: String) {
        if named == by {
            return;
        }

        if !matches!(naming.names, Names::Maybe(_)) {
            *self.are_only_thrown.entry(named.clone()).or_insert(true) &= naming.is_thrown;
        }

        self.named_by.entry(named).or_default().insert(Namer {
            at: where_it_is(by, naming),
            tie: Tie::Names,
        });
    }

    fn goes_with(&mut self, file: &str, with: &str) {
        self.named_by
            .entry(file.to_owned())
            .or_default()
            .insert(Namer {
                at: Where::of(with),
                tie: Tie::GoesWith,
            });
    }

    fn ties_voices(&mut self, reads: &Reads) {
        let names: BTreeSet<String> = reads.keys().cloned().collect();
        let voices = beside_each(&names);

        for (file, voices) in &voices {
            for voice in voices.values().filter(|voice| *voice != file) {
                self.goes_with(voice, file);
            }
        }

        for file in &names {
            for (_, subtitles) in names_beside(file) {
                if subtitles != *file && names.contains(&subtitles) && may_be_subtitled(file) {
                    self.goes_with(&subtitles, file);
                }
            }
        }
    }

    fn ties_clips(&mut self, reads: &Reads) {
        let models: BTreeMap<String, String> = reads
            .iter()
            .filter(|(_, read)| read.is == Is::Model)
            .map(|(file, _)| file)
            .chain(&self.models)
            .map(|model| (folder_of_the_clips_of(model), model.clone()))
            .collect();

        for file in reads.keys() {
            if name_of_a_made_clip(Path::new(file)).is_some()
                && let Some(model) = models.get(folder_above(file))
            {
                self.goes_with(file, model);
            }
        }
    }
}

fn where_it_is(by: &str, naming: &Naming) -> Where {
    Where {
        file: by.to_owned(),
        line: naming.line,
        entity: naming.entity.clone(),
    }
}

fn what_does_not_read(folder: &Path, reads: &mut Reads, sorted: &Sorted) -> Vec<Found> {
    let mut found = Vec::new();

    for (file, read) in reads {
        let is_named_as_ours = read.is == Is::Unknown
            && !sorted.tables.contains(file)
            && sorted.are_named_surely.contains(file)
            && file.ends_with(TEXT);
        let of_no_kind = is_named_as_ours.then_some((None, Unread::OfNoKind));

        if read.is == Is::Unknown
            && sorted.tables.contains(file)
            && let Err(fault) = table_at(&folder.join(file))
        {
            found.push(Found {
                at: Where::of(file),
                is: Finding::DoesNotRead {
                    why: Arc::new(Unread::Table { fault }),
                },
            });
        }

        found.extend(
            read.wrong
                .drain(..)
                .chain(of_no_kind)
                .map(|(line, why)| Found {
                    at: Where {
                        line,
                        ..Where::of(file)
                    },
                    is: Finding::DoesNotRead { why: Arc::new(why) },
                }),
        );
    }

    found
}

fn keys_no_table_has(looking: &Looking<'_>, reads: &Reads) -> Vec<Found> {
    let mut asked: Vec<(&String, &read::Key)> = reads
        .iter()
        .flat_map(|(file, read)| read.keys.iter().map(move |key| (file, key)))
        .collect();

    for folder in [looking.folder.to_owned()]
        .iter()
        .chain(&looking.also_beside)
    {
        if asked.is_empty() {
            break;
        }

        let roots = Roots::of(&folder.join(FILE), looking.opened, looking.sources);
        let speech = speech_within(&roots, looking.opened);
        let said = speech.keys();

        asked.retain(|(_, key)| {
            !said.contains(key.key.as_str()) && speech.saying(&key.key).is_none()
        });
    }

    asked
        .into_iter()
        .map(|(file, key)| Found {
            at: Where {
                file: file.clone(),
                line: key.line,
                entity: Some(key.entity.clone()),
            },
            is: Finding::NoSuchWords {
                key: key.key.clone(),
            },
        })
        .collect()
}

fn groups_no_project_has(looking: &Looking<'_>, reads: &Reads) -> Vec<Found> {
    let groups = looking
        .opened
        .map(|opened| SoundGroups::of(&opened.project.sound.groups))
        .unwrap_or_default();

    reads
        .iter()
        .flat_map(|(file, read)| read.groups.iter().map(move |named| (file, named)))
        .filter(|(_, named)| !groups.has(&named.name))
        .map(|(file, named)| Found {
            at: Where {
                file: file.clone(),
                line: named.line,
                entity: Some(named.entity.clone()),
            },
            is: Finding::NoSuchGroup {
                field: named.field.clone(),
                name: named.name.clone(),
                comes: named.comes,
            },
        })
        .collect()
}

fn marks_not_understood_in(looking: &Looking<'_>, reads: &Reads) -> Vec<Found> {
    let marked: Vec<(&String, &read::Marked)> = reads
        .iter()
        .flat_map(|(file, read)| read.marked.iter().map(move |words| (file, words)))
        .collect();

    if marked.is_empty() {
        return Vec::new();
    }

    let speeches: Vec<_> = [looking.folder.to_owned()]
        .iter()
        .chain(&looking.also_beside)
        .map(|folder| {
            let roots = Roots::of(&folder.join(FILE), looking.opened, looking.sources);

            speech_within(&roots, looking.opened)
        })
        .collect();

    marked
        .into_iter()
        .flat_map(|(file, words)| {
            let at = Where {
                file: file.clone(),
                line: words.line,
                entity: Some(words.entity.clone()),
            };
            let colours = match &words.colours {
                Colouring::These(colours) => NamedColours::These(colours),
                Colouring::OfAStyle | Colouring::ThatDoNotRead => NamedColours::Unknown,
            };
            let mut wrong = BTreeSet::new();

            if words.key.is_empty() {
                for mark in marks_not_understood(&words.says, colours) {
                    wrong.insert((None, mark));
                }
            } else {
                for speech in &speeches {
                    for language in speech.languages_of_the_game() {
                        let phrases = speech
                            .saying_in(language, &words.key)
                            .map_or_else(Vec::new, Saying::phrases);

                        for phrase in phrases {
                            for mark in marks_not_understood(&phrase.as_written(), colours) {
                                let said_in = SaidIn {
                                    language,
                                    key: words.key.clone(),
                                };

                                wrong.insert((Some(said_in), mark));
                            }
                        }
                    }
                }
            }

            let unread = matches!(words.colours, Colouring::ThatDoNotRead)
                .then_some(Finding::ColoursThatDoNotRead);

            unread
                .into_iter()
                .chain(
                    wrong
                        .into_iter()
                        .map(|(said_in, mark)| Finding::MarkNotUnderstood { mark, said_in }),
                )
                .map(move |is| Found { at: at.clone(), is })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn with_their_lines(folder: &Path, lacking: Vec<(Said, Finding)>) -> Vec<Found> {
    let mut by_file: BTreeMap<String, Vec<(Said, Finding)>> = BTreeMap::new();

    for (said, is) in lacking {
        by_file
            .entry(said.file.clone())
            .or_default()
            .push((said, is));
    }

    by_file
        .into_iter()
        .flat_map(|(file, lacking)| {
            let text = files::read_to_string(&folder.join(&file)).unwrap_or_default();
            let lines = Lines::of(&text);

            lacking
                .into_iter()
                .map(|(said, is)| {
                    let entity = said.entity.as_ref().map(Id::as_str);

                    Found {
                        at: Where {
                            file: file.clone(),
                            line: lines.of_an_entity(entity, &[&said.part, &said.field]),
                            entity: said.entity,
                        },
                        is,
                    }
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn not_cooked_yet(models: BTreeSet<String>) -> Vec<Found> {
    models
        .into_iter()
        .map(|model| Found {
            at: Where::of(&model),
            is: Finding::NotKnownUntilCooked,
        })
        .collect()
}

fn recorded_too_fast(reads: &Reads) -> Vec<Found> {
    reads
        .iter()
        .filter_map(|(file, read)| Some((file, read.recorded_at.filter(|rate| *rate > RATE)?)))
        .map(|(file, rate)| Found {
            at: Where::of(file),
            is: Finding::RecordedFasterThanPlayed { rate, played: RATE },
        })
        .collect()
}

fn thrown_too_wide(folder: &Path, sorted: &Sorted) -> Vec<Found> {
    sorted
        .are_only_thrown
        .iter()
        .filter(|(_, is_only_thrown)| **is_only_thrown)
        .filter_map(|(file, _)| {
            let bytes = files::read(&folder.join(file)).ok()?;
            let across = size_of_a_picture(&bytes).ok()?.into_iter().max()?;

            (across > MOST_ACROSS_A_THROWN_PICTURE).then(|| Found {
                at: Where::of(file),
                is: Finding::WiderThanShown {
                    across,
                    shown: MOST_ACROSS_A_THROWN_PICTURE,
                },
            })
        })
        .collect()
}

fn held_twice(folder: &Path, reads: &Reads, linked: &BTreeSet<String>) -> Vec<Found> {
    let mut by_size: BTreeMap<u64, Vec<&String>> = BTreeMap::new();

    for (file, read) in reads {
        let is_brought_in = matches!(read.is, Is::Model | Is::Sound | Is::Picture | Is::Other);

        if is_brought_in
            && !linked.contains(file)
            && let Ok(bytes) = files::bytes_of(&folder.join(file))
            && bytes >= FEWEST_BYTES_WORTH_TELLING
        {
            by_size.entry(bytes).or_default().push(file);
        }
    }

    by_size
        .into_par_iter()
        .filter(|(_, files)| files.len() > 1)
        .flat_map_iter(|(bytes, files)| {
            let mut first_with: BTreeMap<[u8; 32], &String> = BTreeMap::new();
            let mut found = Vec::new();

            for file in files {
                let Ok(held) = files::read(&folder.join(file)) else {
                    continue;
                };
                let first = *first_with
                    .entry(*blake3::hash(&held).as_bytes())
                    .or_insert(file);

                if first != file {
                    found.push(Found {
                        at: Where::of(file),
                        is: Finding::HoldsTheSameAs {
                            file: first.clone(),
                            bytes,
                        },
                    });
                }
            }

            found
        })
        .collect()
}

fn named_by_nothing(reads: &Reads, sorted: &Sorted, opened: Option<&Opened>) -> Vec<Found> {
    let is_of_a_game_too = |file: &str| {
        opened.is_some_and(|opened| files::path_beneath(&opened.folder.join(file)).is_some())
    };
    let is_run_by_the_maker = |file: &str| {
        opened.is_some_and(|opened| {
            let path = opened.folder.join(file);

            is_of_a_test(&path, &opened.tests()) || is_of_a_tool(&path, &opened.tools())
        })
    };

    reads
        .iter()
        .filter(|(file, _)| !is_run_by_the_maker(file) && !is_of_a_game_too(file))
        .filter(|(_, read)| match read.is {
            Is::Scene => opened.is_some(),
            Is::Written | Is::Model | Is::Sound | Is::Picture | Is::Other => true,
            Is::Said | Is::Unknown => false,
        })
        .filter(|(file, _)| !sorted.named_by.contains_key(*file))
        .map(|(file, _)| Found {
            at: Where::of(file),
            is: Finding::NothingNamesIt,
        })
        .collect()
}

fn tools_amiss(opened: &Opened, sources: &Path) -> Vec<Found> {
    let is_told_already = |source: &laurus_script::Error| {
        matches!(
            source,
            laurus_script::Error::NotAScript { .. }
                | laurus_script::Error::TakesWhatIsNotThere { .. }
        )
    };

    OwnTools::of(opened, sources)
        .all
        .into_iter()
        .filter_map(|ToolFile { file, is, .. }| {
            let at = Where::of(&file);

            let (at, why) = match is.err()? {
                Unusable::NotRead { source } => match *source {
                    Error::Script { source } if is_told_already(&source) => return None,

                    Error::Script { source } => (
                        Where {
                            line: Some(source.at().line).filter(|line| *line > 0),
                            ..Where::of(source.file())
                        },
                        Unread::ToolScript { source },
                    ),

                    _ => return None,
                },

                unusable => (at, Unread::Tool { source: unusable }),
            };

            Some(Found {
                at,
                is: Finding::DoesNotRead { why: Arc::new(why) },
            })
        })
        .collect()
}

fn groups_left_out_of(opened: &Opened) -> Vec<Found> {
    let text = fs::read_to_string(opened.folder.join(FILE)).unwrap_or_default();
    let lines = Lines::of(&text);

    SoundGroups::of(&opened.project.sound.groups)
        .left_out()
        .iter()
        .map(|why| Found {
            at: Where {
                line: lines.of_a_key(&[SOUND, GROUPS, why.name()]),
                ..Where::of(FILE)
            },
            is: Finding::GroupLeftOut { why: why.clone() },
        })
        .collect()
}

fn packs_amiss(opened: &Opened) -> Vec<Found> {
    let used = &opened.project.packs;
    let text = fs::read_to_string(opened.folder.join(FILE)).unwrap_or_default();
    let lines = Lines::of(&text);

    let gone = used
        .iter()
        .filter(|name| !opened.pack_file(name).is_file())
        .map(|name| Found {
            at: Where {
                line: lines.of_a_key(&[PACKS]),
                ..Where::of(FILE)
            },
            is: Finding::NoSuchPack { name: name.clone() },
        });
    let unused = packs_in(&opened.folder.join(PACKS))
        .into_iter()
        .filter(|path| used.iter().all(|name| opened.pack_file(name) != *path))
        .filter_map(|path| {
            Some(Found {
                at: Where::of(&named_within(&opened.folder, &path)?),
                is: Finding::NothingNamesIt,
            })
        });

    gone.chain(unused).collect()
}

pub struct SceneAtHand<'a> {
    pub path: &'a Path,
    pub written: Scene,
    pub laid_out: &'a Scene,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClipSayings {
    pub said: Vec<Said>,
    pub of_another_too: BTreeSet<Said>,
}

pub fn who_names_a_clip(
    at_hand: SceneAtHand<'_>,
    (folders, registry): (&Folders, &Registry),
    (clip_file, clip): (&Path, &str),
) -> Result<ClipSayings> {
    let only_at_hand = !files::is_file(clip_file);

    let found = who_names(
        at_hand,
        (folders, registry),
        only_at_hand,
        |over, around, clips| naming_the_clip_in(over, around, clips, (clip_file, clip)),
    )?;
    let (this_one, another): (Vec<_>, Vec<_>) =
        found.into_iter().partition(|(_, is_this)| *is_this);

    Ok(ClipSayings {
        said: this_one.into_iter().map(|(said, _)| said).collect(),
        of_another_too: another.into_iter().map(|(said, _)| said).collect(),
    })
}

pub fn who_names_a_part(
    at_hand: SceneAtHand<'_>,
    (folders, registry): (&Folders, &Registry),
    (figure_file, part): (&Path, NamedPart<'_>),
) -> Result<Vec<Said>> {
    who_names(
        at_hand,
        (folders, registry),
        false,
        |over, around, clips| naming_the_part_in(over, around, clips, (figure_file, part)),
    )
}

pub fn slots_of_a_model(scene: &Path, folders: &Folders, file: &str) -> Option<Vec<String>> {
    let scene = path::absolute(scene).unwrap_or_else(|_| scene.to_owned());
    let opened = Opened::around(&scene);

    let model = Roots::of(&scene, opened.as_ref(), &folders.sources)
        .found(file)
        .ok()?;

    slots_once_cooked(&model, &Library::in_folder(&folders.library))
        .ok()
        .flatten()
}

pub fn asks_what_is_heard(
    path: &Path,
    (folders, registry): (&Folders, &Registry),
    (scene, prefabs): (&Scene, &PrefabFiles),
    given: Option<&str>,
) -> bool {
    let path = path::absolute(path).unwrap_or_else(|_| path.to_owned());
    let opened = Opened::around(&path);

    let roots = Roots::of(&path, opened.as_ref(), &folders.sources);
    let Ok(unfolded) = prefabs.to_play(scene, registry) else {
        return false;
    };

    let mut files: Vec<String> = unfolded
        .scene
        .entities
        .values()
        .filter_map(|written| Some(written.part::<Script>()?.file))
        .collect();
    let mut texts: Vec<String> = given.map(str::to_owned).into_iter().collect();
    let mut read = BTreeSet::new();

    loop {
        for text in texts.drain(..) {
            if calls(&text, WHAT_IS_HEARD) {
                return true;
            }

            files.extend(used_in(&text).into_iter().map(|used| used.file));
        }

        let Some(file) = files.pop() else {
            return false;
        };

        if read.insert(file.clone()) {
            texts.extend(
                roots
                    .found(&file)
                    .ok()
                    .and_then(|found| files::read_to_string(&found).ok()),
            );
        }
    }
}

fn who_names<T: Ord>(
    at_hand: SceneAtHand<'_>,
    (folders, registry): (&Folders, &Registry),
    only_at_hand: bool,
    naming: impl Fn(&Over<'_>, (&Path, &Scene), &ClipsOfModels<'_>) -> Vec<T>,
) -> Result<Vec<T>> {
    let path = path::absolute(at_hand.path).unwrap_or_else(|_| at_hand.path.to_owned());
    let opened = Opened::around(&path);
    let folder = match &opened {
        Some(opened) => opened.folder.clone(),
        None => path.parent().unwrap_or(&path).to_owned(),
    };
    let sources = folders.sources.as_path();
    let library = Library::in_folder(&folders.library);
    let clips = ClipsOfModels::of_the_library(&library);

    let at_hand_is = named_within(&folder, &path);

    let prefabs = PrefabFiles::within(Roots::of(&path, opened.as_ref(), sources));
    let mut scenes: BTreeMap<String, Arc<Scene>> = if only_at_hand {
        BTreeMap::new()
    } else {
        files_of(&folder, opened.as_ref())?
            .into_iter()
            .filter(|(file, _)| file.ends_with(TEXT) && at_hand_is.as_ref() != Some(file))
            .filter_map(|(file, path)| {
                let text = files::read_to_string(&path).ok()?;

                if !Scene::is_one(&text) {
                    return None;
                }

                let scene = prefabs.read_at(&path, registry).ok()?;

                Some((file, Arc::new(scene)))
            })
            .collect()
    };

    if let Some(file) = &at_hand_is {
        scenes.insert(file.clone(), Arc::new(at_hand.written));
    }

    let over = Over {
        folder: &folder,
        opened: opened.as_ref(),
        sources,
        registry,
        scenes,
    };
    let mut said: BTreeSet<T> = naming(&over, (&path, at_hand.laid_out), &clips)
        .into_iter()
        .collect();

    for file in over
        .scenes
        .keys()
        .filter(|file| at_hand_is.as_ref() != Some(*file))
    {
        let other = folder.join(file);
        let mut prefabs = PrefabFiles::within(Roots::of(&other, opened.as_ref(), sources));

        if let Ok(unfolded) = prefabs.laid_out(&other, registry) {
            said.extend(naming(&over, (&other, &unfolded.scene), &clips));
        }
    }

    Ok(said.into_iter().collect())
}

struct Gone<'a> {
    looking: Looking<'a>,
    registry: Registry,
    reads: Reads,
    sorted: Sorted,
}

impl<'a> Gone<'a> {
    fn over(looking: Looking<'a>) -> Self {
        Self {
            looking,
            registry: Game::default().registry().clone(),
            reads: Reads::new(),
            sorted: Sorted::default(),
        }
    }

    fn reads(&mut self, files: BTreeMap<String, PathBuf>) {
        let around = (&self.registry, self.looking.folder);
        let read: Reads = files
            .into_par_iter()
            .map(|(file, path)| {
                let read = read(&file, &path, around);

                (file, read)
            })
            .collect();

        for (file, read) in &read {
            self.sorted.takes_what_is_named(&self.looking, file, read);
        }

        self.reads.extend(read);
        self.follows_its_tables();
    }

    fn follows_its_tables(&mut self) {
        while let Some(table) = self
            .sorted
            .tables
            .iter()
            .find(|table| !self.sorted.followed.contains(*table))
            .cloned()
        {
            self.sorted.followed.insert(table.clone());
            self.follows(&table);
        }
    }

    fn follows(&mut self, table: &str) {
        let path = self.looking.folder.join(table);

        let Ok(said) = table_at(&path) else {
            return;
        };

        let text = files::read_to_string(&path).unwrap_or_default();
        let lines = Lines::of(&text);
        let names: Vec<Naming> = named_in_a_table(&said)
            .into_iter()
            .map(|named| {
                let line = lines.naming(&[], &named.text);
                let names = match named.how {
                    How::ToBeThere => Names::AFile(named.text),
                    How::AsAnyText => Names::Maybe(named.text),
                };

                Naming {
                    key: Some(named.key),
                    ..Naming::at(line, names)
                }
            })
            .collect();

        for naming in &names {
            let (Names::AFile(file) | Names::Maybe(file)) = &naming.names else {
                continue;
            };

            if let Resolved::Within(named) = self.looking.resolved(&path, file)
                && self.is_a_table(&named)
            {
                self.sorted.tables.insert(named);
            }
        }

        let read = Read {
            names,
            ..Read::of(Is::Unknown)
        };

        self.sorted.takes_what_is_named(&self.looking, table, &read);
    }

    fn is_a_table(&self, file: &str) -> bool {
        match self.reads.get(file) {
            Some(read) => file.ends_with(TEXT) && read.is == Is::Unknown,
            None => is_a_table_at(
                &self.looking.folder.join(file),
                &self.registry,
                self.looking.folder,
            ),
        }
    }

    fn goes_on_from(&mut self, scene: String) {
        let mut left = BTreeSet::from([scene]);

        while !left.is_empty() {
            let files = left
                .iter()
                .map(|file| (file.clone(), self.looking.folder.join(file)))
                .collect();

            self.reads(files);
            self.sorted.ties_clips(&self.reads);

            left = self
                .sorted
                .named_by
                .keys()
                .filter(|file| !self.reads.contains_key(*file))
                .cloned()
                .collect();
        }
    }

    fn lacks(&mut self) -> (Vec<Found>, EntitiesSeen) {
        let Looking {
            folder,
            opened,
            sources,
            library,
            ..
        } = self.looking;
        let scenes = self
            .reads
            .iter()
            .filter_map(|(file, read)| Some((file.clone(), Arc::clone(read.scene.as_ref()?))))
            .collect();

        let over = Over {
            folder,
            opened,
            sources,
            registry: &self.registry,
            scenes,
        };

        let clips = ClipsOfModels::of_the_library(library);
        let OfScenes {
            lacking,
            uncooked,
            entities,
        } = what_scenes_lack(&over, &self.sorted.brought_in_by_scripts, &clips);
        let made = what_made_clips_lack(&self.looking, &self.reads, &self.sorted, &clips);

        let found = [
            mem::take(&mut self.sorted.found),
            what_does_not_read(folder, &mut self.reads, &self.sorted),
            keys_no_table_has(&self.looking, &self.reads),
            marks_not_understood_in(&self.looking, &self.reads),
            groups_no_project_has(&self.looking, &self.reads),
            with_their_lines(folder, lacking),
            not_cooked_yet(uncooked),
            made,
            recorded_too_fast(&self.reads),
        ]
        .concat();

        (found, entities)
    }

    fn whole(mut self) -> Uses {
        let Looking {
            folder,
            opened,
            sources,
            ..
        } = self.looking;

        self.sorted.ties_voices(&self.reads);
        self.sorted.ties_clips(&self.reads);

        let (lacking, entities) = self.lacks();
        let sought = what_scripts_seek(&self.looking, &self.reads, &self.sorted, &entities);

        let of_rules = what_rules_are_amiss(&self.looking, &self.reads, &self.sorted);

        let found = [
            lacking,
            sought,
            of_rules,
            pictures_out_of_range(&self.looking, &self.reads),
            thrown_too_wide(folder, &self.sorted),
            held_twice(folder, &self.reads, &self.sorted.linked),
            named_by_nothing(&self.reads, &self.sorted, opened),
            amiss_in_a_mod(folder, &self.reads),
            opened.map(packs_amiss).unwrap_or_default(),
            opened.map(groups_left_out_of).unwrap_or_default(),
            opened
                .map(|opened| tools_amiss(opened, sources))
                .unwrap_or_default(),
        ]
        .concat();

        Uses::told(found, self.sorted.named_by)
    }
}

impl Uses {
    fn told(mut found: Vec<Found>, named_by: BTreeMap<String, BTreeSet<Namer>>) -> Self {
        found.sort_by(Found::in_order);
        found.dedup_by(|one, other| one.in_order(other).is_eq());

        Self { found, named_by }
    }

    pub fn of(asked: &Path, folders: &Folders) -> Result<Self> {
        let sources = folders.sources.as_path();
        let library = Library::in_folder(&folders.library);
        let _checks = span("work out what uses what");
        let asked = path::absolute(asked).unwrap_or_else(|_| asked.to_owned());

        let is_whole = asked.is_dir() || Opened::is_at(&asked);

        if !is_whole && !files::is_file(&asked) {
            return Err(Error::NoSuchFile { path: asked });
        }

        let opened = if Opened::is_at(&asked) {
            Some(Opened::at(&asked)?)
        } else {
            Opened::around(&asked)
        };
        let folder = match &opened {
            Some(opened) => opened.folder.clone(),
            None if is_whole => asked.clone(),
            None => asked.parent().unwrap_or(&asked).to_owned(),
        };

        let looking = Looking {
            folder: &folder,
            opened: opened.as_ref(),
            sources,
            also_beside: BTreeSet::new(),
            library: &library,
        };

        if is_whole {
            let files = files_of(&folder, opened.as_ref())?;

            let also_beside = files
                .keys()
                .filter(|file| file.ends_with(TEXT))
                .map(|file| folder.join(folder_above(file)))
                .collect();
            let mut gone = Gone::over(Looking {
                also_beside,
                ..looking
            });

            gone.reads(files);

            return Ok(gone.whole());
        }

        let mut gone = Gone::over(Looking {
            also_beside: asked.parent().map(Path::to_owned).into_iter().collect(),
            ..looking
        });

        if let Some(scene) = named_within(&folder, &asked) {
            gone.goes_on_from(scene);
        }

        let (found, _) = gone.lacks();

        Ok(Self::told(found, gone.sorted.named_by))
    }

    pub fn how_many_are_broken(&self) -> usize {
        self.found
            .iter()
            .filter(|found| found.is.is_broken())
            .count()
    }

    pub fn who_names(&self, files: &[impl AsRef<str>]) -> Vec<&Namer> {
        let is_among = |other: &str| {
            files.iter().any(|file| {
                other
                    .strip_prefix(file.as_ref())
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            })
        };

        let namers: BTreeSet<&Namer> = self
            .named_by
            .iter()
            .filter(|(named, _)| is_among(named))
            .flat_map(|(_, namers)| namers)
            .filter(|namer| !is_among(&namer.at.file))
            .collect();

        namers.into_iter().collect()
    }
}
