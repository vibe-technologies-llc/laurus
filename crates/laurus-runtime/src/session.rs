use std::{
    ffi::CString,
    path::Path,
    time::{Duration, Instant},
};

use laurus_color::ImageDescription;
use laurus_platform::{Event, Key, Press, Request, Size, Wait, Window as _};
use laurus_render::{Complaints, Drawn, Eye, Renderer, Seen, Shot, Validation};

use crate::{
    backend::Window,
    error::{Error, Result},
    governor::Governor,
    stage::{Folders, Stage},
    walk::Walk,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Drew(Drawn),
    Closed,
}

struct Playing {
    stage: Stage,
    eye: Eye,
    walk: Walk,
    governor: Governor,
    last: Instant,
}

pub struct Session {
    playing: Option<Playing>,
    renderer: Renderer,
    window: Window,
    events: Vec<Event>,
    not_declarable: Option<ImageDescription>,
}

const TIME_OF_A_FRAME: Duration = Duration::from_nanos(16_666_667);
const VIEWS_BY_KEY: [Key; 9] = [
    Key::Digit1,
    Key::Digit2,
    Key::Digit3,
    Key::Digit4,
    Key::Digit5,
    Key::Digit6,
    Key::Digit7,
    Key::Digit8,
    Key::Digit9,
];

impl Playing {
    fn follow(&mut self, events: &[Event], passed: Duration) {
        for event in events {
            self.walk.hear(event);

            if let Event::Key {
                key,
                press: Press::Pressed,
            } = event
                && let Some(number) = VIEWS_BY_KEY.iter().position(|named| named == key)
                && let Some(named) = self.stage.views().get(number)
            {
                self.walk.stand_at(named.view);
            }
        }

        self.walk.step(passed);
    }
}

impl Session {
    pub fn open(request: &Request, validation: Validation) -> Result<Self> {
        let window = Window::open(request).map_err(|source| Error::Window { source })?;

        Self::over(window, &request.application, validation)
    }

    pub fn over(window: Window, application: &str, validation: Validation) -> Result<Self> {
        let application = CString::new(application.replace('\0', "")).unwrap_or_default();
        let renderer = Renderer::new(&window, &application, validation)
            .map_err(|source| Error::Render { source })?;

        Ok(Self {
            playing: None,
            renderer,
            window,
            events: Vec::new(),
            not_declarable: None,
        })
    }

    pub fn play(&mut self, scene: &Path, view: Option<&str>, folders: &Folders) -> Result<()> {
        let stage = Stage::open(self.renderer.gpu(), scene, folders)?;
        let walk = Walk::from(stage.view(view)?);

        self.playing = Some(Playing {
            stage,
            eye: Eye::new(),
            walk,
            governor: Governor::new(TIME_OF_A_FRAME),
            last: Instant::now(),
        });

        Ok(())
    }

    pub fn events_of_the_last_frame(&self) -> &[Event] {
        &self.events
    }

    pub const fn drawn_size(&self) -> Size {
        self.renderer.size()
    }

    pub fn complaints(&self) -> Complaints {
        self.renderer.complaints()
    }

    pub const fn pixels(&self) -> &ImageDescription {
        self.renderer.pixels()
    }

    pub fn preferred(&self) -> ImageDescription {
        self.window.preferred()
    }

    fn follow_the_display(&mut self) -> Result<()> {
        let wanted = self.renderer.would_encode_for(&self.window.preferred());

        if wanted == *self.renderer.pixels() || self.not_declarable == Some(wanted) {
            return Ok(());
        }

        if let Err(error) = self.window.declare(&wanted) {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "the window could not be told of new pixels; they stay as they were"
            );
            self.not_declarable = Some(wanted);

            return Ok(());
        }

        self.renderer
            .encode_as(wanted)
            .map_err(|source| Error::Render { source })
    }

    pub fn frame(&mut self) -> Result<Step> {
        self.events.clear();
        self.window
            .pump(Wait::Not, &mut self.events)
            .map_err(|source| Error::Window { source })?;

        for event in &self.events {
            match event {
                Event::CloseRequested => return Ok(Step::Closed),
                Event::Resized { size, .. } => self.renderer.resize(*size),
                _ => {}
            }
        }

        self.follow_the_display()?;

        let seen = self.playing.as_mut().map(|playing| {
            let since_the_last = playing.last.elapsed();

            playing.last += since_the_last;
            playing.follow(&self.events, since_the_last);

            Seen {
                world: &playing.stage.world,
                eye: &mut playing.eye,
                shot: Shot {
                    scene: playing.stage.scene(),
                    view: playing.walk.view(),
                    effort: playing.governor.effort(),
                    size: self.renderer.size(),
                    since_the_last,
                },
            }
        });

        let drawn = self
            .renderer
            .draw(seen)
            .map_err(|source| Error::Render { source })?;

        if let Some(playing) = self.playing.as_mut().filter(|_| drawn == Drawn::Presented) {
            playing.governor.hear(self.renderer.device_took());
        }

        Ok(Step::Drew(drawn))
    }

    pub fn run(mut self) -> Result<()> {
        while self.frame()? != Step::Closed {}

        Ok(())
    }
}
