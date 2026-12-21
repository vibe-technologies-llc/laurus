use std::time::Duration;

use ash::vk;
use laurus_platform::Size;

#[derive(Clone, Copy)]
pub struct Lent {
    pub image: vk::Image,
    pub view: vk::ImageView,
}

pub struct Handed {
    pub light: Lent,
    pub depth: Lent,
    pub motion: Lent,
    pub output: Lent,
    pub rendered: Size,
    pub shown: Size,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Takes {
    InGeneral,
    ToBeSampled,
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

pub struct Between {
    pub shown: vk::Image,
    pub depth: vk::Image,
    pub motion: vk::Image,
    pub output: vk::Image,
    pub rendered: Size,
    pub size: Size,
}

#[derive(Clone, Copy, Debug)]
pub struct Generated {
    pub upscaled: Upscaled,
    pub brightest: f32,
    pub forward: [f32; 3],
    pub up: [f32; 3],
    pub right: [f32; 3],
}
