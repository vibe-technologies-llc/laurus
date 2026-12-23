use laurus_platform::Size;
use laurus_vk::{Canvas, Compute, Format, Graph, Picture, Pipeline, Spot};

use crate::{
    error::Result,
    gpu::Gpu,
    overlay::LIGHT,
    painter::ONE_NUMBER,
    shaders::{Display, Gauging, Peeking, framed, gauged, numbered, peeked},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reads {
    Numbers,
    Parts(u32),
}

pub struct Peeks {
    gauged: Compute,
    peeked: Pipeline,
    numbered: Pipeline,
    framed: Pipeline,
}

const fn read_as(format: Format) -> Reads {
    match format {
        Format::OneUint | Format::TwoUints => Reads::Numbers,
        Format::OneShort | Format::OneFloat | Format::Depth => Reads::Parts(1),
        Format::TwoHalves | Format::TwoChannelBlocks => Reads::Parts(2),
        Format::FourFloats
        | Format::FourHalves
        | Format::FourBytes
        | Format::FourCurvedBytes
        | Format::FourChannelBlocks
        | Format::FourCurvedChannelBlocks
        | Format::SharedExponent
        | Format::LightBlocks => Reads::Parts(4),
    }
}

impl Peeks {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device().compiling_once_used();
        let canvas = Canvas::of_pictures(&device, LIGHT);

        Ok(Self {
            gauged: Compute::new(&device, &gauged::PROGRAM, &gauged::COMPUTE_MAIN)?,
            peeked: Pipeline::filling(
                &canvas,
                &peeked::PROGRAM,
                &peeked::VERTEX_MAIN,
                &peeked::FRAGMENT_MAIN,
            )?,
            numbered: Pipeline::filling(
                &canvas,
                &numbered::PROGRAM,
                &numbered::VERTEX_MAIN,
                &numbered::FRAGMENT_MAIN,
            )?,
            framed: Pipeline::filling(
                &canvas,
                &framed::PROGRAM,
                &framed::VERTEX_MAIN,
                &framed::FRAGMENT_MAIN,
            )?,
        })
    }

    pub fn over<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        spot: &Spot,
        (under, shown): (Picture, Size),
        display: &Display,
    ) -> Option<Picture> {
        let (what, _, format) = graph.picture_at(spot)?;
        let reads = read_as(format);
        let parts = match reads {
            Reads::Numbers => 0,
            Reads::Parts(parts) => parts,
        };
        let peeking = Peeking {
            display: *display,
            shown: [shown.width, shown.height],
            parts,
        }
        .bytes();
        let blank = graph.picture(shown, LIGHT);

        let seen = match reads {
            Reads::Numbers => graph
                .fill(blank, &self.numbered, &peeking)
                .reads(numbered::bound::WHAT, what)
                .picture(),

            Reads::Parts(parts) => {
                let unmeasured = graph.picture(ONE_NUMBER, Format::FourFloats);
                let mut pass = graph.compute(&self.gauged, ONE_NUMBER, &Gauging { parts }.bytes());

                pass.reads(gauged::bound::WHAT, what);

                let gauge = pass.writes(gauged::bound::GAUGE, unmeasured);

                graph
                    .fill(blank, &self.peeked, &peeking)
                    .reads(peeked::bound::WHAT, what)
                    .reads(peeked::bound::GAUGE, gauge)
                    .picture()
            }
        };
        let framed = graph.picture(shown, LIGHT);

        Some(
            graph
                .fill(framed, &self.framed, &[])
                .reads(framed::bound::UNDER, under)
                .reads(framed::bound::PEEKED, seen)
                .picture(),
        )
    }
}

#[cfg(test)]
mod tests {
    use laurus_vk::Format;

    use super::{Reads, read_as};

    #[test]
    fn what_a_picture_holds_is_told_by_its_format() {
        assert_eq!(read_as(Format::TwoUints), Reads::Numbers);
        assert_eq!(read_as(Format::Depth), Reads::Parts(1));
        assert_eq!(read_as(Format::TwoHalves), Reads::Parts(2));
        assert_eq!(read_as(Format::FourHalves), Reads::Parts(4));
    }
}
