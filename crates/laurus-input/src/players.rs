use std::{collections::BTreeMap, num::NonZeroU8};

use laurus_platform::PadId;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Player(NonZeroU8);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Holds {
    #[default]
    Nothing,
    There(PadId),
    Gone(PadId),
    Afar,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Place {
    holds: Holds,
    stay: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taken {
    ByWhoPlays,
    ByWhoJoins(Player),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ToTheKeyboard {
    asked: bool,
    said: Option<bool>,
}

#[derive(Clone, Debug)]
pub struct Players {
    most: Player,
    first_keeps: ToTheKeyboard,
    places: BTreeMap<Player, Place>,
    stays: u64,
    pressed_last: Option<PadId>,
}

impl Player {
    pub const FIRST: Self = Self(NonZeroU8::MIN);
    pub const LAST: Self = Self(NonZeroU8::MIN.saturating_add(7));

    pub fn numbered(number: u8) -> Option<Self> {
        NonZeroU8::new(number)
            .map(Self)
            .filter(|player| *player <= Self::LAST)
    }

    pub const fn number(self) -> u8 {
        self.0.get()
    }

    pub fn all() -> impl Iterator<Item = Self> {
        Self::up_to(Self::LAST)
    }

    fn up_to(last: Self) -> impl Iterator<Item = Self> {
        (1..=last.number()).filter_map(Self::numbered)
    }
}

impl ToTheKeyboard {
    fn holds(self) -> bool {
        self.said.unwrap_or(self.asked)
    }
}

impl Holds {
    const fn pad(self) -> Option<PadId> {
        match self {
            Self::Nothing | Self::Afar => None,
            Self::There(pad) | Self::Gone(pad) => Some(pad),
        }
    }

    const fn is_there(self) -> bool {
        matches!(self, Self::There(_))
    }

    const fn lacks_a_pad(self) -> bool {
        matches!(self, Self::Nothing | Self::Gone(_))
    }
}

impl Default for Players {
    fn default() -> Self {
        Self {
            most: Player::FIRST,
            first_keeps: ToTheKeyboard::default(),
            places: [(Player::FIRST, Place::default())].into(),
            stays: 0,
            pressed_last: None,
        }
    }
}

impl Players {
    pub const fn most(&self) -> Player {
        self.most
    }

    pub fn are_several(&self) -> bool {
        self.most > Player::FIRST
    }

    pub fn there(&self) -> impl Iterator<Item = Player> {
        self.places
            .keys()
            .copied()
            .filter(|player| *player <= self.most)
    }

    pub fn stay_of(&self, player: Player) -> u64 {
        self.places.get(&player).map_or(0, |place| place.stay)
    }

    pub fn has_lost_a_pad(&self, player: Player) -> bool {
        self.places
            .get(&player)
            .is_some_and(|place| matches!(place.holds, Holds::Gone(_)))
    }

    pub fn pad_of(&self, player: Player) -> Option<PadId> {
        self.places
            .get(&player)
            .filter(|place| place.holds.is_there())
            .and_then(|place| place.holds.pad())
    }

    pub fn whose(&self, pad: PadId) -> Option<Player> {
        self.places
            .iter()
            .find(|(_, place)| place.holds.pad() == Some(pad))
            .map(|(player, _)| *player)
    }

    pub fn are_at_most(&mut self, most: Player) {
        let were_several = self.are_several();

        self.most = most;

        if !self.are_several() {
            if were_several {
                self.places = Self::default().places;
            }

            return;
        }

        self.places.retain(|player, _| *player <= most);

        if !were_several
            && !self.first_keeps.holds()
            && self.pad_of(Player::FIRST).is_none()
            && let Some(pad) = self.pressed_last
            && self.whose(pad).is_none()
        {
            self.gives(Player::FIRST, pad);
        }
    }

    pub const fn is_first_asked_to_keep_to_the_keyboard(&self) -> bool {
        self.first_keeps.asked
    }

    pub fn first_is_asked_to_keep_to_the_keyboard(&mut self, asked: bool) {
        self.first_keeps.asked = asked;
        self.first_lets_go_of_what_is_for_others();
    }

    pub fn first_is_said_to_keep_to_the_keyboard(&mut self, said: Option<bool>) {
        self.first_keeps.said = said;
        self.first_lets_go_of_what_is_for_others();
    }

    fn first_lets_go_of_what_is_for_others(&mut self) {
        if self.first_keeps.holds()
            && let Some(place) = self.places.get_mut(&Player::FIRST)
        {
            place.holds = Holds::Nothing;
        }
    }

    fn may_have_a_pad(&self, player: Player) -> bool {
        player != Player::FIRST || !self.first_keeps.holds()
    }

    fn gives(&mut self, player: Player, pad: PadId) {
        self.places.entry(player).or_default().holds = Holds::There(pad);
    }

    pub fn has_come(&mut self, pad: PadId) {
        if let Some(player) = self.whose(pad) {
            self.gives(player, pad);
        }
    }

    pub fn has_gone(&mut self, pad: PadId) {
        if self.pressed_last == Some(pad) {
            self.pressed_last = None;
        }

        if let Some(player) = self.whose(pad)
            && let Some(place) = self.places.get_mut(&player)
        {
            place.holds = Holds::Gone(pad);
        }
    }

    pub fn is_pressed(&mut self, pad: PadId) -> Option<Taken> {
        self.pressed_last = Some(pad);

        if !self.are_several() || self.whose(pad).is_some() {
            return None;
        }

        let lacks_one = self
            .places
            .iter()
            .find(|(player, place)| place.holds.lacks_a_pad() && self.may_have_a_pad(**player))
            .map(|(player, _)| *player);

        if let Some(player) = lacks_one {
            self.gives(player, pad);

            return Some(Taken::ByWhoPlays);
        }

        let joins = self.seats(Holds::There(pad))?;

        Some(Taken::ByWhoJoins(joins))
    }

    fn seats(&mut self, holds: Holds) -> Option<Player> {
        let joins = Player::up_to(self.most).find(|player| !self.places.contains_key(player))?;

        self.stays += 1;
        self.places.insert(
            joins,
            Place {
                holds,
                stay: self.stays,
            },
        );

        Some(joins)
    }

    pub fn seats_one_from_afar(&mut self) -> Option<Player> {
        self.are_several()
            .then(|| self.seats(Holds::Afar))
            .flatten()
    }

    pub fn plays_from_afar(&self, player: Player) -> bool {
        self.places
            .get(&player)
            .is_some_and(|place| place.holds == Holds::Afar)
    }

    pub fn who_plays_from_afar(&self) -> impl Iterator<Item = Player> {
        self.places
            .iter()
            .filter(|(_, place)| place.holds == Holds::Afar)
            .map(|(player, _)| *player)
    }

    pub fn is_sent_away(&mut self, player: Player) {
        if player > Player::FIRST {
            self.places.remove(&player);
        } else if let Some(place) = self.places.get_mut(&player) {
            place.holds = Holds::Nothing;
        }
    }

    pub fn stay_seated_as_in(&mut self, before: &Self) {
        let Self {
            most, first_keeps, ..
        } = *self;

        *self = Self {
            most: Player::FIRST,
            first_keeps,
            ..before.clone()
        };
        self.are_at_most(most);
        self.first_lets_go_of_what_is_for_others();
    }

    pub fn have_these_pads(&mut self, there: &[PadId]) {
        let known: Vec<PadId> = self
            .places
            .values()
            .filter_map(|place| place.holds.pad())
            .chain(self.pressed_last)
            .collect();

        for pad in known {
            if there.contains(&pad) {
                self.has_come(pad);
            } else {
                self.has_gone(pad);
            }
        }
    }
}

#[cfg(test)]
mod tests;
