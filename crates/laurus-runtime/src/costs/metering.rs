use std::time::{Duration, Instant};

use laurus_core::{records_spans, takes_spans};
use laurus_platform::Size;
use laurus_render::{Area, Effort, Eye, Gpu, Measured, Shot, Spent, Studio};
use laurus_script::{Tallying, records_script_costs, takes_script_costs};

use super::{
    census::{Census, Drawing},
    reckoning::Reckoning,
    report::{Drawn as FramesOf, MeasuredOn, Report},
};
use crate::{
    error::{Error, Result},
    stage::Stage,
};

const FRAME: Duration = Duration::from_nanos(16_666_667);

struct Draws {
    studio: Studio,
    eye: Eye,
    size: Size,
    particles: (u32, u32),
}

pub struct Metering {
    reckoning: Reckoning,
    draws: Option<Draws>,
    heard_at: Option<Instant>,
}

impl Metering {
    pub fn begins() -> Self {
        records_spans(true);
        records_script_costs(Tallying::Operations);

        Self {
            reckoning: Reckoning::default(),
            draws: None,
            heard_at: None,
        }
    }

    pub fn begins_drawing(gpu: &Gpu, size: Size) -> Result<Self> {
        let studio = Studio::new(gpu).map_err(|source| Error::Render { source })?;

        let mut metering = Self::begins();

        metering.draws = Some(Draws {
            studio,
            eye: Eye::new(),
            size,
            particles: (0, 0),
        });

        Ok(metering)
    }

    pub fn report(&self, census: Census, on: MeasuredOn) -> Report {
        Report {
            on,
            costs: self.reckoning.reckoned(),
            census,
        }
    }

    fn ends_a_frame(&mut self, began: Instant, card: Option<&Measured>) {
        let took = began.elapsed();

        self.reckoning
            .hears((began, took), takes_spans(), takes_script_costs(), card);
    }

    pub fn plays_a_frame_alone(&mut self, does: impl FnOnce()) {
        let began = Instant::now();

        does();
        self.ends_a_frame(began, None);
    }

    pub fn plays_a_frame(&mut self, stage: &mut Stage, passed: Duration) -> Result<()> {
        let began = Instant::now();

        stage.advance(passed);
        stage.hears_in_silence(passed);

        let measured = self
            .draws
            .as_mut()
            .map(|draws| draws.draws_one(stage))
            .transpose()?;

        self.ends_a_frame(began, measured.as_ref());
        stage.wait_for_what_is_coming();

        Ok(())
    }

    pub fn hears_a_drawn_frame(&mut self, measured: &Measured) {
        if let Some(began) = self.heard_at.replace(Instant::now()) {
            self.ends_a_frame(began, Some(measured));
        } else {
            takes_spans();
            takes_script_costs();
        }
    }

    pub fn census_of_a_stage(&self, gpu: &Gpu, stage: &mut Stage) -> Census {
        let drawn = self.drawing(stage);

        Census::of_a_stage(gpu, stage, drawn)
    }

    pub fn report_of_a_capture(
        &self,
        gpu: &Gpu,
        stage: &mut Stage,
        size: Size,
        spent: &Spent,
    ) -> Report {
        let particles = (spent.particles.emitters, spent.particles.particles);
        let drawn = Census::drawing_of(stage, spent.culled, particles);
        let census = Census::of_a_stage(gpu, stage, Some(drawn));

        self.report(
            census,
            MeasuredOn::of_a_stage(gpu, stage, size, FramesOf::Captured),
        )
    }

    pub fn drawing(&self, stage: &Stage) -> Option<Drawing> {
        self.draws
            .as_ref()
            .map(|draws| Census::drawing_of(stage, draws.studio.culled(), draws.particles))
    }
}

pub fn costs_of_a_stage_played(
    gpu: &Gpu,
    stage: &mut Stage,
    size: Size,
    lasts: Duration,
) -> Result<Report> {
    let mut metering = Metering::begins_drawing(gpu, size)?;

    for _ in 0..lasts.as_nanos() / FRAME.as_nanos() {
        metering.plays_a_frame(stage, FRAME)?;
    }

    let census = metering.census_of_a_stage(gpu, stage);

    Ok(metering.report(
        census,
        MeasuredOn::of_a_stage(gpu, stage, size, FramesOf::Played),
    ))
}

impl Draws {
    fn draws_one(&mut self, stage: &mut Stage) -> Result<Measured> {
        let view = match stage.watched() {
            Some(view) => view,
            None => stage.view(None)?,
        };

        stage.lays_its_interface(Area::whole(self.size), &view)?;

        let shot = Shot {
            scene: stage.scene_seen_from(view.position),
            view,
            effort: Effort {
                lit: stage.lit(),
                ..Effort::LIVE
            },
            size: self.size,
            since_the_last: FRAME,
            reveals: None,
        };

        self.studio
            .plays_one(&stage.world, &mut self.eye, &shot)
            .map_err(|source| Error::Render { source })?;

        let particles = self.studio.particles_drawn();

        self.particles = (particles.emitters, particles.particles);

        Ok(self.studio.measured().clone())
    }
}

impl Drop for Metering {
    fn drop(&mut self) {
        records_spans(false);
        records_script_costs(Tallying::Nothing);
    }
}
