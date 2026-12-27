use std::{f32::consts::PI, mem, sync::Arc};

use glam::Vec3;
use laurus_core::steps::Steps;
use laurus_render::{
    Aged, AtASurface, Begins as Starting, Course, Emitter, Knot, LetGo, LetsGo as Goes, Meets,
    Pages, Puffs, Splash,
};
use laurus_scene::{
    Id,
    effect::{Begins, Flow, GIVEN_AT_ITS_BIRTH, Gives, Meeting, Starts, When},
};

use crate::{game::STEP, particles::trail::LetsGo};

const IS_A_SPLASH: u32 = 1;
const APART_BY: u32 = 65_537;
const HALF_OF_A_LIFE: f32 = 0.5;
const SECONDS_BETWEEN_TRIES: f64 = 0.5;

const _: () = assert!(GIVEN_AT_ITS_BIRTH == Gives::Size as usize);

pub struct Told {
    pub flows: Vec<Flow>,
    steps: Vec<Arc<Steps>>,
    lasts: Vec<f64>,
    splashes: Vec<Option<usize>>,
    tried_again_after: Option<f64>,
}

#[derive(Clone, Copy)]
pub struct Played {
    pub whose: u64,
    pub number: u32,
    pub scale: f32,
    pub is_flat: bool,
}

fn one(gives: Vec3) -> f32 {
    gives.max_element()
}

fn tag_of(id: &Id) -> u32 {
    let mixed = id.as_str().bytes().fold(2_166_136_261_u32, |mixed, byte| {
        (mixed ^ u32::from(byte)).wrapping_mul(16_777_619)
    });

    (mixed & !IS_A_SPLASH).max(IS_A_SPLASH << 1)
}

const fn surface(meeting: Meeting) -> AtASurface {
    match meeting {
        Meeting::Bounces => AtASurface::Bounces,
        Meeting::Slides => AtASurface::Slides,
        Meeting::Stays => AtASurface::Stays,
        Meeting::Goes => AtASurface::Goes,
    }
}

fn is_let_go_by_a_strike(flow: &Flow) -> Option<usize> {
    match flow.begins {
        Begins::LetGo {
            of,
            when: When::AsItStrikes,
            ..
        } => Some(of),
        _ => None,
    }
}

impl Told {
    pub fn of(mut flows: Vec<Flow>) -> Self {
        let life = |flow: &Flow| f64::from(one(flow.reach(Gives::Life).most));
        let mut splashes = vec![None; flows.len()];

        for (at, flow) in flows.iter().enumerate() {
            if let Some(of) = is_let_go_by_a_strike(flow) {
                splashes[of] = Some(at);
            }
        }

        let mut lasts: Vec<f64> = flows
            .iter()
            .zip(&splashes)
            .map(|(flow, splash)| life(flow) + splash.map_or(0.0, |splash| life(&flows[splash])))
            .collect();

        for at in (0..flows.len()).rev() {
            let Begins::LetGo { of, when, .. } = flows[at].begins else {
                continue;
            };

            let after = match when {
                When::AtItsBirth => 0.0,
                When::AtItsEnd | When::AlongItsWay | When::AsItStrikes => life(&flows[of]),
            };

            lasts[of] = lasts[of].max(after + lasts[at]);
        }

        let goes_on_without_end = flows.iter().any(|flow| {
            matches!(
                flow.begins,
                Begins::ByItself { a_second, goes_on, .. } if a_second > 0.0 && goes_on <= 0.0
            )
        });
        let ends_after = flows
            .iter()
            .zip(&lasts)
            .map(|(flow, lasts)| match flow.begins {
                Begins::ByItself { waits, goes_on, .. } => f64::from(waits + goes_on) + lasts,
                Begins::LetGo { .. } => 0.0,
            })
            .fold(0.0, f64::max);
        let has_bursts = flows.iter().any(|flow| {
            matches!(flow.begins, Begins::ByItself { burst, goes_on, .. } if burst > 0.0 || goes_on > 0.0)
        });
        let steps = flows
            .iter_mut()
            .map(|flow| Arc::new(mem::take(&mut flow.steps)))
            .collect();

        Self {
            tried_again_after: (has_bursts || !goes_on_without_end)
                .then_some(ends_after + SECONDS_BETWEEN_TRIES),
            flows,
            steps,
            lasts,
            splashes,
        }
    }

    pub const fn tried_again_after(&self) -> Option<f64> {
        self.tried_again_after
    }

    pub fn lets_go(&self, at: usize, plays: bool, let_go: u32) -> LetsGo {
        let flow = &self.flows[at];
        let goes = LetsGo {
            plays: false,
            a_second: 0.0,
            burst: 0.0,
            let_go,
            each: 0.0,
            waits: 0.0,
            goes_on: 0.0,
            goes_already: false,
            lasts: self.lasts[at],
            drag: f64::from(flow.drag),
            tried_again_after: self.tried_again_after,
        };

        match flow.begins {
            Begins::LetGo { .. } => goes,

            Begins::ByItself {
                a_second,
                burst,
                waits,
                goes_on,
                already_going,
            } => LetsGo {
                plays,
                a_second: f64::from(a_second),
                burst: f64::from(burst),
                each: f64::from(burst),
                waits: f64::from(waits),
                goes_on: f64::from(goes_on),
                goes_already: plays && already_going && a_second > 0.0 && goes_on <= 0.0,
                ..goes
            },
        }
    }

    fn handed_on(&self, flow: &Flow) -> f32 {
        match flow.begins {
            Begins::LetGo {
                of,
                when,
                keeps_speed,
                ..
            } if when != When::AsItStrikes => self.flows[of].fastest * keeps_speed.abs(),
            _ => 0.0,
        }
    }

    fn puffs(&self, flow: &Flow, scale: f32, pages: Option<Pages>) -> Puffs {
        let most = |gives: Gives| flow.reach(gives).farthest();
        let half = flow.size * 0.5 * scale;
        let aged = Aged {
            half: most(Gives::Size) * 0.5 * scale,
            colour: flow.reach(Gives::Colour).most,
            opacity: most(Gives::Opacity),
            nits: most(Gives::Nits),
        };

        Puffs {
            life: one(flow.reach(Gives::Life).most),
            varies: flow.varies,
            begins: match flow.starts {
                Starts::AtAPoint => Starting::AtAPoint,
                Starts::InABall | Starts::OnARing => Starting::InABall(half),
                Starts::InABox => Starting::InABox(half),
            },
            speed: (most(Gives::Speed) + self.handed_on(flow)) * scale,
            spread: PI,
            weight: most(Gives::Weight),
            drag: flow.drag,
            swirls: most(Gives::Swirls) * scale,
            spin: 0.0,
            streaks: flow.streaks,
            ripe: HALF_OF_A_LIFE,
            aged: [aged; 3],
            ragged: flow.ragged,
            pages,
            carried: flow.carried,
        }
    }

    fn course(&self, at: usize, scale: f32, let_go: Option<LetGo>) -> Course {
        let flow = &self.flows[at];

        Course {
            steps: Arc::clone(&self.steps[at]),
            gives: flow.gives,
            at: flow.at * scale,
            scale,
            is_a_ring: flow.starts == Starts::OnARing,
            least_life: flow.reach(Gives::Life).least.min_element(),
            let_go,
        }
    }

    fn emitter(
        &self,
        at: usize,
        played: Played,
        knots: &impl Fn(&Id) -> Vec<Knot>,
        pages: &impl Fn(&Flow) -> Option<Pages>,
    ) -> Emitter {
        let flow = &self.flows[at];
        let let_go = match flow.begins {
            Begins::LetGo {
                of,
                when,
                how_many,
                keeps_speed,
            } => {
                let when = match when {
                    When::AtItsEnd => Some(Goes::AtItsEnd),
                    When::AtItsBirth => Some(Goes::AtItsBirth),
                    When::AlongItsWay => Some(Goes::AlongItsWay),
                    When::AsItStrikes => None,
                };

                when.map(|when| {
                    let mut by = self.emitter(of, played, knots, pages);

                    by.puffs.carried &= played.is_flat || self.flows[of].struck.is_none();

                    LetGo {
                        by: Box::new(by),
                        when,
                        how_many,
                        keeps_speed,
                        is_heeded: flow.heeds_what_let_it_go,
                    }
                })
            }

            Begins::ByItself { .. } => None,
        };

        Emitter {
            whose: played.whose | u64::from(tag_of(&flow.id)),
            number: played
                .number
                .wrapping_add(flow.seed)
                .wrapping_add((at as u32).wrapping_mul(APART_BY)),
            puffs: self.puffs(flow, played.scale, pages(flow)),
            trail: knots(&flow.id),
            meets: None,
            course: Some(self.course(at, played.scale, let_go)),
        }
    }

    pub fn emitters(
        &self,
        played: Played,
        knots: impl Fn(&Id) -> Vec<Knot>,
        pages: impl Fn(&Flow) -> Option<Pages>,
    ) -> Vec<Emitter> {
        let splash_of = |at: usize| {
            let splash = self.splashes[at]?;
            let Begins::LetGo { how_many, .. } = self.flows[splash].begins else {
                return None;
            };
            let of = self.emitter(splash, played, &knots, &pages);

            Some(Splash {
                drops: how_many.round() as u32,
                of: Box::new(Emitter {
                    whose: of.whose | u64::from(IS_A_SPLASH),
                    ..of
                }),
            })
        };

        self.flows
            .iter()
            .enumerate()
            .filter(|(_, flow)| is_let_go_by_a_strike(flow).is_none())
            .map(|(at, flow)| Emitter {
                meets: flow.struck.filter(|_| !played.is_flat).map(|struck| Meets {
                    does: surface(struck.does),
                    keeps_along: struck.keeps_along,
                    keeps_against: struck.keeps_against,
                    solid: struck.solid,
                    most_strikes: struck.at_most,
                    seconds_a_step: STEP.as_secs_f64(),
                    splash: splash_of(at),
                }),
                ..self.emitter(at, played, &knots, &pages)
            })
            .collect()
    }
}
