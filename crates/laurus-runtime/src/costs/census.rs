use bevy_ecs::{entity::Entity, query::With, world::World};
use laurus_physics::{Walker, bodies_held, bytes_of_solids};
use laurus_render::{Culled, Gpu, HeldFor};
use laurus_scene::{Effect, Id, Lamp, Particles};
use laurus_script::bytes_scripts_keep;

use crate::{
    counted::{HeldBesides, bytes_of_the_parts, resident},
    navigation::Navigates,
    sound::Sound,
    stage::Stage,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Drawing {
    pub things_stood: u32,
    pub things_drawn: Option<u32>,
    pub cluster_triangles_drawn: Option<u32>,
    pub emitters_drawn: u32,
    pub particles_drawn: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InTheRenderer {
    pub meshes: u32,
    pub triangles: u64,
    pub materials: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Census {
    pub entities: u32,
    pub lamps: u32,
    pub bodies: u32,
    pub walkers: u32,
    pub walkers_that_find_ways: u32,
    pub sounds: u32,
    pub particle_parts: u32,
    pub drawn: Option<Drawing>,
    pub held: Option<InTheRenderer>,
    pub card_memory: Vec<(&'static str, u64)>,
    pub processor_memory: Vec<(&'static str, u64)>,
    pub resident: Option<u64>,
}

pub const fn name_of_card_memory(held: HeldFor) -> &'static str {
    match held {
        HeldFor::Textures => "Textures",
        HeldFor::Meshes => "Meshes",
        HeldFor::Structures => "Ray tracing",
        HeldFor::TheFrame => "Pictures of a frame",
        HeldFor::Apart => "Kept between frames",
        HeldFor::Tables => "Records",
        HeldFor::HandedOver => "Handed over",
        HeldFor::Staging => "On its way",
        HeldFor::Films => "Films",
    }
}

pub const fn name_of_processor_memory(held: HeldBesides) -> &'static str {
    match held {
        HeldBesides::Motions => "Motions",
        HeldBesides::Heights => "Heights",
        HeldBesides::Sounds => "Sounds",
        HeldBesides::Parts => "Parts",
        HeldBesides::Solids => "Solid shapes",
        HeldBesides::Scripts => "Scripts",
        HeldBesides::Interface => "Interface",
    }
}

fn how_many<F: bevy_ecs::query::QueryFilter>(world: &mut World) -> u32 {
    world.query_filtered::<Entity, F>().iter(world).count() as u32
}

impl Census {
    pub fn of(world: &mut World) -> Self {
        let processor = [
            (HeldBesides::Parts, bytes_of_the_parts(world)),
            (HeldBesides::Solids, bytes_of_solids(world) as u64),
            (HeldBesides::Scripts, bytes_scripts_keep(world) as u64),
        ];

        Self {
            entities: how_many::<With<Id>>(world),
            lamps: how_many::<With<Lamp>>(world),
            bodies: bodies_held(world) as u32,
            walkers: how_many::<With<Walker>>(world),
            walkers_that_find_ways: how_many::<With<Navigates>>(world),
            sounds: how_many::<With<Sound>>(world),
            particle_parts: how_many::<With<Particles>>(world) + how_many::<With<Effect>>(world),
            processor_memory: processor
                .into_iter()
                .map(|(held, bytes)| (name_of_processor_memory(held), bytes))
                .collect(),
            resident: resident(),
            ..Self::default()
        }
    }

    pub(crate) fn of_a_stage(gpu: &Gpu, stage: &mut Stage, drawn: Option<Drawing>) -> Self {
        let processor = stage
            .holds()
            .into_iter()
            .map(|(held, bytes)| (name_of_processor_memory(held), bytes))
            .collect();

        Self {
            drawn,
            held: Some(stage.holds_in_the_renderer()),
            card_memory: gpu
                .memory_held()
                .into_iter()
                .map(|(held, bytes)| (name_of_card_memory(held), bytes))
                .collect(),
            processor_memory: processor,
            ..Self::of(&mut stage.game.world)
        }
    }

    pub(crate) fn drawing_of(
        stage: &Stage,
        culled: Option<Culled>,
        particles: (u32, u32),
    ) -> Drawing {
        let (emitters_drawn, particles_drawn) = particles;

        Drawing {
            things_stood: stage.placings().all().count() as u32,
            things_drawn: culled.map(|culled| culled.drawn),
            cluster_triangles_drawn: culled.map(|culled| culled.clusters.triangles),
            emitters_drawn,
            particles_drawn,
        }
    }
}
