use laurus_vk::{Canvas, Graph, Picture, Pipeline, Sampler};

use crate::{
    error::Result,
    eye::Readied,
    painter::Painted,
    shaders::{Display, bared, developed, graded},
    world::World,
};

pub(crate) struct Developing {
    plain: Pipeline,
    graded: Pipeline,
    bared: Pipeline,
}

pub fn developed_into(canvas: &Canvas) -> Result<Pipeline> {
    Ok(Pipeline::filling(
        canvas,
        &developed::PROGRAM,
        &developed::VERTEX_MAIN,
        &developed::FRAGMENT_MAIN,
    )?)
}

impl Developing {
    pub fn onto(canvas: &Canvas) -> Result<Self> {
        Ok(Self {
            plain: developed_into(canvas)?,
            graded: Pipeline::filling(
                canvas,
                &graded::PROGRAM,
                &graded::VERTEX_MAIN,
                &graded::FRAGMENT_MAIN,
            )?,
            bared: Pipeline::filling(
                &canvas.compiling_once_used(),
                &bared::PROGRAM,
                &bared::VERTEX_MAIN,
                &bared::FRAGMENT_MAIN,
            )?,
        })
    }

    pub fn developed<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        into: Picture,
        painted: &Painted,
        (world, readied): (&'a World, &Readied),
        display: &Display,
    ) -> Picture {
        let grade = readied.grade().filter(|_| painted.bare.is_none());
        let pipeline = match (painted.bare, grade) {
            (Some(_), _) => &self.bared,
            (None, Some(_)) => &self.graded,
            (None, None) => &self.plain,
        };

        let mut pass = graph.fill(into, pipeline, &display.bytes());

        pass.reads(developed::bound::WORKING, painted.light)
            .reads(developed::bound::METERED, painted.metered)
            .reads(developed::bound::GLARE, painted.glare)
            .samples_with(developed::bound::SMOOTH, Sampler::SmoothHeldAtTheEdge);

        if let Some(bare) = painted.bare {
            pass.reads(bared::bound::BARE, bare);
        }

        if let Some(grade) = grade {
            pass.is_given(graded::bound::GRADE, &grade.bytes())
                .reads_heap(graded::bound::HEAP, &world.heap);
        }

        pass.picture()
    }
}
