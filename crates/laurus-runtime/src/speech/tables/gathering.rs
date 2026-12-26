use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    path::{self, Path, PathBuf},
};

use laurus_asset::files;
use laurus_interface::{
    Form, Keying, MOST_BYTES_OF_ONE, Said, Vocabulary, has_a_letter_of_its_own, keyed_into,
    phrase_saying_every_brace, phrase_saying_what_is_written, values_read,
};
use laurus_scene::{Id, Registry, Scene, Written};
use toml::{Table, Value};

use super::{WordTables, written};
use crate::{
    error::{Error, Result},
    game::Game,
    named::scripts::parts_a_script_writes_the_words_of,
    prefabs::PrefabFiles,
    project::Opened,
    roots::Roots,
    speech::{file_of, is_a_table_of_words, read_with_its_text},
    stage::Folders,
    uses::{PLACES_OF_WORDS, PlaceOfWords, scenes_and_scripts_of},
};

const MOST_BYTES_OF_A_SCENE: u64 = 16 << 20;
const SCENE: &str = "toml";
const SCRIPT: &str = "rhai";
const WORDS: &str = "words";
const LINE: &str = "line";
const FIELD: &str = "field";
const STYLE: &str = "style";
const FOLLOWS: &str = "follows";
const VARIABLE: &str = "variable";
const WRITES: &str = "writes";
const GIVEN: &str = "given";
const MARKED: &str = "marked";
const OF_THE_HEADER: [&str; 2] = ["laurus", "version"];
const OF_THE_ENGINE: &str = "engine";
const INSTEAD_OF_THE_ENGINE: &str = "engine-scene";
const COUNTED_BY: &str = "by";
const UNNAMED: &str = "words";
const BETWEEN: char = '.';
const INSIDE: char = '/';

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MovedWords {
    pub file: String,
    pub entity: String,
    pub part: &'static str,
    pub said_in: &'static str,
    pub key: String,
    pub table: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrittenOver {
    pub file: String,
    pub entity: String,
    pub part: &'static str,
    pub said_in: &'static str,
    pub by: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrittenByAScript {
    pub file: String,
    pub part: &'static str,
    pub said_in: &'static str,
}

#[derive(Debug, Default)]
pub struct WordsGathered {
    pub moved: Vec<MovedWords>,
    pub left: Vec<WrittenOver>,
    pub by_scripts: Vec<WrittenByAScript>,
}

impl fmt::Display for MovedWords {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            file,
            entity,
            part,
            said_in,
            key,
            table,
        } = self;

        write!(
            formatter,
            "{file}: {part}.{said_in} of `{entity}` is `{key}` of {table}"
        )
    }
}

impl fmt::Display for WrittenOver {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            file,
            entity,
            part,
            said_in,
            by,
        } = self;

        write!(
            formatter,
            "{file}: {part}.{said_in} of `{entity}` is left as it is written, since {by} writes over it and a key would be shown instead"
        )
    }
}

impl fmt::Display for WrittenByAScript {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            file,
            part,
            said_in,
        } = self;

        write!(
            formatter,
            "{file} writes {part}.{said_in}, which is not shown where a key has been set"
        )
    }
}

struct SceneFile {
    file: String,
    path: PathBuf,
    text: String,
    written: Scene,
    laid_out: BTreeMap<Id, Written>,
    is_gathered: bool,
}

type Held = (usize, Id, &'static str, &'static str);

struct Candidate {
    scene: usize,
    entity: Id,
    place: PlaceOfWords,
    phrase: String,
}

impl Candidate {
    fn held(&self) -> Held {
        (
            self.scene,
            self.entity.clone(),
            self.place.part,
            self.place.said_in,
        )
    }
}

struct Asked {
    folder: PathBuf,
    opened: Option<Opened>,
    of: PathBuf,
    is_a_scene: bool,
}

struct Around<'a> {
    opened: Option<&'a Opened>,
    sources: PathBuf,
    registry: Registry,
}

impl Asked {
    fn of(project: &Path, asked: &Path) -> Result<Self> {
        let beside_the_project = Opened::is_at(project).then(|| project.join(asked));
        let found = [Some(asked.to_owned()), beside_the_project]
            .into_iter()
            .flatten()
            .find(|path| path.exists())
            .ok_or_else(|| Error::NoSuchFile {
                path: asked.to_owned(),
            })?;
        let found = path::absolute(&found).unwrap_or(found);

        if Opened::is_at(&found) {
            let opened = Opened::at(&found)?;

            return Ok(Self {
                folder: opened.folder.clone(),
                of: opened.folder.clone(),
                opened: Some(opened),
                is_a_scene: false,
            });
        }

        let is_a_scene = !found.is_dir();
        let parent = found.parent().unwrap_or(&found).to_owned();
        let opened = Opened::around(&if is_a_scene {
            found.clone()
        } else {
            found.join(UNNAMED)
        });

        let folder = opened.as_ref().map_or_else(
            || {
                if is_a_scene { parent } else { found.clone() }
            },
            |opened| opened.folder.clone(),
        );

        Ok(Self {
            folder,
            opened,
            of: found,
            is_a_scene,
        })
    }

    fn takes(&self, path: &Path) -> bool {
        if self.is_a_scene {
            path == self.of
        } else if self.opened.is_some() {
            path.starts_with(&self.of)
        } else {
            path.parent() == Some(&self.of)
        }
    }
}

fn text_of(path: &Path) -> Result<String> {
    let reading = |source| Error::ReadingAScene {
        path: path.to_owned(),
        source,
    };
    let bytes = files::bytes_of(path).map_err(reading)?;

    if bytes > MOST_BYTES_OF_A_SCENE {
        return Err(Error::SceneTooLarge {
            path: path.to_owned(),
            bytes,
        });
    }

    files::read_to_string(path).map_err(reading)
}

fn has_the_extension(path: &Path, extension: &str) -> bool {
    path.extension().is_some_and(|held| held == extension)
}

fn laid_out(path: &Path, around: &Around<'_>) -> Result<BTreeMap<Id, Written>> {
    let roots = Roots::of(path, around.opened, &around.sources);
    let unfolded = PrefabFiles::within(roots).laid_out(path, &around.registry)?;
    let mut entities = unfolded.scene.entities;

    for region in unfolded.regions.into_values() {
        entities.extend(region.entities);
    }

    Ok(entities)
}

fn scenes_in(
    files: &BTreeMap<String, PathBuf>,
    asked: &Asked,
    around: &Around<'_>,
) -> Result<Vec<SceneFile>> {
    let mut scenes = Vec::new();

    for (file, path) in files {
        if !has_the_extension(path, SCENE) || is_a_table_of_words(path) {
            continue;
        }

        let is_gathered = asked.takes(path);
        let read = text_of(path).and_then(|text| {
            if !Scene::is_one(&text) {
                return Ok(None);
            }

            let written = Scene::read(&text, &around.registry).map_err(|source| Error::Scene {
                path: path.clone(),
                source,
            })?;

            Ok(Some((text, written, laid_out(path, around)?)))
        });

        match read {
            Ok(Some((text, written, laid_out))) => scenes.push(SceneFile {
                file: file.clone(),
                path: path.clone(),
                text,
                written,
                laid_out,
                is_gathered,
            }),
            Ok(None) => {}

            Err(error) if is_gathered => return Err(error),
            Err(error) => tracing::warn!(
                error = &error as &dyn std::error::Error,
                "a scene is not looked through for words written over another's"
            ),
        }
    }

    Ok(scenes)
}

fn said<'a>(parts: &'a BTreeMap<String, Table>, part: &str, field: &str) -> Option<&'a str> {
    parts.get(part)?.get(field)?.as_str()
}

fn is_shown_by_what_it_follows(entity: &Written) -> Option<&str> {
    let variable = said(&entity.parts, FOLLOWS, VARIABLE).filter(|name| !name.is_empty())?;

    Some(variable)
}

fn phrase_of(written: &Written, shown: &Written, place: PlaceOfWords) -> Option<String> {
    let says = said(&written.parts, place.part, place.said_in).filter(|says| !says.is_empty())?;
    let has_a_key = said(&shown.parts, place.part, place.key_in).is_some_and(|key| !key.is_empty());
    let follows = is_shown_by_what_it_follows(shown);
    let is_replaced = follows.is_some()
        && said(&shown.parts, FOLLOWS, WRITES).is_none_or(|writes| !writes.is_empty());
    let is_never_shown = place.part == WORDS
        && (shown.parts.contains_key(FIELD) || shown.parts.contains_key(STYLE) || is_replaced);

    if has_a_key || is_never_shown {
        return None;
    }

    let mut given: BTreeSet<String> = BTreeSet::new();

    if place.part == WORDS {
        given.extend(
            said(&shown.parts, WORDS, GIVEN)
                .and_then(values_read)
                .into_iter()
                .flat_map(BTreeMap::into_keys),
        );
        given.extend(follows.map(str::to_owned));
    }

    let as_words = phrase_saying_what_is_written(says, &given);
    let is_marked = place.part == WORDS
        && shown
            .parts
            .get(WORDS)
            .and_then(|words| words.get(MARKED))
            .and_then(Value::as_bool)
            == Some(true);

    if !has_a_letter_of_its_own(&as_words, is_marked) {
        return None;
    }

    let phrase = if place.part == LINE {
        phrase_saying_every_brace(says)
    } else {
        as_words
    };

    (phrase.len() <= MOST_BYTES_OF_ONE).then_some(phrase)
}

fn candidates_in(scenes: &[SceneFile]) -> Vec<Candidate> {
    let mut candidates = Vec::new();

    for (at, scene) in scenes.iter().enumerate() {
        if !scene.is_gathered {
            continue;
        }

        for (id, written) in &scene.written.entities {
            let Some(shown) = scene.laid_out.get(id).filter(|_| !written.is_gone) else {
                continue;
            };

            candidates.extend(PLACES_OF_WORDS.into_iter().filter_map(|place| {
                Some(Candidate {
                    scene: at,
                    entity: id.clone(),
                    place,
                    phrase: phrase_of(written, shown, place)?,
                })
            }));
        }
    }

    candidates
}

struct Placed<'a> {
    scenes: &'a [SceneFile],
    around: &'a Around<'a>,
    by_path: BTreeMap<&'a Path, usize>,
}

impl<'a> Placed<'a> {
    fn of(scenes: &'a [SceneFile], around: &'a Around<'a>) -> Self {
        Self {
            scenes,
            around,
            by_path: scenes
                .iter()
                .enumerate()
                .map(|(at, scene)| (scene.path.as_path(), at))
                .collect(),
        }
    }

    fn lies_in(&self, scene: usize, id: &Id) -> Vec<(usize, Id)> {
        let held = &self.scenes[scene];
        let inner = id.as_str().split_once(INSIDE).and_then(|(head, rest)| {
            let from = held
                .written
                .entities
                .get(&Id::new(head)?)?
                .from
                .as_deref()?;
            let roots = Roots::of(&held.path, self.around.opened, &self.around.sources);

            let prefab = path::absolute(roots.found(from).ok()?).ok()?;

            Some((*self.by_path.get(prefab.as_path())?, Id::new(rest)?))
        });

        let Some((prefab, rest)) = inner else {
            return Vec::new();
        };

        let mut chain = self.lies_in(prefab, &rest);

        chain.push((prefab, rest));

        chain
    }

    fn writes_over(&self, taking: &BTreeSet<Held>) -> BTreeMap<Held, usize> {
        let mut covered = BTreeMap::new();

        for (at, scene) in self.scenes.iter().enumerate() {
            for (id, written) in &scene.written.entities {
                for place in PLACES_OF_WORDS {
                    let part = written.parts.get(place.part);
                    let is_reset = written
                        .without
                        .contains(&format!("{}{BETWEEN}{}", place.part, place.said_in));
                    let writes = part.is_some_and(|part| part.contains_key(place.said_in));
                    let has_a_key = part.is_some_and(|part| part.contains_key(place.key_in));

                    if has_a_key
                        || !(writes || is_reset)
                        || taking.contains(&(at, id.clone(), place.part, place.said_in))
                    {
                        continue;
                    }

                    for (inner, entity) in self.lies_in(at, id) {
                        covered
                            .entry((inner, entity, place.part, place.said_in))
                            .or_insert(at);
                    }
                }
            }
        }

        covered
    }

    fn kept(&self, mut candidates: Vec<Candidate>) -> (Vec<Candidate>, Vec<WrittenOver>) {
        let mut left = Vec::new();

        loop {
            let taking = candidates.iter().map(Candidate::held).collect();
            let covered = self.writes_over(&taking);
            let before = candidates.len();

            candidates.retain(|candidate| {
                let Some(by) = covered.get(&candidate.held()) else {
                    return true;
                };

                left.push(WrittenOver {
                    file: self.scenes[candidate.scene].file.clone(),
                    entity: candidate.entity.as_str().to_owned(),
                    part: candidate.place.part,
                    said_in: candidate.place.said_in,
                    by: self.scenes[*by].file.clone(),
                });

                false
            });

            if candidates.len() == before {
                return (candidates, left);
            }
        }
    }
}

fn segment(text: &str) -> Option<String> {
    let mut segment = String::new();

    for letter in text.chars() {
        if letter.is_alphanumeric() || letter == '_' {
            segment.extend(letter.to_lowercase());
        } else if !segment.is_empty() && !segment.ends_with('-') {
            segment.push('-');
        }
    }

    let segment = segment.trim_end_matches('-');

    (!segment.is_empty()).then(|| segment.to_owned())
}

#[derive(Default)]
struct Taken(BTreeSet<String>);

impl Taken {
    fn has_beneath(&self, key: &str) -> bool {
        let beneath = format!("{key}{BETWEEN}");

        self.0
            .range(beneath.clone()..)
            .next()
            .is_some_and(|held| held.starts_with(&beneath))
    }

    fn numbered(mut tried: impl FnMut(&str) -> bool, plain: &str) -> String {
        if tried(plain) {
            return plain.to_owned();
        }

        let mut number = 2_usize;

        loop {
            let numbered = format!("{plain}-{number}");

            if tried(&numbered) {
                return numbered;
            }

            number += 1;
        }
    }

    fn section_of(&self, scene: &str) -> String {
        let named = segment(scene).unwrap_or_else(|| UNNAMED.to_owned());
        let named = if named == OF_THE_ENGINE {
            INSTEAD_OF_THE_ENGINE.to_owned()
        } else {
            named
        };

        Self::numbered(
            |section| !self.0.contains(section) && !OF_THE_HEADER.contains(&section),
            &named,
        )
    }

    fn key_in(&mut self, section: &str, name: &str) -> String {
        let key = Self::numbered(
            |name| {
                let key = format!("{section}{BETWEEN}{name}");
                let is_a_form = Form::named(name).is_some() || name == COUNTED_BY;

                !is_a_form && !self.0.contains(&key) && !self.has_beneath(&key)
            },
            name,
        );
        let key = format!("{section}{BETWEEN}{key}");

        self.0.insert(key.clone());

        key
    }
}

fn name_of(scene: &SceneFile, id: &Id) -> String {
    let written = scene
        .laid_out
        .get(id)
        .and_then(|entity| entity.name.as_deref())
        .and_then(segment);
    let last = id.as_str().rsplit(INSIDE).next().and_then(segment);

    written.or(last).unwrap_or_else(|| UNNAMED.to_owned())
}

fn keyed(scenes: &[SceneFile], candidates: &[Candidate], taken: &mut Taken) -> Vec<String> {
    let mut said_already: BTreeMap<(usize, &str), String> = BTreeMap::new();
    let mut sections: BTreeMap<usize, String> = BTreeMap::new();

    candidates
        .iter()
        .map(|candidate| {
            let scene = &scenes[candidate.scene];
            let section = sections
                .entry(candidate.scene)
                .or_insert_with(|| {
                    let stem = Path::new(&scene.file)
                        .file_stem()
                        .and_then(|stem| stem.to_str())
                        .unwrap_or_default();

                    taken.section_of(stem)
                })
                .clone();

            said_already
                .entry((candidate.scene, candidate.phrase.as_str()))
                .or_insert_with(|| taken.key_in(&section, &name_of(scene, &candidate.entity)))
                .clone()
        })
        .collect()
}

fn as_it_should_read(scene: &Scene, keyings: &[Keying]) -> Scene {
    let mut scene = scene.clone();

    for keying in keyings {
        let part = Id::new(&keying.entity)
            .and_then(|id| scene.entities.get_mut(&id))
            .and_then(|entity| entity.parts.get_mut(keying.part));

        let Some(part) = part else {
            continue;
        };

        let key = Value::String(keying.key.clone());

        if part.insert(keying.key_in.to_owned(), key).is_some() {
            part.insert(keying.said_in.to_owned(), Value::String(String::new()));
        } else {
            part.remove(keying.said_in);
        }
    }

    scene
}

fn rewritten(scene: &SceneFile, keyings: &[Keying], registry: &Registry) -> Result<String> {
    let text = keyed_into(&scene.text, keyings).map_err(|source| Error::WordsNotKeyed {
        path: scene.path.clone(),
        source,
    })?;
    let read = Scene::read(&text, registry).map_err(|source| Error::Scene {
        path: scene.path.clone(),
        source,
    })?;

    if read != as_it_should_read(&scene.written, keyings) {
        return Err(Error::KeyedSceneDiffers {
            path: scene.path.clone(),
        });
    }

    Ok(text)
}

fn written_by_scripts(
    files: &BTreeMap<String, PathBuf>,
    moved: &[MovedWords],
) -> Result<Vec<WrittenByAScript>> {
    let mut found = Vec::new();

    for (file, path) in files {
        if !has_the_extension(path, SCRIPT) {
            continue;
        }

        let writes = parts_a_script_writes_the_words_of(&text_of(path)?);

        found.extend(
            writes
                .into_iter()
                .filter(|(part, said_in)| {
                    moved
                        .iter()
                        .any(|moved| moved.part == *part && moved.said_in == *said_in)
                })
                .map(|(part, said_in)| WrittenByAScript {
                    file: file.clone(),
                    part,
                    said_in,
                }),
        );
    }

    Ok(found)
}

impl WordTables {
    pub fn gathered(project: &Path, asked: &Path) -> Result<WordsGathered> {
        let asked = Asked::of(project, asked)?;
        let around = Around {
            opened: asked.opened.as_ref(),
            sources: Folders::of_this_person()
                .map(|folders| folders.sources)
                .unwrap_or_default(),
            registry: Game::default().registry().clone(),
        };

        let files = scenes_and_scripts_of(&asked.folder, around.opened)?;
        let scenes = scenes_in(&files, &asked, &around)?;

        if asked.is_a_scene && !scenes.iter().any(|scene| scene.is_gathered) {
            return Err(Error::NotASceneToGather { path: asked.of });
        }

        let candidates = candidates_in(&scenes);
        let (candidates, left) = Placed::of(&scenes, &around).kept(candidates);

        if candidates.is_empty() {
            return Ok(WordsGathered {
                left,
                ..WordsGathered::default()
            });
        }

        let at = match &asked.opened {
            Some(opened) => opened.folder.as_path(),
            None => &scenes[candidates[0].scene].path,
        };

        Self::there(at)?.takes_in(&scenes, &candidates, (&files, &around), left)
    }

    fn takes_in(
        &self,
        scenes: &[SceneFile],
        candidates: &[Candidate],
        (files, around): (&BTreeMap<String, PathBuf>, &Around<'_>),
        left: Vec<WrittenOver>,
    ) -> Result<WordsGathered> {
        let mut taken = Taken(self.asking()?.keys().clone());

        taken.0.extend(
            self.speech
                .keys_said_by_the_game()
                .into_iter()
                .map(str::to_owned),
        );

        for path in files.values().filter(|path| is_a_table_of_words(path)) {
            let (words, _) = read_with_its_text(path)?;

            taken.0.extend(words.keys().map(str::to_owned));
        }

        let keys = keyed(scenes, candidates, &mut taken);
        let path = self.folder.join(file_of(self.made_in));
        let table = self.named(&path);

        let changes: BTreeMap<String, Said> = keys
            .iter()
            .zip(candidates)
            .map(|(key, candidate)| (key.clone(), Said::Plain(candidate.phrase.clone())))
            .collect();
        let mut passed = BTreeSet::new();

        let order: Vec<String> = keys
            .iter()
            .filter(|key| passed.insert(key.as_str()))
            .cloned()
            .collect();
        let words = self.with_what_is_gathered(&path, &changes, &order)?;

        let mut keyings: BTreeMap<usize, Vec<Keying>> = BTreeMap::new();
        let mut moved = Vec::new();

        for (key, candidate) in keys.iter().zip(candidates) {
            keyings.entry(candidate.scene).or_default().push(Keying {
                entity: candidate.entity.as_str().to_owned(),
                part: candidate.place.part,
                said_in: candidate.place.said_in,
                key_in: candidate.place.key_in,
                key: key.clone(),
            });
            moved.push(MovedWords {
                file: scenes[candidate.scene].file.clone(),
                entity: candidate.entity.as_str().to_owned(),
                part: candidate.place.part,
                said_in: candidate.place.said_in,
                key: key.clone(),
                table: table.clone(),
            });
        }

        let texts = keyings
            .iter()
            .map(|(at, keyings)| {
                let scene = &scenes[*at];

                Ok((&scene.path, rewritten(scene, keyings, &around.registry)?))
            })
            .collect::<Result<Vec<_>>>()?;
        let by_scripts = written_by_scripts(files, &moved)?;

        written(&path, &words)?;

        for (path, text) in texts {
            written(path, &text)?;
        }

        Ok(WordsGathered {
            moved,
            left,
            by_scripts,
        })
    }

    fn with_what_is_gathered(
        &self,
        path: &Path,
        changes: &BTreeMap<String, Said>,
        order: &[String],
    ) -> Result<String> {
        let held = self.ours().any(|table| table.path == path);

        if held || !files::is_file(path) {
            return self.amended(path, changes, order);
        }

        let (_, text) = read_with_its_text(path)?;

        Vocabulary::amended(&text, changes, order).map_err(|source| Error::WordsNotWritten {
            path: path.to_owned(),
            source,
        })
    }
}
