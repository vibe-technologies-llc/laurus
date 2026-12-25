use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
};

use super::{
    Entities, FROM, NAME, OF_A_PART, ORDER, PARENT,
    differing::{Differs, those_in},
};
use crate::{
    id::Id,
    scene::{Scene, Written},
};

const GONE: &str = "gone";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Said {
    Name,
    From,
    Parent,
    Order,
    Gone,
    Part { part: String },
    Field { part: String, field: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    Everything,
    Entity(Id),
    Of(Id, Said),
}

impl Said {
    pub fn of(key: &str) -> Self {
        match (key, key.split_once(OF_A_PART)) {
            (NAME, _) => Self::Name,
            (FROM, _) => Self::From,
            (PARENT, _) => Self::Parent,
            (ORDER, _) => Self::Order,
            (GONE, _) => Self::Gone,

            (_, Some((part, field))) => Self::Field {
                part: part.to_owned(),
                field: field.to_owned(),
            },

            (part, None) => Self::Part {
                part: part.to_owned(),
            },
        }
    }

    pub fn key(&self) -> String {
        match self {
            Self::Name => NAME.to_owned(),
            Self::From => FROM.to_owned(),
            Self::Parent => PARENT.to_owned(),
            Self::Order => ORDER.to_owned(),
            Self::Gone => GONE.to_owned(),
            Self::Part { part } => part.clone(),
            Self::Field { part, field } => format!("{part}{OF_A_PART}{field}"),
        }
    }
}

impl Differs {
    pub fn says(&self) -> BTreeSet<Said> {
        let of_the_prefab = self.said.as_ref().map(|said| &said.parts);
        let Written {
            name,
            parent,
            order,
            from,
            parts,
            without,
            is_gone,
            ..
        } = &self.change;

        let of_its_own = [
            (name.is_some(), Said::Name),
            (from.is_some(), Said::From),
            (parent.is_some(), Said::Parent),
            (order.is_some(), Said::Order),
            (*is_gone, Said::Gone),
        ]
        .into_iter()
        .filter_map(|(is_said, said)| is_said.then_some(said));

        let of_parts = parts.iter().flat_map(|(part, table)| {
            let is_in_both = of_the_prefab.is_some_and(|parts| parts.contains_key(part));
            let whole = (!is_in_both).then(|| Said::Part { part: part.clone() });

            let fields = table
                .keys()
                .filter(move |_| is_in_both)
                .map(|field| Said::Field {
                    part: part.clone(),
                    field: field.clone(),
                });

            whole.into_iter().chain(fields)
        });

        of_its_own
            .chain(of_parts)
            .chain(without.iter().map(|without| Said::of(without)))
            .collect()
    }
}

impl Written {
    fn moves_out(&mut self, said: &Said) -> Self {
        let mut out = Self::default();

        match said {
            Said::Name => out.name = self.name.take(),
            Said::From => out.from = self.from.take(),
            Said::Parent => out.parent = self.parent.take(),
            Said::Order => out.order = self.order.take(),
            Said::Gone => out.is_gone = mem::take(&mut self.is_gone),
            Said::Part { part } => out.parts.extend(self.parts.remove_entry(part)),

            Said::Field { part, field } => {
                if let Some(table) = self.parts.get_mut(part) {
                    let moved = table.remove_entry(field).into_iter().collect();
                    let is_left_empty = table.is_empty();

                    out.parts.insert(part.clone(), moved);

                    if is_left_empty {
                        self.parts.remove(part);
                    }
                }
            }
        }

        let key = said.key();
        let is_of_it = |without: &String| match said {
            Said::Part { part } => without
                .strip_prefix(part.as_str())
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(OF_A_PART)),
            _ => *without == key,
        };

        out.without = self.without.extract_if(.., |one| is_of_it(one)).collect();
        out
    }
}

impl Scene {
    pub fn added_to(&self, placed: &Id) -> BTreeSet<Id> {
        let mut is_below: BTreeMap<&Id, bool> = BTreeMap::new();

        for id in self.entities.keys().filter(|id| !id.is_inside()) {
            let mut passed = vec![];
            let mut at = Some(id);

            let hangs_below = loop {
                let Some(now) = at else {
                    break false;
                };

                if passed.contains(&now) {
                    break false;
                }

                if !passed.is_empty() && (now == placed || now.is_in(placed)) {
                    break true;
                }

                if let Some(known) = is_below.get(now) {
                    break *known;
                }

                passed.push(now);
                at = self
                    .entities
                    .get(now)
                    .and_then(|written| written.parent.as_ref());
            };

            is_below.extend(passed.into_iter().map(|id| (id, hangs_below)));
        }

        is_below
            .into_iter()
            .filter(|(id, hangs_below)| *hangs_below && !id.is_inside())
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub fn with_all_below(&self, id: &Id) -> BTreeSet<Id> {
        self.added_to(id)
            .into_iter()
            .chain([id.clone()])
            .flat_map(|id| {
                let inside: Vec<_> = self.inside(&id).map(|(id, _)| id.clone()).collect();

                inside.into_iter().chain([id])
            })
            .collect()
    }

    pub fn moves_out(&mut self, placed: &Id, pieces: &[Piece]) -> Entities {
        let mut out = Entities::new();

        let mut moves_whole = |entities: &mut Entities, ids: BTreeSet<Id>| {
            for id in ids {
                if let Some(written) = entities.remove(&id) {
                    out.insert(id, written);
                }
            }
        };

        let wholes = pieces.iter().filter_map(|piece| match piece {
            Piece::Everything => Some(
                those_in(&self.entities, placed)
                    .map(|(id, _)| id.clone())
                    .collect::<BTreeSet<_>>(),
            ),
            Piece::Entity(id) if id != placed => Some([id.clone()].into()),
            Piece::Entity(_) | Piece::Of(..) => None,
        });

        for ids in wholes.collect::<Vec<_>>() {
            moves_whole(&mut self.entities, ids);
        }

        for piece in pieces {
            let Piece::Of(id, said) = piece else {
                continue;
            };
            let Some(written) = self
                .entities
                .get_mut(id)
                .filter(|_| id != placed && id.is_in(placed))
            else {
                continue;
            };

            let moved = written.moves_out(said);

            if *written == Written::default() {
                self.entities.remove(id);
            }

            if moved != Written::default() {
                out.entry(id.clone()).or_default().also_changed_by(&moved);
            }
        }

        out
    }
}
