use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

use laurus_scene::{Id, Part, Place, Region, Scene, Standing, Written};

use super::{
    Document, StillSaid,
    among::{sequences_in_order, stand_alone_in},
    calling::{Calling, Lost},
    tidied, unused_in,
};
use crate::error::{Error, Result};

pub const ACTS_ON_WHAT_IT_HANGS_FROM: [&str; 23] = [
    "ground",
    "strewn",
    "over",
    "gait",
    "space",
    "repertoire",
    "state",
    "way",
    "value",
    "gaze",
    "reach",
    "landing",
    "foot",
    "swing",
    "morph",
    "grip",
    "mark",
    "bone",
    "intent",
    "layer",
    "meter",
    "turn",
    "pin",
];
const MAKES_A_PREFAB: &str = "make a prefab";

pub type Texts = BTreeMap<String, BTreeMap<String, String>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unstood {
    HangFromSeveral,
    GivenByAPrefab { id: Id },
    HoldsWhatStaysBehind { id: Id },
    ActsOnWhatItHangsFrom { id: Id },
    NamedPast { asking: Id },
    NamedPastByTheScene,
    NotInThePrefab { id: Id },
    NoIdIsFree,
}

impl fmt::Display for Unstood {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HangFromSeveral => formatter.write_str("they hang from different entities"),
            Self::GivenByAPrefab { id } => write!(formatter, "{id} is given by a prefab"),

            Self::HoldsWhatStaysBehind { id } => {
                write!(formatter, "{id} belongs to one of them and hangs elsewhere")
            }

            Self::ActsOnWhatItHangsFrom { id } => {
                write!(formatter, "{id} acts on what it hangs from")
            }

            Self::NamedPast { asking } => {
                write!(formatter, "what {asking} names could not be said any more")
            }

            Self::NamedPastByTheScene => {
                formatter.write_str("what the scene names could not be said any more")
            }

            Self::NotInThePrefab { id } => write!(formatter, "the prefab would not give {id} back"),
            Self::NoIdIsFree => formatter.write_str("no ID is free for it"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Placing {
    pub named: &'static str,
    pub stands: Option<Standing>,
    pub region: Option<Region>,
}

impl Placing {
    pub const WHERE_THE_FIRST_STOOD: Self = Self {
        named: MAKES_A_PREFAB,
        stands: None,
        region: None,
    };
}

struct Taking {
    tops: Vec<Id>,
    taken: BTreeSet<Id>,
}

impl Taking {
    fn anchor(&self) -> Option<&Id> {
        self.tops.first()
    }

    fn holds(&self, id: &Id) -> bool {
        self.taken.iter().any(|outer| id.is_in(outer))
    }
}

impl Document {
    fn taking(&self, of: &BTreeSet<Id>) -> Taking {
        let tops = self.outermost(of);
        let taken = self.with_all_below(tops.iter().cloned());

        Taking { tops, taken }
    }

    pub fn prefab_of(&self, of: &BTreeSet<Id>) -> Result<String> {
        self.prefab_about(of, None)
    }

    pub fn prefab_about(&self, of: &BTreeSet<Id>, stands: Option<Standing>) -> Result<String> {
        let taking = self.taking(of);
        let anchor = taking.anchor().filter(|_| stands.is_none());
        let stands_at = stands
            .or_else(|| anchor.map(|anchor| self.standing(anchor)))
            .unwrap_or_default();
        let mut scene = Scene::default();

        for id in &taking.taken {
            if let Some(written) = self.scene.entities.get(id) {
                scene.entities.insert(id.clone(), written.clone());
            }
        }

        for (id, stray) in &self.scene.strays {
            if taking.holds(id) {
                scene.strays.insert(id.clone(), stray.clone());
            }
        }

        for id in &taking.tops {
            let Some(written) = scene.entities.get_mut(id) else {
                continue;
            };

            written.parent = None;

            if Some(id) == anchor {
                written.parts.remove(Place::NAME);
            } else {
                let stands = stands_at.place_of(&self.standing(id));
                let before = written.part::<Place>().unwrap_or_default();

                written.put(&tidied(&before, &stands));
            }
        }

        stand_alone_in(&mut scene, &self.as_they_stand(taking.tops));

        self.prefabs
            .copied(&scene, &self.registry)
            .map_err(|source| Error::Runtime {
                source: Box::new(source),
            })
    }

    fn may_give_way(&self, taking: &Taking) -> std::result::Result<(), Unstood> {
        let parent = taking.anchor().and_then(|anchor| self.parent(anchor));

        if taking.tops.iter().any(|top| self.parent(top) != parent) {
            return Err(Unstood::HangFromSeveral);
        }

        let is_given = |id: &&Id| id.around().any(|outer| !taking.taken.contains(&outer));

        if let Some(id) = taking.taken.iter().find(is_given) {
            return Err(Unstood::GivenByAPrefab { id: id.clone() });
        }

        let left_behind = self
            .scene
            .entities
            .keys()
            .find(|id| taking.holds(id) && !taking.taken.contains(*id));

        if let Some(id) = left_behind {
            return Err(Unstood::HoldsWhatStaysBehind { id: id.clone() });
        }

        let acts_on_its_parent = |id: &&Id| {
            self.scene.entities.get(*id).is_some_and(|written| {
                written.parent.is_some()
                    && written
                        .parts
                        .keys()
                        .any(|part| ACTS_ON_WHAT_IT_HANGS_FROM.contains(&part.as_str()))
            })
        };

        match taking.tops.iter().find(acts_on_its_parent) {
            Some(id) => Err(Unstood::ActsOnWhatItHangsFrom { id: id.clone() }),
            None => Ok(()),
        }
    }

    fn free_for(&self, file: &str, taking: &Taking) -> Option<Id> {
        let mut rest = Scene {
            entities: self.scene.entities.clone(),
            ..Scene::default()
        };

        rest.entities.retain(|id, _| !taking.taken.contains(id));

        unused_in(&rest, &BTreeSet::new(), &super::called_after(file))
    }

    pub fn stands_in(
        &mut self,
        of: &BTreeSet<Id>,
        file: &str,
        texts: &Texts,
        placing: Placing,
    ) -> Result<std::result::Result<(Id, BTreeSet<StillSaid>), Unstood>> {
        let Placing {
            named,
            stands,
            region,
        } = placing;
        let taking = self.taking(of);

        if let Err(unstood) = self.may_give_way(&taking) {
            return Ok(Err(unstood));
        }

        let Some(anchor) = taking.anchor() else {
            return Ok(Err(Unstood::NoIdIsFree));
        };
        let Some(id) = self.free_for(file, &taking) else {
            return Ok(Err(Unstood::NoIdIsFree));
        };

        let parent = self.parent(anchor).cloned();
        let stood_at = match stands {
            Some(stands) => {
                let under = parent
                    .as_ref()
                    .map(|parent| self.standing(parent))
                    .unwrap_or_default();

                tidied(&Place::default(), &under.place_of(&stands))
            }

            None => self
                .scene
                .entities
                .get(anchor)
                .and_then(Written::part::<Place>)
                .unwrap_or_default(),
        };

        self.prefabs = self.prefabs.without(&BTreeSet::from([file.to_owned()]));

        let brought = self
            .prefabs
            .placing(&id, file, &stood_at, &self.registry)
            .map_err(|source| Error::Placing {
                file: file.to_owned(),
                source: Box::new(source),
            })?
            .entities;

        let lacking = taking.taken.iter().find(|taken| {
            taken
                .within(&id)
                .is_none_or(|within| !brought.contains_key(&within))
        });

        if let Some(lacking) = lacking {
            return Ok(Err(Unstood::NotInThePrefab {
                id: lacking.clone(),
            }));
        }

        let calling =
            Calling::taking_into(&self.scene, &self.registry, &id, &taking.taken, &brought);

        let followed = match calling.followed_by_the_rest() {
            Ok(followed) => followed,
            Err(Lost::By(asking)) => return Ok(Err(Unstood::NamedPast { asking })),
            Err(Lost::ByTheScene) => return Ok(Err(Unstood::NamedPastByTheScene)),
        };

        let still_said = texts
            .iter()
            .flat_map(|(script, texts)| {
                let carriers = self.scene.entities.iter().filter_map(|(id, written)| {
                    let carried = written.parts.get("script")?.get("file")?.as_str()?;

                    (carried == script).then_some(id)
                });

                calling.left_in(carriers, texts)
            })
            .collect();

        let strays_taken: Vec<Id> = self
            .scene
            .strays
            .keys()
            .filter(|stray| taking.holds(stray))
            .cloned()
            .collect();

        let sequences = sequences_in_order(&self.scene, |held| held == anchor)
            .into_iter()
            .map(|sequence| {
                sequence
                    .into_iter()
                    .filter_map(|held| match held == *anchor {
                        true => Some(id.clone()),
                        false => (!taking.taken.contains(&held)).then_some(held),
                    })
                    .collect()
            })
            .collect();

        self.edit(named, None, |editing| {
            for taken in &taking.taken {
                editing.take(taken);
            }

            for stray in &strays_taken {
                editing.stray_becomes(stray, None);
            }

            for (other, written) in followed.entities {
                editing.put(&other, written);
            }

            for (stray, written) in followed.strays {
                editing.stray_becomes(&stray, Some(written));
            }

            if let Some(whole) = followed.whole {
                *editing.whole() = whole;
            }

            for (brought, mut written) in brought {
                if brought == id {
                    written.parent.clone_from(&parent);

                    if let Some(region) = &region {
                        written.put(region);
                    }
                }

                editing.put(&brought, written);
            }

            editing.keeps_in_order(sequences, &BTreeSet::from([id.clone()]));
        });

        Ok(Ok((id, still_said)))
    }
}
