use std::time::Instant;

use bevy_ecs::{resource::Resource, world::World};
use laurus_script::{Call, Gives, Refusal, Said, Verb};

mod judge;

pub use judge::{Blame, Conditions, Heard, Judge, Late, Logged, MOST_LATE_KEPT, Sort};

#[derive(Default, Resource)]
pub struct LateFrames {
    revision: u64,
    kept: Vec<Late>,
}

impl LateFrames {
    pub fn hears(&mut self, judge: &Judge) {
        if self.revision != judge.revision() {
            self.revision = judge.revision();
            self.kept = judge.kept().cloned().collect();
        }
    }

    pub fn kept(&self) -> &[Late] {
        &self.kept
    }
}

fn late_frames(world: &mut World, _: &Call<'_>) -> Result<Said, Refusal> {
    let now = Instant::now();
    let kept = world.resource::<LateFrames>().kept();

    let told = kept.iter().rev().map(|late| {
        let ago = now.saturating_duration_since(late.began).as_secs_f64();

        Said::Text(format!("{ago:.0} s ago: {late}"))
    });

    Ok(Said::List(told.collect()))
}

pub const VERBS: &[Verb] = &[Verb {
    name: "late_frames",
    takes: &[],
    gives: Gives::List(&Gives::Text),
    refuses: &[],
    says: "The last frames that took much longer than usual while the game is being made, newest first, each with what was furthest over its own usual; none in a game that is played.",
    example: "for late in late_frames() {\n    print(late);\n}",
    does: late_frames,
}];

#[cfg(test)]
mod tests;
