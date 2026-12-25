use std::{
    collections::{BTreeMap, BTreeSet},
    iter,
    path::Path,
    sync::Arc,
};

use laurus_asset::files;
use laurus_scene::{Differing, Id, Parts, Piece, Registry, Scene, Written, names_anew_in};

use super::{Entered, LaidOut, Outcome, Unplaced, news, runtime};
use crate::{
    document::{
        Document, StillSaid, Texts,
        among::sequences_in_order,
        calling::{Calling, Pairs},
        own_files::Stands,
    },
    error::Result,
};

const WRITES_IN: &str = "write what differs into the prefab";
const PARENT: &str = "parent";

type Entities = BTreeMap<Id, Written>;

struct Renamed {
    scene: Scene,
    called: Vec<[Id; 2]>,
    still_said: BTreeSet<StillSaid>,
}

fn meant_in(scene: &Scene, asking: Option<&Id>, said: &Id) -> Option<Id> {
    said.may_mean_to(asking)
        .find(|id| scene.entities.contains_key(id))
}

fn with_names(
    registry: &Registry,
    parts: &mut Parts,
    mut anew: impl FnMut(&Id) -> std::result::Result<Option<Id>, Unplaced>,
) -> std::result::Result<(), Unplaced> {
    let mut said_anew: BTreeMap<(String, String), BTreeMap<String, String>> = BTreeMap::new();

    for (part, key, said) in registry.entities_named_in(parts) {
        if let Some(now) = anew(&said)? {
            said_anew
                .entry((part.to_owned(), key.to_owned()))
                .or_default()
                .insert(said.to_string(), now.to_string());
        }
    }

    for ((part, key), anew) in &said_anew {
        if let Some(table) = parts.get_mut(part) {
            names_anew_in(table, key, |said| anew.get(said).cloned());
        }
    }

    Ok(())
}

fn by_what_is_meant(scene: &Scene, id: &Id, registry: &Registry) -> Option<Written> {
    let mut written = scene.entities.get(id)?.clone();

    with_names(registry, &mut written.parts, |said| {
        Ok(meant_in(scene, Some(id), said))
    })
    .ok();

    Some(written)
}

fn is_said_so_in(
    prefab: &Scene,
    registry: &Registry,
    scene: &Scene,
    placed: &Id,
    out: &mut Entities,
) -> std::result::Result<(), Unplaced> {
    for (id, change) in out.iter_mut() {
        let Some(asks) = id.as_said_in(placed) else {
            continue;
        };

        with_names(registry, &mut change.parts, |said| {
            let Some(meant) = meant_in(scene, Some(id), said) else {
                return Ok(None);
            };
            let outside = || Unplaced::NamesOutside {
                asking: id.clone(),
                named: meant.clone(),
            };

            let meant = meant.as_said_in(placed).ok_or_else(outside)?;
            let shortened = iter::once(asks.clone())
                .chain(asks.around())
                .filter_map(|outer| meant.as_said_in(&outer));

            iter::once(said.clone())
                .chain(shortened)
                .chain([meant.clone()])
                .find(|said| meant_in(prefab, Some(&asks), said).as_ref() == Some(&meant))
                .map(Some)
                .ok_or_else(|| Unplaced::MistakenBy { asking: id.clone() })
        })?;
    }

    Ok(())
}

fn as_a_change_in_the_prefab(
    placed: &Id,
    id: &Id,
    mut change: Written,
) -> std::result::Result<(Id, Written), Unplaced> {
    let within = |said: &Id| said.as_said_in(placed);

    if change.parent.as_ref() == Some(placed) {
        change.parent = None;
        change.without.insert(PARENT.to_owned());
    } else if let Some(parent) = change.parent.take() {
        let inner = within(&parent).ok_or_else(|| Unplaced::HangsOutside {
            id: id.clone(),
            from: parent.clone(),
        })?;

        change.parent = Some(inner);
    }

    if let Some(order) = change.order.take() {
        let inner = within(&order).ok_or_else(|| Unplaced::StandsByOneOutside {
            id: id.clone(),
            by: order.clone(),
        })?;

        change.order = Some(inner);
    }

    let id = within(id).ok_or_else(|| Unplaced::ChangesWhatIsNotThere { id: id.clone() })?;

    Ok((id, change))
}

fn goes(file: &mut Scene, laid_out: &Scene, id: &Id) {
    let mut gone = laid_out.with_all_below(id);

    loop {
        let further: Vec<Id> = laid_out
            .entities
            .iter()
            .filter(|(id, written)| {
                !gone.contains(*id)
                    && written
                        .parent
                        .as_ref()
                        .is_some_and(|parent| gone.contains(parent))
            })
            .map(|(id, _)| id.clone())
            .collect();

        if further.is_empty() {
            break;
        }

        for id in further {
            gone.extend(laid_out.with_all_below(&id));
        }
    }

    for id in &gone {
        file.entities.remove(id);
    }

    for id in gone.iter().filter(|id| id.is_inside()) {
        let is_of_one_that_goes = id
            .around()
            .any(|outer| !outer.is_inside() && gone.contains(&outer));

        if !is_of_one_that_goes {
            let written = Written {
                is_gone: true,
                ..Written::default()
            };

            file.entities.insert(id.clone(), written);
        }
    }
}

fn takes_in_the_changes(
    file: &Scene,
    laid_out: &Scene,
    placed: &Id,
    out: &Entities,
) -> std::result::Result<Scene, Unplaced> {
    let mut file = file.clone();

    for (id, change) in out {
        let (id, change) = as_a_change_in_the_prefab(placed, id, change.clone())?;

        if change.is_gone {
            goes(&mut file, laid_out, &id);

            continue;
        }

        let written = file.entities.entry(id.clone()).or_default();

        if id.is_inside() {
            written.also_changed_by(&change);
        } else {
            written.changed_by(&change);
        }
    }

    Ok(file)
}

fn looks_otherwise(placed: &Id, was: &Scene, is: &Scene, registry: &Registry) -> Option<Id> {
    let inside = |scene: &Scene| -> BTreeSet<Id> {
        scene.inside(placed).map(|(id, _)| id.clone()).collect()
    };
    let all = inside(was).into_iter().chain(inside(is));

    all.chain([placed.clone()])
        .find(|id| by_what_is_meant(was, id, registry) != by_what_is_meant(is, id, registry))
}

impl Document {
    fn with_the_added_inside(
        &self,
        placed: &Id,
        tops: &BTreeSet<Id>,
        texts: &Texts,
    ) -> std::result::Result<Renamed, Unplaced> {
        if tops.is_empty() {
            return Ok(Renamed {
                scene: self.scene.clone(),
                called: Vec::new(),
                still_said: BTreeSet::new(),
            });
        }

        let taken: BTreeSet<Id> = tops
            .iter()
            .flat_map(|top| self.scene.with_all_below(top))
            .filter(|id| !id.is_inside())
            .collect();
        let mut called = Vec::new();

        for id in &taken {
            let inner = id
                .within(placed)
                .ok_or_else(|| Unplaced::TooLong { id: id.clone() })?;

            let is_or_is_in = |other: &Id| *other == inner || other.is_in(&inner);
            let is_there = self
                .scene
                .entities
                .keys()
                .chain(self.scene.strays.keys())
                .any(is_or_is_in);

            if is_there {
                return Err(Unplaced::HasOneCalledSo { id: id.clone() });
            }

            called.push([id.clone(), inner]);
        }

        let pairs = Pairs::of(&called);

        if let Some(id) = self
            .scene
            .entities
            .keys()
            .chain(self.scene.strays.keys())
            .find(|id| pairs.is_too_long_for(id))
        {
            return Err(Unplaced::TooLong { id: id.clone() });
        }

        let calling = Calling::of_several(&self.scene, &self.registry, pairs.clone());

        if let Some(asking) = calling.mistaken_by() {
            return Err(Unplaced::MistakenBy {
                asking: asking.clone(),
            });
        }

        if calling.is_mistaken_by_the_scene() {
            return Err(Unplaced::MistakenByTheScene);
        }

        let still_said = self.still_said_by(&calling, texts);
        let mut scene = self.scene.clone();

        calling.everywhere(called.clone()).made_to(&mut scene);

        let moved: BTreeSet<Id> = called.iter().map(|[_, to]| to.clone()).collect();
        let sequences = sequences_in_order(&self.scene, |held| pairs.anew(held).is_some());

        for sequence in sequences {
            let sequence: Vec<Id> = sequence
                .into_iter()
                .map(|id| pairs.anew(&id).unwrap_or(id))
                .collect();

            if !scene.stand_in(&sequence) {
                scene.takes_orders(scene.orders_to_stand_in(&sequence, &moved));
            }
        }

        Ok(Renamed {
            scene,
            called,
            still_said,
        })
    }

    pub(super) fn still_said_by(
        &self,
        calling: &Calling<'_>,
        texts: &Texts,
    ) -> BTreeSet<StillSaid> {
        texts
            .iter()
            .flat_map(|(script, texts)| {
                let carriers = self.scene.entities.iter().filter_map(|(id, written)| {
                    let carried = written.parts.get("script")?.get("file")?.as_str()?;

                    (carried == script).then_some(id)
                });

                calling.left_in(carriers, texts)
            })
            .collect()
    }

    pub fn may_be_written_in(&self, stands: &Stands) -> bool {
        files::pack_around(&stands.path).is_none()
            && self
                .prefabs
                .path_of(&stands.file)
                .is_ok_and(|path| path == stands.path)
    }

    pub fn where_it_is_from(
        &self,
        placed: &Id,
        project: &Path,
    ) -> Result<std::result::Result<Stands, Unplaced>> {
        let Some(file) = self
            .scene
            .entities
            .get(placed)
            .filter(|_| !placed.is_inside())
            .and_then(|written| written.from.clone())
        else {
            return Ok(Err(Unplaced::FromNoPrefab { id: placed.clone() }));
        };

        let path = self.prefabs.path_of(&file).map_err(runtime)?;

        if files::pack_around(&path).is_some() {
            return Ok(Err(Unplaced::OfAPack { path }));
        }

        if !path.starts_with(project) {
            return Ok(Err(Unplaced::OutsideTheProject { path }));
        }

        Ok(Ok(Stands { file, path }))
    }

    fn pieces_to_write(
        &self,
        placed: &Id,
        (differing, added): (&Differing, &BTreeSet<Id>),
        pieces: &[Piece],
    ) -> std::result::Result<(Vec<Piece>, BTreeSet<Id>), Unplaced> {
        let is_there = |id: &Id| {
            differing
                .get(id)
                .is_none_or(|differs| differs.said.is_some())
        };
        let mut chosen = Vec::new();
        let mut tops = BTreeSet::new();

        for piece in pieces {
            match piece {
                Piece::Everything => {
                    let known = differing.keys().filter(|id| is_there(id));

                    chosen.extend(known.cloned().map(Piece::Entity));
                    tops.extend(added.iter().cloned());
                }

                Piece::Entity(id) if added.contains(id) => _ = tops.insert(id.clone()),

                Piece::Entity(id) | Piece::Of(id, _) if !is_there(id) => {
                    return Err(Unplaced::ChangesWhatIsNotThere { id: id.clone() });
                }

                Piece::Entity(id) | Piece::Of(id, _) if id.is_in(placed) => {
                    chosen.push(piece.clone());
                }

                Piece::Entity(_) | Piece::Of(..) => {}
            }
        }

        Ok((chosen, tops))
    }

    pub fn writes_into_its_prefab(
        &mut self,
        placed: &Id,
        pieces: &[Piece],
        texts: &Texts,
        project: &Path,
    ) -> Result<std::result::Result<Entered, Unplaced>> {
        if let Err(unplaced) = self.where_it_is_from(placed, project)? {
            return Ok(Err(unplaced));
        }

        self.takes_up_what_was_written_elsewhere()?;

        let stands = match self.where_it_is_from(placed, project)? {
            Ok(stands) => stands,
            Err(unplaced) => return Ok(Err(unplaced)),
        };

        self.prefab_drafts
            .takes_in(&stands, &self.prefabs, &self.registry)?;

        let differing = self.differing(placed, None)?;
        let added = self.scene.added_to(placed);

        let entered = self
            .pieces_to_write(placed, (&differing, &added), pieces)
            .and_then(|(chosen, tops)| {
                let renamed = self.with_the_added_inside(placed, &tops, texts)?;

                Ok((chosen, renamed))
            });
        let (mut chosen, renamed) = match entered {
            Ok(entered) => entered,
            Err(unplaced) => return Ok(Err(unplaced)),
        };

        for [_, inner] in &renamed.called {
            chosen.push(Piece::Entity(inner.clone()));
            chosen.extend(
                renamed
                    .scene
                    .inside(inner)
                    .map(|(id, _)| Piece::Entity(id.clone())),
            );
        }

        self.enters((placed, &stands), &chosen, renamed)
    }

    fn enters(
        &mut self,
        (placed, stands): (&Id, &Stands),
        chosen: &[Piece],
        renamed: Renamed,
    ) -> Result<std::result::Result<Entered, Unplaced>> {
        let Renamed {
            scene,
            called,
            still_said,
        } = renamed;
        let Some(file) = self.prefab_drafts.now(&stands.path).cloned() else {
            return Ok(Err(Unplaced::FromNoPrefab { id: placed.clone() }));
        };

        let folded = self
            .prefabs
            .folded(&scene, &self.registry)
            .map_err(runtime)?;
        let mut rest = folded.clone();

        let mut out = rest.moves_out(placed, chosen);

        if out.is_empty() {
            return Ok(Err(Unplaced::NothingDiffers {
                placed: placed.clone(),
            }));
        }

        let before = self.laid_out(&folded)?;
        let laid_out = self.laid_out(&file)?;

        let first = match takes_in_the_changes(&file, &laid_out.scene, placed, &out) {
            Ok(first) => self.laid_out(&first)?,
            Err(unplaced) => return Ok(Err(unplaced)),
        };
        let said = is_said_so_in(&first.scene, &self.registry, &scene, placed, &mut out)
            .and_then(|()| takes_in_the_changes(&file, &laid_out.scene, placed, &out));

        let says = match said {
            Ok(says) => self.laid_out(&says)?,
            Err(unplaced) => return Ok(Err(unplaced)),
        };
        let says = self
            .prefabs
            .folded(&says.scene, &self.registry)
            .map_err(runtime)?;
        let says = Arc::new(Scene {
            called_anew: file.called_anew.clone(),
            ..says
        });

        let mut prefabs = self.prefabs.clone();

        prefabs.says_instead(&stands.path, &says, true);

        let after = prefabs
            .laid_out_from(&rest, &self.registry)
            .map_err(runtime)?;
        let after = LaidOut {
            scene: after.scene,
            amiss: after.amiss,
        };

        let was = scene.clone().plainly(&self.registry);
        let is = after.scene.clone().plainly(&self.registry);

        if let Some(id) = looks_otherwise(placed, &was, &is, &self.registry) {
            return Ok(Err(Unplaced::WouldLookOtherwise { id }));
        }

        let still = |id: &Id| {
            (was.entities.get(id) == is.entities.get(id))
                .then(|| scene.entities.get(id).cloned())
                .flatten()
        };
        let becomes = Scene {
            entities: after
                .scene
                .entities
                .into_iter()
                .map(|(id, written)| {
                    let written = still(&id).unwrap_or(written);

                    (id, written)
                })
                .collect(),
            strays: after.scene.strays,
            ..scene.clone()
        };
        let stood = self.scene.clone();

        self.prefabs = prefabs;
        self.edit(WRITES_IN, None, |editing| {
            editing.becomes_as(&stood, becomes);
            editing.has_a_prefab_say(&stands.path, &says);
            editing.called.extend(called);
        });

        Ok(Ok(Entered {
            path: stands.path.clone(),
            outcome: Outcome {
                pieces: out.len(),
                still_said,
                amiss: news(&before.amiss, after.amiss),
            },
        }))
    }
}
