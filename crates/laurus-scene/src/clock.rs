use std::time::Duration;

use bevy_ecs::resource::Resource;

#[derive(Clone, Copy, Debug, PartialEq, Resource)]
pub struct Clock {
    pub passed: Duration,
    pub since_the_start: Duration,
    pub passed_outside: Duration,
    pub pace: f32,
    pub is_paused: bool,
    pub frames: u64,
    pub steps: u64,
    pub share_of_a_step: f32,
}

impl Default for Clock {
    fn default() -> Self {
        Self {
            passed: Duration::ZERO,
            since_the_start: Duration::ZERO,
            passed_outside: Duration::ZERO,
            pace: 1.0,
            is_paused: false,
            frames: 0,
            steps: 0,
            share_of_a_step: 0.0,
        }
    }
}

impl Clock {
    pub const fn seconds(&self) -> f32 {
        self.passed.as_secs_f32()
    }
}
