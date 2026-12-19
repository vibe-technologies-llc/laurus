use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
};

use laurus_platform::Event;

use crate::{
    input::{Input, Now, Word},
    listening::Listening,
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

struct Entered {
    context: &'static str,
    deaf_to: BTreeSet<Source>,
}

const IS_HELD_FROM: f32 = 0.5;
const IS_LET_GO_UNDER: f32 = 0.4;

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
    entered: Vec<Entered>,
    held: BTreeSet<Source>,
    leans: BTreeMap<Source, f32>,
    frame: Heard,
    step: Heard,
    keys_are_typed_with: bool,
    pub(crate) listening: Listening,
    pub(crate) wishes: Wishes,
}

#[derive(Default)]
struct Heard {
    struck: BTreeSet<Source>,
    pushed: [f32; 2],
    notches: f32,
    before: Input,
}

struct Audible<'a> {
    heard: &'a Heard,
    held: &'a BTreeSet<Source>,
    leans: &'a BTreeMap<Source, f32>,
    taken: &'a BTreeSet<Source>,
    deaf_to: &'a BTreeSet<Source>,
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

const fn is_a_key(source: &Source) -> bool {
    matches!(source, Source::Key(_))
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

        !is_typed_with && !self.taken.contains(&source) && !self.deaf_to.contains(&source)
    }

    fn is_held(&self, sources: &[Source]) -> bool {
        sources
            .iter()
            .any(|source| self.held.contains(source) && self.is_heard(*source))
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
                self.leans.get(source).copied().unwrap_or_default()
            } else {
                f32::from(u8::from(
                    self.held.contains(source) || self.heard.struck.contains(source),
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
        self.entered
            .iter()
            .any(|entered| entered.context == context)
    }

    pub fn enter(&mut self, context: &'static str) {
        if !self.is_in(context) {
            self.entered.push(Entered {
                context,
                deaf_to: self.held.clone(),
            });
        }
    }

    pub fn enter_above_all(&mut self, context: &'static str) {
        self.enter(context);

        let is_above_all = |entered: &Entered| entered.context == context;

        if !self.entered.last().is_some_and(is_above_all)
            && let Some(at) = self.entered.iter().position(is_above_all)
        {
            let entered = self.entered.remove(at);

            self.entered.push(entered);
        }
    }

    pub fn leave(&mut self, context: &str) {
        let left = self
            .entered
            .iter()
            .any(|entered| entered.context == context);

        if !left {
            return;
        }

        let used_there: Vec<_> = self
            .context(context)
            .into_iter()
            .flat_map(Context::sources)
            .filter(|source| self.held.contains(source))
            .collect();

        self.entered.retain(|entered| entered.context != context);

        for entered in &mut self.entered {
            entered.deaf_to.extend(&used_there);
        }
    }

    pub fn keys_are_typed_with(&mut self, are_typed_with: bool) {
        if self.keys_are_typed_with && !are_typed_with {
            for entered in &mut self.entered {
                entered
                    .deaf_to
                    .extend(self.held.iter().filter(|source| is_a_key(source)));
            }
        }

        self.keys_are_typed_with = are_typed_with;
    }

    pub fn let_go(&mut self) {
        self.hear(&Event::Focused(false));
        self.hear(&Event::PointerLeft);

        for heard in [&mut self.frame, &mut self.step] {
            heard.struck.clear();
            heard.pushed = [0.0; 2];
            heard.notches = 0.0;
        }
    }

    pub fn hear(&mut self, event: &Event) {
        let mut news = self.listening.to(event);

        if let Some([x, y]) = self.pointer {
            news.pushed[0] *= x;
            news.pushed[1] *= y;
        }

        if news.everything_was_let_go {
            self.held.clear();
            self.leans.clear();
        }

        for (source, by) in &news.leans {
            let was_held = self.held.contains(source);

            self.leans.insert(*source, *by);

            if !was_held && *by >= IS_HELD_FROM {
                news.struck.push(*source);
                news.stays_held = true;
            } else if was_held && *by < IS_LET_GO_UNDER {
                news.let_go.push(*source);
            }
        }

        for source in news.let_go {
            self.held.remove(&source);
        }

        for source in &news.struck {
            if news.stays_held {
                self.held.insert(*source);
            }
        }

        if self.keys_are_typed_with {
            news.struck.retain(|source| !is_a_key(source));
        }

        for heard in [&mut self.frame, &mut self.step] {
            heard.struck.extend(&news.struck);
            heard.notches += news.notches;

            for (pushed, by) in heard.pushed.iter_mut().zip(news.pushed) {
                *pushed += by;
            }
        }

        for entered in &mut self.entered {
            entered.deaf_to.retain(|source| self.held.contains(source));
        }
    }

    fn taken(&self, heard: &Heard) -> Input {
        let mut taken = BTreeSet::new();
        let mut push_is_taken = false;
        let mut wheel_is_taken = false;
        let mut input = Input::default();

        for entered in self.entered.iter().rev() {
            let Some(context) = self.contexts.get(entered.context) else {
                continue;
            };
            let audible = Audible {
                heard,
                held: &self.held,
                leans: &self.leans,
                taken: &taken,
                deaf_to: &entered.deaf_to,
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

    fn since(&mut self, which: fn(&mut Self) -> &mut Heard) -> Input {
        let heard = mem::take(which(self));
        let input = self.taken(&heard);

        which(self).before = input.clone();

        input
    }

    pub fn since_the_last_frame(&mut self) -> Input {
        self.since(|controls| &mut controls.frame)
    }

    pub fn since_the_last_step(&mut self) -> Input {
        self.since(|controls| &mut controls.step)
    }
}

#[cfg(test)]
mod tests;
