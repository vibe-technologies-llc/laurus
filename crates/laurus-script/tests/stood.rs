use std::{collections::BTreeMap, time::Duration};

use bevy_ecs::{entity::Entity, world::World};
use glam::DVec3;
use laurus_scene::{Clock, Id, Known, Place, Registry, Value, rest_is_known};
use laurus_script::{
    Faults, Script, Scripts, scripts_are_known, scripts_begin, scripts_each_frame,
    scripts_each_step, scripts_hear,
};

const A_FRAME: Duration = Duration::from_millis(100);

pub struct Stood {
    pub world: World,
}

pub fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

impl Default for Stood {
    fn default() -> Self {
        let mut world = World::new();

        rest_is_known(&mut world);

        world.init_resource::<Known>();
        world.insert_resource(Clock {
            passed: A_FRAME,
            ..Clock::default()
        });
        world.insert_resource(Registry::default().with::<Script>());
        scripts_are_known(&mut world);

        Self { world }
    }
}

impl Stood {
    pub fn with(text: &str) -> (Self, Entity) {
        let mut stood = Self::default();

        stood.write("a.rhai", text);

        let entity = stood.put("one", "a.rhai", &[]);

        (stood, entity)
    }

    pub fn write(&mut self, file: &str, text: &str) {
        self.world
            .resource_mut::<Scripts>()
            .read(file, text)
            .expect("a script");
    }

    pub fn put(&mut self, named: &str, file: &str, variables: &[(&str, Value)]) -> Entity {
        let script = Script {
            file: file.to_owned(),
            variables: variables
                .iter()
                .map(|(name, value)| ((*name).to_owned(), value.clone()))
                .collect::<BTreeMap<_, _>>(),
        };

        self.world.spawn((id(named), Place::default(), script)).id()
    }

    pub fn frames(&mut self, frames: usize) {
        for _ in 0..frames {
            self.world.resource_mut::<Clock>().since_the_start += A_FRAME;
            self.world.increment_change_tick();
            scripts_each_step(&mut self.world);
            scripts_begin(&mut self.world);
            scripts_hear(&mut self.world);
            scripts_each_frame(&mut self.world);
        }
    }

    pub fn at(&self, entity: Entity) -> DVec3 {
        self.world
            .get::<Place>(entity)
            .map(|place| DVec3::from(place.at))
            .expect("it is placed")
    }

    pub fn faults(&self) -> Vec<String> {
        let mut said = Vec::new();

        for (_, error) in &self.world.resource::<Faults>().0 {
            let mut cause: Option<&dyn std::error::Error> = Some(error);
            let mut words = Vec::new();

            while let Some(because) = cause {
                words.push(because.to_string());
                cause = because.source();
            }

            said.push(words.join(": "));
        }

        said
    }

    pub fn nothing_went_wrong(&self) {
        assert_eq!(self.faults(), Vec::<String>::new());
    }
}
