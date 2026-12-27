use std::sync::Arc;

use bevy_ecs::{
    component::Component,
    entity::Entity,
    hierarchy::ChildOf,
    resource::Resource,
    world::{Mut, World},
};
use laurus_core::Asks;
use laurus_interface::{Button, Panel, Picture, Words};
use laurus_scene::{
    CastFile, Id,
    story::{Does, Spoken},
};

use super::{
    files::StoryFiles,
    going::{follows_the_host, playing, story_of, words_of},
    parts::{BY_ANYONE, IN_A_BOX, IN_SUBTITLES, Story},
};
use crate::{
    cutscenes::SaidIn,
    interface::Wishes,
    lines_shown::{LineAt, LineShown},
    net::{Net, files::FilesPlayed},
};

const GO_ON: &str = "engine.stories.go-on";
const LOCKED: &str = "engine.stories.locked";
const WIDE: f32 = 1240.0;
const FROM_THE_EDGE: f32 = 44.0;
const PORTRAIT: f32 = 168.0;
const TYPE: f32 = 32.0;
const TYPE_OF_A_NAME: f32 = 25.0;
const INK: [f32; 3] = [0.94, 0.93, 0.9];
const INK_OF_A_NAME: [f32; 3] = [0.93, 0.66, 0.34];
const INK_OF_A_LOCKED_ANSWER: [f32; 3] = [0.38, 0.37, 0.36];
const TYPE_OF_WHY: f32 = 22.0;
const GROUND: [f32; 3] = [0.012, 0.012, 0.016];
const RAISED: [f32; 3] = [0.035, 0.035, 0.044];
const OVER: [f32; 3] = [0.16, 0.12, 0.07];
const ROUND: f32 = 12.0;

#[derive(Clone, Copy, Debug, Component)]
pub(crate) struct ShownOfAStory;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Chooses {
    ToGoOn,
    Answer(Id),
}

#[derive(Clone, Debug, PartialEq, Eq, Component)]
pub struct Pressed {
    pub story: Entity,
    pub question: u32,
    pub chooses: Chooses,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Worded {
    pub key: String,
    pub says: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Offer {
    pub id: Id,
    pub words: Worded,
    pub locked: Option<Worded>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Shows {
    story: Entity,
    line: u32,
    question: u32,
    is_in_a_box: bool,
    name: Worded,
    words: Worded,
    portrait: String,
    answers: Vec<Offer>,
    waits: bool,
    is_answered_here: bool,
}

#[derive(Default, Resource)]
pub struct Shown {
    now: Option<(Shows, Entity)>,
    lines: Vec<SaidIn>,
}

impl Worded {
    fn of(key: &str, says: &str) -> Self {
        Self {
            key: key.to_owned(),
            says: says.to_owned(),
        }
    }

    const fn is_nothing(&self) -> bool {
        self.key.is_empty() && self.says.is_empty()
    }

    fn sized(&self, size: f32, colour: [f32; 3]) -> Words {
        Words {
            says: self.says.clone(),
            key: self.key.clone(),
            size,
            colour,
            ..Words::default()
        }
    }

    pub(super) fn read(&self, world: &World) -> String {
        words_of(world, (&self.key, &self.says))
    }
}

pub(super) fn cast_of(world: &mut World, story: &Story) -> Option<Arc<CastFile>> {
    let file = story_of(world, story.is_in())?;
    let played = world.get_resource::<FilesPlayed>().cloned();

    world
        .resource_mut::<StoryFiles>()
        .cast(&file.cast, played.as_ref())
}

pub(super) fn spoken_now(world: &mut World, story: &Story) -> Option<(Spoken, bool)> {
    if story.enters {
        return None;
    }

    let file = story_of(world, story.is_in())?;

    match &file.nodes.get(&Id::new(&story.node)?)?.does {
        Does::Talk { lines, .. } => lines
            .get(story.line as usize)
            .map(|line| (line.spoken.clone(), !line.goes_on)),

        Does::Question { asks, .. } => Some((asks.clone(), true)),
        _ => None,
    }
}

pub(super) fn answers_now(world: &mut World, story: &Story) -> Vec<Offer> {
    if story.enters {
        return Vec::new();
    }

    let Some(file) = story_of(world, story.is_in()) else {
        return Vec::new();
    };
    let at = Id::new(&story.node).and_then(|node| file.nodes.get(&node));

    let Some(Does::Question { answers, .. }) = at.map(|node| &node.does) else {
        return Vec::new();
    };

    answers
        .iter()
        .filter_map(|answer| {
            let is_open = story.offered().any(|offer| offer == answer.id.as_str());
            let locked = answer
                .locked
                .as_ref()
                .filter(|_| !is_open)
                .map(|why| Worded::of(&why.key, &why.says));

            (is_open || locked.is_some()).then(|| Offer {
                id: answer.id.clone(),
                words: Worded::of(&answer.key, &answer.says),
                locked,
            })
        })
        .collect()
}

pub(super) fn who_speaks(world: &mut World, story: &Story, spoken: &Spoken) -> (Worded, String) {
    let Some(who) = &spoken.who else {
        return Default::default();
    };

    cast_of(world, story)
        .and_then(|cast| {
            let person = cast.people.get(who)?;

            Some((
                Worded::of(&person.key, &person.name),
                person.portrait_in(&spoken.mood).to_owned(),
            ))
        })
        .unwrap_or_else(|| (Worded::of("", who.as_str()), String::new()))
}

fn plays_here(world: &World) -> bool {
    world
        .get_resource::<Net>()
        .is_some_and(|net| net.plays_as().is_some())
}

fn shows(world: &mut World, story: Entity, said: &Story) -> Option<Shows> {
    let (spoken, waits) = spoken_now(world, said)?;
    let (name, portrait) = who_speaks(world, said, &spoken);
    let answers = answers_now(world, said);
    let is_the_host = !follows_the_host(world);

    let shows = Shows {
        story,
        line: said.line,
        question: said.questions,
        is_in_a_box: said.shown_as == IN_A_BOX,
        name,
        words: Worded::of(&spoken.key, &spoken.says),
        portrait,
        waits: waits && answers.is_empty() && is_the_host,
        answers,
        is_answered_here: is_the_host || said.chosen_by == BY_ANYONE && plays_here(world),
    };

    (shows.is_in_a_box || shows.waits || !shows.answers.is_empty()).then_some(shows)
}

struct Laid {
    root: Entity,
    goes_on: Option<Entity>,
}

struct Laying<'a> {
    world: &'a mut World,
    rank: i32,
}

impl Laying<'_> {
    fn panel(&mut self, within: Option<Entity>, panel: Panel) -> Entity {
        self.rank += 1;

        let made = self
            .world
            .spawn((
                Panel {
                    rank: self.rank,
                    ..panel
                },
                ShownOfAStory,
            ))
            .id();

        if let Some(within) = within {
            self.world.entity_mut(made).insert(ChildOf(within));
        }

        made
    }

    fn words(&mut self, within: Entity, words: Words) {
        let panel = self.panel(Some(within), Panel::default());

        self.world.entity_mut(panel).insert(words);
    }

    fn button(
        &mut self,
        within: Entity,
        (words, stands): (Words, &str),
        is_on: bool,
        pressed: Pressed,
    ) -> Entity {
        let panel = self.panel(
            Some(within),
            Panel {
                within: 12.0,
                round: ROUND,
                colour: RAISED,
                opacity: 1.0,
                ..Panel::default()
            },
        );

        self.world.entity_mut(panel).insert((
            Button {
                is_on,
                over: OVER,
                ..Button::default()
            },
            Words {
                stands: stands.to_owned(),
                ..words
            },
            pressed,
        ));

        panel
    }

    fn locked_answer(&mut self, within: Entity, words: &Worded, why: &Worded) {
        let button = self.panel(
            Some(within),
            Panel {
                within: 12.0,
                round: ROUND,
                colour: RAISED,
                opacity: 0.6,
                gathers: "start".to_owned(),
                gap: 4.0,
                ..Panel::default()
            },
        );

        self.world.entity_mut(button).insert(Button {
            is_on: false,
            ..Button::default()
        });
        self.words(button, words.sized(TYPE, INK_OF_A_LOCKED_ANSWER));
        self.words(
            button,
            Worded::of(LOCKED, "").sized(TYPE_OF_WHY, INK_OF_A_NAME),
        );

        if !why.is_nothing() {
            self.words(button, why.sized(TYPE_OF_WHY, INK_OF_A_LOCKED_ANSWER));
        }
    }

    fn said(&mut self, within: Entity, shows: &Shows) {
        let across = self.panel(
            Some(within),
            Panel {
                holds: "across".to_owned(),
                gap: 26.0,
                ..Panel::default()
            },
        );

        if !shows.portrait.is_empty() {
            let portrait = self.panel(
                Some(across),
                Panel {
                    wide: Some(PORTRAIT),
                    high: Some(PORTRAIT),
                    ..Panel::default()
                },
            );

            self.world.entity_mut(portrait).insert(Picture {
                file: shows.portrait.clone(),
                ..Picture::default()
            });
        }

        let spoken = self.panel(
            Some(across),
            Panel {
                fills: true,
                gap: 8.0,
                gathers: "start".to_owned(),
                speaks_up: true,
                ..Panel::default()
            },
        );

        if !shows.name.is_nothing() {
            self.words(spoken, shows.name.sized(TYPE_OF_A_NAME, INK_OF_A_NAME));
        }

        if !shows.words.is_nothing() {
            self.words(spoken, shows.words.sized(TYPE, INK));
        }
    }

    fn told_alone(&mut self, within: Entity, says: String) {
        self.panel(
            Some(within),
            Panel {
                called: says,
                speaks_up: true,
                ..Panel::default()
            },
        );
    }

    fn lays(&mut self, shows: &Shows) -> Laid {
        let root = self.panel(
            None,
            Panel {
                stands: "bottom".to_owned(),
                wide: Some(WIDE),
                within: 26.0,
                apart: FROM_THE_EDGE,
                gap: 18.0,
                round: ROUND,
                colour: GROUND,
                opacity: if shows.is_in_a_box { 0.88 } else { 0.0 },
                ..Panel::default()
            },
        );

        if shows.is_in_a_box {
            self.said(root, shows);
        } else {
            let says = subtitled(self.world, &shows.name, &shows.words);

            self.told_alone(root, says);
        }

        if !shows.answers.is_empty() {
            let list = self.panel(
                Some(root),
                Panel {
                    gap: 8.0,
                    ..Panel::default()
                },
            );

            for offer in &shows.answers {
                if let Some(why) = &offer.locked {
                    self.locked_answer(list, &offer.words, why);

                    continue;
                }

                self.button(
                    list,
                    (offer.words.sized(TYPE, INK), "left"),
                    shows.is_answered_here,
                    Pressed {
                        story: shows.story,
                        question: shows.question,
                        chooses: Chooses::Answer(offer.id.clone()),
                    },
                );
            }
        }

        let goes_on = shows.waits.then(|| {
            self.button(
                root,
                (Worded::of(GO_ON, "").sized(TYPE_OF_A_NAME, INK), "middle"),
                true,
                Pressed {
                    story: shows.story,
                    question: shows.question,
                    chooses: Chooses::ToGoOn,
                },
            )
        });

        Laid { root, goes_on }
    }
}

fn subtitled(world: &World, name: &Worded, words: &Worded) -> String {
    let (name, words) = (name.read(world), words.read(world));

    if name.is_empty() {
        words
    } else {
        format!("{name}: {words}")
    }
}

fn lines_of(world: &mut World, playing: &[(Entity, Story)]) -> Vec<SaidIn> {
    playing
        .iter()
        .filter(|(_, story)| story.shown_as == IN_SUBTITLES)
        .filter_map(|(_, story)| {
            let (spoken, _) = spoken_now(world, story)?;
            let words = Worded::of(&spoken.key, &spoken.says);

            if words.is_nothing() {
                return None;
            }

            let (name, _) = who_speaks(world, story, &spoken);

            Some(SaidIn {
                says: subtitled(world, &name, &words),
                always: spoken.voice.is_empty(),
            })
        })
        .collect()
}

pub(crate) fn lines_shown(world: &mut World) -> Vec<LineShown> {
    if !world.contains_resource::<StoryFiles>() {
        return Vec::new();
    }

    playing(world)
        .into_iter()
        .filter(|(_, story)| [IN_A_BOX, IN_SUBTITLES].contains(&story.shown_as.as_str()))
        .filter_map(|(entity, story)| {
            let (spoken, _) = spoken_now(world, &story)?;
            let words = Worded::of(&spoken.key, &spoken.says);

            if words.is_nothing() {
                return None;
            }

            let (name, _) = who_speaks(world, &story, &spoken);

            Some(LineShown {
                at: LineAt::OfAStory {
                    story: entity,
                    node: story.node,
                    line: story.line,
                    question: story.questions,
                },
                who: name.read(world),
                says: words.read(world),
            })
        })
        .collect()
}

pub fn stories_are_shown(world: &mut World) {
    let playing = playing(world);

    if let Some(goes_on) = are_shown(world, &playing) {
        world
            .resource_mut::<Wishes>()
            .asks(goes_on, Asks::StandsOnIt);
    }
}

pub(crate) fn is_shown_as_it_stands(world: &mut World, story: Option<&Story>) {
    let playing = story.map(|story| (Entity::PLACEHOLDER, story.clone()));

    are_shown(world, playing.as_slice());
}

fn are_shown(world: &mut World, playing: &[(Entity, Story)]) -> Option<Entity> {
    if playing.is_empty() && world.resource::<Shown>().now.is_none() {
        world.resource_mut::<Shown>().lines.clear();

        return None;
    }

    let lines = lines_of(world, playing);
    let wanted = playing
        .iter()
        .filter(|(_, story)| [IN_A_BOX, IN_SUBTITLES].contains(&story.shown_as.as_str()))
        .find_map(|(entity, story)| shows(world, *entity, story));

    world.resource_scope(|world, mut shown: Mut<'_, Shown>| {
        shown.lines = lines;

        let is_as_wanted = match (&shown.now, &wanted) {
            (Some((now, root)), Some(wanted)) => now == wanted && world.get_entity(*root).is_ok(),

            (now, wanted) => now.is_none() && wanted.is_none(),
        };

        if is_as_wanted {
            return None;
        }

        if let Some((_, root)) = shown.now.take()
            && world.get_entity(root).is_ok()
        {
            world.despawn(root);
        }

        let wanted = wanted?;
        let Laid { root, goes_on } = Laying { world, rank: 0 }.lays(&wanted);

        shown.now = Some((wanted, root));

        goes_on
    })
}

pub(crate) fn lines_said(world: &World) -> &[SaidIn] {
    world
        .get_resource::<Shown>()
        .map_or(&[], |shown| &shown.lines)
}
