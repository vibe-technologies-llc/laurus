use std::time::Duration;

use tracing::subscriber::{NoSubscriber, with_default};

use super::{footing::Footing, print::Stray, run::Shot};
use crate::{
    choices::{AsSet, BoundAnew},
    course::{Makes, Wished},
    error::Result,
    game::Game,
    scenario::Scenario,
    voices::VoicesWished,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Strayed {
    pub frame: u64,
    pub at: Duration,
    pub how: Stray,
}

pub struct Past {
    pub(crate) scenario: Scenario,
    at: u64,
    strayed: Option<Strayed>,
}

fn leaves_all_wishes_ungranted(game: &mut Game) {
    let world = &mut game.world;

    world.resource_mut::<Wished>().0.clear();
    world.resource_mut::<BoundAnew>().0 = false;
    world.remove_resource::<VoicesWished>();

    if let Some(mut as_set) = world.get_resource_mut::<AsSet>() {
        as_set.wished.clear();
    }
}

impl Past {
    pub(crate) fn begun(footing: &Footing, first: u64, makes: &Makes) -> Result<Self> {
        with_default(NoSubscriber::default(), || {
            Ok(Self {
                scenario: Scenario::goes_on_from(footing, makes.another()?)?,
                at: first,
                strayed: None,
            })
        })
    }

    pub const fn frame(&self) -> u64 {
        self.at
    }

    pub const fn strayed(&self) -> Option<&Strayed> {
        self.strayed.as_ref()
    }

    pub(crate) fn goes_by(&mut self, shot: &Shot) {
        with_default(NoSubscriber::default(), || {
            self.scenario.replay(std::slice::from_ref(&*shot.taped));
        });
        self.at += 1;
        leaves_all_wishes_ungranted(&mut self.scenario.game);

        if self.strayed.is_none()
            && let Some(print) = &shot.print
        {
            self.strayed = print
                .strayed_from_in(&mut self.scenario.game.world)
                .map(|how| Strayed {
                    frame: self.at,
                    at: shot.at,
                    how,
                });
        }
    }

    pub(crate) fn is_led_on_by(&mut self, shot: Option<&Shot>) -> bool {
        if let Some(shot) = shot {
            self.goes_by(shot);
        }

        shot.is_some()
    }
}
