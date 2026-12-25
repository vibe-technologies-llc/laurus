mod families;
#[cfg(test)]
mod fuzzed;
#[cfg(test)]
mod tests;

use std::{sync::Arc, time::Duration};

use bevy_ecs::{
    entity::{Entity, EntityHashMap},
    hierarchy::{ChildOf, Children},
    resource::Resource,
    world::{Mut, World},
};
use laurus_asset::Rig;
use laurus_audio::{Mouth, Mouthing, Piece};
use laurus_physics::Walker;
use laurus_scene::{Id, Kind, Known, Model};

pub use self::families::Jaw;
use self::families::{Facet, Speaks};
use crate::{
    films::Video,
    motion::Rigs,
    sound::{PlayedBy, Sound, VOICES},
};

const SECONDS_A_MOUTH_IS_LET_GO_OVER: f64 = 0.12;
const MOST_LOOKED_THROUGH: usize = 4096;

laurus_scene::part! {
    "lips" => Lips says "How the model beside it moves its mouth as it speaks. One whose shapes, or whose jaw, go by a name in common use speaks without it." {
        share: f32 = 1.0, Kind::number(0.0, 1.0, "×"), "How much of the way its mouth goes from what the clips say to what the voice does, from 0 to 1.";
        open: String = String::new(), Kind::Text, "The shape of an open mouth, as in ah; several with commas between, each with how much of it after a colon.";
        wide: String = String::new(), Kind::Text, "The shape of a mouth drawn wide, as in ee.";
        round: String = String::new(), Kind::Text, "The shape of a mouth made round, as in oo.";
        closed: String = String::new(), Kind::Text, "The shape of lips that meet, as in m.";
        teeth: String = String::new(), Kind::Text, "The shape of a lip on the teeth, as in f.";
        tongue: String = String::new(), Kind::Text, "The shape of the tongue at the teeth, as in n.";
        hiss: String = String::new(), Kind::Text, "The shape of teeth that almost meet, as in s.";
        jaw: String = String::new(), Kind::Text, "The joint of the jaw to turn; nothing finds one by its name where the model has no shapes to speak with.";
        opens: f32 = 14.0, Kind::number(-90.0, 90.0, "°"), "How far the jaw turns down at its widest, in degrees.";
    },
    shown: {
        "" [
            share,
        ]
        "Shapes" [
            open,
            wide,
            round,
            closed as "Lips closed",
            teeth as "Lip on teeth",
            tongue as "Tongue at teeth",
            hiss,
        ]
        "Jaw" [
            jaw as "Joint",
            opens,
        ]
    }
}

pub struct Voiced {
    pub by: Entity,
    pub file: String,
    pub seconds: f64,
    pub goes: f64,
    pub of_a_film: Option<Piece>,
}

struct Utterance {
    of: Entity,
    by: Entity,
    mouthing: Arc<Mouthing>,
    seconds: f64,
    goes: f64,
    share: f64,
}

struct Learnt {
    rig: Arc<Rig>,
    lips: Lips,
    speaks: Option<Arc<Speaks>>,
}

#[derive(Default, Resource)]
pub struct Faces {
    speaking: Vec<Utterance>,
    live: Vec<(Entity, Mouth)>,
    learnt: EntityHashMap<Learnt>,
}

pub struct Spoken {
    pub of: Entity,
    pub weights: Vec<(usize, f32)>,
    pub share: f32,
    pub jaw: Option<Jaw>,
}

impl Lips {
    fn said(&self) -> [(Facet, &str); 7] {
        [
            (Facet::Open, &self.open),
            (Facet::Wide, &self.wide),
            (Facet::Round, &self.round),
            (Facet::Closed, &self.closed),
            (Facet::Teeth, &self.teeth),
            (Facet::Tongue, &self.tongue),
            (Facet::Hiss, &self.hiss),
        ]
        .map(|(facet, said)| (facet, said.as_str()))
    }
}

pub fn is_a_voice(group: &str, said_by: &str) -> bool {
    group == VOICES || !said_by.is_empty()
}

fn named_as_saying<'a>(world: &'a World, voiced: &Voiced) -> &'a str {
    let sound = world.get::<Sound>(voiced.by).map(|sound| &sound.said_by);
    let film = world.get::<Video>(voiced.by).map(|film| &film.said_by);

    let said_by = if voiced.of_a_film.is_some() {
        film.or(sound)
    } else {
        sound.or(film)
    };

    said_by.map_or("", String::as_str)
}

fn with_all_below(world: &World, entity: Entity) -> Vec<Entity> {
    let mut found = vec![entity];
    let mut looked_at = 0;

    while let Some(entity) = found.get(looked_at).copied()
        && found.len() < MOST_LOOKED_THROUGH
    {
        if let Some(children) = world.get::<Children>(entity) {
            found.extend(children.iter().copied());
        }

        looked_at += 1;
    }

    found
}

impl Utterance {
    fn mouth(&self, passed: f64) -> Mouth {
        let mouth = self
            .mouthing
            .at(self.seconds + passed * self.goes)
            .unwrap_or_default();

        Mouth {
            speaks: mouth.speaks * self.share as f32,
            ..mouth
        }
    }
}

impl Faces {
    fn speaks(&mut self, world: &World, entity: Entity) -> Option<Arc<Speaks>> {
        let model = world.get::<Model>(entity)?;
        let rig = world.resource::<Rigs>().of(&model.file)?;
        let none_said = Lips::default();
        let lips = world.get::<Lips>(entity).unwrap_or(&none_said);

        if let Some(learnt) = self.learnt.get(&entity)
            && Arc::ptr_eq(&learnt.rig, &rig)
            && learnt.lips == *lips
        {
            return learnt.speaks.clone();
        }

        let speaks = Speaks::of(&rig, lips).map(Arc::new);

        self.learnt.insert(
            entity,
            Learnt {
                rig,
                lips: lips.clone(),
                speaks: speaks.clone(),
            },
        );

        speaks
    }

    fn at_or_below(&mut self, world: &World, entity: Entity) -> Vec<Entity> {
        with_all_below(world, entity)
            .into_iter()
            .filter(|entity| self.speaks(world, *entity).is_some())
            .collect()
    }

    fn that_say(&mut self, world: &World, voiced: &Voiced) -> Vec<Entity> {
        let by = voiced.by;
        let said_by = named_as_saying(world, voiced);

        if !said_by.is_empty() {
            let speaker = Id::new(said_by).and_then(|named| {
                world
                    .resource::<Known>()
                    .found_from(world.get::<Id>(by), &named)
            });

            return speaker.map_or_else(Vec::new, |speaker| self.at_or_below(world, speaker));
        }

        let begins = world.get::<PlayedBy>(by).map_or(by, |played| played.0);
        let mut above = Some(begins);

        while let Some(entity) = above {
            let faces = self.at_or_below(world, entity);

            if !faces.is_empty() {
                let is_one_figure = faces.len() == 1
                    || faces.contains(&entity)
                    || world.get::<Walker>(entity).is_some();

                return if is_one_figure { faces } else { Vec::new() };
            }

            above = world.get::<ChildOf>(entity).map(ChildOf::parent);
        }

        Vec::new()
    }

    fn hear(
        &mut self,
        world: &World,
        voiced: &[Voiced],
        passed: f64,
        mut mouthing_of: impl FnMut(&Voiced) -> Option<Arc<Mouthing>>,
    ) {
        let mut speaking = Vec::new();

        for voiced in voiced {
            let faces = self.that_say(world, voiced);

            if faces.is_empty() {
                continue;
            }

            let Some(mouthing) = mouthing_of(voiced) else {
                continue;
            };

            speaking.extend(faces.into_iter().map(|of| Utterance {
                of,
                by: voiced.by,
                mouthing: Arc::clone(&mouthing),
                seconds: voiced.seconds,
                goes: voiced.goes,
                share: 1.0,
            }));
        }

        let let_go: Vec<Utterance> = self
            .speaking
            .drain(..)
            .filter(|was| {
                let goes_on = speaking
                    .iter()
                    .any(|now| (now.of, now.by) == (was.of, was.by));

                !goes_on && was.share > 0.0 && world.get_entity(was.of).is_ok()
            })
            .map(|was| Utterance {
                goes: 0.0,
                share: (was.share - passed / SECONDS_A_MOUTH_IS_LET_GO_OVER).max(0.0),
                ..was
            })
            .collect();

        speaking.extend(let_go);
        self.speaking = speaking;
        self.learnt
            .retain(|entity, _| world.get_entity(*entity).is_ok());
    }

    fn spoken(&mut self, world: &World, passed: f64) -> Vec<Spoken> {
        let mut mouths = EntityHashMap::<Mouth>::default();

        for utterance in &self.speaking {
            let mouth = mouths.entry(utterance.of).or_default();

            *mouth = mouth.or_more(utterance.mouth(passed));
        }

        for (of, live) in &self.live {
            let mouth = mouths.entry(*of).or_default();

            *mouth = mouth.or_more(*live);
        }

        mouths
            .into_iter()
            .filter_map(|(of, mouth)| {
                let speaks = self.speaks(world, of)?;
                let share = world.get::<Lips>(of).map_or(1.0, |lips| lips.share);

                Some(Spoken {
                    of,
                    weights: speaks.weights(mouth).collect(),
                    share: mouth.speaks * share,
                    jaw: speaks.jaw_in(mouth).map(|jaw| Jaw {
                        opens: jaw.opens * share,
                        ..jaw
                    }),
                })
            })
            .collect()
    }
}

pub fn faces_hear(
    world: &mut World,
    voiced: &[Voiced],
    passed: f64,
    mouthing_of: impl FnMut(&Voiced) -> Option<Arc<Mouthing>>,
) {
    let is_anyone_speaking = world
        .get_resource::<Faces>()
        .is_some_and(|faces| !faces.speaking.is_empty());

    if voiced.is_empty() && !is_anyone_speaking {
        return;
    }

    world.try_resource_scope(|world, mut faces: Mut<'_, Faces>| {
        faces.hear(world, voiced, passed, mouthing_of);
    });
}

pub fn faces_below(world: &mut World, figure: Entity) -> Vec<Entity> {
    world
        .try_resource_scope(|world, mut faces: Mut<'_, Faces>| faces.at_or_below(world, figure))
        .unwrap_or_default()
}

pub fn faces_say(world: &mut World, live: Vec<(Entity, Mouth)>) {
    if let Some(mut faces) = world.get_resource_mut::<Faces>()
        && !(live.is_empty() && faces.live.is_empty())
    {
        faces.live = live;
    }
}

pub fn what_is_spoken(world: &mut World, passed: Option<Duration>) -> Vec<Spoken> {
    let faces = world.resource::<Faces>();

    if faces.speaking.is_empty() && faces.live.is_empty() {
        return Vec::new();
    }

    let passed = passed.unwrap_or_default().as_secs_f64();

    world.resource_scope(|world, mut faces: Mut<'_, Faces>| faces.spoken(world, passed))
}
