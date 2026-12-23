use bevy_ecs::{component::Component, entity::Entity, hierarchy::Children, world::World};
use laurus_scene::{Id, Known};

use super::parts::{Act, Cue, Lane, Line, Prompt, Shot};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Laid {
    pub shots: Vec<(Entity, Shot)>,
    pub acts: Vec<(Entity, Act)>,
    pub cues: Vec<(Entity, Cue)>,
    pub lines: Vec<(Entity, Line)>,
    pub prompts: Vec<(Entity, Prompt)>,
    pub lanes: Vec<(Entity, Lane)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Happens {
    CueEnds(usize),
    ActBegins(usize),
    CueBegins(usize),
    Told(usize),
}

fn lying<T: Component + Clone>(
    world: &World,
    cutscene: Entity,
    begins: impl Fn(&T) -> f64,
) -> Vec<(Entity, T)> {
    let mut lying: Vec<(Entity, T)> = world
        .get::<Children>(cutscene)
        .into_iter()
        .flat_map(|children| children.iter())
        .filter_map(|child| Some((*child, world.get::<T>(*child)?.clone())))
        .collect();

    lying.sort_by(|(one_of, one), (other_of, other)| {
        begins(one)
            .total_cmp(&begins(other))
            .then_with(|| world.get::<Id>(*one_of).cmp(&world.get::<Id>(*other_of)))
            .then(one_of.cmp(other_of))
    });

    lying
}

impl Laid {
    pub fn on(world: &World, cutscene: Entity) -> Self {
        Self {
            shots: lying(world, cutscene, |shot: &Shot| shot.begins),
            acts: lying(world, cutscene, |act: &Act| act.begins),
            cues: lying(world, cutscene, |cue: &Cue| cue.begins),
            lines: lying(world, cutscene, |line: &Line| line.begins),
            prompts: lying(world, cutscene, |prompt: &Prompt| prompt.begins),
            lanes: lying(world, cutscene, |_: &Lane| 0.0),
        }
    }

    pub fn cues_on_at(&self, seconds: f64) -> impl Iterator<Item = &(Entity, Cue)> {
        self.cues.iter().filter(move |(_, cue)| {
            cue.begins <= seconds && cue.ends().is_none_or(|ends| ends > seconds)
        })
    }

    pub fn turn_of(&self, world: &World, cue: Entity) -> u32 {
        let of = |(cue, said): &(Entity, Cue)| named(world, *cue, &said.of);
        let sounds = self.cues.iter().find(|(one, _)| *one == cue).and_then(of);

        self.cues
            .iter()
            .take_while(|(one, _)| *one != cue)
            .filter(|before| of(before) == sounds)
            .count() as u32
    }

    pub fn happens(&self, after: f64, until: f64) -> Vec<(f64, Happens)> {
        let acts = self.acts.iter().enumerate();
        let cues = self.cues.iter().enumerate();
        let prompts = self.prompts.iter().enumerate();

        let mut happens: Vec<(f64, Happens)> = acts
            .map(|(act, (_, said))| (said.begins, Happens::ActBegins(act)))
            .chain(
                cues.clone()
                    .map(|(cue, (_, said))| (said.begins, Happens::CueBegins(cue))),
            )
            .chain(cues.filter_map(|(cue, (_, said))| Some((said.ends()?, Happens::CueEnds(cue)))))
            .chain(prompts.map(|(prompt, (_, said))| (said.begins, Happens::Told(prompt))))
            .filter(|(at, _)| *at > after && *at <= until)
            .collect();

        happens.sort_by(|(one_at, one), (other_at, other)| {
            one_at.total_cmp(other_at).then(one.cmp(other))
        });

        happens
    }
}

pub fn named(world: &World, asking: Entity, name: &str) -> Option<Entity> {
    if name.is_empty() {
        return None;
    }

    world
        .resource::<Known>()
        .found_from(world.get::<Id>(asking), &Id::new(name)?)
}
