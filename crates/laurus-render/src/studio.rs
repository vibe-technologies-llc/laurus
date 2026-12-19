use std::{iter, path::Path};

use laurus_color::ImageDescription;
use laurus_platform::Size;
use laurus_vk::{Canvas, Format, Graph, Recorder, Timed, Upscaler};

use crate::{
    developing::Developing,
    display::display_seen_under,
    error::{Error, Result},
    eye::{Eye, Shot},
    gpu::Gpu,
    overlay::{Cover, LIGHT, Layer, Under, unsignalled},
    painter::Painter,
    world::World,
};

const FRAMES_TO_METER_BY: usize = 2;

pub struct Studio {
    recorder: Recorder,
    painter: Painter,
    developed: Developing,
    underneath: Developing,
    layer: Layer,
    gpu: Gpu,
}

#[derive(Clone, Debug, Default)]
pub struct Filmed {
    pub light: Vec<[f32; 4]>,
    pub developed: Vec<[f32; 4]>,
    pub timed: Vec<Timed>,
}

#[derive(Default)]
struct Times {
    frames: u32,
    together: Vec<Timed>,
}

impl Times {
    fn adds(&mut self, timed: &[Timed]) {
        self.frames += u32::from(!timed.is_empty());

        for one in timed {
            match self.together.iter_mut().find(|had| had.pass == one.pass) {
                Some(had) => had.took += one.took,
                None => self.together.push(*one),
            }
        }
    }

    fn of_a_frame(self) -> Vec<Timed> {
        self.together
            .into_iter()
            .map(|timed| Timed {
                took: timed.took / self.frames.max(1),
                ..timed
            })
            .collect()
    }
}

impl Studio {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let canvas = Canvas::of_pictures(gpu.device(), Format::FourFloats);

        Ok(Self {
            recorder: Recorder::new(gpu.device())?,
            painter: Painter::new(gpu)?,
            developed: Developing::onto(&canvas)?,
            underneath: Developing::onto(&Canvas::of_pictures(gpu.device(), LIGHT))?,
            layer: Layer::new(gpu, &canvas)?,
            gpu: gpu.clone(),
        })
    }

    pub fn upscale_with(&mut self, folder: &Path) -> Result<()> {
        let upscaler = Upscaler::open(self.gpu.device(), folder)?;

        self.painter.upscale_with(Some(upscaler));

        Ok(())
    }

    pub fn upscaled_by(&self) -> Option<&str> {
        self.painter.upscaled_by()
    }

    pub fn filmed<'a>(
        &mut self,
        world: &World,
        shots: impl IntoIterator<Item = Shot<'a>>,
        pixels: &ImageDescription,
    ) -> Result<Filmed> {
        self.filmed_under(world, shots, pixels, None)
    }

    pub fn filmed_under<'a>(
        &mut self,
        world: &World,
        shots: impl IntoIterator<Item = Shot<'a>>,
        pixels: &ImageDescription,
        cover: Option<(&Cover<'_>, Size)>,
    ) -> Result<Filmed> {
        let cover = cover.filter(|(cover, whole)| cover.changes_what_is_seen(*whole));
        let mut shots = shots.into_iter().peekable();
        let mut eye = Eye::new();
        let metering = shots
            .peek()
            .filter(|first| !first.effort.reconstructed)
            .copied();

        for shot in iter::repeat_n(metering, FRAMES_TO_METER_BY).flatten() {
            self.filmed_once(world, &mut eye, &shot, None)?;
        }

        eye.start_over();

        let mut times = Times::default();

        while let Some(shot) = shots.next() {
            let last = shots.peek().is_none().then_some((pixels, cover));
            let filmed = self.filmed_once(world, &mut eye, &shot, last)?;

            times.adds(self.recorder.timed());

            if let Some(filmed) = filmed {
                return Ok(Filmed {
                    timed: times.of_a_frame(),
                    ..filmed
                });
            }
        }

        Err(Error::NothingToSee)
    }

    fn filmed_once(
        &mut self,
        world: &World,
        eye: &mut Eye,
        shot: &Shot<'_>,
        pixels: Option<(&ImageDescription, Option<(&Cover<'_>, Size)>)>,
    ) -> Result<Option<Filmed>> {
        let readied = self.painter.readied(world, eye, shot)?;
        let mut graph = Graph::new();

        let painted = self.painter.painted(&mut graph, world, eye, &readied)?;
        let readings = match pixels {
            Some((pixels, cover)) => {
                let display =
                    display_seen_under(pixels, shot.view.white).ok_or(Error::NoDisplay)?;
                let (format, display_under, developed) = match cover {
                    None => (Format::FourFloats, display, &self.developed),
                    Some(_) => (LIGHT, unsignalled(&display), &self.underneath),
                };
                let blank = graph.picture(shot.size, format);

                let under = developed.developed(&mut graph, blank, &painted, &display_under);
                let shown = match cover {
                    None => under,

                    Some((cover, size)) => {
                        let whole = graph.picture(size, Format::FourFloats);

                        let silhouettes =
                            self.painter
                                .silhouettes(&mut graph, world, &readied, &cover.outlines);

                        self.layer.lay(
                            &mut graph,
                            cover,
                            &Under {
                                world: under,
                                away: Some(painted.away),
                                silhouettes,
                            },
                            (whole, size),
                            (pixels, display),
                        )?
                    }
                };

                Some((graph.read(painted.light), graph.read(shown)))
            }

            None => None,
        };
        let ran = self.recorder.run(graph)?;

        let filmed = readings.map(|(light, shown)| Filmed {
            light: ran.pixels(light),
            developed: ran.pixels(shown),
            timed: Vec::new(),
        });

        eye.saw(readied);

        Ok(filmed)
    }
}
