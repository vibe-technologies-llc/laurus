use std::{borrow::Cow, collections::BTreeMap, mem};

use crate::players::Player;

pub type Word = Cow<'static, str>;

pub fn is_a_word(action: &str) -> bool {
    !action.is_empty()
        && action
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Now {
    pub held: bool,
    pub pressed: bool,
    pub released: bool,
    pub by: [f32; 2],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Input {
    actions: BTreeMap<Word, Now>,
    apart: BTreeMap<Player, Apart>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Apart {
    pub asks: Input,
    pub stay: u64,
    pub has_lost_a_pad: bool,
}

static OF_NOBODY: Input = Input {
    actions: BTreeMap::new(),
    apart: BTreeMap::new(),
};

impl Input {
    pub fn bytes(&self) -> usize {
        let apart: usize = self
            .apart
            .values()
            .map(|apart| size_of::<(Player, Apart)>() + apart.asks.bytes())
            .sum();

        self.actions.len() * size_of::<(Word, Now)>() + apart
    }

    #[must_use]
    pub fn with(mut self, action: impl Into<Word>, now: Now) -> Self {
        self.actions.insert(action.into(), now);
        self
    }

    #[must_use]
    pub(crate) fn heard_apart(mut self, apart: BTreeMap<Player, Apart>) -> Self {
        self.apart = apart;
        self
    }

    #[must_use]
    pub fn of_one_alone(player: Player, asks: Self) -> Self {
        Self {
            actions: asks.actions.clone(),
            apart: [(
                player,
                Apart {
                    asks,
                    ..Apart::default()
                },
            )]
            .into(),
        }
    }

    pub fn of(&self, player: Player) -> &Self {
        match self.apart.get(&player) {
            Some(apart) => &apart.asks,
            None if self.apart.is_empty() && player == Player::FIRST => self,
            None => &OF_NOBODY,
        }
    }

    pub fn stays(&self) -> BTreeMap<Player, u64> {
        if self.apart.is_empty() {
            return [(Player::FIRST, 0)].into();
        }

        self.apart
            .iter()
            .map(|(player, apart)| (*player, apart.stay))
            .collect()
    }

    pub fn players(&self) -> Vec<Player> {
        self.stays().into_keys().collect()
    }

    pub fn has_lost_a_pad(&self, player: Player) -> bool {
        self.apart
            .get(&player)
            .is_some_and(|apart| apart.has_lost_a_pad)
    }

    #[must_use]
    pub fn kept(mut self, keeps: impl Fn(&str) -> bool + Copy) -> Self {
        self.actions.retain(|action, _| keeps(action));

        for apart in self.apart.values_mut() {
            apart.asks = mem::take(&mut apart.asks).kept(keeps);
        }

        self
    }

    pub fn actions(&self) -> impl Iterator<Item = (&str, Now)> {
        self.actions
            .iter()
            .map(|(action, now)| (action.as_ref(), *now))
    }

    pub(crate) fn knows(&self, action: &str) -> bool {
        self.actions.contains_key(action)
    }

    pub fn now(&self, action: &str) -> Now {
        self.actions.get(action).copied().unwrap_or_default()
    }

    pub fn held(&self, action: &str) -> bool {
        self.now(action).held
    }

    pub fn pressed(&self, action: &str) -> bool {
        self.now(action).pressed
    }

    pub fn released(&self, action: &str) -> bool {
        self.now(action).released
    }

    pub fn along(&self, action: &str) -> f32 {
        self.now(action).by[0]
    }

    pub fn toward(&self, action: &str) -> [f32; 2] {
        self.now(action).by
    }
}
