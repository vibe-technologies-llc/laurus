use std::{collections::BTreeSet, mem, sync::Arc};

use bevy_ecs::{
    change_detection::DetectChangesMut,
    entity::{Entity, EntityHashSet},
    hierarchy::ChildOf,
    resource::Resource,
    world::{Mut, World},
};
use laurus_input::{Context, Reads, Source};
use laurus_interface::{Speech, Values as Given};
use laurus_platform::{Key, PadButton};
use laurus_scene::{
    Clock, Id, Known, Value,
    story::{LONGEST_LINE, Line, SHORTEST_LINE, Sets, StoryFile},
};
use laurus_script::{Dice, Hook, Said, script_keeps_the, scripts_answer_each};

use super::{
    files::StoryFiles,
    machine::{Asks, Comes, Hands, goes_on},
    parts::{Story, TO_GO_ON, TO_SKIP},
    shown::{Chooses, Pressed},
};
use crate::{
    course::keeps,
    cutscenes::{AtTheScreen, Cutscene, Over, is_skipped},
    game::{Asked, Bound},
    interface::Chosen,
    motion::{Heeded, Values},
    net::{files::FilesPlayed, rolls::ToldRolls},
    verbs::tells_it_and_all_above,
};

pub const STORY: &str = "story";
const SKIP: &str = "skip-story";

const GIVEN_ONCE: &str = "story given";
const TAKEN_LAST: &str = "story took";

const LETTERS_READ_IN_A_SECOND: f64 = 15.0;
const SECONDS_TO_FIND_A_LINE: f64 = 1.0;

#[derive(Default, Resource)]
pub struct Stories {
    heeded: Heeded,
    lacked: BTreeSet<(Entity, Id)>,
    went_round: EntityHashSet,
    pub(super) cut: EntityHashSet,
    pub holds_who_plays: bool,
}

#[derive(Default, Resource)]
pub struct Come(Vec<(Entity, String)>);

struct OfTheWorld<'a> {
    world: &'a mut World,
    stories: &'a mut Stories,
    entity: Entity,
    is_nobody_here: bool,
}

struct Remembered<'a> {
    world: &'a World,
    entity: Entity,
}

pub fn in_a_story() -> Context {
    Context::default().with(
        SKIP,
        Reads::button([Source::from(Key::Backspace), PadButton::North.into()]),
    )
}

pub(super) fn follows_the_host(world: &World) -> bool {
    world.contains_resource::<ToldRolls>()
}

pub(super) fn story_of(world: &mut World, file: &str) -> Option<Arc<StoryFile>> {
    let played = world.get_resource::<FilesPlayed>().cloned();

    world
        .resource_mut::<StoryFiles>()
        .story(file, played.as_ref())
}

fn name_of_a_memory(kind: &str, of: &Id, file: &str) -> String {
    format!("{kind} {of} {file}")
}

pub(super) fn found(world: &World, asking: Entity, id: &Id) -> Option<Entity> {
    world
        .resource::<Known>()
        .found_from(world.get::<Id>(asking), id)
}

pub(super) fn playing(world: &mut World) -> Vec<(Entity, Story)> {
    let mut held = world.query::<(Entity, Option<&Id>, &Story)>();

    let mut playing: Vec<_> = held
        .iter(world)
        .filter(|(_, _, story)| story.plays)
        .collect();

    playing.sort_by_key(|(entity, id, _)| (id.is_none(), *id, *entity));

    playing
        .into_iter()
        .map(|(entity, _, story)| (entity, story.clone()))
        .collect()
}

pub fn seconds_to_read(words: &str) -> f64 {
    let letters = words.chars().count() as f64;

    (SECONDS_TO_FIND_A_LINE + letters / LETTERS_READ_IN_A_SECOND).clamp(SHORTEST_LINE, LONGEST_LINE)
}

pub(super) fn words_of(world: &World, (key, says): (&str, &str)) -> String {
    let said = world
        .get_resource::<Speech>()
        .filter(|_| !key.is_empty())
        .and_then(|speech| speech.says(key, &Given::new()).says);

    said.unwrap_or_else(|| says.to_owned())
}

fn as_a_number(said: &Said) -> f32 {
    match said {
        Said::Flag(flag) => f32::from(u8::from(*flag)),
        Said::Count(count) => *count as f32,
        Said::Number(number) => *number as f32,
        Said::Text(text) => f32::from(u8::from(!text.is_empty())),
        _ => 0.0,
    }
}

impl Remembered<'_> {
    fn said(&self, name: &str) -> Option<Said> {
        if let Some(kept) = self.world.resource::<crate::course::Kept>().0.get(name) {
            return Some(kept.clone());
        }

        let mut at = Some(self.entity);

        while let Some(entity) = at {
            if let Some(said) = script_keeps_the(self.world, entity, name) {
                return Some(said);
            }

            at = self.world.get::<ChildOf>(entity).map(ChildOf::parent);
        }

        None
    }
}

impl Values for Remembered<'_> {
    fn number(&self, name: &str) -> f32 {
        self.said(name).as_ref().map_or(0.0, as_a_number)
    }

    fn is_set(&self, name: &str) -> bool {
        self.number(name) != 0.0
    }
}

impl OfTheWorld<'_> {
    fn cutscene(&mut self, id: &Id) -> Option<Entity> {
        let found = found(self.world, self.entity, id)
            .filter(|cutscene| self.world.get::<Cutscene>(*cutscene).is_some());

        if found.is_none() && self.stories.lacked.insert((self.entity, id.clone())) {
            tracing::warn!(cutscene = %id, "a story plays a cutscene that is not there, and goes on");
        }

        found
    }
}

impl OfTheWorld<'_> {
    fn recalls(&self, name: &str) -> Option<Said> {
        self.world
            .resource::<crate::course::Kept>()
            .0
            .get(name)
            .cloned()
    }

    fn remembers(&mut self, name: &str, what: Said) {
        if let Err(refused) = keeps(self.world, name, what) {
            tracing::warn!(name, %refused, "a story could not remember where it has been");
        }
    }
}

impl Hands for OfTheWorld<'_> {
    fn story(&mut self, file: &str) -> Option<Arc<StoryFile>> {
        story_of(self.world, file)
    }

    fn comes_to(&mut self, node: &Id) {
        self.world
            .resource_mut::<Come>()
            .0
            .push((self.entity, node.to_string()));
    }

    fn holds(&mut self, when: &str) -> bool {
        let remembered = Remembered {
            world: self.world,
            entity: self.entity,
        };

        self.stories
            .heeded
            .of(when)
            .is_some_and(|condition| condition.holds(&remembered))
    }

    fn sets(&mut self, name: &str, sets: &Sets) {
        if name.is_empty() {
            return;
        }

        let remembered = Remembered {
            world: self.world,
            entity: self.entity,
        };
        let was = match remembered.said(name) {
            Some(Said::Count(count)) => Some(count as f64),
            Some(Said::Number(number)) => Some(number),
            _ => None,
        };

        let to = match sets.after(was) {
            Value::Number(number) => Said::Number(number),
            Value::Flag(flag) => Said::Flag(flag),
            Value::Text(text) => Said::Text(text),
            _ => Said::Nothing,
        };

        if let Err(refused) = keeps(self.world, name, to) {
            tracing::warn!(name, %refused, "a story could not set a variable");
        }
    }

    fn tells(&mut self, word: &str) {
        tells_it_and_all_above(self.world, self.entity, word);
    }

    fn lasts(&mut self, line: &Line) -> f64 {
        line.seconds.unwrap_or_else(|| {
            let spoken = &line.spoken;

            if spoken.says.is_empty() {
                seconds_to_read(&words_of(self.world, (&spoken.key, "")))
            } else {
                seconds_to_read(&spoken.says)
            }
        })
    }

    fn goes_on_by_itself(&mut self, line: &Line) -> bool {
        line.goes_on || self.is_nobody_here
    }

    fn stages(&mut self, cutscene: &Id) -> bool {
        let Some(cutscene) = self.cutscene(cutscene) else {
            return false;
        };

        if let Some(mut said) = self.world.get_mut::<Cutscene>(cutscene) {
            said.plays = true;
        }

        true
    }

    fn is_staged(&mut self, cutscene: &Id) -> bool {
        self.cutscene(cutscene)
            .and_then(|cutscene| self.world.get::<Cutscene>(cutscene))
            .is_some_and(|said| said.plays)
    }

    fn skips(&mut self, cutscene: &Id) {
        if let Some(cutscene) = self.cutscene(cutscene) {
            is_skipped(self.world, cutscene);
        }
    }

    fn casts(&mut self) -> f64 {
        self.world.resource_mut::<Dice>().cast()
    }

    fn is_given(&mut self, file: &str, answer: &Id) -> bool {
        self.recalls(&name_of_a_memory(GIVEN_ONCE, answer, file))
            .is_some()
    }

    fn gives(&mut self, file: &str, answer: &Id) {
        self.remembers(
            &name_of_a_memory(GIVEN_ONCE, answer, file),
            Said::Flag(true),
        );
    }

    fn took_last(&mut self, file: &str, node: &Id) -> Option<Id> {
        match self.recalls(&name_of_a_memory(TAKEN_LAST, node, file))? {
            Said::Text(way) => Id::new(&way),
            _ => None,
        }
    }

    fn takes(&mut self, file: &str, node: &Id, way: &Id) {
        self.remembers(
            &name_of_a_memory(TAKEN_LAST, node, file),
            Said::Text(way.to_string()),
        );
    }
}

fn steps(world: &mut World, stories: &mut Stories, (entity, mut story): (Entity, Story)) {
    let is_nobody_here = world.resource::<AtTheScreen>().is_nobody;
    let seconds = f64::from(world.resource::<Clock>().seconds());
    let asks = if story.asks() == Asks::ToSkip && !story.skips {
        Asks::Nothing
    } else {
        story.asks()
    };

    if asks == Asks::ToSkip {
        stories.cut.insert(entity);
    }

    let mut stand = story.stand();

    let comes = goes_on(
        &mut stand,
        asks,
        seconds,
        &mut OfTheWorld {
            world,
            stories,
            entity,
            is_nobody_here,
        },
    );

    if comes == Comes::GoesRound && stories.went_round.insert(entity) {
        let node = stand.node.as_ref().map(Id::as_str);

        tracing::warn!(
            story = stand.file,
            node,
            "a story goes round and round with nothing to wait for"
        );
    }

    if comes == Comes::Ends {
        story.is_put_back();
        world.resource_mut::<Over>().hears_of(entity);
    } else {
        story.stands_at(&stand);
    }

    if let Some(mut held) = world.get_mut::<Story>(entity) {
        held.set_if_neq(story);
    }
}

pub fn stories_go_on(world: &mut World) {
    if follows_the_host(world) {
        return;
    }

    let playing = playing(world);

    if playing.is_empty() {
        return;
    }

    world.resource_scope(|world, mut stories: Mut<'_, Stories>| {
        for one in playing {
            steps(world, &mut stories, one);
        }
    });
}

pub fn stories_are_heard(world: &mut World) {
    let come = mem::take(&mut world.resource_mut::<Come>().0);

    if come.is_empty() {
        return;
    }

    let each = come
        .into_iter()
        .map(|(entity, node)| (entity, vec![Said::Text(node)]))
        .collect();

    scripts_answer_each(world, Hook::ComesTo, each);
}

pub(super) fn is_asked(world: &mut World, entity: Entity, change: impl FnOnce(&mut Story)) {
    if let Some(mut story) = world.get_mut::<Story>(entity)
        && story.plays
    {
        change(&mut story);
    }
}

pub fn stories_hear(world: &mut World) {
    if follows_the_host(world) {
        return;
    }

    let pressed: Vec<Pressed> = world
        .resource::<Chosen>()
        .0
        .iter()
        .filter_map(|button| world.get::<Pressed>(*button).cloned())
        .collect();

    for Pressed { story, chooses } in pressed {
        is_asked(world, story, |story| match chooses {
            Chooses::ToGoOn => TO_GO_ON.clone_into(&mut story.asked),
            Chooses::Answer(id) => story.answered = id.to_string(),
        });
    }

    if world.resource::<Asked>().0.pressed(SKIP) {
        for (entity, story) in playing(world) {
            if story.skips {
                is_asked(world, entity, |story| TO_SKIP.clone_into(&mut story.asked));
            }
        }
    }
}

pub fn stories_are_known(world: &mut World) {
    world.resource_mut::<StoryFiles>().follows_its_files();

    let files: BTreeSet<String> = world
        .query::<&Story>()
        .iter(world)
        .flat_map(|story| [&story.file, &story.now])
        .filter(|file| !file.is_empty())
        .cloned()
        .collect();

    for file in &files {
        story_of(world, file);
    }

    let playing = playing(world);
    let may_be_skipped = !follows_the_host(world) && playing.iter().any(|(_, story)| story.skips);

    world.resource_mut::<Stories>().holds_who_plays = playing.iter().any(|(_, story)| story.holds);

    let controls = &mut world.resource_mut::<Bound>().0;

    if may_be_skipped {
        controls.enter(STORY);
    } else {
        controls.leave(STORY);
    }
}
