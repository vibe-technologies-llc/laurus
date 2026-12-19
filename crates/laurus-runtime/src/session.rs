use std::ffi::CString;

use laurus_color::ImageDescription;
use laurus_platform::{Event, Request, Size, Wait, Window as _};
use laurus_render::{Complaints, Drawn, Renderer, Validation};

use crate::{
    backend::Window,
    error::{Error, Result},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Drew(Drawn),
    Closed,
}

pub struct Session {
    renderer: Renderer,
    window: Window,
    events: Vec<Event>,
    not_declarable: Option<ImageDescription>,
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
            renderer,
            window,
            events: Vec::new(),
            not_declarable: None,
        })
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
        self.renderer
            .draw()
            .map(Step::Drew)
            .map_err(|source| Error::Render { source })
    }

    pub fn run(mut self) -> Result<()> {
        while self.frame()? != Step::Closed {}

        Ok(())
    }
}
