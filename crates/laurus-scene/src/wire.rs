use std::collections::{BTreeMap, BTreeSet};

use toml::Table;

use crate::{
    id::Id,
    packed::{Packs, Unpacked, Unpacking},
    part::{Part, Wrong},
    parts::Place,
    registry::{Registered, Registry},
    scene::{DEEPEST, Parts, Written},
    value::{Kind, Value, as_it_is_said},
};

pub const MOST_TOLD: usize = 1 << 20;

const WHOLE: u8 = 0;
const COMES: u8 = 1;
const CHANGES: u8 = 2;
const GOES: u8 = 3;

const SAYS_ITS_NAME: u8 = 1;
const SAYS_ITS_PARENT: u8 = 1 << 1;
const SAYS_WHAT_IT_IS_FROM: u8 = 1 << 2;
const SAYS_ITS_PARTS: u8 = 1 << 3;
const SAYS_ITS_ORDER: u8 = 1 << 4;
const EVERYTHING_IT_SAYS: u8 =
    SAYS_ITS_NAME | SAYS_ITS_PARENT | SAYS_WHAT_IT_IS_FROM | SAYS_ITS_PARTS | SAYS_ITS_ORDER;

const IS_NOTHING: u8 = 0;
const IS_SAID: u8 = 1;

const UNSAID: u8 = 0;
const FALSE: u8 = 1;
const TRUE: u8 = 2;
const WHOLE_NUMBER: u8 = 3;
const SINGLE: u8 = 4;
const DOUBLE: u8 = 5;
const THREE: u8 = 6;
const TEXT: u8 = 7;
const CHOICE: u8 = 8;
const NOTHING: u8 = 9;

const BITS_OF_A_NUMBER: usize = 2;
const NUMBER_TAGS: [u8; 3] = [WHOLE_NUMBER, SINGLE, DOUBLE];
const LARGEST_WHOLE_NUMBER: f64 = (1_u64 << 31) as f64;

const FIRST_OF_FNV: u64 = 0xcbf2_9ce4_8422_2325;
const TIMES_OF_FNV: u64 = 0x0000_0100_0000_01b3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Telling<'a> {
    Whole {
        before: &'a Parts,
        after: &'a Parts,
    },
    Comes {
        number: u32,
        id: &'a Id,
        written: &'a Written,
    },
    Changes {
        number: u32,
        before: &'a Written,
        after: &'a Written,
    },
    Goes {
        number: u32,
    },
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Garbled {
    #[error("its bytes are none that were written")]
    Unpacking {
        #[from]
        source: Unpacking,
    },
    #[error("{0} says nothing that can be told")]
    Kind(u8),
    #[error("{0:#x} says what no entity has")]
    Says(u8),
    #[error("{0} is no value a field can have")]
    Tag(u8),
    #[error("there is no part of number {0}")]
    NoSuchPart(u64),
    #[error("a field past the last of {part} is told")]
    NoSuchField { part: &'static str },
    #[error("{field} of {part} chooses what is not there")]
    NoSuchChoice {
        part: &'static str,
        field: &'static str,
    },
    #[error("{part} says something it cannot")]
    Wrong {
        part: &'static str,
        #[source]
        source: Wrong,
    },
    #[error("something is told by what is no id")]
    NotAnId,
    #[error("number {0} comes twice")]
    ComesTwice(u32),
    #[error("nothing has come by number {0}")]
    NeverCame(u32),
    #[error("{entity} belongs to {parent}, which was not told")]
    NoSuchParent { entity: Id, parent: Id },
    #[error("{entity} stands more than {deepest} deep, or belongs to itself")]
    TooDeep { entity: Id, deepest: usize },
    #[error("{entity} goes and leaves something behind that belongs to it")]
    LeavesSomething { entity: Id },
    #[error("more than {most} entities are told")]
    TooMany { most: usize },
}

type Result<T> = std::result::Result<T, Garbled>;

pub struct Wire<'a> {
    parts: Vec<&'a Registered>,
}

#[derive(Clone, Debug, PartialEq)]
struct Held {
    number: u32,
    written: Written,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    whole: Parts,
    entities: BTreeMap<Id, Held>,
    numbers: BTreeMap<u32, Id>,
    below: BTreeMap<Id, BTreeSet<Id>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Followed {
    pub whole: bool,
    pub changed: BTreeSet<Id>,
    pub placed: BTreeSet<Id>,
}

#[derive(Default)]
struct Next {
    whole: Option<Parts>,
    entities: BTreeMap<Id, Option<Held>>,
    numbers: BTreeMap<u32, Option<Id>>,
}

struct HungAnew<'a> {
    id: &'a Id,
    held: Option<&'a Held>,
    was: Option<&'a Id>,
    is: Option<&'a Id>,
}

fn hashed(hash: u64, bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .fold(hash, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(TIMES_OF_FNV)
        })
        .wrapping_mul(TIMES_OF_FNV)
}

fn tag_of(number: f64) -> u8 {
    let is_whole = number.fract() == 0.0
        && number.abs() < LARGEST_WHOLE_NUMBER
        && !(number == 0.0 && number.is_sign_negative());

    if is_whole {
        WHOLE_NUMBER
    } else if as_it_is_said(number as f32).to_bits() == number.to_bits() {
        SINGLE
    } else {
        DOUBLE
    }
}

fn number_packed(number: f64, tag: u8, into: &mut Vec<u8>) {
    match tag {
        WHOLE_NUMBER => into.pack_whole_number(number as i64),
        SINGLE => into.extend_from_slice(&(number as f32).to_le_bytes()),
        _ => into.extend_from_slice(&number.to_le_bytes()),
    }
}

fn number_unpacked(tag: u8, bytes: &mut Unpacked<'_>) -> Result<f64> {
    match tag {
        WHOLE_NUMBER => Ok(bytes.whole_number()? as f64),
        SINGLE => Ok(as_it_is_said(bytes.single()?)),
        DOUBLE => Ok(bytes.double()?),
        other => Err(Garbled::Tag(other)),
    }
}

fn value_packed(value: &Value, kind: Kind, into: &mut Vec<u8>) {
    match value {
        Value::Nothing => into.push(NOTHING),
        Value::Flag(flag) => into.push(if *flag { TRUE } else { FALSE }),

        Value::Number(number) => {
            let tag = tag_of(*number);

            into.push(tag);
            number_packed(*number, tag, into);
        }

        Value::Three(three) => {
            let tags = three.map(tag_of);
            let together = tags.iter().enumerate().fold(0, |together, (index, tag)| {
                together | (tag - WHOLE_NUMBER) << (index * BITS_OF_A_NUMBER)
            });

            into.extend_from_slice(&[THREE, together]);

            for (number, tag) in three.iter().zip(tags) {
                number_packed(*number, tag, into);
            }
        }

        Value::Text(text) => {
            let choice = match kind {
                Kind::OneOf(choices) => choices.iter().position(|choice| choice == text),
                _ => None,
            };

            if let Some(choice) = choice {
                into.push(CHOICE);
                into.pack_count(choice as u64);
            } else {
                into.push(TEXT);
                into.pack_text(text);
            }
        }
    }
}

fn value_unpacked(
    part: &Registered,
    field: usize,
    bytes: &mut Unpacked<'_>,
) -> Result<Option<Value>> {
    let field = part.fields[field];

    Ok(Some(match bytes.byte()? {
        UNSAID => return Ok(None),
        NOTHING => Value::Nothing,
        FALSE => Value::Flag(false),
        TRUE => Value::Flag(true),

        THREE => {
            let together = bytes.byte()?;
            let mut three = [0.0; 3];

            for (index, number) in three.iter_mut().enumerate() {
                let which = usize::from(together >> (index * BITS_OF_A_NUMBER) & 3);
                let tag = NUMBER_TAGS.get(which).ok_or(Garbled::Tag(together))?;

                *number = number_unpacked(*tag, bytes)?;
            }

            Value::Three(three)
        }

        TEXT => Value::Text(bytes.text()?.to_owned()),

        CHOICE => {
            let choice = bytes.count()?;
            let choices = match field.kind {
                Kind::OneOf(choices) => choices,
                _ => &[],
            };

            usize::try_from(choice)
                .ok()
                .and_then(|choice| choices.get(choice))
                .map(|choice| Value::Text((*choice).to_owned()))
                .ok_or(Garbled::NoSuchChoice {
                    part: part.name,
                    field: field.name,
                })?
        }

        tag => Value::Number(number_unpacked(tag, bytes)?),
    }))
}

fn text_packed(text: Option<&str>, into: &mut Vec<u8>) {
    match text {
        None => into.push(IS_NOTHING),

        Some(text) => {
            into.push(IS_SAID);
            into.pack_text(text);
        }
    }
}

fn text_unpacked(bytes: &mut Unpacked<'_>) -> Result<Option<String>> {
    match bytes.byte()? {
        IS_NOTHING => Ok(None),
        IS_SAID => Ok(Some(bytes.text()?.to_owned())),
        other => Err(Garbled::Tag(other)),
    }
}

fn id_unpacked(bytes: &mut Unpacked<'_>) -> Result<Id> {
    Id::new(bytes.text()?).ok_or(Garbled::NotAnId)
}

fn id_or_nothing_unpacked(bytes: &mut Unpacked<'_>) -> Result<Option<Id>> {
    text_unpacked(bytes)?
        .map(|id| Id::new(&id).ok_or(Garbled::NotAnId))
        .transpose()
}

fn differing(
    part: &Registered,
    before: Option<&Table>,
    after: &Table,
) -> Vec<(usize, Option<Value>)> {
    part.fields
        .iter()
        .enumerate()
        .filter_map(|(index, field)| {
            let was = before
                .and_then(|before| before.get(field.name))
                .and_then(Value::read);
            let is = after.get(field.name).and_then(Value::read);

            (was != is).then_some((index, is))
        })
        .collect()
}

impl<'a> Wire<'a> {
    pub fn of(registry: &'a Registry) -> Self {
        Self {
            parts: registry.parts().collect(),
        }
    }

    pub fn digest(&self) -> u64 {
        self.parts.iter().fold(FIRST_OF_FNV, |hash, part| {
            let hash = hashed(hash, part.name.as_bytes());
            let hash = hashed(hash, &part.version().to_le_bytes());

            part.fields.iter().fold(hash, |hash, field| {
                let kind = format!("{:?} {}", field.kind, field.may_be_nothing);

                hashed(hashed(hash, field.name.as_bytes()), kind.as_bytes())
            })
        })
    }

    fn parts_packed(&self, before: &Parts, after: &Parts) -> Vec<u8> {
        let mut told = Vec::new();
        let mut count = 0;

        for (index, part) in self.parts.iter().enumerate() {
            let (was, is) = (before.get(part.name), after.get(part.name));
            let is_taken = is.is_none();

            if was.is_none() && is_taken {
                continue;
            }

            let Some(is) = is else {
                count += 1;
                told.pack_count(index as u64 * 2 + 1);

                continue;
            };
            let differs = differing(part, was, is);

            if was.is_some() && differs.is_empty() {
                continue;
            }

            let mut which = vec![0_u8; part.fields.len().div_ceil(8)];

            for (field, _) in &differs {
                which[field / 8] |= 1 << (field % 8);
            }

            count += 1;
            told.pack_count(index as u64 * 2);
            told.extend_from_slice(&which);

            for (field, value) in &differs {
                match value {
                    Some(value) => value_packed(value, part.fields[*field].kind, &mut told),
                    None => told.push(UNSAID),
                }
            }
        }

        if count == 0 {
            return Vec::new();
        }

        let mut packed = Vec::with_capacity(told.len() + 1);

        packed.pack_count(count);
        packed.extend_from_slice(&told);
        packed
    }

    fn entity_packed(&self, before: &Written, after: &Written, into: &mut Vec<u8>) {
        let parts = self.parts_packed(&before.parts, &after.parts);
        let says = [
            (SAYS_ITS_NAME, before.name != after.name),
            (SAYS_ITS_PARENT, before.parent != after.parent),
            (SAYS_WHAT_IT_IS_FROM, before.from != after.from),
            (SAYS_ITS_PARTS, !parts.is_empty()),
            (SAYS_ITS_ORDER, before.order != after.order),
        ]
        .into_iter()
        .filter(|(_, differs)| *differs)
        .fold(0, |says, (which, _)| says | which);

        into.push(says);

        if says & SAYS_ITS_NAME != 0 {
            text_packed(after.name.as_deref(), into);
        }

        if says & SAYS_ITS_PARENT != 0 {
            text_packed(after.parent.as_ref().map(Id::as_str), into);
        }

        if says & SAYS_ITS_ORDER != 0 {
            text_packed(after.order.as_ref().map(Id::as_str), into);
        }

        if says & SAYS_WHAT_IT_IS_FROM != 0 {
            text_packed(after.from.as_deref(), into);
        }

        into.extend_from_slice(&parts);
    }

    pub fn packed(&self, telling: Telling<'_>, into: &mut Vec<u8>) {
        match telling {
            Telling::Whole { before, after } => {
                let parts = self.parts_packed(before, after);

                into.push(WHOLE);

                if parts.is_empty() {
                    into.pack_count(0);
                } else {
                    into.extend_from_slice(&parts);
                }
            }

            Telling::Comes {
                number,
                id,
                written,
            } => {
                into.push(COMES);
                into.pack_count(number.into());
                into.pack_text(id.as_str());
                self.entity_packed(&Written::default(), written, into);
            }

            Telling::Changes {
                number,
                before,
                after,
            } => {
                into.push(CHANGES);
                into.pack_count(number.into());
                self.entity_packed(before, after, into);
            }

            Telling::Goes { number } => {
                into.push(GOES);
                into.pack_count(number.into());
            }
        }
    }

    fn part_unpacked(
        &self,
        part: &Registered,
        before: Option<Table>,
        bytes: &mut Unpacked<'_>,
    ) -> Result<Table> {
        let which = bytes.taken(part.fields.len().div_ceil(8))?;
        let mut table = before.unwrap_or_default();

        for index in 0..which.len() * 8 {
            if which[index / 8] & 1 << (index % 8) == 0 {
                continue;
            }

            let field = part
                .fields
                .get(index)
                .ok_or(Garbled::NoSuchField { part: part.name })?;

            match value_unpacked(part, index, bytes)?.map(|value| value.said()) {
                Some(value) => {
                    table.insert(field.name.to_owned(), value);
                }

                None => {
                    table.remove(field.name);
                }
            }
        }

        part.check(&table).map_err(|source| Garbled::Wrong {
            part: part.name,
            source,
        })?;

        Ok(table)
    }

    fn parts_unpacked(&self, parts: &mut Parts, bytes: &mut Unpacked<'_>) -> Result<()> {
        for _ in 0..bytes.count()? {
            let which = bytes.count()?;
            let part = usize::try_from(which / 2)
                .ok()
                .and_then(|index| self.parts.get(index))
                .ok_or(Garbled::NoSuchPart(which / 2))?;
            let before = parts.remove(part.name);

            if which % 2 == 0 {
                let table = self.part_unpacked(part, before, bytes)?;

                parts.insert(part.name.to_owned(), table);
            }
        }

        Ok(())
    }

    fn entity_unpacked(&self, mut written: Written, bytes: &mut Unpacked<'_>) -> Result<Written> {
        let says = bytes.byte()?;

        if says & !EVERYTHING_IT_SAYS != 0 {
            return Err(Garbled::Says(says));
        }

        if says & SAYS_ITS_NAME != 0 {
            written.name = text_unpacked(bytes)?;
        }

        if says & SAYS_ITS_PARENT != 0 {
            written.parent = id_or_nothing_unpacked(bytes)?;
        }

        if says & SAYS_ITS_ORDER != 0 {
            written.order = id_or_nothing_unpacked(bytes)?;
        }

        if says & SAYS_WHAT_IT_IS_FROM != 0 {
            written.from = text_unpacked(bytes)?;
        }

        if says & SAYS_ITS_PARTS != 0 {
            self.parts_unpacked(&mut written.parts, bytes)?;
        }

        Ok(written)
    }

    fn one_unpacked(&self, seen: &Seen, next: &mut Next, bytes: &mut Unpacked<'_>) -> Result<()> {
        match bytes.byte()? {
            WHOLE => {
                let mut whole = next.whole.take().unwrap_or_else(|| seen.whole.clone());

                self.parts_unpacked(&mut whole, bytes)?;
                next.whole = Some(whole);
            }

            COMES => {
                let number = bytes.small_count()?;
                let id = id_unpacked(bytes)?;
                let written = self.entity_unpacked(Written::default(), bytes)?;

                if next.id_of(seen, number).is_some() {
                    return Err(Garbled::ComesTwice(number));
                }

                if seen.entities.len() + next.entities.len() >= MOST_TOLD {
                    return Err(Garbled::TooMany { most: MOST_TOLD });
                }

                if let Some(held) = next.held(seen, &id) {
                    let was = held.number;

                    next.numbers.insert(was, None);
                }

                next.numbers.insert(number, Some(id.clone()));
                next.entities.insert(id, Some(Held { number, written }));
            }

            CHANGES => {
                let number = bytes.small_count()?;
                let id = next
                    .id_of(seen, number)
                    .cloned()
                    .ok_or(Garbled::NeverCame(number))?;

                let before = next
                    .held(seen, &id)
                    .map(|held| held.written.clone())
                    .ok_or(Garbled::NeverCame(number))?;
                let written = self.entity_unpacked(before, bytes)?;

                next.entities.insert(id, Some(Held { number, written }));
            }

            GOES => {
                let number = bytes.small_count()?;

                if let Some(id) = next.id_of(seen, number).cloned() {
                    next.entities.insert(id, None);
                }

                next.numbers.insert(number, None);
            }

            other => return Err(Garbled::Kind(other)),
        }

        Ok(())
    }

    pub fn unpacked(&self, bytes: &[u8], seen: &mut Seen) -> Result<Followed> {
        let mut bytes = Unpacked(bytes);
        let mut next = Next::default();

        while !bytes.is_over() {
            self.one_unpacked(seen, &mut next, &mut bytes)?;
        }

        next.is_a_forest(seen)?;

        Ok(seen.goes_on_to(next))
    }
}

impl Next {
    fn id_of<'a>(&'a self, seen: &'a Seen, number: u32) -> Option<&'a Id> {
        match self.numbers.get(&number) {
            Some(id) => id.as_ref(),
            None => seen.numbers.get(&number),
        }
    }

    fn held<'a>(&'a self, seen: &'a Seen, id: &Id) -> Option<&'a Held> {
        match self.entities.get(id) {
            Some(held) => held.as_ref(),
            None => seen.entities.get(id),
        }
    }

    fn hung_anew<'a>(&'a self, seen: &'a Seen) -> Vec<HungAnew<'a>> {
        self.entities
            .iter()
            .map(|(id, held)| HungAnew {
                id,
                held: held.as_ref(),
                was: seen
                    .entities
                    .get(id)
                    .and_then(|held| held.written.parent.as_ref()),
                is: held.as_ref().and_then(|held| held.written.parent.as_ref()),
            })
            .filter(|hung| hung.was != hung.is || hung.held.is_none())
            .collect()
    }

    fn is_a_forest(&self, seen: &Seen) -> Result<()> {
        let hung_anew = self.hung_anew(seen);
        let mut below: BTreeMap<&Id, BTreeSet<&Id>> = BTreeMap::new();

        for hung in &hung_anew {
            for parent in [Some(hung.id), hung.was, hung.is].into_iter().flatten() {
                below
                    .entry(parent)
                    .or_insert_with(|| seen.below.get(parent).into_iter().flatten().collect());
            }
        }

        for hung in &hung_anew {
            if let Some(below) = hung.was.and_then(|was| below.get_mut(was)) {
                below.remove(hung.id);
            }

            if let Some(below) = hung.is.and_then(|is| below.get_mut(is)) {
                below.insert(hung.id);
            }
        }

        let children = |id: &Id| -> Vec<&Id> {
            below.get(id).map_or_else(
                || seen.below.get(id).into_iter().flatten().collect(),
                |below| below.iter().copied().collect(),
            )
        };

        for hung in &hung_anew {
            let below = children(hung.id);

            if hung.held.is_none() {
                if !below.is_empty() {
                    return Err(Garbled::LeavesSomething {
                        entity: hung.id.clone(),
                    });
                }

                continue;
            }

            let depth = self.depth_under(seen, hung)?;
            let mut left: Vec<(&Id, usize)> =
                below.into_iter().map(|child| (child, depth + 1)).collect();

            while let Some((child, depth)) = left.pop() {
                if depth > DEEPEST {
                    return Err(hung.too_deep());
                }

                left.extend(children(child).into_iter().map(|child| (child, depth + 1)));
            }
        }

        Ok(())
    }

    fn depth_under(&self, seen: &Seen, hung: &HungAnew<'_>) -> Result<usize> {
        let mut depth = 0;
        let mut above = hung.is;

        while let Some(parent) = above {
            depth += 1;

            if depth > DEEPEST {
                return Err(hung.too_deep());
            }

            above = self
                .held(seen, parent)
                .ok_or_else(|| Garbled::NoSuchParent {
                    entity: hung.id.clone(),
                    parent: parent.clone(),
                })?
                .written
                .parent
                .as_ref();
        }

        Ok(depth)
    }
}

impl HungAnew<'_> {
    fn too_deep(&self) -> Garbled {
        Garbled::TooDeep {
            entity: self.id.clone(),
            deepest: DEEPEST,
        }
    }
}

impl Seen {
    pub const fn whole(&self) -> &Parts {
        &self.whole
    }

    pub fn len(&self) -> usize {
        self.entities.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }

    pub fn ids(&self) -> impl Iterator<Item = &Id> {
        self.entities.keys()
    }

    pub fn written(&self, id: &Id) -> Option<&Written> {
        self.entities.get(id).map(|held| &held.written)
    }

    pub fn id(&self, number: u32) -> Option<&Id> {
        self.numbers.get(&number)
    }

    fn hangs(&mut self, id: &Id, from: Option<&Id>, to: Option<&Id>) {
        if from == to {
            return;
        }

        if let Some(from) = from
            && let Some(below) = self.below.get_mut(from)
        {
            below.remove(id);

            if below.is_empty() {
                self.below.remove(from);
            }
        }

        if let Some(to) = to {
            self.below.entry(to.clone()).or_default().insert(id.clone());
        }
    }

    fn goes_on_to(&mut self, next: Next) -> Followed {
        let whole = next.whole.is_some();
        let mut changed = BTreeSet::new();
        let mut placed = BTreeSet::new();

        if let Some(whole) = next.whole {
            self.whole = whole;
        }

        for (id, held) in next.entities {
            let was = self.entities.get(&id);
            let [hung_from, hangs_from] =
                [was, held.as_ref()].map(|held| held.and_then(|held| held.written.parent.clone()));
            let [stood, stands] = [was, held.as_ref()]
                .map(|held| held.and_then(|held| held.written.parts.get(Place::NAME)));

            let stands_where_it_was_told = was.is_some() && was == held.as_ref();

            if stood != stands || stands_where_it_was_told {
                placed.insert(id.clone());
            }

            self.hangs(&id, hung_from.as_ref(), hangs_from.as_ref());

            match held {
                Some(held) => self.entities.insert(id.clone(), held),
                None => self.entities.remove(&id),
            };

            changed.insert(id);
        }

        for (number, id) in next.numbers {
            match id {
                Some(id) => self.numbers.insert(number, id),
                None => self.numbers.remove(&number),
            };
        }

        Followed {
            whole,
            changed,
            placed,
        }
    }
}

#[cfg(test)]
mod tests;
