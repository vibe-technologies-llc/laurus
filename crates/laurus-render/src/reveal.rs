use laurus_vk::{Compute, Format, Graph, Picture};

use crate::{
    aspect::Aspect,
    error::Result,
    eye::Readied,
    gpu::Gpu,
    lasting::Light,
    painter::Surfaces,
    shaders::{Revealing, revealed},
    world::World,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reveal {
    pub aspect: Aspect,
    pub from: f32,
}

#[derive(Clone, Copy)]
pub struct Told {
    pub seen: Picture,
    pub surfaces: Surfaces,
    pub reference: Picture,
    pub live: Option<Live>,
    pub rays: Option<Picture>,
}

#[derive(Clone, Copy)]
pub struct Live {
    pub light: Light,
    pub moments: Picture,
    pub fresh: Picture,
}

pub struct Revealer {
    revealed: Compute,
}

impl Aspect {
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|aspect| aspect.name() == name)
    }

    pub const fn said(self) -> &'static str {
        match self {
            Self::Colour => "What a surface scatters, by colour",
            Self::MirroredColour => "What a surface mirrors, by colour",
            Self::Roughness => "From a mirror in black to chalk in white",

            Self::Normals => {
                "Where a surface faces with its relief: east red, up green, south blue"
            }

            Self::Facing => "Where the triangles themselves face, without any relief",
            Self::Glow => "What shines by itself",
            Self::Distance => "How far away it is, from a quarter of a metre to a kilometre",
            Self::Motion => "How far each pixel moved since the last frame",
            Self::Triangles => "Each triangle in a colour of its own",

            Self::Levels => {
                "How coarse each cluster is, from the finest in violet to the coarsest in yellow, and grey what has none"
            }

            Self::ClustersHeld => {
                "How much of each mesh is held: all that is wanted in green, less from yellow to red, more in blue, and grey what always comes whole"
            }

            Self::TexturesHeld => {
                "How much of what each material reads is held, in the colours of the clusters"
            }

            Self::Objects => "Each placed mesh in a colour of its own",

            Self::Light => {
                "Light that arrives from lamps and by way of other surfaces, without the sun"
            }

            Self::Reflections => "What is mirrored, whatever the mirror takes of it",
            Self::Sun => "How much of the sun reaches a surface",
            Self::Memory => "How many frames a pixel remembers, up to thirty-two",
            Self::Fresh => "What one frame traced, before anything is reused or smoothed",

            Self::Rays => {
                "How many rays each traced pixel casts, a mean over the last few frames, from none to thirty-two"
            }

            Self::Reference => "The mean of all that was traced since the view last moved",
        }
    }

    pub const fn is_of_what_is_played(self) -> bool {
        matches!(
            self,
            Self::Light | Self::Reflections | Self::Sun | Self::Memory | Self::Fresh | Self::Rays
        )
    }

    fn told_by(self, told: &Told) -> Option<Picture> {
        match self {
            Self::Light => told.live.map(|live| live.light.scattered),
            Self::Reflections => told.live.map(|live| live.light.mirrored),
            Self::Sun => told.live.map(|live| live.light.sun),
            Self::Memory => told.live.map(|live| live.moments),
            Self::Fresh => told.live.map(|live| live.fresh),
            Self::Rays => told.rays,
            Self::Reference => Some(told.reference),

            Self::Colour
            | Self::MirroredColour
            | Self::Roughness
            | Self::Normals
            | Self::Facing
            | Self::Glow
            | Self::Distance
            | Self::Motion
            | Self::Triangles
            | Self::Levels
            | Self::ClustersHeld
            | Self::TexturesHeld
            | Self::Objects => Some(told.surfaces.diffuse),
        }
    }
}

impl Reveal {
    pub const fn of(aspect: Aspect) -> Self {
        Self { aspect, from: 0.0 }
    }

    fn first_column(self, width: u32) -> u32 {
        (self.from.clamp(0.0, 1.0) * width as f32) as u32
    }
}

impl Revealer {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device().compiling_once_used();

        Ok(Self {
            revealed: Compute::new(&device, &revealed::PROGRAM, &revealed::COMPUTE_MAIN)?,
        })
    }

    pub fn revealed<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        (world, readied): (&'a World, &Readied),
        reveal: Reveal,
        told: &Told,
    ) -> Option<Picture> {
        let light = reveal.aspect.told_by(told)?;
        let revealing = Revealing {
            aspect: reveal.aspect.in_a_shader(),
            from: reveal.first_column(readied.shown.width),
        };
        let blank = graph.picture(readied.shown, Format::FourHalves);

        let mut pass = graph.compute(&self.revealed, readied.shown, &revealing.bytes());

        if let Some(written) = readied.written.get() {
            pass.reads_records(revealed::bound::INSTANCES, written.instances);
        }

        pass.shares(revealed::bound::HELD_FOR, &readied.held_for)
            .shares(revealed::bound::FRAME, &readied.frame)
            .reads_heap(revealed::bound::HEAP, &world.heap)
            .reads(revealed::bound::DIFFUSE, told.surfaces.diffuse)
            .reads(revealed::bound::SEEPINGS, told.surfaces.seepings)
            .reads(revealed::bound::SPECULAR, told.surfaces.specular)
            .reads(revealed::bound::GLOW, told.surfaces.glow)
            .reads(revealed::bound::FACING, told.surfaces.facing)
            .reads(revealed::bound::AWAY, told.surfaces.away)
            .reads(revealed::bound::MOTION, told.surfaces.motion)
            .reads(revealed::bound::SEEN, told.seen)
            .reads(revealed::bound::TOLD, light);

        Some(pass.writes(revealed::bound::BARE, blank))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::Reveal;
    use crate::aspect::Aspect;

    #[test]
    fn an_aspect_is_found_by_its_name_and_numbered_as_the_shader_has_it() {
        let numbers: BTreeSet<u32> = Aspect::ALL.map(Aspect::in_a_shader).into();

        assert_eq!(numbers.len(), Aspect::ALL.len());

        for aspect in Aspect::ALL {
            assert_eq!(Aspect::named(aspect.name()), Some(aspect));
        }

        assert_eq!(Aspect::named("wonder"), None);
    }

    #[test]
    fn what_is_revealed_starts_where_it_is_asked_to_and_never_outside_the_picture() {
        let starts = |from| {
            Reveal {
                aspect: Aspect::Normals,
                from,
            }
            .first_column(100)
        };

        assert_eq!(
            [-1.0, 0.0, 0.5, 2.0, f32::NAN].map(starts),
            [0, 0, 50, 100, 0]
        );
    }
}
