use std::{
    cell::{OnceCell, RefCell},
    collections::{BTreeMap, BTreeSet, HashMap},
    path::{self, Path, PathBuf},
    sync::Arc,
};

use bevy_ecs::world::World;
use laurus_asset::{Library, clips_of, files, rig_once_cooked};
use laurus_interface::Sees;
use laurus_scene::{Amiss, Id, Keyed, Keys, Kind, Known, Parts, Scene, Written};
use parking_lot::Mutex;
use rayon::prelude::*;
use toml::{Table, Value};

use super::{
    Over,
    finding::Finding,
    hung::{Hung, is_a_written_figure},
};
use crate::{
    gathered::named_within, meanings::colour_named, models::made::FilesOfClips,
    prefabs::PrefabFiles, roots::Roots,
};

const HIGHEST: usize = 256;
const MODEL: &str = "model";
const FILE: &str = "file";
const FIGURE: &str = "figure";
const SHOWS: &str = "shows";
const MOTION: &str = "motion";
const CLIPS_OF: &str = "clips_of";
const ACT: &str = "act";
const OF: &str = "of";
const LANE: &str = "lane";
const SETS: &str = "sets";
const KEYS: &str = "keys";
const CLIP: &str = "clip";
const KNOWN_AS: &str = "known_as";
const NAMES: &str = "names";
const MEANS: &str = "means";
const NAME: &str = "name";
const MIND: &str = "mind";
const WATCHES_ALL: &str = "watches_all";
const BETWEEN_CLIPS: char = ',';
const NAME_A_CLIP: [(&str, &str); 11] = [
    (MOTION, CLIP),
    (MOTION, "next"),
    ("over", "from"),
    ("gait", CLIP),
    ("repertoire", "clips"),
    ("state", "plays"),
    (ACT, CLIP),
    ("mark", CLIP),
    ("landing", CLIP),
    ("ragdoll", "rises_with"),
    ("intent", "plays"),
];
const NAME_WHAT_IS_PLAYED_AS_A_CLIP: [(&str, &str); 4] = [
    ("space", "name"),
    ("repertoire", "name"),
    ("state", OF),
    ("gait", OF),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NamedPart<'a> {
    Joint(&'a str),
    Piece(&'a str),
}

#[derive(Clone, Copy)]
enum Whose {
    ItselfOrAbove,
    Above,
    AboveTheCloth,
}

const NAME_A_JOINT: [(&str, &str, Whose); 14] = [
    ("motion", "carries", Whose::ItselfOrAbove),
    ("repertoire", "feet", Whose::ItselfOrAbove),
    ("repertoire", "root", Whose::ItselfOrAbove),
    ("over", "joint", Whose::Above),
    ("gaze", "joint", Whose::Above),
    ("gaze", "along", Whose::Above),
    ("reach", "joint", Whose::Above),
    ("foot", "joint", Whose::Above),
    ("foot", "hips", Whose::Above),
    ("swing", "joint", Whose::Above),
    ("swing", "to", Whose::Above),
    ("landing", "joint", Whose::Above),
    ("grip", "joint", Whose::Above),
    ("pin", "joint", Whose::AboveTheCloth),
];
const NAME_A_BONE: (&str, &str, Whose) = ("bone", "joint", Whose::Above);
const NAME_SEVERAL_JOINTS: [(&str, &str); 2] = [("gaze", "along"), ("repertoire", "feet")];

impl NamedPart<'_> {
    pub fn is_named_by(self, (part, field): (&str, &str), held: &str) -> bool {
        self.called_anew((part, field), held, "")
            .is_some_and(|anew| anew != held)
    }

    pub fn called_anew(
        self,
        (part, field): (&str, &str),
        held: &str,
        anew: &str,
    ) -> Option<String> {
        match self {
            Self::Joint(joint) if NAME_SEVERAL_JOINTS.contains(&(part, field)) => Some(
                held.split(BETWEEN_CLIPS)
                    .map(|one| {
                        if one.trim() == joint {
                            one.replacen(joint, anew, 1)
                        } else {
                            one.to_owned()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(&BETWEEN_CLIPS.to_string()),
            ),

            Self::Joint(joint) => (held == joint).then(|| anew.to_owned()),

            Self::Piece(piece) => Some(
                held.split('\n')
                    .map(|line| match line.split_once(':') {
                        Some((of, picture)) if of.trim() == piece => {
                            format!("{}:{picture}", of.replacen(piece, anew, 1))
                        }

                        _ => line.to_owned(),
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Said {
    pub file: String,
    pub entity: Option<Id>,
    pub part: String,
    pub field: String,
    pub is: String,
}

#[derive(Default)]
struct OfOne {
    told: Vec<Told>,
    changes_nothing: Vec<(String, Id)>,
    uncooked: BTreeSet<String>,
    entities: EntitiesSeen,
}

#[derive(Default)]
pub struct EntitiesSeen {
    pub called: BTreeSet<String>,
    pub are_all_known: bool,
}

pub struct OfScenes {
    pub lacking: Vec<(Said, Finding)>,
    pub uncooked: BTreeSet<String>,
    pub entities: EntitiesSeen,
}

#[derive(Clone, Debug)]
pub struct Told {
    pub said: Said,
    pub is: Option<Finding>,
}

#[derive(Clone)]
pub enum CameWith {
    Clips(Arc<BTreeSet<String>>),
    NotCookedYet,
    Unreadable,
}

pub enum KnownClips {
    Every(BTreeSet<String>),
    NotCookedYet,
    Unreadable,
}

pub struct ClipsOfModels<'a> {
    library: &'a Library,
    known: Mutex<HashMap<PathBuf, CameWith>>,
}

struct Around<'a> {
    over: &'a Over<'a>,
    prefabs: &'a PrefabFiles,
    roots: &'a Roots,
    clips: &'a ClipsOfModels<'a>,
    scene: &'a Scene,
    played_by_name: BTreeSet<&'a str>,
    uncooked: RefCell<BTreeSet<String>>,
    spawned: OnceCell<Option<World>>,
}

fn text<'a>(parts: &'a Parts, (part, field): (&str, &str)) -> Option<&'a str> {
    parts
        .get(part)?
        .get(field)?
        .as_str()
        .filter(|held| !held.is_empty())
}

impl<'a> ClipsOfModels<'a> {
    pub fn of_the_library(library: &'a Library) -> Self {
        Self {
            library,
            known: Mutex::default(),
        }
    }

    pub fn that_came_with(&self, path: &Path) -> CameWith {
        if let Some(known) = self.known.lock().get(path) {
            return known.clone();
        }

        let came_with = match clips_of(path) {
            Ok(Some(clips)) => CameWith::Clips(Arc::new(BTreeSet::from_iter(clips))),
            Ok(None) => self.of_the_cooked(path),
            Err(_) => CameWith::Unreadable,
        };

        self.known.lock().insert(path.to_owned(), came_with.clone());
        came_with
    }

    fn of_the_cooked(&self, path: &Path) -> CameWith {
        match rig_once_cooked(path, self.library) {
            Ok(Some(rig)) => CameWith::Clips(Arc::new(
                rig.clips.iter().map(|clip| clip.name.clone()).collect(),
            )),
            Ok(None) => CameWith::NotCookedYet,
            Err(_) => CameWith::Unreadable,
        }
    }

    fn of(&self, model: &str, roots: &Roots) -> KnownClips {
        let Ok(path) = roots.found(model) else {
            return KnownClips::Unreadable;
        };

        match self.that_came_with(&path) {
            CameWith::Clips(came_with_it) => {
                let made = FilesOfClips::beside(model, roots).files.into_keys();

                KnownClips::Every(came_with_it.iter().cloned().chain(made).collect())
            }

            CameWith::NotCookedYet => KnownClips::NotCookedYet,
            CameWith::Unreadable => KnownClips::Unreadable,
        }
    }
}

impl<'a> Around<'a> {
    fn written_in(&self, path: &Path, said: (&Id, &str, &str)) -> Option<(String, Id)> {
        let (id, part, field) = said;
        let mut file = named_within(self.over.folder, path)?;
        let mut within = id.clone();
        let mut scene = Arc::clone(self.over.scenes.get(&file)?);

        for _ in 0..HIGHEST {
            let says_it = scene
                .entities
                .get(&within)
                .and_then(|written| written.parts.get(part))
                .is_some_and(|table| table.contains_key(field));

            if says_it {
                return Some((file, within));
            }

            let (outer, from) = within.around().find_map(|outer| {
                Some((outer.clone(), scene.entities.get(&outer)?.from.clone()?))
            })?;
            let inner = within.as_said_in(&outer)?;

            file = named_within(self.over.folder, &self.roots.found(&from).ok()?)?;
            scene = self.prefabs.as_written(&from, self.over.registry).ok()?;
            within = inner;
        }

        None
    }

    fn found(&self, asking: Option<&Id>, named: &str) -> Option<Id> {
        Id::new(named)?
            .may_mean_to(asking)
            .find(|id| self.scene.entities.contains_key(id) || self.scene.strays.contains_key(id))
    }

    fn says_no_colour(&self, asking: Option<&Id>, found: &Id, named: &str) -> bool {
        let spawned = self.spawned.get_or_init(|| {
            let mut world = World::new();

            world.init_resource::<Known>();
            self.scene
                .spawned(&mut world, self.over.registry)
                .ok()
                .map(|()| world)
        });

        self.scene.entities.contains_key(found)
            && spawned
                .as_ref()
                .is_some_and(|world| colour_named(world, asking, named, Sees::default()).is_none())
    }

    fn figure_at_or_above(&self, id: &Id) -> Option<&'a Written> {
        let mut at = id.clone();

        for _ in 0..HIGHEST {
            let written = self.scene.entities.get(&at)?;

            if text(&written.parts, (MODEL, FILE)).is_some() {
                return Some(written);
            }

            at = written.parent.clone()?;
        }

        None
    }

    fn not_cooked_yet(&self, model: &str) {
        let named = self
            .roots
            .found(model)
            .ok()
            .and_then(|path| named_within(self.over.folder, &path))
            .unwrap_or_else(|| model.to_owned());

        self.uncooked.borrow_mut().insert(named);
    }

    fn clips_known_to(&self, id: &Id) -> Option<(&str, BTreeSet<String>, Vec<&str>)> {
        let figure = self.figure_at_or_above(id)?;
        let model = text(&figure.parts, (MODEL, FILE))?;
        let other = text(&figure.parts, (MOTION, CLIPS_OF));
        let mut clips = BTreeSet::new();
        let mut uncooked = Vec::new();

        for model in [Some(model), other].into_iter().flatten() {
            match self.clips.of(model, self.roots) {
                KnownClips::Every(known) => clips.extend(known),
                KnownClips::NotCookedYet => uncooked.push(model),
                KnownClips::Unreadable => return None,
            }
        }

        Some((model, clips, uncooked))
    }

    fn entities_named(
        &self,
        asking: Option<&Id>,
        parts: &'a Parts,
    ) -> impl Iterator<Item = (&'a str, &'a str, &'a str, Option<Finding>)> {
        let of_a_part = |(name, table): (&'a String, &'a Table)| {
            let part = self.over.registry.part(name)?;

            Some(
                part.fields
                    .iter()
                    .filter(|field| matches!(field.kind, Kind::Entity | Kind::Entities))
                    .filter_map(move |field| Some((field.name, table.get(field.name)?.as_str()?)))
                    .flat_map(move |(field, held)| {
                        held.lines()
                            .map(str::trim)
                            .filter(|named| !named.is_empty())
                            .map(move |named| (name.as_str(), field, named))
                    }),
            )
        };

        parts
            .iter()
            .filter_map(of_a_part)
            .flatten()
            .map(move |(part, field, named)| {
                let said_in = || format!("{part}.{field}");
                let lacks = match self.found(asking, named) {
                    None => Some(Finding::NoSuchEntity {
                        field: said_in(),
                        id: named.to_owned(),
                    }),

                    Some(found) => (field == MEANS && self.says_no_colour(asking, &found, named))
                        .then(|| Finding::NoColourToMean {
                            field: said_in(),
                            id: named.to_owned(),
                        }),
                };

                (part, field, named, lacks)
            })
    }

    fn names_watched(
        &self,
        parts: &'a Parts,
    ) -> Option<(&'static str, &'static str, &'a str, Option<Finding>)> {
        let name = text(parts, (MIND, WATCHES_ALL))?;

        let is_known = self.scene.entities.values().any(|written| {
            written
                .parts
                .get(KNOWN_AS)
                .and_then(|known| known.get(NAMES))
                .and_then(Value::as_array)
                .is_some_and(|names| names.iter().any(|known| known.as_str() == Some(name)))
        });
        let lacks = (!is_known).then(|| Finding::NoneKnownAs {
            name: name.to_owned(),
        });

        Some((MIND, WATCHES_ALL, name, lacks))
    }

    fn clips_named(
        &self,
        id: &Id,
        parts: &'a Parts,
    ) -> Vec<(&'static str, &'static str, &'a str, Option<Finding>)> {
        NAME_A_CLIP
            .into_iter()
            .filter_map(|(part, field)| Some((part, field, text(parts, (part, field))?)))
            .filter_map(|(part, field, held)| {
                let plays = if part == ACT {
                    self.found(Some(id), text(parts, (ACT, OF))?)?
                } else {
                    id.clone()
                };
                let (model, clips, uncooked) = self.clips_known_to(&plays)?;

                let not_found = held
                    .split(BETWEEN_CLIPS)
                    .map(str::trim)
                    .filter(|clip| !clip.is_empty() && !clips.contains(held))
                    .find(|clip| !clips.contains(*clip) && !self.played_by_name.contains(clip));
                let lacks = match not_found {
                    Some(_) if !uncooked.is_empty() => {
                        for model in uncooked {
                            self.not_cooked_yet(model);
                        }

                        None
                    }

                    not_found => not_found.map(|clip| Finding::NoSuchClip {
                        clip: clip.to_owned(),
                        model: model.to_owned(),
                    }),
                };

                Some((part, field, held, lacks))
            })
            .collect()
    }

    fn pieces_shown(
        &self,
        parts: &'a Parts,
    ) -> Vec<(&'static str, &'static str, &'a str, Option<Finding>)> {
        let of_a_figure = || {
            let model = text(parts, (MODEL, FILE))?;
            let path = self.roots.found(model).ok()?;
            let is_known = is_a_written_figure(&path) || files::pack_around(&path).is_some();

            let hung = is_known.then(|| Hung::of(&path, self.clips.library))??;
            let shows = text(parts, (FIGURE, SHOWS))?;

            let told = shows
                .lines()
                .filter_map(|line| Some((line, line.split_once(':')?)))
                .map(|(line, (piece, picture))| {
                    let lacks = hung.lacks_of_a_piece((piece.trim(), Some(picture.trim())), model);

                    (FIGURE, SHOWS, line, lacks)
                })
                .collect();

            Some(told)
        };

        of_a_figure().unwrap_or_default()
    }

    fn naming_the_clip(&self, path: &Path, (clip_file, clip): (&Path, &str)) -> Vec<(Said, bool)> {
        let lies_at = |path: &Path| path::absolute(path).ok();
        let wanted = lies_at(clip_file);
        let is_on_disk = files::is_file(clip_file);
        let mut holds_it = HashMap::<String, bool>::new();

        let mut takes_it_from = |model: &str| {
            *holds_it.entry(model.to_owned()).or_insert_with(|| {
                let beside = FilesOfClips::beside(model, self.roots);

                match beside.files.get(clip) {
                    Some(held) => lies_at(held) == wanted,

                    None if !is_on_disk => clip_file.file_name().is_some_and(|name| {
                        beside
                            .folders
                            .iter()
                            .any(|folder| lies_at(&folder.join(name)) == wanted)
                    }),

                    None => false,
                }
            })
        };

        if self.played_by_name.contains(clip) {
            return Vec::new();
        }

        self.scene
            .entities
            .iter()
            .flat_map(|(id, written)| {
                self.sayings_of_a_clip(id, &written.parts, clip)
                    .into_iter()
                    .map(move |saying| (id, saying))
            })
            .filter_map(|(id, (part, field, held, plays))| {
                let figure = self.figure_at_or_above(&plays)?;

                let models = [
                    text(&figure.parts, (MODEL, FILE)),
                    text(&figure.parts, (MOTION, CLIPS_OF)),
                ];

                let is_this_one = models.into_iter().flatten().any(&mut takes_it_from);
                let is_another = !is_this_one
                    && self
                        .clips_known_to(&plays)
                        .is_some_and(|(_, clips, _)| clips.contains(clip));

                if !is_this_one && !is_another {
                    return None;
                }

                let (file, entity) = self.written_in(path, (id, part, field))?;

                let said = Said {
                    file,
                    entity: Some(entity),
                    part: part.to_owned(),
                    field: field.to_owned(),
                    is: held.to_owned(),
                };

                Some((said, is_this_one))
            })
            .collect()
    }

    fn sayings_of_a_clip(
        &self,
        id: &Id,
        parts: &'a Parts,
        clip: &str,
    ) -> Vec<(&'a str, &'a str, &'a str, Id)> {
        let names_it =
            |held: &str| held == clip || held.split(BETWEEN_CLIPS).any(|one| one.trim() == clip);
        let played_by = |part: &str, on: &Id| {
            if part == ACT {
                let parts = &self.scene.entities.get(on)?.parts;

                self.found(Some(on), text(parts, (ACT, OF))?)
            } else {
                Some(on.clone())
            }
        };

        let of_fields = NAME_A_CLIP.into_iter().filter_map(|(part, field)| {
            let held = text(parts, (part, field)).filter(|held| names_it(held))?;

            Some((part, field, held, played_by(part, id)?))
        });
        let of_a_lane = || {
            let (part, field) = text(parts, (LANE, SETS))?.split_once('.')?;

            if !NAME_A_CLIP.contains(&(part, field)) {
                return None;
            }

            let held = text(parts, (LANE, KEYS))?;
            let is_keyed = Keys::read(held)
                .ok()?
                .iter()
                .any(|key| matches!(&key.is, Keyed::Text(said) if names_it(said)));

            if !is_keyed {
                return None;
            }

            let on = self.found(Some(id), text(parts, (LANE, OF))?)?;

            Some((LANE, KEYS, held, played_by(part, &on)?))
        };

        of_fields.chain(of_a_lane()).collect()
    }

    fn naming_the_part(
        &self,
        path: &Path,
        (figure_file, named): (&Path, NamedPart<'_>),
    ) -> Vec<Said> {
        let lies_at = |path: &Path| path::absolute(path).ok();
        let wanted = lies_at(figure_file);

        let fields: Vec<(&str, &str, Whose)> = match named {
            NamedPart::Joint(_) => NAME_A_JOINT.into_iter().chain([NAME_A_BONE]).collect(),
            NamedPart::Piece(_) => vec![(FIGURE, SHOWS, Whose::ItselfOrAbove)],
        };
        self.scene
            .entities
            .iter()
            .flat_map(|(id, written)| {
                fields.iter().filter_map(move |&(part, field, whose)| {
                    let held = text(&written.parts, (part, field))?;

                    Some((id, written, (part, field, whose), held))
                })
            })
            .filter(|(_, _, (part, field, _), held)| named.is_named_by((part, field), held))
            .filter_map(|(id, written, (part, field, whose), held)| {
                let from = match whose {
                    Whose::ItselfOrAbove => id.clone(),
                    Whose::Above => written.parent.clone()?,
                    Whose::AboveTheCloth => self
                        .scene
                        .entities
                        .get(written.parent.as_ref()?)?
                        .parent
                        .clone()?,
                };
                let figure = self.figure_at_or_above(&from)?;
                let model = text(&figure.parts, (MODEL, FILE))?;

                if lies_at(&self.roots.found(model).ok()?) != wanted {
                    return None;
                }

                let (file, entity) = self.written_in(path, (id, part, field))?;

                Some(Said {
                    file,
                    entity: Some(entity),
                    part: part.to_owned(),
                    field: field.to_owned(),
                    is: held.to_owned(),
                })
            })
            .collect()
    }

    fn told(&self, path: &Path) -> Vec<Told> {
        let of_the_whole =
            self.entities_named(None, &self.scene.whole)
                .filter_map(|(part, field, named, is)| {
                    Some(Told {
                        said: Said {
                            file: named_within(self.over.folder, path)?,
                            entity: None,
                            part: part.to_owned(),
                            field: field.to_owned(),
                            is: named.to_owned(),
                        },
                        is,
                    })
                });
        let of_entities = self.scene.entities.iter().flat_map(|(id, written)| {
            self.entities_named(Some(id), &written.parts)
                .chain(self.clips_named(id, &written.parts))
                .chain(self.pieces_shown(&written.parts))
                .chain(self.names_watched(&written.parts))
                .filter_map(|(part, field, named, is)| {
                    let (file, entity) = self.written_in(path, (id, part, field))?;

                    Some(Told {
                        said: Said {
                            file,
                            entity: Some(entity),
                            part: part.to_owned(),
                            field: field.to_owned(),
                            is: named.to_owned(),
                        },
                        is,
                    })
                })
                .collect::<Vec<_>>()
        });

        of_the_whole.chain(of_entities).collect()
    }
}

fn called_in<'a>(scene: &'a Scene) -> impl Iterator<Item = String> + 'a {
    let ids = scene
        .entities
        .keys()
        .chain(scene.strays.keys())
        .map(|id| id.as_str().to_owned());
    let names = scene.entities.values().flat_map(|written| {
        written
            .parts
            .iter()
            .flat_map(|(part, table)| {
                let known_as = (part == KNOWN_AS)
                    .then(|| table.get(NAMES).and_then(Value::as_array))
                    .flatten();
                let named = table.get(NAME).and_then(Value::as_str);

                known_as
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .chain(named)
            })
            .map(str::to_owned)
    });

    ids.chain(names)
}

fn played_by_name(scene: &Scene) -> BTreeSet<&str> {
    scene
        .entities
        .values()
        .flat_map(|written| {
            NAME_WHAT_IS_PLAYED_AS_A_CLIP
                .into_iter()
                .filter_map(|named| text(&written.parts, named))
        })
        .collect()
}

pub fn naming_the_part_in(
    over: &Over<'_>,
    (path, laid_out): (&Path, &Scene),
    clips: &ClipsOfModels<'_>,
    part: (&Path, NamedPart<'_>),
) -> Vec<Said> {
    let roots = Roots::of(path, over.opened, over.sources);
    let prefabs = PrefabFiles::within(roots.clone());

    let around = Around {
        over,
        prefabs: &prefabs,
        roots: &roots,
        clips,
        played_by_name: BTreeSet::new(),
        scene: laid_out,
        uncooked: RefCell::default(),
        spawned: OnceCell::new(),
    };

    around.naming_the_part(path, part)
}

pub fn naming_the_clip_in(
    over: &Over<'_>,
    (path, laid_out): (&Path, &Scene),
    clips: &ClipsOfModels<'_>,
    clip: (&Path, &str),
) -> Vec<(Said, bool)> {
    let roots = Roots::of(path, over.opened, over.sources);
    let prefabs = PrefabFiles::within(roots.clone());

    let around = Around {
        over,
        prefabs: &prefabs,
        roots: &roots,
        clips,
        played_by_name: played_by_name(laid_out),
        scene: laid_out,
        uncooked: RefCell::default(),
        spawned: OnceCell::new(),
    };

    around.naming_the_clip(path, clip)
}

fn told_of_one(over: &Over<'_>, path: &Path, scene: &Scene, clips: &ClipsOfModels<'_>) -> OfOne {
    let roots = Roots::of(path, over.opened, over.sources);
    let mut prefabs = PrefabFiles::within(roots.clone());

    let Ok(unfolded) = prefabs.laid_out(path, over.registry) else {
        return OfOne::default();
    };

    let around = Around {
        over,
        prefabs: &prefabs,
        roots: &roots,
        clips,
        played_by_name: played_by_name(&unfolded.scene),
        scene: &unfolded.scene,
        uncooked: RefCell::default(),
        spawned: OnceCell::new(),
    };
    let changes_nothing = unfolded
        .amiss
        .iter()
        .filter_map(|amiss| match amiss {
            Amiss::NoLongerThere { id } if scene.entities.contains_key(id) => {
                Some((named_within(over.folder, path)?, id.clone()))
            }

            _ => None,
        })
        .collect();

    let told = around.told(path);
    let entities = EntitiesSeen {
        called: called_in(&unfolded.scene).chain(called_in(scene)).collect(),
        are_all_known: true,
    };

    OfOne {
        told,
        changes_nothing,
        uncooked: around.uncooked.take(),
        entities,
    }
}

pub fn what_scenes_lack(
    over: &Over<'_>,
    are_brought_in_by_scripts: &BTreeSet<String>,
    clips: &ClipsOfModels<'_>,
) -> OfScenes {
    let told: Vec<OfOne> = over
        .scenes
        .par_iter()
        .map(|(file, scene)| told_of_one(over, &over.folder.join(file), scene, clips))
        .collect();
    let mut uncooked = BTreeSet::new();
    let mut entities = EntitiesSeen {
        called: BTreeSet::new(),
        are_all_known: true,
    };

    let mut held_somewhere = BTreeSet::new();
    let mut lacking = BTreeMap::new();
    let mut found = Vec::new();

    for OfOne {
        told,
        changes_nothing,
        uncooked: not_cooked,
        entities: seen,
    } in told
    {
        uncooked.extend(not_cooked);
        entities.called.extend(seen.called);
        entities.are_all_known &= seen.are_all_known;

        for Told { said, is } in told {
            match is {
                None => {
                    held_somewhere.insert(said);
                }

                Some(is) => {
                    lacking.entry(said).or_insert(is);
                }
            }
        }

        found.extend(changes_nothing.into_iter().map(|(file, id)| {
            let said = Said {
                file,
                entity: Some(id.clone()),
                part: String::new(),
                field: String::new(),
                is: id.to_string(),
            };

            (said, Finding::ChangesNothing { id })
        }));
    }

    let of_what_is_whole = lacking.into_iter().filter(|(said, _)| {
        !held_somewhere.contains(said) && !are_brought_in_by_scripts.contains(&said.file)
    });

    found.extend(of_what_is_whole);

    OfScenes {
        lacking: found,
        uncooked,
        entities,
    }
}
