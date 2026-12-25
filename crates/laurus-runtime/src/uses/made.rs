use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

use laurus_asset::files;
use laurus_core::is_named_as_a_model;
use laurus_scene::{Keyed, MadeClip, Swapped, folder_of_the_clips_of, name_of_a_made_clip};

use super::{
    Finding, Found, Is, Looking, Reads, Sorted, Where, folder_above,
    hung::Hung,
    lines::Lines,
    placed::{CameWith, ClipsOfModels},
};
use crate::gathered::named_within;

const FROM: &str = "from";
const CLIP: &str = "clip";
const JOINTS: &str = "joints";
const PIECES: &str = "pieces";
const SHAPES: &str = "shapes";
const TRAVELS: &str = "travels";
const PAIRS: &str = "pairs";

struct Model {
    named: String,
    path: PathBuf,
}

struct Checked<'a> {
    looking: &'a Looking<'a>,
    clips: &'a ClipsOfModels<'a>,
    hung: BTreeMap<PathBuf, Option<Hung>>,
    found: Vec<Found>,
}

fn models_of_the_clips(
    looking: &Looking<'_>,
    reads: &Reads,
    sorted: &Sorted,
) -> BTreeMap<String, Vec<Model>> {
    let within = reads
        .iter()
        .filter(|(_, read)| read.is == Is::Model)
        .map(|(file, _)| (file.clone(), looking.folder.join(file)));
    let named = sorted
        .models
        .iter()
        .filter(|name| is_named_as_a_model(Path::new(name)))
        .filter_map(|name| {
            let path = looking.found(&looking.folder.join(name), name)?;

            Some((name.clone(), path))
        });

    let mut models: BTreeMap<String, Vec<Model>> = BTreeMap::new();

    for (named, path) in within.chain(named) {
        let of_the_folder = models.entry(folder_of_the_clips_of(&named)).or_default();

        if of_the_folder.iter().all(|model| model.path != path) {
            of_the_folder.push(Model { named, path });
        }
    }

    models
}

impl Checked<'_> {
    fn is_not_cooked(&mut self, model: &Model) {
        let named = named_within(self.looking.folder, &model.path);
        let file = named.as_deref().unwrap_or(&model.named);

        self.found.push(Found {
            at: Where::of(file),
            is: Finding::NotKnownUntilCooked,
        });
    }

    fn lacks_a_clip(&mut self, clip: &str, models: &[Model]) -> Option<String> {
        let mut has_it = false;
        let mut are_all_known = true;

        for model in models {
            match self.clips.that_came_with(&model.path) {
                CameWith::Clips(clips) => has_it |= clips.contains(clip),

                CameWith::NotCookedYet => {
                    are_all_known = false;
                    self.is_not_cooked(model);
                }

                CameWith::Unreadable => are_all_known = false,
            }
        }

        let first = models.first()?;

        (!has_it && are_all_known).then(|| first.named.clone())
    }

    fn hung_in(&mut self, path: &Path) -> Option<Hung> {
        let library = self.looking.library;

        self.hung
            .entry(path.to_owned())
            .or_insert_with(|| Hung::of(path, library))
            .clone()
    }

    fn all_hung_in(&mut self, models: &[Model]) -> Option<Vec<Hung>> {
        let mut all = Vec::new();
        let mut are_all_known = true;

        for model in models {
            match self.hung_in(&model.path) {
                Some(hung) => all.push(hung),

                None => {
                    are_all_known = false;

                    if !matches!(self.clips.that_came_with(&model.path), CameWith::Unreadable) {
                        self.is_not_cooked(model);
                    }
                }
            }
        }

        are_all_known.then_some(all)
    }

    fn clip(&mut self, file: &str, clip: &MadeClip, models: &[Model], lines: &Lines<'_>) {
        if let Some(taken) = clip.taken() {
            let other = if taken.file.is_empty() {
                None
            } else {
                let by = self.looking.folder.join(file);

                let Some(path) = self.looking.found(&by, &taken.file) else {
                    return;
                };

                Some([Model {
                    named: taken.file.clone(),
                    path,
                }])
            };
            let of = other.as_ref().map_or(models, |other| other.as_slice());

            if let Some(model) = self.lacks_a_clip(&taken.clip, of) {
                self.found.push(Found {
                    at: Where {
                        line: lines.of_a_key(&[FROM, CLIP]),
                        ..Where::of(file)
                    },
                    is: Finding::NoSuchClip {
                        clip: taken.clip.clone(),
                        model,
                    },
                });
            }
        }

        self.joints(file, clip, models, lines);
        self.shapes(file, clip, models, lines);
        self.pieces(file, clip, models, lines);
    }

    fn joints(&mut self, file: &str, clip: &MadeClip, models: &[Model], lines: &Lines<'_>) {
        let keyed = clip
            .joints
            .keys()
            .map(|joint| (joint.as_str(), vec![JOINTS, joint.as_str()]));
        let travelling = (!clip.travels.is_empty()).then(|| (clip.travels.as_str(), vec![TRAVELS]));
        let paired = clip.pairs.iter().flat_map(|(left, right)| {
            [left, right].map(|joint| (joint.as_str(), vec![PAIRS, left.as_str()]))
        });

        let named: BTreeMap<&str, Vec<&str>> = keyed.chain(travelling).chain(paired).collect();

        let Some(first) = models.first().filter(|_| !named.is_empty()) else {
            return;
        };

        let Some(hung) = self.all_hung_in(models) else {
            return;
        };

        for (joint, key) in named {
            if !hung.iter().any(|hung| hung.has_a_joint(joint)) {
                self.found.push(Found {
                    at: Where {
                        line: lines.of_a_key(&key),
                        ..Where::of(file)
                    },
                    is: Finding::NoSuchJoint {
                        joint: joint.to_owned(),
                        model: first.named.clone(),
                    },
                });
            }
        }
    }

    fn shapes(&mut self, file: &str, clip: &MadeClip, models: &[Model], lines: &Lines<'_>) {
        let Some(first) = models.first().filter(|_| !clip.shapes.is_empty()) else {
            return;
        };

        let Some(hung) = self.all_hung_in(models) else {
            return;
        };

        for shape in clip.shapes.keys() {
            if !hung.iter().any(|hung| hung.has_a_shape(shape)) {
                self.found.push(Found {
                    at: Where {
                        line: lines.of_a_key(&[SHAPES, shape]),
                        ..Where::of(file)
                    },
                    is: Finding::NoSuchShape {
                        shape: shape.clone(),
                        model: first.named.clone(),
                    },
                });
            }
        }
    }

    fn pieces(&mut self, file: &str, clip: &MadeClip, models: &[Model], lines: &Lines<'_>) {
        let Some(first) = models.first().filter(|_| !clip.pieces.is_empty()) else {
            return;
        };

        let Some(hung) = self.all_hung_in(models) else {
            return;
        };

        for (piece, keyed) in &clip.pieces {
            let shown: BTreeSet<&str> = keyed
                .keys(Swapped::Picture)
                .iter()
                .filter_map(|key| match &key.is {
                    Keyed::Text(picture) => Some(picture.as_ref()),
                    Keyed::Flag(_) | Keyed::Number(_) | Keyed::Three(_) => None,
                })
                .collect();

            let lacking: BTreeMap<String, Finding> = [None]
                .into_iter()
                .chain(shown.into_iter().map(Some))
                .filter_map(|picture| {
                    let of_each: Option<Vec<Finding>> = hung
                        .iter()
                        .map(|hung| hung.lacks_of_a_piece((piece, picture), &first.named))
                        .collect();

                    of_each?.into_iter().next()
                })
                .map(|finding| (finding.to_string(), finding))
                .collect();

            self.found.extend(lacking.into_values().map(|is| Found {
                at: Where {
                    line: lines.of_a_key(&[PIECES, piece]),
                    ..Where::of(file)
                },
                is,
            }));
        }
    }
}

pub fn what_made_clips_lack(
    looking: &Looking<'_>,
    reads: &Reads,
    sorted: &Sorted,
    clips: &ClipsOfModels<'_>,
) -> Vec<Found> {
    let made: BTreeSet<&String> = reads
        .keys()
        .filter(|file| name_of_a_made_clip(Path::new(file)).is_some())
        .collect();

    if made.is_empty() {
        return Vec::new();
    }

    let models = models_of_the_clips(looking, reads, sorted);
    let mut checked = Checked {
        looking,
        clips,
        hung: BTreeMap::new(),
        found: Vec::new(),
    };

    for file in made {
        let Some(models) = models.get(folder_above(file)) else {
            continue;
        };

        let Ok(text) = files::read_to_string(&looking.folder.join(file)) else {
            continue;
        };

        if let Ok(clip) = MadeClip::read(&text) {
            checked.clip(file, &clip, models, &Lines::of(&text));
        }
    }

    checked.found
}
