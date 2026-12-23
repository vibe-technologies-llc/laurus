use std::{collections::BTreeMap, mem, time::Duration};

use glam::{DVec3, Quat};
use laurus_render::{Emitter, Pages};
use laurus_scene::{Id, effect::Flow};

use crate::{
    game::STEP,
    particles::{
        framed::where_it_is_mostly_seen,
        told::{Played, Told},
        trail::{LetsGo, Stands, Trail},
    },
};

const HERE: Stands = Stands {
    at: DVec3::ZERO,
    turned: Quat::IDENTITY,
};
const STILL_AIR: DVec3 = DVec3::ZERO;
pub const METRES_THE_FLOOR_LIES_BELOW: f64 = 0.5;
const WHOSE: u64 = (u32::MAX as u64) << u32::BITS;
const SECONDS_TOLD_OF_WHAT_NEVER_ENDS: f64 = 10.0;
const MOST_SECONDS_GONE_OVER: f64 = 60.0;
const MOST_PASSED_AT_ONCE: Duration = Duration::from_millis(250);

struct Laid {
    lets: LetsGo,
    trail: Trail,
}

pub struct EffectAlone {
    told: Told,
    laid: BTreeMap<Id, Laid>,
    seconds: f64,
    owed: Duration,
    is_paused: bool,
}

fn gone_over(lets: &LetsGo, seconds: f64) -> Trail {
    let steps = (seconds.min(MOST_SECONDS_GONE_OVER) / STEP.as_secs_f64()).round() as u32;
    let mut trail = Trail::begun(lets, HERE, STILL_AIR);

    for _ in 0..steps {
        trail.goes_on(lets, HERE, STILL_AIR, STEP);
    }

    trail
}

fn may_go_on_as(before: &LetsGo, now: &LetsGo) -> bool {
    let as_before = LetsGo {
        a_second: before.a_second,
        drag: before.drag,
        lasts: before.lasts,
        tried_again_after: before.tried_again_after,
        ..*now
    };

    as_before == *before && now.lasts <= before.lasts
}

impl Default for EffectAlone {
    fn default() -> Self {
        Self {
            told: Told::of(Vec::new()),
            laid: BTreeMap::new(),
            seconds: 0.0,
            owed: Duration::ZERO,
            is_paused: false,
        }
    }
}

impl EffectAlone {
    pub fn is_of(&mut self, flows: Vec<Flow>) {
        self.told = Told::of(flows);

        let mut before = mem::take(&mut self.laid);

        self.laid = self
            .told
            .flows
            .iter()
            .enumerate()
            .map(|(at, flow)| {
                let lets = self.told.lets_go(at, true, 0);
                let trail = before
                    .remove(&flow.id)
                    .filter(|laid| may_go_on_as(&laid.lets, &lets))
                    .map_or_else(|| gone_over(&lets, self.seconds), |laid| laid.trail);

                (flow.id.clone(), Laid { lets, trail })
            })
            .collect();
    }

    pub fn is_nothing(&self) -> bool {
        self.laid.is_empty()
    }

    pub fn begins_again(&mut self) {
        self.stands_at(0.0);
    }

    pub fn stands_at(&mut self, seconds: f64) {
        self.seconds = seconds.clamp(0.0, self.is_told_for());
        self.owed = Duration::ZERO;

        for laid in self.laid.values_mut() {
            laid.trail = gone_over(&laid.lets, self.seconds);
        }
    }

    pub const fn is_paused(&self) -> bool {
        self.is_paused
    }

    pub const fn pauses(&mut self, is_paused: bool) {
        self.is_paused = is_paused;
    }

    pub const fn seconds(&self) -> f64 {
        self.seconds
    }

    pub const fn ends(&self) -> bool {
        self.told.tried_again_after().is_some()
    }

    pub fn is_told_for(&self) -> f64 {
        self.told
            .tried_again_after()
            .unwrap_or(SECONDS_TOLD_OF_WHAT_NEVER_ENDS)
            .min(MOST_SECONDS_GONE_OVER)
    }

    pub fn strikes(&self) -> bool {
        self.told.flows.iter().any(|flow| flow.struck.is_some())
    }

    pub fn goes_on(&mut self, passed: Duration) {
        if self.is_paused || self.is_nothing() {
            return;
        }

        self.owed += passed.min(MOST_PASSED_AT_ONCE);

        while let Some(left) = self.owed.checked_sub(STEP) {
            self.owed = left;
            self.goes_a_step();
        }
    }

    fn goes_a_step(&mut self) {
        if self
            .told
            .tried_again_after()
            .is_some_and(|after| self.seconds > after)
        {
            self.seconds = 0.0;

            for laid in self.laid.values_mut() {
                laid.trail.begins_again();
            }
        }

        self.seconds += STEP.as_secs_f64();

        for laid in self.laid.values_mut() {
            laid.trail.goes_on(&laid.lets, HERE, STILL_AIR, STEP);
        }
    }

    pub fn pictures(&self) -> impl Iterator<Item = &str> {
        self.told
            .flows
            .iter()
            .map(|flow| flow.drawn.picture.as_str())
            .filter(|file| !file.is_empty())
    }

    pub fn emitters(&self, pages_of: impl Fn(&str, [u32; 2]) -> Option<Pages>) -> Vec<Emitter> {
        let played = Played {
            whose: WHOSE,
            number: 0,
            scale: 1.0,
            is_flat: false,
        };
        let share = self.owed.div_duration_f64(STEP);

        self.told.emitters(
            played,
            |id| {
                self.laid
                    .get(id)
                    .map(|laid| laid.trail.shown(share))
                    .unwrap_or_default()
            },
            |flow| pages_of(&flow.drawn.picture, [flow.drawn.columns, flow.drawn.rows]),
        )
    }

    pub fn where_it_is_mostly_seen(&self) -> Option<[DVec3; 2]> {
        let floor = -METRES_THE_FLOOR_LIES_BELOW;

        where_it_is_mostly_seen(&self.told.flows).map(|room| {
            if self.strikes() {
                room.map(|corner| corner.with_y(corner.y.max(floor)))
            } else {
                room
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use laurus_scene::effect::{EffectFile, Given, Others};

    use super::*;

    const A_BURST: &str = r#"
        laurus = "effect"
        version = 1

        [nodes.sparks]
        is = "emitter"
        births = "goes"
        life = 1

        [nodes.goes]
        is = "births"
        a_second = 0
        burst = 20
    "#;

    fn flows(text: &str) -> Vec<Flow> {
        EffectFile::read(text)
            .expect("an effect")
            .nodes()
            .flows("sparks.toml", &Given::new(), &Others::new())
            .expect("flows")
    }

    fn alive(alone: &EffectAlone) -> u32 {
        alone.emitters(|_, _| None).iter().map(Emitter::count).sum()
    }

    fn goes_on_for(alone: &mut EffectAlone, seconds: f64) {
        for _ in 0..(seconds / STEP.as_secs_f64()).round() as u32 {
            alone.goes_on(STEP);
        }
    }

    #[test]
    fn what_strikes_is_seen_no_lower_than_the_floor_it_lands_on() {
        let falls = "\n[nodes.falls]\nis = \"moves\"\nweight = 1\n";
        let lands = "\n[nodes.lands]\nis = \"strikes\"\n";
        let text = format!("{A_BURST}{falls}").replace("life = 1", "life = 3\nmotion = \"falls\"");
        let mut falling = EffectAlone::default();
        let mut landing = EffectAlone::default();

        falling.is_of(flows(&text));
        landing.is_of(flows(
            &format!("{text}{lands}").replace("life = 3", "life = 3\nstrikes = \"lands\""),
        ));

        let lowest = |alone: &EffectAlone| alone.where_it_is_mostly_seen().expect("a room")[0].y;

        assert!(lowest(&falling) < -METRES_THE_FLOOR_LIES_BELOW);
        assert_eq!(lowest(&landing), -METRES_THE_FLOOR_LIES_BELOW);
    }

    #[test]
    fn what_ends_begins_again_by_itself() {
        let mut alone = EffectAlone::default();

        alone.is_of(flows(A_BURST));

        assert!(alone.ends());
        assert_eq!(alive(&alone), 0);

        goes_on_for(&mut alone, 0.5);

        assert_eq!(alive(&alone), 20);

        goes_on_for(&mut alone, 0.8);

        assert_eq!(alive(&alone), 0);

        goes_on_for(&mut alone, 0.5);

        assert_eq!(alive(&alone), 20);
        assert!(alone.seconds() < 0.5);
    }

    #[test]
    fn where_it_is_put_in_its_time_is_where_it_would_have_come_to() {
        let mut put = EffectAlone::default();
        let mut come = EffectAlone::default();

        put.is_of(flows(A_BURST));
        come.is_of(flows(A_BURST));
        put.pauses(true);
        put.stands_at(0.5);
        goes_on_for(&mut come, 0.5);

        assert_eq!(put.emitters(|_, _| None), come.emitters(|_, _| None));

        put.goes_on(Duration::from_millis(200));

        assert_eq!(put.emitters(|_, _| None), come.emitters(|_, _| None));
    }

    #[test]
    fn a_change_is_seen_though_it_is_paused_and_what_else_is_in_the_air_stays() {
        let mut alone = EffectAlone::default();

        alone.is_of(flows(A_BURST));
        alone.pauses(true);
        alone.stands_at(0.5);
        alone.is_of(flows(&A_BURST.replace("burst = 20", "burst = 50")));

        assert_eq!(alive(&alone), 50);

        let steady = A_BURST.replace("a_second = 0", "a_second = 40");

        alone.pauses(false);
        alone.is_of(flows(&steady.replace("burst = 20", "burst = 0")));
        goes_on_for(&mut alone, 3.0);

        let before = alone.emitters(|_, _| None);

        alone.is_of(flows(
            &steady
                .replace("burst = 20", "burst = 0")
                .replace("a_second = 40", "a_second = 80"),
        ));

        assert!(!alone.ends());
        assert_eq!(before[0].trail, alone.emitters(|_, _| None)[0].trail);
    }
}
