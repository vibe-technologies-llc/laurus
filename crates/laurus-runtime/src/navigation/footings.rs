mod covers;
mod patches;
mod paved;
mod shape;
mod volume;

use std::{
    collections::{BTreeMap, BTreeSet},
    hash::{Hash, Hasher},
    sync::Arc,
};

use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    query::{Has, With, Without},
    resource::Resource,
    system::{Query, SystemParam},
};
use glam::{DVec3, Vec2, Vec3, Vec3Swizzles};
use laurus_navigation::{Footing as Number, Seen};
use laurus_physics::Solid;
use laurus_scene::{Id, Kind as Unit, Place, Standing, Terrain, Tilemap, truly_standing};

pub use self::covers::{Covers, Land};
use self::{covers::Sampled, paved::Paved, volume::Volume};
use crate::regions::Afar;

pub const BOX: &str = "box";
pub const BALL: &str = "ball";
pub const OUTLINE: &str = "outline";

pub fn laid_in_its_place(corner: Vec2, is_flat: bool) -> Vec3 {
    if is_flat {
        corner.extend(0.0)
    } else {
        Vec3::new(corner.x, 0.0, -corner.y)
    }
}

pub fn corner_of_its_place(local: Vec3, is_flat: bool) -> Vec2 {
    if is_flat {
        local.xy()
    } else {
        Vec2::new(local.x, -local.z)
    }
}

laurus_scene::part! {
    "footing" => Footing says "Says what kind of ground lies in a place, for walkers to find dear, cheap or not to be walked." {
        kind: String = String::new(), Unit::Text, "What the ground in it is called, as those who walk name it in what they say it costs: road, mud, lawn.";
        shape: String = BOX.to_owned(), Unit::OneOf(&[BOX, BALL, OUTLINE]), "Whether it is a box, a ball or an outline as high as it is large.";
        size: [f64; 3] = [4.0, 1.0, 4.0], Unit::Size, "How large it is along each side, in metres; ground a quarter of a metre over or under it is in it too. A flat scene heeds no depth, and an outline no more than its height.";
        points: String = String::new(), Unit::Text, "The corners of an outline from its place, in metres to the right and ahead, or up in a flat scene, as 0 0, 8 0, 8 3.";
        over: u32 = 0, Unit::number(0.0, 1e6, ""), "Which holds where several lie over one another; the highest does.";
    },
    shown: {
        "" [kind, shape, size, points as "Corners", over as "Order"]
    }
}

pub type Numbers = BTreeMap<String, Number>;

struct Known {
    footing: Footing,
    standing: Standing,
    volume: Option<Arc<Volume>>,
}

struct Named {
    over: u32,
    id: Option<Id>,
    entity: Entity,
    kind: Arc<str>,
    volume: Arc<Volume>,
}

struct Laid<T> {
    id: Option<Id>,
    entity: Entity,
    lies: Arc<T>,
}

#[derive(Default, Resource)]
pub struct Footings {
    seen: Seen,
    known: BTreeMap<Entity, Known>,
    named: Vec<Named>,
    paved: Vec<Laid<Paved>>,
    lands: Vec<Laid<Land>>,
}

type Said = (Entity, &'static Footing, Option<&'static Id>);
type Mapped = (Entity, &'static Tilemap, Has<Solid>, Option<&'static Id>);
type Covered = (Entity, &'static Covers, Option<&'static Id>);
type OfALand = (Without<Afar>, With<Terrain>);

#[derive(SystemParam)]
pub struct Underfoot<'w, 's> {
    footings: Query<'w, 's, Said, Without<Afar>>,
    tilemaps: Query<'w, 's, Mapped, Without<Afar>>,
    terrains: Query<'w, 's, Covered, OfALand>,
    places: Query<'w, 's, &'static Place>,
    above: Query<'w, 's, &'static ChildOf>,
}

pub struct Beneath {
    seen: Seen,
    least: DVec3,
    most: DVec3,
    volumes: Vec<(Arc<Volume>, Number)>,
    paved: Vec<(Arc<Paved>, Vec<Number>)>,
    lands: Vec<(Arc<Land>, Vec<Number>)>,
}

pub struct Felt {
    beneath: Arc<Beneath>,
    sampled: Vec<Option<Sampled>>,
}

fn number_of(numbers: &Numbers, kind: &str) -> Number {
    numbers.get(kind).copied().unwrap_or(Number::PLAIN)
}

impl Underfoot<'_, '_> {
    fn standing(&self, entity: Entity) -> Standing {
        truly_standing(
            entity,
            |of| self.places.get(of).ok().cloned(),
            |of| self.above.get(of).ok().map(ChildOf::parent),
        )
    }

    pub(super) fn is_now(&self, footings: &mut Footings, seen: Seen) {
        if footings.seen != seen {
            *footings = Footings {
                seen,
                ..Footings::default()
            };
        }

        footings
            .known
            .retain(|entity, _| self.footings.contains(*entity));
        footings.named = self
            .footings
            .iter()
            .filter(|(_, footing, _)| !footing.kind.trim().is_empty())
            .filter_map(|(entity, footing, id)| {
                let standing = self.standing(entity);

                let known = footings
                    .known
                    .get(&entity)
                    .filter(|known| known.footing == *footing && known.standing == standing);
                let volume = known.map_or_else(
                    || Volume::of(footing, &standing, seen).map(Arc::new),
                    |known| known.volume.clone(),
                );

                if known.is_none() {
                    footings.known.insert(
                        entity,
                        Known {
                            footing: footing.clone(),
                            standing,
                            volume: volume.clone(),
                        },
                    );
                }

                Some(Named {
                    over: footing.over,
                    id: id.cloned(),
                    entity,
                    kind: footing.kind.trim().into(),
                    volume: volume?,
                })
            })
            .collect();
        footings.named.sort_by(|one, other| {
            (other.over, &other.id, other.entity).cmp(&(one.over, &one.id, one.entity))
        });

        if seen == Seen::InDepth {
            self.lands_are_now(footings);
        } else {
            self.tiles_are_now(footings);
        }
    }

    fn lands_are_now(&self, footings: &mut Footings) {
        footings.lands = self
            .terrains
            .iter()
            .filter(|(_, covers, _)| covers.says_kinds())
            .map(|(entity, covers, id)| Laid {
                id: id.cloned(),
                entity,
                lies: Arc::new(Land::of(covers, &self.standing(entity))),
            })
            .collect();
        footings
            .lands
            .sort_by(|one, other| (&one.id, one.entity).cmp(&(&other.id, other.entity)));
    }

    fn tiles_are_now(&self, footings: &mut Footings) {
        let mut before: BTreeMap<Entity, Arc<Paved>> = footings
            .paved
            .drain(..)
            .map(|laid| (laid.entity, laid.lies))
            .collect();

        footings.paved = self
            .tilemaps
            .iter()
            .filter(|(_, tilemap, ..)| !tilemap.kinds.trim().is_empty())
            .map(|(entity, tilemap, is_solid, id)| {
                let before = before.remove(&entity).map(Arc::unwrap_or_clone);

                Laid {
                    id: id.cloned(),
                    entity,
                    lies: Arc::new(Paved::now(
                        before,
                        tilemap,
                        &self.standing(entity),
                        is_solid,
                    )),
                }
            })
            .collect();
        footings.paved.sort_by(|one, other| {
            (other.lies.layer(), &other.id, other.entity).cmp(&(
                one.lies.layer(),
                &one.id,
                one.entity,
            ))
        });
    }
}

impl Footings {
    pub(super) fn kinds(&self) -> BTreeSet<&str> {
        let named = self.named.iter().map(|named| &*named.kind);
        let paved = self.paved.iter().flat_map(|laid| laid.lies.kinds());
        let covers = self
            .lands
            .iter()
            .flat_map(|laid| laid.lies.covers.kinds())
            .map(String::as_str);

        named
            .chain(paved)
            .chain(covers)
            .filter(|kind| !kind.is_empty())
            .collect()
    }

    pub(super) fn kind_at(&self, place: DVec3) -> Option<&str> {
        if let Some(named) = self.named.iter().find(|named| named.volume.holds(place)) {
            return Some(&named.kind);
        }

        let paved = self.paved.iter().find_map(|laid| {
            let kind = laid.lies.kind_at(self.seen, place)?;

            laid.lies.kinds().nth(kind)
        });

        paved.or_else(|| {
            self.lands
                .iter()
                .find_map(|laid| {
                    let cover = laid.lies.cover_at(place, None)?;

                    laid.lies.covers.kinds().get(cover)
                })
                .map(String::as_str)
                .filter(|kind| !kind.is_empty())
        })
    }

    pub(super) fn between(&self, numbers: &Numbers, least: DVec3, most: DVec3) -> Option<Beneath> {
        if numbers.is_empty() {
            return None;
        }

        let volumes: Vec<(Arc<Volume>, Number)> = self
            .named
            .iter()
            .filter(|named| named.volume.is_met_by(least, most))
            .map(|named| (Arc::clone(&named.volume), number_of(numbers, &named.kind)))
            .collect();
        let paved: Vec<(Arc<Paved>, Vec<Number>)> = self
            .paved
            .iter()
            .filter(|laid| laid.lies.is_met_by(self.seen, least, most))
            .map(|laid| {
                let kinds = laid.lies.kinds().map(|kind| number_of(numbers, kind));

                (Arc::clone(&laid.lies), kinds.collect())
            })
            .collect();
        let lands: Vec<(Arc<Land>, Vec<Number>)> = self
            .lands
            .iter()
            .filter(|laid| laid.lies.is_met_by(least, most))
            .map(|laid| {
                let kinds = laid.lies.covers.kinds().iter();

                (
                    Arc::clone(&laid.lies),
                    kinds.map(|kind| number_of(numbers, kind)).collect(),
                )
            })
            .collect();

        let is_plain = volumes
            .iter()
            .map(|(_, number)| number)
            .chain(paved.iter().flat_map(|(_, kinds)| kinds))
            .chain(lands.iter().flat_map(|(_, kinds)| kinds))
            .all(|number| *number == Number::PLAIN);

        (!is_plain).then_some(Beneath {
            seen: self.seen,
            least,
            most,
            volumes,
            paved,
            lands,
        })
    }
}

impl Beneath {
    pub fn sign(&self, hasher: &mut impl Hasher) {
        for (volume, number) in &self.volumes {
            number.hash(hasher);
            volume.sign(hasher);
        }

        for (paved, kinds) in &self.paved {
            kinds.hash(hasher);
            paved.sign(self.seen, self.least, self.most, hasher);
        }

        for (land, kinds) in &self.lands {
            kinds.hash(hasher);
            land.sign(self.least, self.most, hasher);
        }
    }

    pub fn felt(self: Arc<Self>) -> Felt {
        let sampled = self
            .lands
            .iter()
            .map(|(land, _)| land.sampled_between(self.least, self.most))
            .collect();

        Felt {
            beneath: self,
            sampled,
        }
    }
}

impl Felt {
    pub fn at(&self, laid: DVec3) -> Number {
        let Beneath {
            seen,
            volumes,
            paved,
            lands,
            ..
        } = &*self.beneath;
        let place = seen.stood_up(laid);

        if let Some((_, number)) = volumes.iter().find(|(volume, _)| volume.holds(place)) {
            return *number;
        }

        let tiled = paved
            .iter()
            .find_map(|(paved, kinds)| kinds.get(paved.kind_at(*seen, place)?));
        let covered = || {
            lands
                .iter()
                .zip(&self.sampled)
                .find_map(|((land, kinds), sampled)| {
                    kinds.get(land.cover_at(place, sampled.as_ref())?)
                })
        };

        tiled.or_else(covered).copied().unwrap_or(Number::PLAIN)
    }
}
