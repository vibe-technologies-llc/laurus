use std::time::Duration;

use ash::vk;
use laurus_platform::Size;

pub struct Handed {
    pub light: vk::Image,
    pub depth: vk::Image,
    pub motion: vk::Image,
    pub output: vk::Image,
    pub rendered: Size,
    pub shown: Size,
}

#[derive(Clone, Copy, Debug)]
pub struct Upscaled {
    pub jitter: [f32; 2],
    pub since_the_last: Duration,
    pub exposed: f32,
    pub near: f32,
    pub field_of_view_down: f32,
    pub starts_over: bool,
}
