use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
    sync::Arc,
};

use bevy_ecs::{
    component::Component,
    entity::{Entity, EntityHashMap},
    lifecycle::HookContext,
    query::{ArchetypeFilter, Or, With},
    resource::Resource,
    system::{Query, SystemState},
    world::{DeferredWorld, EntityRef, Ref, World as Entities},
};
use laurus_physics::{Breaks, Cast, Cloth, Shard, Soft, Solid};
use laurus_scene::{Block, BlockSort, EvenAtRest, Model, Moulding, Profile, Row, Rows, Strewn};

use crate::{
    blocks::grid::GRID,
    cables::Cable,
    meanings::{Meant, as_meant_with},
    models::{Guise, Shade, broken::LookedThrough},
    motion::Motion,
    regions::Afar,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask<File> {
    Seen {
        file: File,
        variant: File,
        wears: File,
        shade: Shade,
        cast: Option<Cast>,
    },
    Felt {
        file: File,
        cast: Cast,
    },
    Moves {
        file: File,
    },
    Wears {
        file: File,
    },
}

const MOST_ASKS: usize = 13;

type AsksOf<File> = [Option<Ask<File>>; MOST_ASKS];
type Kept = [Option<Arc<Ask<String>>>; MOST_ASKS];

#[derive(Debug, Default)]
struct Asking {
    by: usize,
    since: u64,
}

type Parts<T, Beside = ()> =
    Query<'static, 'static, (Entity, Ref<'static, T>), (Beside, EvenAtRest)>;
type Watching = (
    (Parts<Model>, Parts<Meant<Model>>),
    Parts<Strewn>,
    Parts<Motion>,
    (
        Parts<Row>,
        Parts<Profile>,
        Parts<Moulding>,
        Parts<Cable>,
        Parts<Block>,
    ),
    Parts<Solid, Or<(With<Model>, With<Strewn>, With<Row>, With<Moulding>)>>,
    (Parts<Cloth, With<Model>>, Parts<Soft, With<Model>>),
    Parts<Breaks, With<Model>>,
    Parts<Shard, With<Model>>,
    Parts<LookedThrough, With<Model>>,
);

trait MayAsk: Component {
    fn surely_asks_as(&self, _before: &Kept) -> bool {
        false
    }
}

#[derive(Default, Resource)]
pub struct Askers {
    asks: BTreeMap<Arc<Ask<String>>, Asking>,
    of: EntityHashMap<Kept>,
    stirred: BTreeSet<Entity>,
    first_asked: u64,
    watching: Option<SystemState<Watching>>,
}

impl Ask<&str> {
    fn owned(self) -> Ask<String> {
        match self {
            Self::Seen {
                file,
                variant,
                wears,
                shade,
                cast,
            } => Ask::Seen {
                file: file.to_owned(),
                variant: variant.to_owned(),
                wears: wears.to_owned(),
                shade,
                cast,
            },

            Self::Felt { file, cast } => Ask::Felt {
                file: file.to_owned(),
                cast,
            },

            Self::Moves { file } => Ask::Moves {
                file: file.to_owned(),
            },

            Self::Wears { file } => Ask::Wears {
                file: file.to_owned(),
            },
        }
    }
}

impl Ask<String> {
    fn borrowed(&self) -> Ask<&str> {
        match self {
            Self::Seen {
                file,
                variant,
                wears,
                shade,
                cast,
            } => Ask::Seen {
                file,
                variant,
                wears,
                shade: *shade,
                cast: *cast,
            },

            Self::Felt { file, cast } => Ask::Felt { file, cast: *cast },
            Self::Moves { file } => Ask::Moves { file },
            Self::Wears { file } => Ask::Wears { file },
        }
    }
}

impl MayAsk for Model {
    fn surely_asks_as(&self, [seen, ..]: &Kept) -> bool {
        match seen.as_deref() {
            Some(Ask::Seen {
                file,
                variant,
                wears,
                shade,
                ..
            }) => {
                shade.is_of(self)
                    && *file == self.file
                    && *variant == self.variant
                    && *wears == self.wears
            }

            _ => self.file.is_empty(),
        }
    }
}

impl MayAsk for Motion {
    fn surely_asks_as(&self, [_, _, moves, ..]: &Kept) -> bool {
        match moves.as_deref() {
            Some(Ask::Moves { file }) => *file == self.clips_of,
            _ => self.clips_of.is_empty(),
        }
    }
}

impl MayAsk for Strewn {}

impl MayAsk for Row {}

impl MayAsk for Moulding {}

fn is_worn_as_asked(worn: &Option<Arc<Ask<String>>>, material: &str) -> bool {
    match worn.as_deref() {
        Some(Ask::Wears { file }) => file == material,
        _ => material.is_empty(),
    }
}

impl MayAsk for Profile {
    fn surely_asks_as(&self, [.., worn, _, _]: &Kept) -> bool {
        is_worn_as_asked(worn, &self.material)
    }
}

impl MayAsk for Cable {
    fn surely_asks_as(&self, [.., worn, _]: &Kept) -> bool {
        is_worn_as_asked(worn, &self.material)
    }
}

pub fn material_of_a_block(block: &Block) -> &str {
    match block.sorted() {
        BlockSort::Doorway => "",
        _ if block.material.is_empty() => GRID,
        _ => &block.material,
    }
}

impl MayAsk for Block {
    fn surely_asks_as(&self, [.., worn]: &Kept) -> bool {
        is_worn_as_asked(worn, material_of_a_block(self))
    }
}

impl MayAsk for Solid {}

impl MayAsk for Cloth {}

impl MayAsk for Soft {}

impl MayAsk for Breaks {}

impl MayAsk for Shard {}

impl MayAsk for LookedThrough {}

impl MayAsk for Meant<Model> {}

fn asks_of_a_row(row: &Row, cast: Option<Cast>) -> [Option<Ask<&str>>; 4] {
    row.files().map(|file| {
        (!file.is_empty()).then(|| Ask::Seen {
            file,
            variant: row.variant.as_str(),
            wears: row.wears.as_str(),
            shade: Shade::of(&row.dressed_as(file), Guise::Whole),
            cast,
        })
    })
}

fn asks_of_a_moulding(moulding: &Moulding, cast: Option<Cast>) -> [Option<Ask<&str>>; 3] {
    moulding.files().map(|file| {
        (!file.is_empty()).then(|| Ask::Seen {
            file,
            variant: moulding.variant.as_str(),
            wears: moulding.wears.as_str(),
            shade: Shade::of(&moulding.dressed_as(file), Guise::Whole),
            cast: cast.filter(|_| file != moulding.model),
        })
    })
}

fn asks_of<'a>(entity: EntityRef<'a>) -> Option<AsksOf<&'a str>> {
    let model = entity.get::<Model>();
    let strewn = entity.get::<Strewn>();
    let motion = entity.get::<Motion>();
    let row = entity.get::<Row>();
    let profile = entity.get::<Profile>();
    let cable = entity.get::<Cable>();
    let moulding = entity.get::<Moulding>();
    let block = entity.get::<Block>();

    if model.is_none()
        && strewn.is_none()
        && motion.is_none()
        && row.is_none()
        && profile.is_none()
        && cable.is_none()
        && moulding.is_none()
        && block.is_none()
    {
        return None;
    }

    if entity.contains::<Afar>() {
        return Some([None; MOST_ASKS]);
    }

    let solid = entity.get::<Solid>();
    let cast = solid.and_then(Solid::cast);

    let seen = model.filter(|model| !model.file.is_empty()).map(|model| {
        let shown = as_meant_with(model, entity.get::<Meant<Model>>());

        Ask::Seen {
            file: model.file.as_str(),
            variant: model.variant.as_str(),
            wears: model.wears.as_str(),
            shade: Shade::of(&shown, Guise::worn_on(entity)),
            cast: cast.filter(|_| !entity.contains::<Shard>()),
        }
    });
    let felt = strewn
        .filter(|strewn| !strewn.model.is_empty())
        .zip(cast)
        .map(|(strewn, cast)| Ask::Felt {
            file: strewn.model.as_str(),
            cast,
        });
    let moves = motion
        .filter(|motion| !motion.clips_of.is_empty())
        .map(|motion| Ask::Moves {
            file: motion.clips_of.as_str(),
        });

    let [along, first, last, at_points] = row.map_or([None; 4], |row| {
        asks_of_a_row(row, solid.map(Solid::cast_along))
    });
    let [moulded, moulded_first, moulded_last] = moulding.map_or([None; 3], |moulding| {
        asks_of_a_moulding(moulding, solid.map(Solid::cast_along))
    });
    let wears = |file: &'a str| (!file.is_empty()).then_some(Ask::Wears { file });
    let worn_along = profile.and_then(|profile| wears(&profile.material));
    let worn_by_a_cable = cable.and_then(|cable| wears(&cable.material));
    let worn_by_a_block = block.and_then(|block| wears(material_of_a_block(block)));

    Some([
        seen,
        felt,
        moves,
        along,
        first,
        last,
        at_points,
        moulded,
        moulded_first,
        moulded_last,
        worn_along,
        worn_by_a_cable,
        worn_by_a_block,
    ])
}

fn is_stirred(mut entities: DeferredWorld<'_>, context: HookContext) {
    if let Some(mut askers) = entities.get_resource_mut::<Askers>()
        && askers.of.contains_key(&context.entity)
    {
        askers.stirred.insert(context.entity);
    }
}

impl Askers {
    pub fn listen_in(entities: &mut Entities) {
        fn hears_of_the_loss_of<T: Component>(entities: &mut Entities) {
            entities
                .register_component_hooks::<T>()
                .on_remove(is_stirred);
        }

        entities.init_resource::<Self>();

        hears_of_the_loss_of::<Model>(entities);
        hears_of_the_loss_of::<Strewn>(entities);
        hears_of_the_loss_of::<Motion>(entities);
        hears_of_the_loss_of::<Row>(entities);
        hears_of_the_loss_of::<Profile>(entities);
        hears_of_the_loss_of::<Cable>(entities);
        hears_of_the_loss_of::<Moulding>(entities);
        hears_of_the_loss_of::<Block>(entities);
        hears_of_the_loss_of::<Solid>(entities);
        hears_of_the_loss_of::<Cloth>(entities);
        hears_of_the_loss_of::<Soft>(entities);
        hears_of_the_loss_of::<Breaks>(entities);
        hears_of_the_loss_of::<Shard>(entities);
        hears_of_the_loss_of::<LookedThrough>(entities);
        hears_of_the_loss_of::<Meant<Model>>(entities);

        entities
            .register_component_hooks::<Afar>()
            .on_add(is_stirred)
            .on_remove(is_stirred);
    }

    pub fn asks(&self) -> impl Iterator<Item = (&Ask<String>, u64)> {
        self.asks.iter().map(|(ask, asking)| (&**ask, asking.since))
    }

    pub fn ask_for_the_moves_of(&self, file: &str) -> bool {
        self.asks.contains_key(&Ask::Moves {
            file: file.to_owned(),
        })
    }

    pub fn catch_up_with(entities: &mut Entities) -> usize {
        let mut askers = mem::take(&mut *entities.resource_mut::<Self>());

        let looked_at = askers.look_at_what_changed(entities);

        *entities.resource_mut::<Self>() = askers;

        looked_at
    }

    fn look_at_what_changed(&mut self, entities: &mut Entities) -> usize {
        let mut watching = self
            .watching
            .take()
            .unwrap_or_else(|| SystemState::new(entities));
        let mut stirred = mem::take(&mut self.stirred);

        let (
            (models, meant_models),
            strewn,
            motions,
            (rows, profiles, mouldings, cables, blocks),
            solids,
            (cloths, softs),
            breaking,
            shards,
            looked_through,
        ) = watching
            .get(entities)
            .expect("queries that only read a world");

        let rows_gone_through = self.stir(&mut stirred, &models)
            + self.stir(&mut stirred, &meant_models)
            + self.stir(&mut stirred, &strewn)
            + self.stir(&mut stirred, &motions)
            + self.stir(&mut stirred, &rows)
            + self.stir(&mut stirred, &profiles)
            + self.stir(&mut stirred, &mouldings)
            + self.stir(&mut stirred, &cables)
            + self.stir(&mut stirred, &blocks)
            + self.stir(&mut stirred, &solids)
            + self.stir(&mut stirred, &cloths)
            + self.stir(&mut stirred, &softs)
            + self.stir(&mut stirred, &breaking)
            + self.stir(&mut stirred, &shards)
            + self.stir(&mut stirred, &looked_through);

        for entity in &stirred {
            let asks = entities.get_entity(*entity).ok().and_then(asks_of);

            self.asks_now(*entity, asks);
        }

        self.watching = Some(watching);

        rows_gone_through + stirred.len()
    }

    fn stir<T: MayAsk, Beside: ArchetypeFilter>(
        &self,
        stirred: &mut BTreeSet<Entity>,
        parts: &Query<'_, '_, (Entity, Ref<'static, T>), (Beside, EvenAtRest)>,
    ) -> usize {
        let mut gone_through = 0;

        for (entities, parts) in parts.contiguous_iter().expect("parts stand in tables") {
            let (parts, Some(rows)) = Rows::changed_among(parts) else {
                continue;
            };

            let asks_otherwise = |entity: &Entity, part: &T| {
                self.of
                    .get(entity)
                    .is_none_or(|kept| !part.surely_asks_as(kept))
            };

            stirred.extend(
                entities
                    .iter()
                    .zip(parts)
                    .enumerate()
                    .filter(|(row, (entity, part))| {
                        rows.is_changed(*row) && asks_otherwise(entity, part)
                    })
                    .map(|(_, (entity, _))| *entity),
            );
            gone_through += entities.len();
        }

        gone_through
    }

    fn asks_now(&mut self, entity: Entity, asks: Option<AsksOf<&str>>) {
        let before = self.of.get(&entity);

        let is_as_before = match (before, &asks) {
            (Some(before), Some(asks)) => before
                .iter()
                .map(|ask| ask.as_deref().map(Ask::borrowed))
                .eq(asks.iter().copied()),

            (None, None) => true,
            _ => false,
        };

        if is_as_before {
            return;
        }

        let before = match asks {
            Some(asks) => {
                let kept = asks.map(|ask| ask.map(|ask| self.one_more_asks(ask.owned())));

                self.of.insert(entity, kept)
            }

            None => self.of.remove(&entity),
        };

        for ask in before.into_iter().flatten().flatten() {
            self.one_less_asks(&ask);
        }
    }

    fn one_more_asks(&mut self, ask: Ask<String>) -> Arc<Ask<String>> {
        let ask = self
            .asks
            .get_key_value(&ask)
            .map_or_else(|| Arc::new(ask), |(known, _)| Arc::clone(known));

        self.asks
            .entry(Arc::clone(&ask))
            .or_insert_with(|| {
                self.first_asked += 1;

                Asking {
                    by: 0,
                    since: self.first_asked,
                }
            })
            .by += 1;

        ask
    }

    fn one_less_asks(&mut self, ask: &Arc<Ask<String>>) {
        if let Some(asking) = self.asks.get_mut(ask) {
            asking.by -= 1;

            if asking.by == 0 {
                self.asks.remove(ask);
            }
        }
    }
}

#[cfg(test)]
mod tests;
