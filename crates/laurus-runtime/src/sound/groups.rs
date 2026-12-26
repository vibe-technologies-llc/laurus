use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    sync::Arc,
};

use bevy_ecs::{resource::Resource, world::World};
use laurus_audio::{Group, MOST_GROUPS, Ways};
use laurus_scene::{ALL_GROUPS, is_a_group_name};
use parking_lot::Mutex;

use super::{GROUPS, Sound};
use crate::films::Video;

pub const MOST_OWN_GROUPS: usize = MOST_GROUPS - GROUPS.len();
const OF_EFFECTS: usize = 0;
const MOST_UNKNOWN_TOLD: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GroupLeftOut {
    NotAName { name: String },
    NameIsTaken { name: String },
    OfNoGroup { name: String, of: String },
    PastTheMost { name: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum WhatComesOfIt {
    CountsAs(&'static str),
    TreatsNothing,
    GivesNoWay,
}

pub trait HeardInAGroup: Default {
    fn group(&self) -> &str;
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Own {
    name: String,
    of: usize,
}

#[derive(Clone, Debug, Default, Resource)]
pub struct SoundGroups {
    own: Arc<[Own]>,
    left_out: Arc<[GroupLeftOut]>,
    unknown_told: Arc<Mutex<BTreeSet<(String, WhatComesOfIt)>>>,
}

fn among_the_five(name: &str) -> Option<usize> {
    GROUPS.iter().position(|group| *group == name)
}

fn taken_in(name: &str, of: &str, held: usize) -> Result<Own, GroupLeftOut> {
    let named = || name.to_owned();

    if among_the_five(name).is_some() || name == ALL_GROUPS {
        return Err(GroupLeftOut::NameIsTaken { name: named() });
    }

    if !is_a_group_name(name) {
        return Err(GroupLeftOut::NotAName { name: named() });
    }

    let Some(of) = among_the_five(of) else {
        return Err(GroupLeftOut::OfNoGroup {
            name: named(),
            of: of.to_owned(),
        });
    };

    if held >= MOST_OWN_GROUPS {
        return Err(GroupLeftOut::PastTheMost { name: named() });
    }

    Ok(Own { name: named(), of })
}

pub(crate) fn usual_group_of<Part: HeardInAGroup>() -> &'static str {
    GROUPS[among_the_five(Part::default().group()).unwrap_or(OF_EFFECTS)]
}

pub(crate) fn heeds_the_groups(world: &mut World, said: &BTreeMap<String, String>) {
    let groups = SoundGroups::of(said);

    if world.get_resource::<SoundGroups>() == Some(&groups) {
        return;
    }

    for left_out in groups.left_out() {
        tracing::warn!(%left_out, "a group of sounds of the project is left out");
    }

    world.insert_resource(groups);
}

impl GroupLeftOut {
    pub fn name(&self) -> &str {
        match self {
            Self::NotAName { name }
            | Self::NameIsTaken { name }
            | Self::OfNoGroup { name, .. }
            | Self::PastTheMost { name } => name,
        }
    }
}

impl fmt::Display for GroupLeftOut {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the group of sounds {} is left out: ",
            self.name()
        )?;

        match self {
            Self::NotAName { .. } => formatter
                .write_str("a name is of small letters, digits and underlines, at most 32 of them"),

            Self::NameIsTaken { .. } => formatter.write_str("the engine has that name for its own"),

            Self::OfNoGroup { of, .. } => write!(
                formatter,
                "it is of {of}, which is none of {}",
                GROUPS.join(", ")
            ),

            Self::PastTheMost { .. } => write!(
                formatter,
                "a project has at most {MOST_OWN_GROUPS} groups of its own"
            ),
        }
    }
}

impl HeardInAGroup for Sound {
    fn group(&self) -> &str {
        &self.group
    }
}

impl HeardInAGroup for Video {
    fn group(&self) -> &str {
        &self.group
    }
}

impl fmt::Display for WhatComesOfIt {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CountsAs(group) => write!(formatter, "what is heard in it counts as {group}"),
            Self::TreatsNothing => formatter.write_str("it treats nothing"),
            Self::GivesNoWay => formatter.write_str("it gives no way"),
        }
    }
}

impl PartialEq for SoundGroups {
    fn eq(&self, other: &Self) -> bool {
        self.own == other.own && self.left_out == other.left_out
    }
}

impl SoundGroups {
    pub fn of(said: &BTreeMap<String, String>) -> Self {
        let mut own = Vec::new();
        let mut left_out = Vec::new();

        for (name, of) in said {
            match taken_in(name, of, own.len()) {
                Ok(group) => own.push(group),
                Err(why) => left_out.push(why),
            }
        }

        Self {
            own: own.into(),
            left_out: left_out.into(),
            unknown_told: Arc::default(),
        }
    }

    pub fn left_out(&self) -> &[GroupLeftOut] {
        &self.left_out
    }

    pub fn own(&self) -> impl Iterator<Item = &str> {
        self.own.iter().map(|group| group.name.as_str())
    }

    pub fn has(&self, name: &str) -> bool {
        among_the_five(name).is_some() || self.own().any(|own| own == name)
    }

    pub fn of_the_five<Part: HeardInAGroup>(&self, part: &Part) -> &'static str {
        self.five_of(self.number_heard_in(part))
    }

    pub(crate) fn mixed_as<Part: HeardInAGroup>(&self, part: &Part) -> Option<Group> {
        Group::numbered(self.number_heard_in(part))
    }

    fn number_heard_in<Part: HeardInAGroup>(&self, part: &Part) -> usize {
        let usual = || WhatComesOfIt::CountsAs(usual_group_of::<Part>());

        self.number_of(part.group()).unwrap_or_else(|| {
            self.tells_once_of(part.group(), usual());

            among_the_five(usual_group_of::<Part>()).unwrap_or(OF_EFFECTS)
        })
    }

    pub(crate) fn number_of(&self, name: &str) -> Option<usize> {
        among_the_five(name).or_else(|| {
            let own = self.own().position(|own| own == name)?;

            Some(GROUPS.len() + own)
        })
    }

    pub(crate) fn number_or_told(&self, name: &str, comes: WhatComesOfIt) -> Option<usize> {
        let number = self.number_of(name);

        if number.is_none() {
            self.tells_once_of(name, comes);
        }

        number
    }

    pub(crate) fn five_of(&self, number: usize) -> &'static str {
        let of = number
            .checked_sub(GROUPS.len())
            .map_or(number, |own| self.own[own].of);

        GROUPS[of]
    }

    pub(crate) fn own_and_of(&self) -> impl Iterator<Item = (usize, usize)> {
        self.own
            .iter()
            .enumerate()
            .map(|(own, group)| (GROUPS.len() + own, group.of))
    }

    pub(crate) fn those_of(&self, number: usize) -> impl Iterator<Item = usize> {
        let its_own = self
            .own_and_of()
            .filter_map(move |(own, of)| (of == number).then_some(own));

        [number].into_iter().chain(its_own)
    }

    pub(crate) fn ways_with_none_given(&self) -> Ways {
        let mut ways = Ways::default();

        for (own, of) in self.own_and_of() {
            if let (Some(own), Some(of)) = (Group::numbered(own), Group::numbered(of)) {
                ways.is_of(own, of);
            }
        }

        ways
    }

    fn tells_once_of(&self, name: &str, comes: WhatComesOfIt) {
        let mut told = self.unknown_told.lock();
        let said = (name.to_owned(), comes);

        if told.len() < MOST_UNKNOWN_TOLD && !told.contains(&said) {
            told.insert(said);
            tracing::warn!(name, "no group of sounds is called that here: {comes}");
        }
    }
}
