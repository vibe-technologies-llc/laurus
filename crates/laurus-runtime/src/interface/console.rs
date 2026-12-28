use std::{collections::VecDeque, mem, slice};

use bevy_ecs::{
    entity::Entity,
    hierarchy::{ChildOf, Children},
    world::{Mut, World},
};
use laurus_core::{Asking, ReadId, Reading};
use laurus_input::{Context, Controls, Reads, Source};
use laurus_interface::{
    Button, Field, Interface, Keys, Panel, Scrolls, Speech, Stroke, Taken, Toward, Values, Words,
};
use laurus_platform::{
    Button as PointerButton, Caps, Event, Key, Modifiers, PadButton, Press, Writing,
};
use laurus_render::{Area, Overlay, View};
use laurus_scene::Id;
use laurus_script::{Helped, Scripting, Sort, offered::Offer};

use super::{
    CLICK, Hearing, Pointing, Screen, Strokes, WHEEL, keys_of,
    menu::{BLUE, INK, OVER, RAISED, SELECTED, WINDOW},
    rows::{holds_as_many, is_told_beside, says},
    writes_at,
};
use crate::{
    beheld::{
        ASKS_WHAT_IS, SHOWS_SOLIDS, SHOWS_SOUNDS, asks_what_is, shows_what_is_heard,
        shows_what_is_solid,
    },
    console::{Answer, Given, LONGEST_LINE, LineAsked, OPENS_THE_CONSOLE, Typed},
    error::Result,
    game::Bound,
    sketches::MAKING,
    speech::engine::EngineWords,
};

const POINTED: &str = "pointed-at-in-the-console";
const MOST_ANSWERS: usize = 64;
const ROWS_OFFERED: usize = 6;
const ANSWERS_THAT_FIT: usize = 6;
const HIGH_OF_THE_ANSWERS: f32 = 340.0;
const A_PAGE_OF_ANSWERS: f32 = 300.0;
const PAST_THE_LAST: f32 = 1e6;
const HIGH_OF_THE_LINE: f32 = 48.0;
const FROM_THE_EDGE: f32 = 16.0;
const WITHIN: f32 = 14.0;
const GAP: f32 = 8.0;
const ROUND: f32 = 8.0;
const BACKED_BY: f32 = 0.88;
const TYPE: f32 = 24.0;
const SMALLER: f32 = 20.0;
const SECONDARY: [f32; 3] = [0.48, 0.55, 0.67];
const WARNING: [f32; 3] = [0.96, 0.57, 0.17];
const TOLD_APART_BY: u64 = 1 << 61;

const ITSELF: EngineWords = EngineWords::by("engine.making.console");
const TITLE: &str = "engine.making.console";
const LINE_FOR: EngineWords = EngineWords::by("engine.making.line-for");
const LINE_FOR_THE_SCENE: EngineWords = EngineWords::by("engine.making.line-for-the-scene");
const HOW_IT_IS_USED: &str = "engine.making.how-it-is-used";
const WRONG: EngineWords = EngineWords::by("engine.making.wrong");
const NOT_FOR_WHO_JOINED: EngineWords = EngineWords::by("engine.making.not-for-who-joined");

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    Nothing,
    Closes,
    Runs(LineAsked),
    Pins,
}

#[derive(Default)]
struct Offered {
    helped: Helped,
    stands_on: Option<usize>,
    is_put_away: bool,
}

pub struct Console {
    screen: Screen,
    world: World,
    itself: Entity,
    list: Entity,
    offers: Entity,
    offer_rows: Vec<Entity>,
    details: Vec<Entity>,
    hint: Entity,
    whose: Entity,
    field: Entity,
    answers: VecDeque<Entity>,
    held: Modifiers,
    typed: Typed,
    recalls: Option<usize>,
    set_aside: String,
    offered: Offered,
    helped_with: Option<(String, usize)>,
    scripting: Scripting,
    to: Option<Id>,
}

fn words(says: &str, size: f32, colour: [f32; 3]) -> Words {
    Words {
        says: says.to_owned(),
        size,
        colour,
        ..Words::default()
    }
}

fn on_one_row(says: &str, size: f32, colour: [f32; 3]) -> Words {
    Words {
        wraps: false,
        ..words(says, size, colour)
    }
}

fn row(rank: usize) -> Panel {
    Panel {
        rank: rank as i32,
        ..Panel::default()
    }
}

fn is_a_press(event: &Event) -> Option<Key> {
    match event {
        Event::Key {
            key,
            press: Press::Pressed,
        }
        | Event::KeyRepeated { key } => Some(*key),
        _ => None,
    }
}

fn hears_what_opens(bound: &Controls) -> Controls {
    let mut controls = Controls::default();

    let opens = bound
        .context(MAKING)
        .and_then(|making| making.reads(OPENS_THE_CONSOLE))
        .cloned()
        .unwrap_or_else(|| Reads::button([Source::from(Key::F8)]));
    let asks = bound
        .context(MAKING)
        .and_then(|making| making.reads(ASKS_WHAT_IS))
        .cloned()
        .unwrap_or_else(asks_what_is);
    let shows = bound
        .context(MAKING)
        .and_then(|making| making.reads(SHOWS_SOLIDS))
        .cloned()
        .unwrap_or_else(shows_what_is_solid);
    let sounds = bound
        .context(MAKING)
        .and_then(|making| making.reads(SHOWS_SOUNDS))
        .cloned()
        .unwrap_or_else(shows_what_is_heard);
    let pointed = Context::default()
        .with(CLICK, Reads::button([PointerButton::Left]))
        .with(WHEEL, Reads::wheel(1.0));

    controls
        .declare(
            MAKING,
            Context::default()
                .with(OPENS_THE_CONSOLE, opens)
                .with(ASKS_WHAT_IS, asks)
                .with(SHOWS_SOLIDS, shows)
                .with(SHOWS_SOUNDS, sounds),
        )
        .declare(POINTED, pointed);
    controls.enter(MAKING);
    controls.enter(POINTED);

    controls
}

fn hinted(offered: &Offered, scripting: &Scripting) -> String {
    let stood_on = offered
        .stands_on
        .and_then(|at| offered.helped.offers.offers.get(at));

    if let Some(offer) = stood_on {
        let says = scripting
            .verbs_named(&offer.label)
            .next()
            .filter(|_| offer.sort == Sort::Verb)
            .map(|verb| verb.says);

        return says.map_or_else(
            || format!("{} {}", offer.label, offer.detail),
            |says| format!("{} · {says}", offer.label),
        );
    }

    offered
        .helped
        .hint
        .as_ref()
        .map_or_else(String::new, |hint| {
            let takes = hint.takes.join(", ");

            format!("{}({takes}) · {}", hint.name, hint.says)
        })
}

impl Offered {
    fn all(&self) -> &[Offer] {
        if self.is_put_away {
            &[]
        } else {
            &self.helped.offers.offers
        }
    }

    fn goes(&mut self, is_down: bool) {
        let count = self.all().len();

        self.stands_on = match (self.stands_on, is_down) {
            _ if count == 0 => None,
            (None, true) => Some(0),
            (None, false) => Some(count - 1),
            (Some(at), true) => (at + 1 < count).then_some(at + 1),
            (Some(at), false) => at.checked_sub(1),
        };
    }

    fn first_shown(&self) -> usize {
        let last_first = self.all().len().saturating_sub(ROWS_OFFERED);

        self.stands_on
            .map_or(0, |at| at.saturating_sub(ROWS_OFFERED / 2))
            .min(last_first)
    }
}

impl Console {
    pub fn new(screen: Screen, scripting: Scripting, typed: Typed) -> Self {
        let mut world = World::new();

        world.insert_resource(Interface::default());
        world.insert_resource(Pointing::default());
        world.insert_resource(Strokes::default());
        world.insert_resource(Keys(keys_of));

        let whole = world
            .spawn(Panel {
                fills: true,
                within: FROM_THE_EDGE,
                mirrors: false,
                ..Panel::default()
            })
            .id();

        world.spawn((
            Panel {
                fills: true,
                ..row(0)
            },
            ChildOf(whole),
        ));

        let itself = world
            .spawn((
                Panel {
                    gap: GAP,
                    within: WITHIN,
                    round: ROUND,
                    colour: WINDOW,
                    opacity: BACKED_BY,
                    mirrors: false,
                    ..row(1)
                },
                ChildOf(whole),
            ))
            .id();
        let mut below = |panel: Panel| world.spawn((panel, ChildOf(itself))).id();

        let list = below(Panel {
            shown: false,
            gap: GAP,
            mirrors: false,
            ..row(0)
        });
        let offers = below(Panel {
            shown: false,
            round: ROUND,
            colour: RAISED,
            opacity: 1.0,
            mirrors: false,
            ..row(1)
        });
        let hint = below(Panel {
            speaks_up: true,
            mirrors: false,
            ..row(2)
        });
        let line = below(Panel {
            holds: "across".to_owned(),
            high: Some(HIGH_OF_THE_LINE),
            gap: GAP * 2.0,
            mirrors: false,
            ..row(3)
        });
        let help = below(row(4));

        world.entity_mut(list).insert(Scrolls::default());
        world.entity_mut(help).insert(Words {
            key: HOW_IT_IS_USED.to_owned(),
            ..words("", SMALLER, SECONDARY)
        });

        let whose = world.spawn((row(0), ChildOf(line))).id();
        let field = world
            .spawn((
                Panel {
                    fills: true,
                    within: GAP,
                    round: ROUND,
                    colour: RAISED,
                    opacity: 1.0,
                    mirrors: false,
                    ..row(1)
                },
                Button {
                    over: RAISED,
                    ..Button::default()
                },
                Field {
                    most: LONGEST_LINE as i32,
                    ..Field::default()
                },
                on_one_row("", TYPE, INK),
                ChildOf(line),
            ))
            .id();

        Self {
            screen,
            world,
            itself,
            list,
            offers,
            offer_rows: Vec::new(),
            details: Vec::new(),
            hint,
            whose,
            field,
            answers: VecDeque::new(),
            held: Modifiers::default(),
            typed,
            recalls: None,
            set_aside: String::new(),
            offered: Offered::default(),
            helped_with: None,
            scripting,
            to: None,
        }
    }

    pub fn opens(&mut self, (bound, caps): (&Controls, &Caps), to: Option<Id>) {
        self.world.resource_mut::<Pointing>().caps.clone_from(caps);
        self.world.insert_resource(Bound(hears_what_opens(bound)));
        self.world.resource_mut::<Strokes>().lets_go();
        self.held = Modifiers::default();
        self.is_said_to(to);
    }

    pub fn is_said_to(&mut self, to: Option<Id>) {
        if self.to != to {
            self.to = to;
            self.helped_with = None;
        }
    }

    pub const fn scripting(&self) -> &Scripting {
        &self.scripting
    }

    pub const fn world(&mut self) -> &mut World {
        &mut self.world
    }

    pub const fn to(&self) -> Option<&Id> {
        self.to.as_ref()
    }

    pub fn writes_at(&mut self, world_in: Area) -> Option<Writing> {
        writes_at(&mut self.world, world_in)
    }

    pub fn is_written(&self) -> (String, usize) {
        let typed = self
            .world
            .resource::<Interface>()
            .what_is_typed(&self.world)
            .map(|(says, caret)| (says.to_owned(), caret.at));

        typed.unwrap_or_else(|| {
            let says = self
                .world
                .get::<Words>(self.field)
                .map(|words| words.says.clone())
                .unwrap_or_default();
            let end = says.len();

            (says, end)
        })
    }

    pub fn wants_help_with(&self) -> Option<(String, usize)> {
        let is_written = self.is_written();

        (self.helped_with.as_ref() != Some(&is_written)).then_some(is_written)
    }

    pub fn is_helped(&mut self, with: (String, usize), helped: Helped) {
        let has_only_moved = self
            .helped_with
            .as_ref()
            .is_some_and(|(before, _)| *before == with.0);

        self.offered = Offered {
            helped,
            stands_on: None,
            is_put_away: has_only_moved || self.recalls.is_some(),
        };
        self.helped_with = Some(with);
    }

    fn makes(&mut self, stroke: Stroke) {
        self.world
            .resource_scope(|world, mut interface: Mut<'_, Interface>| {
                interface.types(world, stroke);
            });
    }

    fn is_typed_into(&mut self) {
        let field = self.field;

        self.world
            .resource_scope(|world, mut interface: Mut<'_, Interface>| {
                if interface.typed_in() != Some(field) {
                    interface.stands_on(Some(field));
                    interface.chooses(world);
                }
            });
    }

    fn is_written_over(&mut self, says: &str) {
        self.makes(Stroke::ChoosesAll);

        if says.is_empty() {
            self.makes(Stroke::Takes(Taken::Back));
        } else {
            self.makes(Stroke::Writes(says.to_owned()));
        }
    }

    fn takes(&mut self, at: usize) {
        let Some(offer) = self.offered.all().get(at).cloned() else {
            return;
        };

        let (written, caret) = self.is_written();
        let from = self.offered.helped.offers.from.min(caret);
        let opens = &offer.insert[offer.caret..];

        let is_opened_already = !opens.is_empty() && written[caret..].starts_with('(');
        let insert = if is_opened_already {
            offer.label.as_str()
        } else {
            offer.insert.as_str()
        };
        let back = insert
            .get(offer.caret..)
            .map_or(0, |after| after.chars().count());

        self.recalls = None;
        self.makes(Stroke::TakesBack {
            before: caret - from,
            after: 0,
        });
        self.makes(Stroke::Writes(insert.to_owned()));

        for _ in 0..back {
            self.makes(Stroke::Goes {
                toward: Toward::Left,
                chooses: false,
            });
        }
    }

    fn recalls(&mut self, is_back: bool) {
        let count = self.typed.lines().len();

        let to = match (self.recalls, is_back) {
            (None, true) => count.checked_sub(1),
            (None, false) => return,
            (Some(at), true) => Some(at.saturating_sub(1)),
            (Some(at), false) => (at + 1 < count).then_some(at + 1),
        };

        if self.recalls.is_none() {
            self.set_aside = self.is_written().0;
        }

        self.recalls = to;

        let says = to
            .and_then(|at| self.typed.lines().get(at).cloned())
            .unwrap_or_else(|| mem::take(&mut self.set_aside));

        self.is_written_over(&says);
        self.offered.is_put_away = true;
    }

    fn runs(&mut self) -> Asked {
        let (says, _) = self.is_written();

        if says.trim().is_empty() {
            return Asked::Nothing;
        }

        self.typed.adds(&says);
        self.recalls = None;
        self.is_written_over("");

        Asked::Runs(LineAsked {
            says,
            to: self.to.clone(),
        })
    }

    fn scrolls_by(&mut self, units: f32) {
        let list = self.list;

        self.world
            .resource_scope(|world, mut interface: Mut<'_, Interface>| {
                if let Some(laid) = interface.is_laid_in(list) {
                    interface.scrolls(world, laid.middle(), units);
                }
            });
    }

    fn hears_a_key(&mut self, key: Key) -> Option<Asked> {
        let is_among_offers = !self.offered.all().is_empty() && self.recalls.is_none();

        match key {
            Key::Escape if is_among_offers => self.offered.is_put_away = true,
            Key::Escape => return Some(Asked::Closes),
            Key::Tab => self.takes(self.offered.stands_on.unwrap_or(0)),

            Key::Enter | Key::NumpadEnter => match self.offered.stands_on {
                Some(at) if is_among_offers => self.takes(at),
                _ => return Some(self.runs()),
            },

            Key::ArrowUp | Key::ArrowDown if is_among_offers => {
                self.offered.goes(key == Key::ArrowDown);
            }

            Key::ArrowUp | Key::ArrowDown => self.recalls(key == Key::ArrowUp),
            Key::PageUp => self.scrolls_by(-A_PAGE_OF_ANSWERS),
            Key::PageDown => self.scrolls_by(A_PAGE_OF_ANSWERS),
            _ => return None,
        }

        Some(Asked::Nothing)
    }

    pub fn hears(
        &mut self,
        events: &[Event],
        (world_in, larger): (Area, f32),
        spells: &dyn Fn(Key) -> Option<char>,
    ) -> Vec<Asked> {
        let mut asked = Vec::new();

        {
            let mut pointing = self.world.resource_mut::<Pointing>();

            pointing.words_are_larger_by = larger;
            pointing.has_moved = false;
            pointing.has_pressed_second = false;
            pointing.hears(events, world_in);
        }

        self.is_laid_out();
        self.is_typed_into();

        for event in events {
            if let Event::Modified(held) = event {
                self.held = *held;
            }

            self.world.resource_mut::<Bound>().0.hear(event);

            let [is_closed, is_pinned] = {
                let bound = &mut self.world.resource_mut::<Bound>().0;
                let now = bound.since_the_last_step();

                [OPENS_THE_CONSOLE, ASKS_WHAT_IS].map(|action| now.pressed(action))
            };

            if is_pinned {
                asked.push(Asked::Pins);

                return asked;
            }

            if is_closed || Source::struck(event) == Some(Source::Pad(PadButton::East)) {
                asked.push(Asked::Closes);

                return asked;
            }

            let is_plain = !self.held.control && !self.held.alt && !self.held.logo;
            let done = is_a_press(event)
                .filter(|_| is_plain)
                .and_then(|key| self.hears_a_key(key));

            if let Some(done) = done {
                let is_over = done == Asked::Closes;

                asked.push(done);

                if is_over {
                    return asked;
                }

                continue;
            }

            self.world
                .resource_mut::<Strokes>()
                .hears(slice::from_ref(event), spells);
            self.takes_its_strokes();
        }

        if let Some(at) = self.hears_the_pointer() {
            self.takes(at);
        }

        self.is_typed_into();

        asked
    }

    pub fn takes_its_strokes(&mut self) {
        let strokes = self.world.resource_mut::<Strokes>().take_what_was_made();

        for stroke in strokes.made() {
            self.recalls = None;
            self.makes(stroke.clone());
        }
    }

    fn is_laid_out(&mut self) {
        let pointing = self.world.resource::<Pointing>().clone();

        self.world
            .resource_scope(|world, mut interface: Mut<'_, Interface>| {
                interface.writes_larger(pointing.words_are_larger_by);
                interface.lays_out(world, pointing.screen, &|_| None);
            });
    }

    fn hears_the_pointer(&mut self) -> Option<usize> {
        let asked = self.world.resource_mut::<Bound>().0.since_the_last_frame();
        let pointing = self.world.resource::<Pointing>().clone();

        let chosen = self
            .world
            .resource_scope(|world, mut interface: Mut<'_, Interface>| {
                let mut hearing = Hearing {
                    world,
                    interface: &mut interface,
                    chosen: Vec::new(),
                    pressed_twice: Vec::new(),
                    pressed_second: Vec::new(),
                };

                hearing.the_pointer(&asked, &pointing);
                hearing.the_wheel(&asked, &pointing, &|_| None);

                hearing.chosen
            });

        self.offer_chosen(&chosen)
    }

    fn offer_chosen(&self, chosen: &[Entity]) -> Option<usize> {
        let row = self
            .offer_rows
            .iter()
            .position(|row| chosen.contains(row))?;

        Some(self.offered.first_shown() + row)
    }

    pub fn is_answered(&mut self, answer: &Answer, speech: &Speech) {
        let (gives, colour) = match &answer.gives {
            Given::Nothing => (None, INK),
            Given::Value(says) => (Some(says.clone()), BLUE),
            Given::Wrong(says) => (Some(says.clone()), WARNING),

            Given::RefusedToWhoJoined => (Some(NOT_FOR_WHO_JOINED.said_by(speech)), WARNING),
        };
        let called = match &answer.gives {
            Given::Wrong(_) => WRONG.said_by(speech),
            Given::Nothing | Given::Value(_) | Given::RefusedToWhoJoined => String::new(),
        };

        let after = self
            .answers
            .back()
            .and_then(|last| self.world.get::<Panel>(*last))
            .map_or(0, |last| last.rank + 1);
        let list = self.list;

        let one = self
            .world
            .spawn((
                Panel {
                    rank: after,
                    mirrors: false,
                    ..Panel::default()
                },
                ChildOf(list),
            ))
            .id();

        let is_all_there_is = gives.is_none() && answer.printed.is_empty();
        let typed = (format!("› {}", answer.line.says), SECONDARY, String::new());
        let printed = answer
            .printed
            .iter()
            .map(|says| (says.clone(), INK, String::new()));
        let gives = gives.map(|says| (says, colour, called));

        for (rank, (says, colour, called)) in
            [typed].into_iter().chain(printed).chain(gives).enumerate()
        {
            self.world.spawn((
                Panel {
                    called,
                    speaks_up: rank > 0 || is_all_there_is,
                    mirrors: false,
                    ..row(rank)
                },
                words(&says, TYPE, colour),
                ChildOf(one),
            ));
        }

        self.answers.push_back(one);

        if self.answers.len() > MOST_ANSWERS
            && let Some(oldest) = self.answers.pop_front()
        {
            self.world.despawn(oldest);
        }

        let rows = self
            .answers
            .iter()
            .filter_map(|answer| self.world.get::<Children>(*answer))
            .map(|children| children.len())
            .sum::<usize>();

        if let Some(mut list) = self.world.get_mut::<Panel>(list) {
            list.shown = true;
            list.high = (rows > ANSWERS_THAT_FIT).then_some(HIGH_OF_THE_ANSWERS);
        }

        if let Some(mut scrolls) = self.world.get_mut::<Scrolls>(self.list) {
            scrolls.at = PAST_THE_LAST;
        }
    }

    fn shows_what_is_offered(&mut self) {
        let first = self.offered.first_shown();
        let shown: Vec<(usize, Offer)> = self
            .offered
            .all()
            .iter()
            .cloned()
            .enumerate()
            .skip(first)
            .take(ROWS_OFFERED)
            .collect();
        let offers = self.offers;

        holds_as_many(
            &mut self.world,
            &mut self.offer_rows,
            shown.len(),
            |world, index| {
                world
                    .spawn((
                        Panel {
                            holds: "across".to_owned(),
                            within: GAP * 0.5,
                            round: ROUND,
                            colour: SELECTED,
                            mirrors: false,
                            ..row(index)
                        },
                        Button {
                            over: OVER,
                            ..Button::default()
                        },
                        ChildOf(offers),
                    ))
                    .id()
            },
        );
        self.details
            .retain(|detail| self.world.get_entity(*detail).is_ok());

        for index in self.details.len()..shown.len() {
            let detail = self
                .world
                .spawn((row(1), ChildOf(self.offer_rows[index])))
                .id();

            self.details.push(detail);
        }

        for (index, (at, offer)) in shown.iter().enumerate() {
            let (row, detail) = (self.offer_rows[index], self.details[index]);
            let is_stood_on = self.offered.stands_on == Some(*at);

            if let Some(mut panel) = self.world.get_mut::<Panel>(row) {
                panel.opacity = f32::from(u8::from(is_stood_on));
                panel.called.clone_from(&offer.label);
            }

            says(
                &mut self.world,
                detail,
                on_one_row(&format!("{}  {}", offer.label, offer.detail), SMALLER, INK),
            );
        }

        if let Some(mut panel) = self.world.get_mut::<Panel>(offers) {
            panel.shown = !shown.is_empty();
        }

        let hint = hinted(&self.offered, &self.scripting);

        if let Some(mut panel) = self.world.get_mut::<Panel>(self.hint) {
            panel.shown = !hint.is_empty();
        }

        says(&mut self.world, self.hint, words(&hint, SMALLER, SECONDARY));
    }

    pub fn shows(&mut self, (world_in, view): (Area, &View), speech: &Speech) -> Result<()> {
        let line_for = self.to.as_ref().map_or_else(
            || LINE_FOR_THE_SCENE.said_by(speech),
            |to| {
                let who = Values::from([(
                    "who".to_owned(),
                    laurus_interface::Given::Text(to.to_string()),
                )]);

                LINE_FOR.said_with(speech, &who)
            },
        );
        let whose = self
            .to
            .as_ref()
            .map_or("›".to_owned(), |to| format!("{to} ›"));

        self.world.insert_resource(speech.as_it_says(TITLE));
        self.shows_what_is_offered();
        says(&mut self.world, self.whose, on_one_row(&whose, TYPE, BLUE));

        for (panel, called) in [
            (self.itself, ITSELF.said_by(speech)),
            (self.field, line_for),
        ] {
            if let Some(mut panel) = self.world.get_mut::<Panel>(panel)
                && panel.called != called
            {
                panel.called = called;
            }
        }

        self.screen.shows(&mut self.world, world_in, view)
    }

    pub fn overlay(&self) -> Overlay<'_> {
        self.screen.overlay()
    }

    pub fn is_told_with(&self, reading: &mut Reading) {
        is_told_beside(reading, &self.world, TOLD_APART_BY);
    }

    pub fn is_asked(&mut self, asking: &Asking) -> bool {
        let ReadId(id) = asking.of;

        let Some(entity) = Entity::try_from_bits(id ^ TOLD_APART_BY)
            .filter(|entity| self.world.get_entity(*entity).is_ok())
        else {
            return false;
        };

        let chosen = self
            .world
            .resource_scope(|world, mut interface: Mut<'_, Interface>| {
                interface.is_asked(world, entity, &asking.what)
            });

        if let Some(at) = self.offer_chosen(&chosen) {
            self.is_typed_into();
            self.takes(at);
        }

        self.is_typed_into();

        true
    }
}
