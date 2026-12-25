use std::{collections::BTreeMap, str};

use glam::{DVec3, Vec3};
use laurus_input::{FromAfar, Player, Word, is_a_word};
use laurus_net::PART_BYTES;
use laurus_physics::Hands;
use laurus_scene::{Id, Packs, Unpacked, Unpacking};

use crate::net::moves::{FARTHEST as FARTHEST_ANYTHING_IS, flag};

pub type Holds = BTreeMap<Word, FromAfar>;

pub const MOST_ACTIONS: usize = 64;
pub const MOST_NAME_BYTES: usize = 64;
pub const MOST_STEPS_TOLD: usize = 6;
pub const MOST_TOLD_UNTIL_HEARD: usize = 4;
pub const FARTHEST: f32 = 1.0e4;
pub const ROOM: usize = PART_BYTES - 1;

const PARTS_OF_A_METRE: f32 = 1024.0;
const FURTHEST_WISH: i64 = (FARTHEST * PARTS_OF_A_METRE) as i64;
const TURNS_OF_A_BEARING: f32 = 65_536.0;
const TURNS_OF_A_PITCH: f32 = 32_767.0;

const HELD: u8 = 1;
const LEANS: u8 = 2;
const NOBODY: u8 = 0;

const HOLDS_THE_SAME: u8 = 1;
const DOES_THE_SAME: u8 = 1 << 1;
const GETS_IN: u8 = 1 << 2;
const GETS_OUT: u8 = 1 << 3;
const LANDS: u8 = 1 << 4;
const SKIPS: u8 = 1 << 5;
const ANSWERS: u8 = 1 << 6;
const EVERY_FLAG: u8 =
    HOLDS_THE_SAME | DOES_THE_SAME | GETS_IN | GETS_OUT | LANDS | SKIPS | ANSWERS;

const NOTHING: u8 = 0;
const WALKS: u8 = 1;
const DRIVES: u8 = 2;
const FLIES: u8 = 3;
const WHAT_IS_DONE: u8 = 3;
const LOOKS: u8 = 1 << 2;
const CROUCHES: u8 = 1 << 3;
const LEAPS: u8 = 1 << 4;
const HOLDS_THE_HANDBRAKE: u8 = 1 << 5;
const SHIFTS_UP: u8 = 1 << 6;
const SHIFTS_DOWN: u8 = 1 << 7;

const PARTS_OF_A_LEVER: f32 = 127.0;
const PARTS_OF_A_METRE_FLOWN: f64 = 1024.0;
const BYTES_OF_AN_ACTION: usize = 10;
const BYTES_OF_A_STEP_WITHOUT_ITS_ACTIONS: usize = 64;
const BYTES_BESIDE_THE_ACTIONS: usize =
    BYTES_OF_A_STEP_WITHOUT_ITS_ACTIONS * (1 + MOST_TOLD_UNTIL_HEARD);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Garbled {
    Unpacking(Unpacking),
    TooLong { bytes: usize },
    TooMany { actions: u8 },
    TooManySteps { steps: u8 },
    BeforeTheFirst { number: u32, steps: u8 },
    OutOfOrder { number: u32 },
    NothingThatMustBeHeard { number: u32 },
    NameLength { bytes: u8 },
    NotAWord,
    NotAnId,
    Twice,
    Flags(u8),
    TooFar,
    NoSuchPlayer(u8),
}

#[derive(Debug, PartialEq)]
pub struct Written {
    pub bytes: Vec<u8>,
    pub left_out: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wish {
    way: [i64; 3],
    leaps: f32,
    pub crouches: bool,
    looks: Looks,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Looks(Option<[u16; 2]>);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Levers {
    throttle: i8,
    steer: i8,
    handbrake: bool,
    shifts: i8,
    looks: Looks,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flight([i64; 3]);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Does {
    #[default]
    Nothing,
    Walks(Wish),
    Drives(Levers),
    Flies(Flight),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gets {
    In,
    Out,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stepped {
    pub number: u32,
    pub holds: Holds,
    pub does: Does,
    pub gets: Option<Gets>,
    pub lands: Option<DVec3>,
    pub skips: Option<u32>,
    pub answers: Option<Answered>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answered {
    pub story: Id,
    pub question: u32,
    pub answer: Id,
}

impl From<Unpacking> for Garbled {
    fn from(source: Unpacking) -> Self {
        Self::Unpacking(source)
    }
}

impl Stepped {
    pub fn must_be_heard(&self) -> bool {
        self.gets.is_some() || self.lands.is_some() || self.answers.is_some() || self.does.shifts()
    }
}

fn within_bounds(number: f32) -> f32 {
    if number.is_finite() {
        number.clamp(-FARTHEST, FARTHEST)
    } else {
        0.0
    }
}

fn single_within_bounds(bytes: &mut Unpacked<'_>) -> Result<f32, Garbled> {
    let number = bytes.single()?;

    if number.abs() > FARTHEST {
        Err(Garbled::TooFar)
    } else {
        Ok(number)
    }
}

impl Looks {
    pub fn at([bearing, pitch]: [f32; 2]) -> Self {
        let turned = within_bounds(bearing).rem_euclid(360.0) / 360.0;
        let raised = within_bounds(pitch).clamp(-90.0, 90.0) / 90.0;

        Self(Some([
            (turned * TURNS_OF_A_BEARING).round() as u32 as u16,
            ((raised * TURNS_OF_A_PITCH).round() as i16) as u16,
        ]))
    }

    pub fn read(self) -> Option<[f32; 2]> {
        self.0.map(|[bearing, pitch]| {
            [
                f32::from(bearing) * 360.0 / TURNS_OF_A_BEARING,
                (f32::from(pitch as i16) * 90.0 / TURNS_OF_A_PITCH).clamp(-90.0, 90.0),
            ]
        })
    }

    const fn flags(self) -> u8 {
        flag(LOOKS, self.0.is_some())
    }

    fn packed(self, into: &mut Vec<u8>) {
        for part in self.0.into_iter().flatten() {
            into.extend_from_slice(&part.to_le_bytes());
        }
    }

    fn unpacked(flags: u8, bytes: &mut Unpacked<'_>) -> Result<Self, Garbled> {
        if flags & LOOKS == 0 {
            Ok(Self::default())
        } else {
            Ok(Self(Some([bytes.short()?, bytes.short()?])))
        }
    }
}

impl Wish {
    pub fn of(wanted: Vec3, leaps: f32, crouches: bool, looks: Looks) -> Self {
        Self {
            way: wanted
                .to_array()
                .map(|along| (within_bounds(along) * PARTS_OF_A_METRE).round() as i64),
            leaps: within_bounds(leaps).max(0.0),
            crouches,
            looks,
        }
    }

    pub fn wanted(&self) -> Vec3 {
        Vec3::from(self.way.map(|along| along as f32 / PARTS_OF_A_METRE))
    }

    pub const fn leaps(&self) -> f32 {
        self.leaps
    }

    fn flags(&self) -> u8 {
        WALKS | flag(CROUCHES, self.crouches) | flag(LEAPS, self.leaps > 0.0) | self.looks.flags()
    }

    fn packed(&self, into: &mut Vec<u8>) {
        for along in self.way {
            into.pack_whole_number(along);
        }

        if self.leaps > 0.0 {
            into.extend_from_slice(&self.leaps.to_le_bytes());
        }

        self.looks.packed(into);
    }

    fn unpacked(flags: u8, bytes: &mut Unpacked<'_>) -> Result<Self, Garbled> {
        let mut way = [0; 3];

        for along in &mut way {
            *along = bytes.whole_number()?;

            if along.unsigned_abs() > FURTHEST_WISH as u64 {
                return Err(Garbled::TooFar);
            }
        }

        let leaps = if flags & LEAPS == 0 {
            0.0
        } else {
            let leaps = single_within_bounds(bytes)?;

            if leaps <= 0.0 {
                return Err(Garbled::Flags(flags));
            }

            leaps
        };

        Ok(Self {
            way,
            leaps,
            crouches: flags & CROUCHES != 0,
            looks: Looks::unpacked(flags, bytes)?,
        })
    }
}

impl Levers {
    pub fn of(hands: &Hands, looks: Looks) -> Self {
        let pulled =
            |by: f32| (within_bounds(by).clamp(-1.0, 1.0) * PARTS_OF_A_LEVER).round() as i8;

        Self {
            throttle: pulled(hands.throttle),
            steer: pulled(hands.steer),
            handbrake: hands.handbrake,
            shifts: hands.shifts.signum(),
            looks,
        }
    }

    pub fn hands(&self) -> Hands {
        let pulled = |by: i8| (f32::from(by) / PARTS_OF_A_LEVER).clamp(-1.0, 1.0);

        Hands {
            throttle: pulled(self.throttle),
            steer: pulled(self.steer),
            handbrake: self.handbrake,
            shifts: self.shifts,
        }
    }

    const fn flags(&self) -> u8 {
        DRIVES
            | flag(HOLDS_THE_HANDBRAKE, self.handbrake)
            | flag(SHIFTS_UP, self.shifts > 0)
            | flag(SHIFTS_DOWN, self.shifts < 0)
            | self.looks.flags()
    }

    fn packed(&self, into: &mut Vec<u8>) {
        into.extend_from_slice(&[self.throttle as u8, self.steer as u8]);
        self.looks.packed(into);
    }

    fn unpacked(flags: u8, bytes: &mut Unpacked<'_>) -> Result<Self, Garbled> {
        let shifts = match (flags & SHIFTS_UP != 0, flags & SHIFTS_DOWN != 0) {
            (true, true) => return Err(Garbled::Flags(flags)),
            (true, false) => 1,
            (false, true) => -1,
            (false, false) => 0,
        };

        Ok(Self {
            throttle: bytes.byte()? as i8,
            steer: bytes.byte()? as i8,
            handbrake: flags & HOLDS_THE_HANDBRAKE != 0,
            shifts,
            looks: Looks::unpacked(flags, bytes)?,
        })
    }
}

impl Flight {
    pub fn at(at: DVec3) -> Self {
        Self(at.to_array().map(|along| {
            let along = if along.is_finite() { along } else { 0.0 };

            (along.clamp(-FARTHEST_ANYTHING_IS, FARTHEST_ANYTHING_IS) * PARTS_OF_A_METRE_FLOWN)
                .round() as i64
        }))
    }

    pub fn looks_from(&self) -> DVec3 {
        DVec3::from(self.0.map(|along| along as f64 / PARTS_OF_A_METRE_FLOWN))
    }

    fn packed(&self, into: &mut Vec<u8>) {
        for along in self.0 {
            into.pack_whole_number(along);
        }
    }

    fn unpacked(bytes: &mut Unpacked<'_>) -> Result<Self, Garbled> {
        let mut at = [0; 3];

        for along in &mut at {
            *along = bytes.whole_number()?;

            if along.unsigned_abs() > (FARTHEST_ANYTHING_IS * PARTS_OF_A_METRE_FLOWN) as u64 {
                return Err(Garbled::TooFar);
            }
        }

        Ok(Self(at))
    }
}

impl Does {
    pub fn looks(&self) -> Option<[f32; 2]> {
        match self {
            Self::Walks(wish) => wish.looks.read(),
            Self::Drives(levers) => levers.looks.read(),
            Self::Nothing | Self::Flies(_) => None,
        }
    }

    const fn shifts(&self) -> bool {
        match self {
            Self::Drives(levers) => levers.shifts != 0,
            Self::Nothing | Self::Walks(_) | Self::Flies(_) => false,
        }
    }

    pub const fn walks(&self) -> Option<&Wish> {
        match self {
            Self::Walks(wish) => Some(wish),
            Self::Nothing | Self::Drives(_) | Self::Flies(_) => None,
        }
    }

    fn packed(&self, into: &mut Vec<u8>) {
        into.push(match self {
            Self::Nothing => NOTHING,
            Self::Walks(wish) => wish.flags(),
            Self::Drives(levers) => levers.flags(),
            Self::Flies(_) => FLIES,
        });

        match self {
            Self::Nothing => {}
            Self::Walks(wish) => wish.packed(into),
            Self::Drives(levers) => levers.packed(into),
            Self::Flies(flight) => flight.packed(into),
        }
    }

    fn unpacked(bytes: &mut Unpacked<'_>) -> Result<Self, Garbled> {
        let flags = bytes.byte()?;
        let known = match flags & WHAT_IS_DONE {
            WALKS => LOOKS | CROUCHES | LEAPS,
            DRIVES => LOOKS | HOLDS_THE_HANDBRAKE | SHIFTS_UP | SHIFTS_DOWN,
            _ => 0,
        };

        if flags & !(WHAT_IS_DONE | known) != 0 {
            return Err(Garbled::Flags(flags));
        }

        match flags & WHAT_IS_DONE {
            WALKS => Wish::unpacked(flags, bytes).map(Self::Walks),
            DRIVES => Levers::unpacked(flags, bytes).map(Self::Drives),
            FLIES => Flight::unpacked(bytes).map(Self::Flies),
            _ => Ok(Self::Nothing),
        }
    }
}

fn landing_packed(lands: Option<DVec3>, into: &mut Vec<u8>) {
    for along in lands.iter().flat_map(DVec3::to_array) {
        into.extend_from_slice(&along.to_le_bytes());
    }
}

fn landing_unpacked(bytes: &mut Unpacked<'_>) -> Result<DVec3, Garbled> {
    let mut at = DVec3::ZERO;

    for along in at.as_mut() {
        *along = bytes.double()?;

        if along.abs() > FARTHEST_ANYTHING_IS {
            return Err(Garbled::TooFar);
        }
    }

    Ok(at)
}

fn held_packed(from: &FromAfar, into: &mut Vec<u8>) {
    let by = from.by.map(within_bounds);
    let leans = by != [0.0; 2];
    let flags = flag(HELD, from.held) | flag(LEANS, leans);

    into.extend_from_slice(&[flags, from.presses]);

    if leans {
        for part in by {
            into.extend_from_slice(&part.to_le_bytes());
        }
    }
}

fn held_unpacked(bytes: &mut Unpacked<'_>) -> Result<FromAfar, Garbled> {
    let flags = bytes.byte()?;
    let presses = bytes.byte()?;

    if flags & !(HELD | LEANS) != 0 {
        return Err(Garbled::Flags(flags));
    }

    let by = if flags & LEANS == 0 {
        [0.0; 2]
    } else {
        [single_within_bounds(bytes)?, single_within_bounds(bytes)?]
    };

    Ok(FromAfar {
        held: flags & HELD != 0,
        presses,
        by,
    })
}

fn answer_packed(answers: Option<&Answered>, into: &mut Vec<u8>) {
    if let Some(answered) = answers {
        into.pack_text(answered.story.as_str());
        into.pack_count(answered.question.into());
        into.pack_text(answered.answer.as_str());
    }
}

fn id_unpacked(bytes: &mut Unpacked<'_>) -> Result<Id, Garbled> {
    Id::new(bytes.text()?).ok_or(Garbled::NotAnId)
}

fn answer_where_flagged(flags: u8, bytes: &mut Unpacked<'_>) -> Result<Option<Answered>, Garbled> {
    if flags & ANSWERS == 0 {
        return Ok(None);
    }

    Ok(Some(Answered {
        story: id_unpacked(bytes)?,
        question: bytes.small_count()?,
        answer: id_unpacked(bytes)?,
    }))
}

fn bytes_of_the_answers(steps: &[Stepped]) -> usize {
    let mut bytes = Vec::new();

    for step in steps {
        answer_packed(step.answers.as_ref(), &mut bytes);
    }

    bytes.len()
}

fn names_told(holds: &Holds, taken_by_answers: usize) -> Vec<&Word> {
    let mut room = ROOM.saturating_sub(BYTES_BESIDE_THE_ACTIONS + taken_by_answers);

    holds
        .keys()
        .filter(|action| is_a_word(action) && action.len() <= MOST_NAME_BYTES)
        .filter(|action| {
            let takes = 1 + action.len() + BYTES_OF_AN_ACTION;
            let fits = takes <= room;

            if fits {
                room -= takes;
            }

            fits
        })
        .take(MOST_ACTIONS)
        .collect()
}

fn flags_of_what_must_be_heard(step: &Stepped) -> u8 {
    flag(GETS_IN, step.gets == Some(Gets::In))
        | flag(GETS_OUT, step.gets == Some(Gets::Out))
        | flag(LANDS, step.lands.is_some())
        | flag(ANSWERS, step.answers.is_some())
}

fn told_until_heard_packed(earlier: &[&Stepped], first: u32, into: &mut Vec<u8>) {
    if earlier.is_empty() {
        return;
    }

    into.push(earlier.len() as u8);

    for step in earlier {
        into.pack_count((first - step.number).into());
        into.push(flags_of_what_must_be_heard(step));
        step.does.packed(into);
        landing_packed(step.lands, into);
        answer_packed(step.answers.as_ref(), into);
    }
}

fn steps_packed(names: &[&Word], steps: &[Stepped]) -> Vec<u8> {
    let mut bytes = vec![names.len() as u8];

    for name in names {
        bytes.push(name.len() as u8);
        bytes.extend_from_slice(name.as_bytes());
    }

    bytes.push(steps.len() as u8);
    bytes.pack_count(steps.last().map_or(0, |step| step.number).into());

    let held = |step: &Stepped, name: &Word| step.holds.get(name).copied().unwrap_or_default();
    let mut before: Option<&Stepped> = None;

    for step in steps {
        let holds_the_same = before.is_some_and(|before| {
            names
                .iter()
                .all(|name| held(before, name) == held(step, name))
        });
        let does_the_same = before.is_some_and(|before| before.does == step.does);

        bytes.push(
            flag(HOLDS_THE_SAME, holds_the_same)
                | flag(DOES_THE_SAME, does_the_same)
                | flags_of_what_must_be_heard(step)
                | flag(SKIPS, step.skips.is_some()),
        );

        if !holds_the_same {
            for name in names {
                held_packed(&held(step, name), &mut bytes);
            }
        }

        if !does_the_same {
            step.does.packed(&mut bytes);
        }

        landing_packed(step.lands, &mut bytes);

        if let Some(skips) = step.skips {
            bytes.pack_count(skips.into());
        }

        answer_packed(step.answers.as_ref(), &mut bytes);

        before = Some(step);
    }

    bytes
}

fn newest_that_must_be_heard(earlier: &[Stepped]) -> Vec<&Stepped> {
    let all: Vec<&Stepped> = earlier.iter().filter(|step| step.must_be_heard()).collect();
    let left_out = all.len().saturating_sub(MOST_TOLD_UNTIL_HEARD);

    all[left_out..].to_vec()
}

pub fn written(steps: &[Stepped]) -> Written {
    let Some(newest) = steps.last() else {
        return Written {
            bytes: vec![0; 3],
            left_out: 0,
        };
    };

    let names = names_told(&newest.holds, bytes_of_the_answers(steps));
    let alike = steps
        .iter()
        .rev()
        .zip((0..=newest.number).rev())
        .take(MOST_STEPS_TOLD)
        .take_while(|(step, number)| {
            step.number == *number && step.holds.keys().eq(newest.holds.keys())
        })
        .count();

    let bytes = (1..=alike)
        .rev()
        .map(|told| {
            let (earlier, last) = steps.split_at(steps.len() - told);
            let mut bytes = steps_packed(&names, last);

            told_until_heard_packed(
                &newest_that_must_be_heard(earlier),
                last[0].number,
                &mut bytes,
            );
            bytes
        })
        .find(|bytes| bytes.len() <= ROOM)
        .unwrap_or_default();

    Written {
        bytes,
        left_out: newest.holds.len() - names.len(),
    }
}

fn names_unpacked(bytes: &mut Unpacked<'_>) -> Result<Vec<Word>, Garbled> {
    let actions = bytes.byte()?;

    if usize::from(actions) > MOST_ACTIONS {
        return Err(Garbled::TooMany { actions });
    }

    let mut names: Vec<Word> = Vec::with_capacity(actions.into());

    for _ in 0..actions {
        let length = bytes.byte()?;

        if length == 0 || usize::from(length) > MOST_NAME_BYTES {
            return Err(Garbled::NameLength { bytes: length });
        }

        let name = str::from_utf8(bytes.taken(length.into())?)
            .ok()
            .filter(|name| is_a_word(name))
            .ok_or(Garbled::NotAWord)?;

        if names.iter().any(|known| known == name) {
            return Err(Garbled::Twice);
        }

        names.push(name.to_owned().into());
    }

    Ok(names)
}

fn gets_unpacked(flags: u8) -> Result<Option<Gets>, Garbled> {
    match (flags & GETS_IN != 0, flags & GETS_OUT != 0) {
        (true, true) => Err(Garbled::Flags(flags)),
        (true, false) => Ok(Some(Gets::In)),
        (false, true) => Ok(Some(Gets::Out)),
        (false, false) => Ok(None),
    }
}

fn landing_where_flagged(flags: u8, bytes: &mut Unpacked<'_>) -> Result<Option<DVec3>, Garbled> {
    (flags & LANDS != 0)
        .then(|| landing_unpacked(bytes))
        .transpose()
}

fn told_until_heard_unpacked(
    first: &Stepped,
    bytes: &mut Unpacked<'_>,
) -> Result<Vec<Stepped>, Garbled> {
    let count = bytes.byte()?;

    if count == 0 || usize::from(count) > MOST_TOLD_UNTIL_HEARD {
        return Err(Garbled::TooManySteps { steps: count });
    }

    let mut earlier: Vec<Stepped> = Vec::with_capacity(count.into());

    for _ in 0..count {
        let number = first.number.saturating_sub(bytes.small_count()?);
        let flags = bytes.byte()?;
        let comes_after = earlier.last().map_or(0, |before| before.number);

        if flags & !(GETS_IN | GETS_OUT | LANDS | ANSWERS) != 0 {
            return Err(Garbled::Flags(flags));
        }

        if number <= comes_after || number >= first.number {
            return Err(Garbled::OutOfOrder { number });
        }

        let step = Stepped {
            number,
            holds: first.holds.clone(),
            gets: gets_unpacked(flags)?,
            does: Does::unpacked(bytes)?,
            lands: landing_where_flagged(flags, bytes)?,
            skips: None,
            answers: answer_where_flagged(flags, bytes)?,
        };

        if !step.must_be_heard() {
            return Err(Garbled::NothingThatMustBeHeard { number });
        }

        earlier.push(step);
    }

    Ok(earlier)
}

pub fn read(bytes: &[u8]) -> Result<Vec<Stepped>, Garbled> {
    if bytes.len() > ROOM {
        return Err(Garbled::TooLong { bytes: bytes.len() });
    }

    let mut bytes = Unpacked(bytes);

    let names = names_unpacked(&mut bytes)?;
    let count = bytes.byte()?;
    let newest = bytes.small_count()?;

    if usize::from(count) > MOST_STEPS_TOLD {
        return Err(Garbled::TooManySteps { steps: count });
    }

    let first = (newest + 1)
        .checked_sub(count.into())
        .filter(|_| newest < u32::MAX)
        .ok_or(Garbled::BeforeTheFirst {
            number: newest,
            steps: count,
        })?;
    let mut steps: Vec<Stepped> = Vec::with_capacity(count.into());

    for number in first..first + u32::from(count) {
        let flags = bytes.byte()?;
        let before = steps.last();

        let copies = flags & (HOLDS_THE_SAME | DOES_THE_SAME) != 0;
        let gets = gets_unpacked(flags)?;

        if flags & !EVERY_FLAG != 0 || copies && before.is_none() {
            return Err(Garbled::Flags(flags));
        }

        let holds = match before {
            Some(before) if flags & HOLDS_THE_SAME != 0 => before.holds.clone(),

            _ => names
                .iter()
                .map(|name| Ok((name.clone(), held_unpacked(&mut bytes)?)))
                .collect::<Result<_, Garbled>>()?,
        };
        let does = match before {
            Some(before) if flags & DOES_THE_SAME != 0 => before.does,
            _ => Does::unpacked(&mut bytes)?,
        };
        let lands = landing_where_flagged(flags, &mut bytes)?;
        let skips = if flags & SKIPS == 0 {
            None
        } else {
            Some(bytes.small_count()?)
        };
        let answers = answer_where_flagged(flags, &mut bytes)?;

        steps.push(Stepped {
            number,
            holds,
            does,
            gets,
            lands,
            skips,
            answers,
        });
    }

    let mut all = match steps.first() {
        Some(first) if !bytes.is_over() => told_until_heard_unpacked(first, &mut bytes)?,
        _ => Vec::new(),
    };

    bytes.ended()?;
    all.append(&mut steps);

    if all.iter().filter(|step| step.answers.is_some()).count() > 1 {
        return Err(Garbled::Twice);
    }

    Ok(all)
}

pub fn seat_written(plays: Option<Player>) -> [u8; 1] {
    [plays.map_or(NOBODY, Player::number)]
}

pub fn seat_read(bytes: &[u8]) -> Result<Option<Player>, Garbled> {
    let mut bytes = Unpacked(bytes);

    let number = bytes.byte()?;

    bytes.ended()?;

    match number {
        NOBODY => Ok(None),
        number => Player::numbered(number)
            .map(Some)
            .ok_or(Garbled::NoSuchPlayer(number)),
    }
}

#[cfg(test)]
mod tests;
