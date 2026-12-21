use std::{
    collections::{BTreeMap, BTreeSet},
    iter, mem,
};

use laurus_platform::{Event, MOST_PADS, PadId, PadState, Press};

use crate::{
    afar::{Far, FromAfar, Since},
    ears::{Ears, Heard, is_a_key},
    input::{Apart, Input, Now, Word},
    listening::Listening,
    players::{Player, Players, Taken},
    source::Source,
    written::Wishes,
};

#[derive(Clone, Debug, PartialEq)]
pub enum Reads {
    Button(Vec<Source>),
    Between {
        less: Vec<Source>,
        more: Vec<Source>,
    },
    Way {
        left: Vec<Source>,
        right: Vec<Source>,
        back: Vec<Source>,
        forward: Vec<Source>,
    },
    Push {
        times: f32,
    },
    Wheel {
        times: f32,
    },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Context {
    pub(crate) actions: BTreeMap<Word, Reads>,
}

#[derive(Clone, Default)]
struct Declarations {
    before: BTreeMap<&'static str, Context>,
    after: BTreeMap<(&'static str, Word), Reads>,
}

#[derive(Default)]
pub struct Controls {
    declarations: Option<Declarations>,
    pub(crate) contexts: BTreeMap<&'static str, Context>,
    pub(crate) defaults: BTreeMap<&'static str, Context>,
    pub(crate) pointer: Option<[f32; 2]>,
    entered: Vec<&'static str>,
    everyone: Ears,
    apart: BTreeMap<Player, Ears>,
    far: BTreeMap<Player, Far>,
    players: Players,
    pub(crate) pads: BTreeMap<PadId, PadState>,
    keys_are_typed_with: bool,
    pub(crate) listening: Listening,
    pub(crate) wishes: Wishes,
}

struct Audible<'a> {
    ears: &'a Ears,
    heard: &'a Heard,
    context: &'static str,
    taken: &'a BTreeSet<Source>,
    push_is_taken: bool,
    wheel_is_taken: bool,
    keys_are_typed_with: bool,
}

impl Reads {
    pub fn button<S: Into<Source>>(sources: impl IntoIterator<Item = S>) -> Self {
        Self::Button(all(sources))
    }

    pub fn between<S: Into<Source>>(
        less: impl IntoIterator<Item = S>,
        more: impl IntoIterator<Item = S>,
    ) -> Self {
        Self::Between {
            less: all(less),
            more: all(more),
        }
    }

    pub fn way<S: Into<Source>>(
        left: impl IntoIterator<Item = S>,
        right: impl IntoIterator<Item = S>,
        back: impl IntoIterator<Item = S>,
        forward: impl IntoIterator<Item = S>,
    ) -> Self {
        Self::Way {
            left: all(left),
            right: all(right),
            back: all(back),
            forward: all(forward),
        }
    }

    pub(crate) fn sides(&self) -> Vec<(&'static str, &Vec<Source>)> {
        match self {
            Self::Button(sources) => vec![("", sources)],
            Self::Between { less, more } => vec![("less", less), ("more", more)],

            Self::Way {
                left,
                right,
                back,
                forward,
            } => vec![
                ("left", left),
                ("right", right),
                ("back", back),
                ("forward", forward),
            ],

            Self::Push { .. } | Self::Wheel { .. } => Vec::new(),
        }
    }

    fn sources(&self) -> impl Iterator<Item = Source> {
        self.sides()
            .into_iter()
            .flat_map(|(_, sources)| sources.clone())
    }
}

fn all<S: Into<Source>>(sources: impl IntoIterator<Item = S>) -> Vec<Source> {
    sources.into_iter().map(Into::into).collect()
}

impl Context {
    #[must_use]
    pub fn with(mut self, action: impl Into<Word>, reads: Reads) -> Self {
        self.actions.insert(action.into(), reads);
        self
    }

    pub fn reads(&self, action: &str) -> Option<&Reads> {
        self.actions.get(action)
    }

    pub fn actions(&self) -> impl Iterator<Item = &str> {
        self.actions.keys().map(AsRef::as_ref)
    }

    pub(crate) fn sources(&self) -> impl Iterator<Item = Source> {
        self.actions.values().flat_map(Reads::sources)
    }
}

impl Audible<'_> {
    fn is_heard(&self, source: Source) -> bool {
        let is_typed_with = self.keys_are_typed_with && is_a_key(&source);

        !is_typed_with
            && !self.taken.contains(&source)
            && !self.ears.is_deaf_to(self.context, source)
    }

    fn is_held(&self, sources: &[Source]) -> bool {
        sources
            .iter()
            .any(|source| self.ears.held.contains(source) && self.is_heard(*source))
    }

    fn was_struck(&self, sources: &[Source]) -> bool {
        sources
            .iter()
            .any(|source| self.heard.struck.contains(source) && self.is_heard(*source))
    }

    fn of_two(&self, less: &[Source], more: &[Source]) -> f32 {
        let given = |source: &Source| {
            if !self.is_heard(*source) {
                0.0
            } else if source.gives_by_how_much() {
                self.ears.leans.get(source).copied().unwrap_or_default()
            } else {
                f32::from(u8::from(
                    self.ears.held.contains(source) || self.heard.struck.contains(source),
                ))
            }
        };
        let side = |sources: &[Source]| sources.iter().map(given).fold(0.0, f32::max);

        side(more) - side(less)
    }

    fn now(&self, reads: &Reads, was: Now) -> Now {
        let moved = |by: [f32; 2]| {
            let held = by != [0.0; 2];

            Now {
                held,
                pressed: held && !was.held,
                released: was.held && !held,
                by,
            }
        };

        match reads {
            Reads::Button(sources) => {
                let held = self.is_held(sources);
                let struck = self.was_struck(sources);

                let began = !was.held && (held || struck);

                Now {
                    held,
                    pressed: began,
                    released: (was.held || began) && !held,
                    by: [f32::from(u8::from(held)), 0.0],
                }
            }

            Reads::Between { less, more } => moved([self.of_two(less, more), 0.0]),

            Reads::Way {
                left,
                right,
                back,
                forward,
            } => {
                let by = [self.of_two(left, right), self.of_two(back, forward)];
                let length = by[0].hypot(by[1]).max(1.0);

                moved(by.map(|part| part / length))
            }

            Reads::Push { .. } if self.push_is_taken => moved([0.0; 2]),
            Reads::Push { times } => moved(self.heard.pushed.map(|part| part * times)),
            Reads::Wheel { .. } if self.wheel_is_taken => moved([0.0; 2]),
            Reads::Wheel { times } => moved([self.heard.notches * times, 0.0]),
        }
    }
}

impl Controls {
    pub fn remade<E>(&self, make: impl FnOnce(&mut Self) -> Result<(), E>) -> Result<Self, E> {
        let declarations = self.declarations.clone().unwrap_or_else(|| Declarations {
            before: self.defaults.clone(),
            after: BTreeMap::new(),
        });

        let mut made = Self {
            defaults: declarations.before.clone(),
            contexts: declarations.before.clone(),
            ..Self::default()
        };

        make(&mut made)?;

        for ((context, action), reads) in &declarations.after {
            made.also_asks(context, action.clone(), reads.clone());
        }

        made.declarations = Some(declarations);

        Ok(made)
    }

    pub fn take_bindings_from(&mut self, made: Self) {
        self.declarations = made.declarations;
        self.defaults = made.defaults;
        self.contexts = made.contexts;
        self.wishes = made.wishes;
        self.listening.dead_zone = made.listening.dead_zone;
    }

    pub fn declare(&mut self, name: &'static str, context: Context) -> &mut Self {
        self.defaults.insert(name, context.clone());
        self.contexts.insert(name, context);
        self
    }

    pub fn also_asks(&mut self, name: &'static str, action: impl Into<Word>, reads: Reads) {
        let action = action.into();

        if let Some(declarations) = &mut self.declarations {
            declarations
                .after
                .insert((name, action.clone()), reads.clone());
        }

        self.defaults
            .entry(name)
            .or_default()
            .actions
            .insert(action.clone(), reads.clone());

        let wished = self.wished(name, &action, &reads);

        self.contexts
            .entry(name)
            .or_default()
            .actions
            .insert(action, wished);
    }

    pub fn forgets(&mut self, context: &str) {
        if let Some(declarations) = &mut self.declarations {
            declarations.after.retain(|(name, _), _| *name != context);
        }

        self.leave(context);
        self.contexts.remove(context);
        self.defaults.remove(context);
    }

    pub fn no_longer_asks(&mut self, context: &str, action: &str) {
        if let Some(declarations) = &mut self.declarations {
            declarations
                .after
                .retain(|(name, asked), _| *name != context || asked != action);
        }

        if let Some(context) = self.defaults.get_mut(context) {
            context.actions.remove(action);
        }

        if let Some(context) = self.contexts.get_mut(context) {
            context.actions.remove(action);
        }
    }

    pub fn context(&self, name: &str) -> Option<&Context> {
        self.contexts.get(name)
    }

    pub fn bind(&mut self, context: &str, action: &str, reads: Reads) -> bool {
        let bound = self
            .contexts
            .get_mut(context)
            .and_then(|context| context.actions.get_mut(action))
            .filter(|bound| mem::discriminant(*bound) == mem::discriminant(&reads));

        bound.map(|bound| *bound = reads).is_some()
    }

    pub fn is_in(&self, context: &str) -> bool {
        self.entered.contains(&context)
    }

    fn all_ears(&mut self) -> impl Iterator<Item = &mut Ears> {
        iter::once(&mut self.everyone).chain(self.apart.values_mut())
    }

    pub fn enter(&mut self, context: &'static str) {
        if !self.is_in(context) {
            self.entered.push(context);

            for ears in self.all_ears() {
                ears.enter(context);
            }
        }
    }

    pub fn enter_above_all(&mut self, context: &'static str) {
        self.enter(context);

        if self.entered.last() != Some(&context) {
            self.entered.retain(|entered| *entered != context);
            self.entered.push(context);
        }
    }

    pub fn leave(&mut self, context: &str) {
        if !self.is_in(context) {
            return;
        }

        let used_there: BTreeSet<Source> = self
            .context(context)
            .into_iter()
            .flat_map(Context::sources)
            .collect();

        self.entered.retain(|entered| *entered != context);

        let entered = self.entered.clone();

        for ears in self.all_ears() {
            ears.leave(context, &entered, &used_there);
        }
    }

    pub fn keys_are_typed_with(&mut self, are_typed_with: bool) {
        if self.keys_are_typed_with && !are_typed_with {
            let entered = self.entered.clone();

            for ears in self.all_ears() {
                ears.are_deaf_to_what_is_held(&entered, is_a_key);
            }
        }

        self.keys_are_typed_with = are_typed_with;
    }

    pub fn let_go(&mut self) {
        self.hear(&Event::Focused(false));
        self.hear(&Event::PointerLeft);

        for ears in self.all_ears() {
            ears.forget_what_was_struck();
        }
    }

    pub fn hear(&mut self, event: &Event) {
        match event {
            Event::PadCame { pad } => self.players.has_come(*pad),

            Event::PadGone { pad } => {
                self.players.has_gone(*pad);
                self.pads.remove(pad);
                self.follow_who_plays();
            }

            Event::Focused(false) => {
                self.pads.clear();

                for ears in self.all_ears() {
                    ears.let_everything_go();
                }
            }

            event => match event.struck_on() {
                Some(pad) => self.hear_a_pad(pad, event),
                None => self.hear_the_first(event),
            },
        }
    }

    fn hear_the_first(&mut self, event: &Event) {
        let mut news = self.listening.to(event);

        if let Some([x, y]) = self.pointer {
            news.pushed[0] *= x;
            news.pushed[1] *= y;
        }

        if let Some(first) = self.apart.get_mut(&Player::FIRST) {
            first.hear(news.clone(), self.keys_are_typed_with);
        }

        self.everyone.hear(news, self.keys_are_typed_with);
    }

    fn hear_a_pad(&mut self, pad: PadId, event: &Event) {
        let mut state = self.pads.remove(&pad).unwrap_or_default();

        state.hears(event);

        if state != PadState::default() && self.pads.len() < MOST_PADS {
            self.pads.insert(pad, state);
        }

        self.players.has_come(pad);

        let is_pressed = matches!(
            event,
            Event::PadButton {
                press: Press::Pressed,
                ..
            }
        );
        let taken = is_pressed.then(|| self.players.is_pressed(pad)).flatten();

        self.follow_who_plays();

        if let Some(Taken::ByWhoJoins(player)) = taken
            && let Some(ears) = self.apart.get_mut(&player)
        {
            ears.forget_what_was_struck();
            ears.are_deaf_to_what_is_held(&self.entered, |_| true);
        }
    }

    fn follow_who_plays(&mut self) {
        let there: BTreeSet<Player> = if self.players.are_several() {
            self.players.there().collect()
        } else {
            BTreeSet::new()
        };

        let (far, near): (BTreeSet<Player>, BTreeSet<Player>) = there
            .into_iter()
            .partition(|player| self.players.plays_from_afar(*player));

        self.apart.retain(|player, _| near.contains(player));
        self.far.retain(|player, _| far.contains(player));

        for player in far {
            self.far.entry(player).or_default();
        }

        for player in near {
            self.apart.entry(player).or_insert_with(|| {
                if player == Player::FIRST {
                    self.everyone.clone()
                } else {
                    Ears::default()
                }
            });
        }

        self.everyone
            .hear_pads(self.pads.values(), &mut self.listening);

        for (player, ears) in &mut self.apart {
            let pad = self.players.pad_of(*player);
            let holds = pad.and_then(|pad| self.pads.get(&pad));

            ears.hear_pads(holds, &mut self.listening);
        }
    }

    pub fn ask_for_players(&mut self, most: Player) {
        self.players.are_at_most(most);
        self.follow_who_plays();
    }

    pub const fn most_players(&self) -> Player {
        self.players.most()
    }

    pub fn send_away(&mut self, player: Player) {
        self.players.is_sent_away(player);
        self.follow_who_plays();
    }

    pub fn seat_one_from_afar(&mut self) -> Option<Player> {
        let player = self.players.seats_one_from_afar();

        self.follow_who_plays();

        player
    }

    pub fn plays_from_afar(&self, player: Player) -> bool {
        self.players.plays_from_afar(player)
    }

    pub fn who_plays_from_afar(&self) -> Vec<Player> {
        self.players.who_plays_from_afar().collect()
    }

    pub fn hear_from_afar(&mut self, player: Player, told: BTreeMap<Word, FromAfar>) {
        if let Some(far) = self.far.get_mut(&player) {
            far.hears(told);
        }
    }

    pub fn keep_the_players_of(&mut self, before: &Self) {
        self.players.stay_seated_as_in(&before.players);
        self.follow_who_plays();
    }

    pub fn have_these_pads(&mut self, there: &[PadId]) {
        self.players.have_these_pads(there);
        self.pads.retain(|pad, _| there.contains(pad));
        self.follow_who_plays();
    }

    pub fn whose(&self, pad: PadId) -> Option<Player> {
        if self.players.are_several() {
            self.players.whose(pad)
        } else {
            Some(Player::FIRST)
        }
    }

    fn taken(&self, ears: &Ears, heard: &Heard) -> Input {
        let mut taken = BTreeSet::new();
        let mut push_is_taken = false;
        let mut wheel_is_taken = false;
        let mut input = Input::default();

        for entered in self.entered.iter().rev() {
            let Some(context) = self.contexts.get(entered) else {
                continue;
            };
            let audible = Audible {
                ears,
                heard,
                context: entered,
                taken: &taken,
                push_is_taken,
                wheel_is_taken,
                keys_are_typed_with: self.keys_are_typed_with,
            };

            for (action, reads) in &context.actions {
                if input.knows(action) {
                    continue;
                }

                input = input.with(action.clone(), audible.now(reads, heard.before.now(action)));
            }

            for reads in context.actions.values() {
                push_is_taken |= matches!(reads, Reads::Push { .. });
                wheel_is_taken |= matches!(reads, Reads::Wheel { .. });
            }

            taken.extend(context.sources());
        }

        for action in self
            .contexts
            .values()
            .flat_map(|context| context.actions.keys())
            .filter(|action| heard.before.held(action))
        {
            if !input.knows(action) {
                input = input.with(
                    action.clone(),
                    Now {
                        released: true,
                        ..Now::default()
                    },
                );
            }
        }

        input
    }

    fn since(
        &mut self,
        which: fn(&mut Ears) -> &mut Heard,
        which_from_afar: fn(&mut Far) -> &mut Since,
    ) -> Input {
        let mut everyone = mem::take(&mut self.everyone);
        let mut apart = mem::take(&mut self.apart);

        let asked_by = |ears: &mut Ears| {
            let heard = mem::take(which(ears));
            let input = self.taken(ears, &heard);

            which(ears).before = input.clone();

            input
        };

        let together = asked_by(&mut everyone);
        let mut each: BTreeMap<Player, Apart> = apart
            .iter_mut()
            .map(|(player, ears)| {
                let apart = Apart {
                    asks: asked_by(ears),
                    stay: self.players.stay_of(*player),
                    has_lost_a_pad: self.players.has_lost_a_pad(*player),
                };

                (*player, apart)
            })
            .collect();
        let known: BTreeSet<&str> = self
            .entered
            .iter()
            .filter_map(|entered| self.contexts.get(entered))
            .flat_map(Context::actions)
            .collect();

        for (player, far) in &mut self.far {
            let mut since = mem::take(which_from_afar(far));

            let asks = far.asked(&mut since, |action| known.contains(action));

            *which_from_afar(far) = since;
            each.insert(
                *player,
                Apart {
                    asks,
                    stay: self.players.stay_of(*player),
                    has_lost_a_pad: false,
                },
            );
        }

        self.everyone = everyone;
        self.apart = apart;

        together.heard_apart(each)
    }

    pub fn since_the_last_frame(&mut self) -> Input {
        self.since(|ears| &mut ears.frame, |far| &mut far.frame)
    }

    pub fn since_the_last_step(&mut self) -> Input {
        self.since(|ears| &mut ears.step, |far| &mut far.step)
    }
}

#[cfg(test)]
mod tests;
