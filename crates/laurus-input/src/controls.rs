use std::{
    collections::{BTreeMap, BTreeSet},
    iter, mem,
};

use laurus_platform::{Event, MOST_PADS, Motion, PadId, PadState, Press};

use crate::{
    afar::{Far, FromAfar, Since},
    ears::{Ears, Heard, PressedOnce, is_a_key},
    input::{Apart, Input, Now, Word},
    listening::Listening,
    motion::Steady,
    players::{Player, Players, Taken},
    source::Source,
    stays::Stays,
    written::Wishes,
};

pub const HELD: &str = "held";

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
        less: Vec<Source>,
        more: Vec<Source>,
    },
    Turn {
        times: f32,
        acts: Acts,
        held: Vec<Source>,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Acts {
    #[default]
    Never,
    Always,
    WhileHeld,
    WhileNotHeld,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TurnsBy {
    pub times: [f32; 2],
    pub acts: Option<Acts>,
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
    leaning: BTreeMap<&'static str, [f32; 2]>,
    turning: BTreeMap<&'static str, TurnsBy>,
    entered: Vec<&'static str>,
    heard_only_by: BTreeMap<&'static str, BTreeSet<Player>>,
    passed_over: BTreeMap<(&'static str, Word), BTreeSet<Player>>,
    everyone: Ears,
    apart: BTreeMap<Player, Ears>,
    far: BTreeMap<Player, Far>,
    players: Players,
    pub(crate) pads: BTreeMap<PadId, PadState>,
    steadies: BTreeMap<PadId, Steady>,
    keys_are_typed_with: bool,
    pub(crate) listening: Listening,
    pub(crate) wishes: Wishes,
    pub(crate) stays: Stays,
}

struct Audible<'a> {
    ears: &'a Ears,
    heard: &'a Heard,
    context: &'static str,
    taken: &'a BTreeSet<Source>,
    is_said_with_another: BTreeSet<Source>,
    push_is_taken: bool,
    turn_is_taken: bool,
    keys_are_typed_with: bool,
    stays: &'a Stays,
    leaning: &'a BTreeMap<&'static str, [f32; 2]>,
    turning: &'a BTreeMap<&'static str, TurnsBy>,
}

impl Acts {
    pub const ALL: [(&'static str, Self); 4] = [
        ("never", Self::Never),
        ("always", Self::Always),
        ("while-held", Self::WhileHeld),
        ("while-not-held", Self::WhileNotHeld),
    ];

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, acts)| *acts)
    }

    pub fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(_, acts)| *acts == self)
            .map_or("", |(name, _)| *name)
    }

    pub const fn heeds_what_is_held(self) -> bool {
        matches!(self, Self::WhileHeld | Self::WhileNotHeld)
    }

    const fn now(self, is_held: bool) -> bool {
        match self {
            Self::Never => false,
            Self::Always => true,
            Self::WhileHeld => is_held,
            Self::WhileNotHeld => !is_held,
        }
    }
}

impl TurnsBy {
    pub const AS_MADE: Self = Self {
        times: [1.0; 2],
        acts: None,
    };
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

    pub fn wheel(times: f32) -> Self {
        Self::Wheel {
            times,
            less: vec![Source::WheelDown],
            more: vec![Source::WheelUp],
        }
    }

    pub const fn turn(times: f32) -> Self {
        Self::Turn {
            times,
            acts: Acts::Always,
            held: Vec::new(),
        }
    }

    pub fn sides(&self) -> Vec<(&'static str, &Vec<Source>)> {
        match self {
            Self::Button(sources) => vec![("", sources)],

            Self::Between { less, more } | Self::Wheel { less, more, .. } => {
                vec![("less", less), ("more", more)]
            }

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

            Self::Turn { held, .. } => vec![(HELD, held)],
            Self::Push { .. } => Vec::new(),
        }
    }

    pub fn held_to_turn(&self) -> Option<&[Source]> {
        match self {
            Self::Turn { held, .. } => Some(held),
            _ => None,
        }
    }

    const fn acts(&self) -> Option<Acts> {
        match self {
            Self::Turn { acts, .. } => Some(*acts),
            _ => None,
        }
    }

    fn sources(&self) -> impl Iterator<Item = Source> {
        let only_heeds = matches!(self, Self::Turn { .. });

        self.sides()
            .into_iter()
            .filter(move |_| !only_heeds)
            .flat_map(|(_, sources)| sources.clone())
    }
}

fn whose_square_is_times(lean: [f32; 2], times: [f32; 2]) -> [f32; 2] {
    let far = lean[0].hypot(lean[1]);
    let squared = [lean[0] * far * times[0], lean[1] * far * times[1]];
    let as_far = squared[0].hypot(squared[1]).sqrt();

    if as_far > 0.0 {
        squared.map(|part| part / as_far)
    } else {
        [0.0; 2]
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
            && !source.parts().any(|part| self.taken.contains(&part))
            && !self.is_said_with_another.contains(&source)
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

    fn given_by(&self, source: Source) -> f32 {
        if !self.is_heard(source) {
            0.0
        } else if source.gives_by_how_much() {
            self.ears.leans.get(&source).copied().unwrap_or_default()
        } else {
            f32::from(u8::from(
                self.ears.held.contains(&source) || self.heard.struck.contains(&source),
            ))
        }
    }

    fn how_far(&self, sources: &[Source], held: bool) -> f32 {
        let (leaning, down): (Vec<Source>, Vec<Source>) = sources
            .iter()
            .partition(|source| source.gives_by_how_much());
        let leans = leaning
            .into_iter()
            .map(|source| self.given_by(source))
            .fold(0.0, f32::max);

        if self.is_held(&down) || held && leans == 0.0 {
            1.0
        } else {
            leans
        }
    }

    fn notches_by(&self, source: Source) -> f32 {
        if !self.is_heard(source) {
            return 0.0;
        }

        let is_struck = self.heard.struck.contains(&source);

        match source.struck_last().unwrap_or(source) {
            Source::WheelUp if is_struck => self.heard.notches.max(0.0),
            Source::WheelDown if is_struck => (-self.heard.notches).max(0.0),
            _ => f32::from(u8::from(is_struck)),
        }
    }

    fn of_a_side(
        &self,
        (action, side): (&Word, &'static str),
        sources: &[Source],
        pressed_once: &PressedOnce,
    ) -> f32 {
        if self.stays.asks_it_of(self.context, action, side) {
            let is_there = sources.iter().any(|source| self.is_heard(*source));

            f32::from(u8::from(
                is_there && pressed_once.stands(self.context, action, side),
            ))
        } else {
            sources
                .iter()
                .map(|source| self.given_by(*source))
                .fold(0.0, f32::max)
        }
    }

    fn turned_over(&self, action: &Word, reads: &Reads, pressed_once: &mut PressedOnce) {
        for (side, sources) in reads.sides() {
            if self.stays.asks_it_of(self.context, action, side) && self.was_struck(sources) {
                pressed_once.turns_over(self.context, action, side);
            }
        }
    }

    const fn is_kept_from_turning(&self) -> bool {
        self.push_is_taken || self.turn_is_taken
    }

    fn acts_now(
        &self,
        (action, acts): (&Word, Acts),
        held: &[Source],
        pressed_once: &PressedOnce,
    ) -> bool {
        let is_held = if self.stays.asks_it_of(self.context, action, HELD) {
            self.of_a_side((action, HELD), held, pressed_once) > 0.0
        } else {
            self.is_held(held)
        };

        !self.is_kept_from_turning() && acts.now(is_held)
    }

    fn may_be_asked_by_name(&self, reads: &Reads) -> bool {
        if matches!(reads, Reads::Push { .. }) {
            return !self.push_is_taken;
        }

        if matches!(reads, Reads::Turn { .. }) {
            return !self.is_kept_from_turning();
        }

        let mut sources = reads.sources().peekable();

        sources.peek().is_none() || sources.any(|source| self.is_heard(source))
    }

    fn asked_by_name(&self, action: &Word, reads: &Reads, was: Now) -> Option<Now> {
        let held = self.ears.named.get(action).copied();
        let struck = self.heard.named.get(action).copied();
        let pushed = self.heard.pushed_by_name.get(action).copied();

        if held.is_none() && struck.is_none() && pushed.is_none()
            || !self.may_be_asked_by_name(reads)
        {
            return None;
        }

        let by = match reads {
            Reads::Push { .. } | Reads::Wheel { .. } | Reads::Turn { .. } => pushed,
            Reads::Button(_) => held,
            Reads::Between { .. } | Reads::Way { .. } => held.or(struck),
        }
        .unwrap_or_default();
        let is_held = by != [0.0; 2];
        let began = !was.held && (is_held || struck.is_some());

        Some(Now {
            held: is_held,
            pressed: began,
            released: (was.held || began) && !is_held,
            by,
        })
    }

    fn now(&self, action: &Word, reads: &Reads, was: Now, pressed_once: &PressedOnce) -> Now {
        let moved = |by: [f32; 2]| {
            let held = by != [0.0; 2];

            Now {
                held,
                pressed: held && !was.held,
                released: was.held && !held,
                by,
            }
        };
        let of_two = |less: (&'static str, &[Source]), more: (&'static str, &[Source])| {
            self.of_a_side((action, more.0), more.1, pressed_once)
                - self.of_a_side((action, less.0), less.1, pressed_once)
        };

        match reads {
            Reads::Button(sources) => {
                let stays = self.stays.asks_it_of(self.context, action, "");
                let struck = self.was_struck(sources);
                let held = if stays {
                    self.of_a_side((action, ""), sources, pressed_once) > 0.0
                } else {
                    self.is_held(sources)
                };

                let began = if stays {
                    struck
                } else {
                    !was.held && (held || struck)
                };

                Now {
                    held,
                    pressed: began,
                    released: (was.held || began) && !held,
                    by: [self.how_far(sources, held), 0.0],
                }
            }

            Reads::Between { less, more } => moved([of_two(("less", less), ("more", more)), 0.0]),

            Reads::Way {
                left,
                right,
                back,
                forward,
            } => {
                let by = [
                    of_two(("left", left), ("right", right)),
                    of_two(("back", back), ("forward", forward)),
                ];
                let length = by[0].hypot(by[1]).max(1.0);

                let lean = by.map(|part| part / length);
                let times = self.leaning.get(action.as_ref());

                moved(times.map_or(lean, |&times| whose_square_is_times(lean, times)))
            }

            Reads::Push { .. } if self.push_is_taken => moved([0.0; 2]),
            Reads::Push { times } => moved(self.heard.pushed.map(|part| part * times)),

            Reads::Turn { times, acts, held } => {
                let by = self
                    .turning
                    .get(action.as_ref())
                    .unwrap_or(&TurnsBy::AS_MADE);
                let acts = by.acts.unwrap_or(*acts);

                if self.acts_now((action, acts), held, pressed_once) {
                    let [right, down] = self.heard.turned.map(|part| part * times);

                    moved([right * by.times[0], down * by.times[1]])
                } else {
                    moved([0.0; 2])
                }
            }

            Reads::Wheel { times, less, more } => {
                let notches = |sources: &[Source]| -> f32 {
                    sources.iter().map(|source| self.notches_by(*source)).sum()
                };

                moved([(notches(more) - notches(less)) * times, 0.0])
            }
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
        self.stays = made.stays;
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

    pub fn contexts(&self) -> impl Iterator<Item = (&'static str, &Context)> {
        self.contexts.iter().map(|(name, context)| (*name, context))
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

    fn is_heard_by(&self, context: &str, player: Player) -> bool {
        self.is_in(context)
            && self
                .heard_only_by
                .get(context)
                .is_none_or(|players| players.contains(&player))
    }

    fn all_ears(&mut self) -> impl Iterator<Item = &mut Ears> {
        iter::once(&mut self.everyone).chain(self.apart.values_mut())
    }

    pub fn enter(&mut self, context: &'static str) {
        self.is_heard_from_now_on(context, None);
    }

    pub fn enter_for(&mut self, context: &'static str, players: &BTreeSet<Player>) {
        if players.is_empty() {
            self.leave(context);
        } else {
            self.is_heard_from_now_on(context, Some(players));
        }
    }

    fn is_heard_from_now_on(&mut self, context: &'static str, only_by: Option<&BTreeSet<Player>>) {
        if self.is_in(context) && self.heard_only_by.get(context) == only_by {
            return;
        }

        let heard_before: BTreeSet<Player> = Player::all()
            .filter(|player| self.is_heard_by(context, *player))
            .collect();
        let used_there = self.used_in(context);

        if !self.is_in(context) {
            self.entered.push(context);
        }

        match only_by {
            Some(players) => self.heard_only_by.insert(context, players.clone()),
            None => self.heard_only_by.remove(context),
        };

        let of_everyone = iter::once((Player::FIRST, &mut self.everyone));
        let of_each = self.apart.iter_mut().map(|(player, ears)| (*player, ears));

        for (player, ears) in of_everyone.chain(of_each) {
            let heard = heard_before.contains(&player);
            let hears = only_by.is_none_or(|players| players.contains(&player));

            if hears && !heard {
                ears.enter(context);
            } else if heard && !hears {
                ears.leave(context, &self.entered, &used_there);
            }
        }
    }

    fn used_in(&self, context: &str) -> BTreeSet<Source> {
        self.context(context)
            .into_iter()
            .flat_map(Context::sources)
            .flat_map(|source| source.parts().chain([source]))
            .collect()
    }

    fn wholly_bound_to(&self, contexts: &[&str], used: &BTreeSet<Source>) -> BTreeSet<Word> {
        contexts
            .iter()
            .filter_map(|context| self.context(context))
            .flat_map(|context| &context.actions)
            .filter(|(_, reads)| {
                let mut sources = reads.sources().peekable();

                sources.peek().is_some() && sources.all(|source| used.contains(&source))
            })
            .map(|(action, _)| action.clone())
            .collect()
    }

    pub fn pass_over_for(
        &mut self,
        context: &'static str,
        action: &'static str,
        players: &BTreeSet<Player>,
    ) {
        let key = (context, Word::from(action));
        let before = self.passed_over.get(&key).cloned().unwrap_or_default();

        if before == *players {
            return;
        }

        let freed = self.used_by_it_alone(context, action);
        let heard_by: BTreeSet<Player> = Player::all()
            .filter(|player| self.is_heard_by(context, *player))
            .collect();

        if players.is_empty() {
            self.passed_over.remove(&key);
        } else {
            self.passed_over.insert(key, players.clone());
        }

        let Some(at) = self.entered.iter().position(|entered| *entered == context) else {
            return;
        };

        let of_everyone = iter::once((Player::FIRST, &mut self.everyone));
        let of_each = self.apart.iter_mut().map(|(player, ears)| (*player, ears));

        for (player, ears) in of_everyone.chain(of_each) {
            let is_passed_over = players.contains(&player);

            if !heard_by.contains(&player) || is_passed_over == before.contains(&player) {
                continue;
            }

            let newly_hear = if is_passed_over {
                &self.entered[..at]
            } else {
                &self.entered[at..=at]
            };

            ears.are_deaf_to_what_is_held(newly_hear, |source| freed.contains(source));
        }
    }

    fn is_passed_over(&self, context: &str, action: &str, player: Player) -> bool {
        self.passed_over.iter().any(|((of, passed), players)| {
            *of == context && passed.as_ref() == action && players.contains(&player)
        })
    }

    fn used_by_it_alone(&self, context: &str, action: &str) -> BTreeSet<Source> {
        let (its, of_others): (Vec<_>, Vec<_>) = self
            .context(context)
            .into_iter()
            .flat_map(|context| &context.actions)
            .partition(|(named, _)| named.as_ref() == action);

        let used = |actions: Vec<(&Word, &Reads)>| -> BTreeSet<Source> {
            actions
                .into_iter()
                .flat_map(|(_, reads)| reads.sources())
                .flat_map(|source| source.parts().chain([source]))
                .collect()
        };

        &used(its) - &used(of_others)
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

        let used_there = self.used_in(context);

        self.entered.retain(|entered| *entered != context);
        self.heard_only_by.remove(context);

        let entered = self.entered.clone();
        let were_hidden = self.wholly_bound_to(&entered, &used_there);

        for ears in self.all_ears() {
            ears.leave(context, &entered, &used_there);
            ears.named.retain(|action, _| !were_hidden.contains(action));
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

    pub fn leans_once_squared_by(&mut self, action: &'static str, times: [f32; 2]) {
        if times.iter().all(|times| times.is_finite()) {
            self.leaning.insert(action, times);
        }
    }

    pub fn turns_by(&mut self, action: &'static str, by: TurnsBy) {
        if by.times.iter().all(|times| times.is_finite()) {
            self.turning.insert(action, by);
        }
    }

    pub fn made_to_act(&self, action: &str) -> Acts {
        self.contexts
            .values()
            .filter_map(|context| context.reads(action)?.acts())
            .find(|acts| *acts != Acts::Never)
            .unwrap_or_default()
    }

    pub fn how_it_acts(&self, action: &str, reads: &Reads) -> Option<Acts> {
        let said = self.turning.get(action).and_then(|by| by.acts);

        reads.acts().map(|made| said.unwrap_or(made))
    }

    pub fn wants_motion(&self) -> bool {
        self.contexts
            .values()
            .flat_map(|context| &context.actions)
            .any(|(action, reads)| self.turns(action, reads))
    }

    fn turns(&self, action: &str, reads: &Reads) -> bool {
        self.how_it_acts(action, reads)
            .is_some_and(|acts| acts != Acts::Never)
    }

    pub fn let_go(&mut self) {
        self.hear(&Event::Focused(false));
        self.hear(&Event::PointerLeft);

        for ears in self.all_ears() {
            ears.forget_what_was_struck();
        }
    }

    pub fn asks_by_name(&self, action: &str) -> Option<&Reads> {
        self.contexts
            .values()
            .find_map(|context| context.reads(action))
    }

    fn ears_of_the_first(&mut self) -> impl Iterator<Item = &mut Ears> {
        iter::once(&mut self.everyone).chain(self.apart.get_mut(&Player::FIRST))
    }

    pub fn holds_by_name(&mut self, action: &str, by: [f32; 2]) {
        let action = Word::from(action.to_owned());

        for ears in self.ears_of_the_first() {
            ears.hear_by_name(&action, by);
        }
    }

    pub fn pushes_by_name(&mut self, action: &str, by: [f32; 2]) {
        let action = Word::from(action.to_owned());

        for ears in self.ears_of_the_first() {
            ears.hear_a_push_by_name(&action, by);
        }
    }

    pub fn hear(&mut self, event: &Event) {
        match event {
            Event::PadCame { pad } => self.players.has_come(*pad),

            Event::PadGone { pad } => {
                self.players.has_gone(*pad);
                self.pads.remove(pad);
                self.steadies.remove(pad);
                self.follow_who_plays();
            }

            Event::PadMoved { pad, motion } => self.feel_a_pad_turned(*pad, motion),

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

    pub fn learn_how_a_pad_rests(&mut self, event: &Event) {
        if let Event::PadMoved { pad, motion } = event {
            self.steadied(*pad, motion);
        }
    }

    fn steadied(&mut self, pad: PadId, motion: &Motion) -> Option<[f32; 2]> {
        let is_one_too_many = !self.steadies.contains_key(&pad) && self.steadies.len() >= MOST_PADS;

        (!is_one_too_many).then(|| self.steadies.entry(pad).or_default().turns(motion))
    }

    fn feel_a_pad_turned(&mut self, pad: PadId, motion: &Motion) {
        let Some(turned) = self.steadied(pad, motion) else {
            return;
        };

        self.everyone.feel_a_turn(turned);

        if let Some(player) = self.players.whose(pad)
            && let Some(ears) = self.apart.get_mut(&player)
        {
            ears.feel_a_turn(turned);
        }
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

    pub fn first_keeps_to_the_keyboard(&mut self, asked: bool) {
        self.players.first_is_asked_to_keep_to_the_keyboard(asked);
        self.follow_who_plays();
    }

    pub fn a_person_keeps_the_first_to_the_keyboard(&mut self, said: Option<bool>) {
        self.players.first_is_said_to_keep_to_the_keyboard(said);
        self.follow_who_plays();
    }

    pub const fn is_first_asked_to_keep_to_the_keyboard(&self) -> bool {
        self.players.is_first_asked_to_keep_to_the_keyboard()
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
        self.steadies.clone_from(&before.steadies);
        self.follow_who_plays();
    }

    pub fn have_these_pads(&mut self, there: &[PadId]) {
        self.players.have_these_pads(there);
        self.pads.retain(|pad, _| there.contains(pad));
        self.steadies.retain(|pad, _| there.contains(pad));
        self.follow_who_plays();
    }

    pub fn whose(&self, pad: PadId) -> Option<Player> {
        if self.players.are_several() {
            self.players.whose(pad)
        } else {
            Some(Player::FIRST)
        }
    }

    fn taken(&self, player: Player, ears: &Ears, heard: &Heard) -> (Input, PressedOnce) {
        let mut pressed_once = heard.pressed_once.clone();
        let mut taken = BTreeSet::new();
        let mut push_is_taken = false;
        let mut turn_is_taken = false;
        let mut input = Input::default();

        for entered in self.entered.iter().rev() {
            if !self.is_heard_by(entered, player) {
                continue;
            }

            let Some(context) = self.contexts.get(entered) else {
                continue;
            };
            let listened_for: Vec<(&Word, &Reads)> = context
                .actions
                .iter()
                .filter(|(action, _)| !self.is_passed_over(entered, action, player))
                .collect();
            let sources = || listened_for.iter().flat_map(|(_, reads)| reads.sources());
            let is_said_with_another: BTreeSet<Source> = sources()
                .filter(|source| heard.struck.contains(source) || ears.began_together(*source))
                .filter_map(Source::struck_last)
                .collect();
            let audible = Audible {
                ears,
                heard,
                context: entered,
                taken: &taken,
                is_said_with_another: is_said_with_another.clone(),
                push_is_taken,
                turn_is_taken,
                keys_are_typed_with: self.keys_are_typed_with,
                stays: &self.stays,
                leaning: &self.leaning,
                turning: &self.turning,
            };

            for &(action, reads) in &listened_for {
                if input.knows(action) {
                    continue;
                }

                audible.turned_over(action, reads, &mut pressed_once);

                let was = heard.before.now(action);

                let now = audible
                    .asked_by_name(action, reads, was)
                    .unwrap_or_else(|| audible.now(action, reads, was, &pressed_once));

                input = input.with(action.clone(), now);
            }

            for &(action, reads) in &listened_for {
                push_is_taken |= matches!(reads, Reads::Push { .. });
                turn_is_taken |= self.turns(action, reads);
            }

            taken.extend(sources());
            taken.extend(is_said_with_another);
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

        (input, pressed_once)
    }

    fn since(
        &mut self,
        which: fn(&mut Ears) -> &mut Heard,
        which_from_afar: fn(&mut Far) -> &mut Since,
    ) -> Input {
        let mut everyone = mem::take(&mut self.everyone);
        let mut apart = mem::take(&mut self.apart);

        let asked_by = |player: Player, ears: &mut Ears| {
            let heard = mem::take(which(ears));
            let (input, pressed_once) = self.taken(player, ears, &heard);
            let heard = which(ears);

            heard.before = input.clone();
            heard.pressed_once = pressed_once;

            input
        };

        let together = asked_by(Player::FIRST, &mut everyone);
        let mut each: BTreeMap<Player, Apart> = apart
            .iter_mut()
            .map(|(player, ears)| {
                let apart = Apart {
                    asks: asked_by(*player, ears),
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
