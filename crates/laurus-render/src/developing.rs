use laurus_vk::{Canvas, Graph, Picture, Pipeline, Sampler};

use crate::{
    error::Result,
    painter::Painted,
    shaders::{Display, bared, developed},
};

pub(crate) struct Developing {
    plain: Pipeline,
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
        display: &Display,
    ) -> Picture {
        let pipeline = match painted.bare {
            None => &self.plain,
            Some(_) => &self.bared,
        };

        let mut pass = graph.fill(into, pipeline, &display.bytes());

        pass.reads(developed::bound::WORKING, painted.light)
            .reads(developed::bound::METERED, painted.metered)
            .reads(developed::bound::GLARE, painted.glare)
            .samples_with(developed::bound::SMOOTH, Sampler::SmoothHeldAtTheEdge);

        if let Some(bare) = painted.bare {
            pass.reads(bared::bound::BARE, bare);
        }

        pass.picture()
    }
}
