use laurus_platform::{MOST_SCREENS, ScreenNamed, screen_meant};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle,
    protocol::{
        wl_output::{self, WlOutput},
        wl_registry::WlRegistry,
    },
};

use crate::state::State;

const NEWEST_UNDERSTOOD: u32 = 4;
const SAYS_WHEN_IT_HAS_SAID_ALL: u32 = 2;
const CAN_BE_RELEASED: u32 = 3;

#[derive(Debug, Default)]
struct Heard {
    make: String,
    model: String,
    connector: String,
}

struct Output {
    global: u32,
    proxy: WlOutput,
    heard: Heard,
    told: Option<ScreenNamed>,
}

#[derive(Default)]
pub struct Screens {
    outputs: Vec<Output>,
    told: Vec<ScreenNamed>,
    chosen: Option<ScreenNamed>,
    asked_on: Option<u32>,
    pub wants_to_fill: bool,
}

impl Screens {
    pub fn told(&self) -> &[ScreenNamed] {
        &self.told
    }

    pub fn is_heard_of_all(&self) -> bool {
        self.outputs.iter().all(|output| output.told.is_some())
    }

    fn meant(&self) -> Option<&Output> {
        let chosen = self.chosen.as_ref()?;
        let at = screen_meant(chosen, &self.told)?;

        self.outputs
            .iter()
            .filter(|output| output.told.is_some())
            .nth(at)
    }

    fn tells_again(&mut self) {
        self.told = self
            .outputs
            .iter()
            .filter_map(|output| output.told.clone())
            .collect();
    }
}

impl State {
    pub fn an_output_comes(
        &mut self,
        registry: &WlRegistry,
        (interface, global, version): (&str, u32, u32),
        queue: &QueueHandle<Self>,
    ) {
        if interface != WlOutput::interface().name || self.screens.outputs.len() >= MOST_SCREENS {
            return;
        }

        let proxy = registry.bind(global, version.min(NEWEST_UNDERSTOOD), queue, global);

        self.screens.outputs.push(Output {
            global,
            proxy,
            heard: Heard::default(),
            told: None,
        });
    }

    pub fn an_output_goes(&mut self, global: u32) {
        let Some(at) = self
            .screens
            .outputs
            .iter()
            .position(|output| output.global == global)
        else {
            return;
        };
        let gone = self.screens.outputs.remove(at);

        if gone.proxy.version() >= CAN_BE_RELEASED {
            gone.proxy.release();
        }

        self.screens.tells_again();
        self.goes_to_the_screen_meant();
    }

    pub fn fills(&mut self, fills: bool) {
        self.screens.wants_to_fill = fills;

        if !fills {
            self.toplevel.unset_fullscreen();

            return;
        }

        let meant = self.screens.meant();

        self.toplevel
            .set_fullscreen(meant.map(|output| &output.proxy));
        self.screens.asked_on = meant.map(|output| output.global);
    }

    pub fn chooses_the_screen(&mut self, chosen: Option<&ScreenNamed>) {
        if self.screens.chosen.as_ref() == chosen {
            return;
        }

        self.screens.chosen = chosen.cloned();
        self.goes_to_the_screen_meant();
    }

    fn goes_to_the_screen_meant(&mut self) {
        let meant = self.screens.meant();
        let global = meant.map(|output| output.global);

        if global == self.screens.asked_on {
            return;
        }

        if self.screens.wants_to_fill {
            if self.fills_the_screen && meant.is_some() {
                self.toplevel.unset_fullscreen();
            }

            self.toplevel
                .set_fullscreen(meant.map(|output| &output.proxy));
        }

        self.screens.asked_on = global;
    }

    fn an_output_has_said_all(&mut self, global: u32) {
        let Some(output) = self
            .screens
            .outputs
            .iter_mut()
            .find(|output| output.global == global)
        else {
            return;
        };
        let Heard {
            make,
            model,
            connector,
        } = &output.heard;

        output.told = Some(ScreenNamed::said(make, model, connector));
        self.screens.tells_again();
        self.goes_to_the_screen_meant();
    }

    fn hears_of_an_output(&mut self, global: u32, hear: impl FnOnce(&mut Heard)) {
        if let Some(output) = self
            .screens
            .outputs
            .iter_mut()
            .find(|output| output.global == global)
        {
            hear(&mut output.heard);
        }
    }
}

impl Dispatch<WlOutput, u32> for State {
    fn event(
        state: &mut Self,
        output: &WlOutput,
        event: wl_output::Event,
        &global: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_output::Event::Geometry { make, model, .. } => {
                state.hears_of_an_output(global, |heard| {
                    heard.make = make;
                    heard.model = model;
                });

                if output.version() < SAYS_WHEN_IT_HAS_SAID_ALL {
                    state.an_output_has_said_all(global);
                }
            }

            wl_output::Event::Name { name } => {
                state.hears_of_an_output(global, |heard| heard.connector = name);
            }

            wl_output::Event::Done => state.an_output_has_said_all(global),
            _ => {}
        }
    }
}
