use std::{
    fs::File,
    io::Read as _,
    path::{Path, PathBuf},
    sync::Arc,
};

use laurus_asset::{
    BROUGHT, Rules, begins_as_a_picture, files, film_at, grading_table, links_of, photometry_of,
};
use laurus_audio::rate_recorded_at;
use laurus_core::is_named_as_a_model;
use laurus_interface::{Colours, Vocabulary};
use laurus_scene::{
    CastFile, EffectFile, Id, Kind, MadeClip, Manifest, MaterialFile, Part as _, Project, Registry,
    Scene, SharedFile, Spot, StoryFile, Written, name_of_a_made_clip,
};
use laurus_script::faults_of;
use laurus_shader::{BroughtIn, brought_in_by};

use super::{
    finding::Unread,
    lines::{Lines, path_in_a_scene},
};
use crate::{
    films::Video,
    motion::Condition,
    named::{
        files_named_in,
        scripts::{
            EntitiesInAScript, How as InScript, entities_in_a_script, looks_like_a_file,
            named_in_a_script, tables_named_in,
        },
    },
    packs::MANIFEST,
    project::FILE,
    sound::{
        GROUPS, Sound,
        groups::{WhatComesOfIt, usual_group_of},
        recorded_at,
        treatments::Treats,
        ways::GivesWay,
    },
    speech::is_a_table_of_words,
    stories::A_SPEAKERS_GROUP,
};

const MOST_BYTES_OF_A_TEXT: u64 = 16 << 20;
const BYTES_THAT_TELL: u64 = 16;
const FROM: &str = "from";
const GROUP: &str = "group";
const NODES: &str = "nodes";
const PEOPLE: &str = "people";
#[derive(Clone, Copy, Debug)]
pub struct PlaceOfWords {
    pub part: &'static str,
    pub said_in: &'static str,
    pub key_in: &'static str,
}

const fn place(part: &'static str, said_in: &'static str, key_in: &'static str) -> PlaceOfWords {
    PlaceOfWords {
        part,
        said_in,
        key_in,
    }
}

pub const PLACES_OF_WORDS: [PlaceOfWords; 4] = [
    place("words", "says", "key"),
    place("panel", "called", "called_key"),
    place("field", "hint", "hint_key"),
    place("line", "says", "key"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Is {
    Scene,
    Written,
    Said,
    Model,
    Sound,
    Picture,
    Other,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Names {
    AFile(String),
    OneOf { said: String, may_be: Vec<String> },
    Linked(PathBuf),
    Maybe(String),
}

#[derive(Clone, Debug)]
pub struct Naming {
    pub names: Names,
    pub line: Option<usize>,
    pub entity: Option<Id>,
    pub key: Option<String>,
    pub is_thrown: bool,
}

#[derive(Clone, Debug)]
pub struct Key {
    pub key: String,
    pub line: Option<usize>,
    pub entity: Id,
}

#[derive(Clone, Debug)]
pub struct GroupNamed {
    pub field: String,
    pub name: String,
    pub comes: WhatComesOfIt,
    pub line: Option<usize>,
    pub entity: Id,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Colouring {
    These(Colours),
    OfAStyle,
    ThatDoNotRead,
}

#[derive(Clone, Debug)]
pub struct Marked {
    pub says: String,
    pub key: String,
    pub colours: Colouring,
    pub line: Option<usize>,
    pub entity: Id,
}

pub struct Read {
    pub is: Is,
    pub scene: Option<Arc<Scene>>,
    pub material: Option<MaterialFile>,
    pub names: Vec<Naming>,
    pub keys: Vec<Key>,
    pub marked: Vec<Marked>,
    pub groups: Vec<GroupNamed>,
    pub wrong: Vec<(Option<usize>, Unread)>,
    pub recorded_at: Option<u32>,
    pub tables: Vec<String>,
    pub entities: EntitiesInAScript,
}

impl Naming {
    pub const fn at(line: Option<usize>, names: Names) -> Self {
        Self {
            names,
            line,
            key: None,
            entity: None,
            is_thrown: false,
        }
    }

    fn by(self, entity: Option<&Id>) -> Self {
        Self {
            entity: entity.cloned(),
            ..self
        }
    }
}

impl Read {
    pub fn of(is: Is) -> Self {
        Self {
            is,
            scene: None,
            material: None,
            names: Vec::new(),
            keys: Vec::new(),
            marked: Vec::new(),
            groups: Vec::new(),
            wrong: Vec::new(),
            recorded_at: None,
            tables: Vec::new(),
            entities: EntitiesInAScript::default(),
        }
    }

    fn but(mut self, why: Unread) -> Self {
        self.wrong.push((None, why));
        self
    }
}

pub fn text_of(path: &Path) -> Result<String, Unread> {
    let bytes = files::bytes_of(path).map_err(|source| Unread::File { source })?;

    if bytes > MOST_BYTES_OF_A_TEXT {
        return Err(Unread::TooLarge { bytes });
    }

    files::read_to_string(path).map_err(|source| Unread::File { source })
}

fn entity_of(error: &laurus_scene::Error) -> Option<&str> {
    match error {
        laurus_scene::Error::Wrong { entity, .. }
        | laurus_scene::Error::SaidOfAnother { entity, .. }
        | laurus_scene::Error::NotAPart { entity, .. }
        | laurus_scene::Error::NoSuchParent { entity, .. }
        | laurus_scene::Error::TooDeep { entity, .. } => Some(entity),

        laurus_scene::Error::NotAnEntity { id }
        | laurus_scene::Error::InsideNothing { id }
        | laurus_scene::Error::TakesAway { id } => Some(id),

        _ => None,
    }
}

fn line_of(error: &laurus_scene::Error, lines: &Lines<'_>) -> Option<usize> {
    match error {
        laurus_scene::Error::NotText { source } => source.span().map(|span| lines.at(span.start)),

        error => lines.of_an_entity(Some(entity_of(error)?), &[]),
    }
}

fn may_name(lines: &Lines<'_>) -> Vec<Naming> {
    lines
        .pieces(looks_like_a_file)
        .into_iter()
        .map(|piece| Naming {
            names: Names::Maybe(piece.text.to_owned()),
            line: Some(piece.line),
            entity: piece.entity.and_then(Id::new),
            key: None,
            is_thrown: false,
        })
        .collect()
}

fn names_of_an_entity(
    lines: &Lines<'_>,
    id: Option<&Id>,
    (from, parts): (Option<&String>, &laurus_scene::Parts),
) -> Vec<Naming> {
    let entity = id.map(Id::as_str);
    let line = |within: &[&str], file: &str| {
        lines
            .naming(&path_in_a_scene(entity, within), file)
            .or_else(|| lines.of_an_entity(entity, within))
    };

    let placed = from
        .filter(|file| !file.is_empty())
        .map(|file| Naming::at(line(&[FROM], file), Names::AFile(file.clone())));
    let of_its_parts = files_named_in(parts).map(|named| Naming {
        is_thrown: named.part == <Spot as laurus_scene::Part>::NAME,
        ..Naming::at(
            line(&[&named.part, named.field], &named.file),
            Names::AFile(named.file),
        )
    });

    placed
        .into_iter()
        .chain(of_its_parts)
        .map(|naming| naming.by(id))
        .collect()
}

fn keys_of(lines: &Lines<'_>, id: &Id, written: &Written) -> Vec<Key> {
    PLACES_OF_WORDS
        .into_iter()
        .filter_map(|PlaceOfWords { part, key_in, .. }| {
            let key = written.parts.get(part)?.get(key_in)?.as_str()?;

            (!key.is_empty()).then(|| Key {
                key: key.to_owned(),
                line: lines.of_an_entity(Some(id.as_str()), &[part, key_in]),
                entity: id.clone(),
            })
        })
        .collect()
}

fn what_comes_of_none(part: &str) -> WhatComesOfIt {
    match part {
        Treats::NAME => WhatComesOfIt::TreatsNothing,
        GivesWay::NAME => WhatComesOfIt::GivesNoWay,
        Video::NAME => WhatComesOfIt::CountsAs(usual_group_of::<Video>()),
        _ => WhatComesOfIt::CountsAs(usual_group_of::<Sound>()),
    }
}

fn groups_of(
    lines: &Lines<'_>,
    registry: &Registry,
    (id, written): (&Id, &Written),
) -> Vec<GroupNamed> {
    written
        .parts
        .iter()
        .filter_map(|(part, table)| Some((part, table, registry.part(part)?)))
        .flat_map(|(part, table, registered)| {
            registered.fields.iter().filter_map(move |field| {
                let Kind::Group(firsts) = field.kind else {
                    return None;
                };
                let name = table.get(field.name)?.as_str()?;

                (!firsts.contains(&name)).then(|| GroupNamed {
                    field: format!("{part}.{}", field.name),
                    name: name.to_owned(),
                    comes: what_comes_of_none(part),
                    line: lines.of_an_entity(Some(id.as_str()), &[part, field.name]),
                    entity: id.clone(),
                })
            })
        })
        .collect()
}

fn marked_words(lines: &Lines<'_>, id: &Id, written: &Written) -> Option<Marked> {
    let words = written.parts.get("words")?;
    let is_typed_into = written.parts.contains_key("field");

    if is_typed_into || words.get("marked")?.as_bool() != Some(true) {
        return None;
    }

    let text_of = |field| {
        words
            .get(field)
            .and_then(|value| value.as_str())
            .unwrap_or_default()
    };
    let colours = text_of("colours");
    let takes_them_from_elsewhere = written.from.is_some() || written.parts.contains_key("wears");

    let colours = if colours.is_empty() && takes_them_from_elsewhere {
        Colouring::OfAStyle
    } else {
        Colours::read(colours).map_or(Colouring::ThatDoNotRead, Colouring::These)
    };
    let key = text_of("key").to_owned();
    let field = if key.is_empty() { "says" } else { "key" };

    Some(Marked {
        says: text_of("says").to_owned(),
        key,
        colours,
        line: lines.of_an_entity(Some(id.as_str()), &["words", field]),
        entity: id.clone(),
    })
}

fn a_scene(text: &str, registry: &Registry) -> Read {
    let lines = Lines::of(text);
    let read = Read::of(Is::Scene);

    let scene = match Scene::read(text, registry) {
        Ok(scene) => scene,

        Err(source) => {
            return Read {
                names: may_name(&lines),
                wrong: vec![(line_of(&source, &lines), Unread::Written { source })],
                ..read
            };
        }
    };

    let of_the_whole = names_of_an_entity(&lines, None, (None, &scene.whole));
    let of_entities = scene.entities.iter().flat_map(|(id, written)| {
        names_of_an_entity(&lines, Some(id), (written.from.as_ref(), &written.parts))
    });

    Read {
        names: of_the_whole
            .into_iter()
            .chain(of_entities)
            .chain(may_name(&lines))
            .collect(),
        keys: scene
            .entities
            .iter()
            .flat_map(|(id, written)| keys_of(&lines, id, written))
            .collect(),
        marked: scene
            .entities
            .iter()
            .filter_map(|(id, written)| marked_words(&lines, id, written))
            .collect(),
        groups: scene
            .entities
            .iter()
            .flat_map(|entity| groups_of(&lines, registry, entity))
            .collect(),
        scene: Some(Arc::new(scene)),
        ..read
    }
}

fn written(text: &str, is: Is, read: Result<Vec<String>, laurus_scene::Error>) -> Read {
    let lines = Lines::of(text);

    match read {
        Ok(files) => Read {
            names: files
                .into_iter()
                .map(|file| Naming::at(lines.naming(&[], &file), Names::AFile(file)))
                .chain(may_name(&lines))
                .collect(),
            ..Read::of(is)
        },

        Err(source) => Read {
            names: may_name(&lines),
            wrong: vec![(line_of(&source, &lines), Unread::Written { source })],
            ..Read::of(is)
        },
    }
}

fn a_material(text: &str) -> Read {
    match MaterialFile::read(text) {
        Ok(material) => {
            let files = material.files().collect();

            Read {
                material: Some(material),
                ..written(text, Is::Written, Ok(files))
            }
        }

        Err(source) => written(text, Is::Written, Err(source)),
    }
}

fn a_story(text: &str) -> Read {
    let lines = Lines::of(text);
    let story = match StoryFile::read(text) {
        Ok(story) => story,
        Err(source) => return written(text, Is::Written, Err(source)),
    };
    let read = written(text, Is::Written, Ok(story.files().into_iter().collect()));

    let line_of_a_node = |node: &Id| lines.of_a_key(&[NODES, node.as_str()]);

    let faults = story.faults().into_iter().map(|fault| {
        let line = fault.node().and_then(line_of_a_node);

        (line, Unread::Story { fault })
    });
    let conditions = story.nodes.iter().flat_map(|(id, node)| {
        node.does.conditions().into_iter().filter_map(|when| {
            let source = Condition::read(when).err()?;
            let line = lines
                .naming(&[NODES, id.as_str()], when)
                .or_else(|| line_of_a_node(id));

            Some((
                line,
                Unread::Condition {
                    when: when.to_owned(),
                    source: Box::new(source),
                },
            ))
        })
    });
    let keys = story.nodes.iter().flat_map(|(id, node)| {
        node.does.keys().into_iter().map(|key| Key {
            key: key.to_owned(),
            line: lines.naming(&[NODES, id.as_str()], key),
            entity: id.clone(),
        })
    });

    Read {
        wrong: read
            .wrong
            .into_iter()
            .chain(faults)
            .chain(conditions)
            .collect(),
        keys: keys.collect(),
        names: read.names,
        ..Read::of(Is::Written)
    }
}

fn a_cast(text: &str) -> Read {
    let lines = Lines::of(text);
    let cast = CastFile::read(text);
    let keys = cast
        .iter()
        .flat_map(|cast| {
            cast.keys().map(|(id, key)| Key {
                key: key.to_owned(),
                line: lines.naming(&[PEOPLE, id.as_str()], key),
                entity: id.clone(),
            })
        })
        .collect();
    let groups = cast
        .iter()
        .flat_map(|cast| &cast.people)
        .filter(|(_, person)| !person.group.is_empty() && !GROUPS.contains(&person.group.as_str()))
        .map(|(id, person)| GroupNamed {
            field: GROUP.to_owned(),
            name: person.group.clone(),
            comes: WhatComesOfIt::CountsAs(A_SPEAKERS_GROUP),
            line: lines.naming(&[PEOPLE, id.as_str()], &person.group),
            entity: id.clone(),
        })
        .collect();

    Read {
        keys,
        groups,
        ..written(
            text,
            Is::Written,
            cast.map(|cast| cast.portraits().into_iter().collect()),
        )
    }
}

fn words(text: &str) -> Read {
    let lines = Lines::of(text);

    let wrong = match Vocabulary::read(text) {
        Ok(vocabulary) => vocabulary
            .faults()
            .iter()
            .map(|fault| {
                let path: Vec<&str> = fault.key.split('.').collect();
                let line = lines.of_a_key(&path);

                (
                    line,
                    Unread::Word {
                        fault: fault.clone(),
                    },
                )
            })
            .collect(),

        Err(source) => {
            let line = match &source {
                laurus_interface::Error::NotWords { source } => line_of(source, &lines),
                laurus_interface::Error::NoCatalogue { line, .. } => Some(*line),
                laurus_interface::Error::TooManyKeys { .. }
                | laurus_interface::Error::NotWrittenInto { .. }
                | laurus_interface::Error::NoRoomFor { .. }
                | laurus_interface::Error::NoPlaceForAKey { .. } => None,
            };

            vec![(line, Unread::Words { source })]
        }
    };

    Read {
        wrong,
        ..Read::of(Is::Said)
    }
}

fn a_manifest(text: &str, is_of_the_whole: bool) -> Read {
    let files = Manifest::read(text).map(|manifest| {
        let listed = manifest.files.keys().filter(|_| is_of_the_whole);

        manifest
            .picture
            .iter()
            .chain(&manifest.values)
            .map(String::as_str)
            .chain(manifest.licence_texts())
            .map(str::to_owned)
            .chain(listed.cloned())
            .collect()
    });

    match written(text, Is::Said, files) {
        Read { wrong, .. }
            if matches!(
                wrong.first(),
                Some((
                    _,
                    Unread::Written {
                        source: laurus_scene::Error::NotOfItsKind { .. }
                    }
                ))
            ) =>
        {
            Read::of(Is::Unknown)
        }

        read => Read {
            names: read
                .names
                .into_iter()
                .filter(|naming| matches!(naming.names, Names::AFile(_)))
                .collect(),
            ..read
        },
    }
}

fn a_project(text: &str) -> Read {
    let files = Project::read(text).map(|project| {
        [
            project.opens,
            project.icon,
            project.waiting,
            project.values,
            project.subtitle_font,
        ]
        .into_iter()
        .flatten()
        .chain(project.fonts.into_values())
        .collect()
    });

    written(text, Is::Said, files)
}

fn rules_of_what_is_brought(text: &str) -> Read {
    let read = Read::of(Is::Said);

    match Rules::read(text) {
        Ok(_) => read,

        Err(source) => {
            let line = match &source {
                laurus_asset::Error::NotRules { source } => {
                    source.span().map(|span| Lines::of(text).at(span.start))
                }

                _ => None,
            };

            Read {
                wrong: vec![(line, Unread::Asset { source })],
                ..read
            }
        }
    }
}

fn authored(path: &Path, text: &str, (registry, within): (&Registry, &Path)) -> Read {
    if path == within.join(FILE) {
        a_project(text)
    } else if path.file_name().is_some_and(|name| name == MANIFEST) {
        a_manifest(text, path.parent() == Some(within))
    } else if path.file_name().is_some_and(|name| name == BROUGHT) {
        rules_of_what_is_brought(text)
    } else if is_a_table_of_words(path) {
        words(text)
    } else if name_of_a_made_clip(path).is_some() {
        written(
            text,
            Is::Written,
            MadeClip::read(text).map(|clip| {
                clip.taken()
                    .map(|taken| taken.file.clone())
                    .filter(|file| !file.is_empty())
                    .into_iter()
                    .collect()
            }),
        )
    } else if MaterialFile::is_one(text) {
        a_material(text)
    } else if EffectFile::is_one(text) {
        written(
            text,
            Is::Written,
            EffectFile::read(text).map(|effect| effect.files().collect()),
        )
    } else if StoryFile::is_one(text) {
        a_story(text)
    } else if CastFile::is_one(text) {
        a_cast(text)
    } else if SharedFile::is_one(text) {
        written(
            text,
            Is::Written,
            SharedFile::read(text).map(|_| Vec::new()),
        )
    } else if Scene::is_one(text) {
        a_scene(text, registry)
    } else {
        Read::of(Is::Unknown)
    }
}

fn a_script(text: &str) -> Read {
    let names = named_in_a_script(text)
        .into_iter()
        .map(|named| {
            let line = Some(named.line);

            match named.how {
                InScript::ToBeThere => Naming::at(line, Names::AFile(named.text)),
                InScript::AsAnyText => Naming::at(line, Names::Maybe(named.text)),
            }
        })
        .collect();
    let wrong = faults_of(text)
        .into_iter()
        .map(|fault| (Some(fault.at.line), Unread::Script { fault: fault.wrong }))
        .collect();

    Read {
        names,
        wrong,
        tables: tables_named_in(text),
        entities: entities_in_a_script(text),
        ..Read::of(Is::Written)
    }
}

fn code(name: &str, text: &str) -> Read {
    let read = Read::of(Is::Written);

    let brought = match brought_in_by(Path::new(name), text) {
        Ok(brought) => brought,
        Err(source) => return read.but(Unread::Code { source }),
    };

    let names = brought
        .into_iter()
        .map(
            |BroughtIn {
                 named,
                 line,
                 may_be,
                 ..
             }| {
                let may_be = may_be
                    .into_iter()
                    .filter_map(|path| path.to_str().map(str::to_owned))
                    .collect();

                Naming::at(
                    usize::try_from(line).ok(),
                    Names::OneOf {
                        said: named,
                        may_be,
                    },
                )
            },
        )
        .collect();

    Read { names, ..read }
}

fn a_model(path: &Path) -> Read {
    match links_of(path) {
        Ok(links) => Read {
            names: links
                .into_iter()
                .map(|link| Naming::at(None, Names::Linked(link)))
                .collect(),
            ..Read::of(Is::Model)
        },

        Err(source) => Read::of(Is::Model).but(Unread::Asset { source }),
    }
}

fn a_sound(path: &Path) -> Read {
    let extension = path.extension().and_then(|extension| extension.to_str());
    let read = Read::of(Is::Sound);

    match recorded_at(path) {
        Ok(source) => match rate_recorded_at(source, extension) {
            Ok(rate) => Read {
                recorded_at: rate,
                ..read
            },

            Err(source) => read.but(Unread::Sound { source }),
        },

        Err(source) => read.but(Unread::File { source }),
    }
}

fn a_picture(path: &Path) -> Read {
    let mut beginning = Vec::new();
    let read = Read::of(Is::Picture);

    match File::open(path).and_then(|file| file.take(BYTES_THAT_TELL).read_to_end(&mut beginning)) {
        Ok(_) if begins_as_a_picture(&beginning) => read,
        Ok(_) => read.but(Unread::NoPicture),
        Err(source) => read.but(Unread::File { source }),
    }
}

fn a_file_of_aseprite(path: &Path) -> Read {
    let read = Read::of(Is::Picture);

    match film_at(path) {
        Ok(_) => read,
        Err(source) => read.but(Unread::Asset { source }),
    }
}

fn or_why_not<T>(read: laurus_asset::Result<T>) -> Read {
    match read {
        Ok(_) => Read::of(Is::Other),
        Err(source) => Read::of(Is::Other).but(Unread::Asset { source }),
    }
}

pub fn is_a_table_at(path: &Path, registry: &Registry, within: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == "toml")
        && read("", path, (registry, within)).is == Is::Unknown
}

pub fn read(name: &str, path: &Path, around: (&Registry, &Path)) -> Read {
    let of_a_text = |reads: &dyn Fn(&str) -> Read| match text_of(path) {
        Ok(text) => reads(&text),
        Err(why) => Read::of(Is::Written).but(why),
    };
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    match extension.as_str() {
        _ if is_named_as_a_model(path) => a_model(path),
        "toml" => of_a_text(&|text| authored(path, text, around)),
        "rhai" => of_a_text(&a_script),
        "slang" => of_a_text(&|text| code(name, text)),
        "ogg" | "opus" | "wav" | "flac" | "mp3" => a_sound(path),
        "png" | "jpg" | "jpeg" | "webp" | "ktx2" | "dds" => a_picture(path),
        "aseprite" | "ase" => a_file_of_aseprite(path),
        "cube" => or_why_not(grading_table(path)),
        "ies" => or_why_not(photometry_of(path)),
        "exr" | "hdr" | "webm" | "mkv" | "ttf" | "otf" | "vtt" => Read::of(Is::Other),
        _ => Read::of(Is::Unknown),
    }
}
