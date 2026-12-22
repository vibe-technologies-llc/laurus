#[cfg(test)]
mod tests;

use std::time::Duration;

use laurus_platform::Size;
use laurus_render::{Crowd, Effort, EyeId, Glance, Reveal, Scene, Shot, View};

use crate::terrains::Sight;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beside {
    pub eye: EyeId,
    pub view: View,
    pub size: Size,
    pub effort: Effort,
    pub reveals: Option<Reveal>,
    pub one_frame_in: u32,
    pub rests_after: Option<u32>,
}

pub struct Onlooker {
    pub looks: Beside,
    pub crowds: Vec<Crowd>,
}

pub fn angle_of_a_pixel(view: &View, size: Size) -> f32 {
    view.drawn().vertical_field / size.height.max(1) as f32
}

impl Beside {
    pub fn sight(&self) -> Sight {
        Sight {
            at: self.view.position,
            angle_of_a_pixel: angle_of_a_pixel(&self.view, self.size),
        }
    }
}

impl Onlooker {
    pub fn glance<'a>(&'a self, scene: Scene<'a>, since_the_last: Duration) -> Glance<'a> {
        let Beside {
            eye,
            view,
            size,
            effort,
            reveals,
            one_frame_in,
            rests_after,
        } = self.looks;

        Glance {
            eye,
            shot: Shot {
                scene: Scene {
                    crowds: &self.crowds,
                    ..scene
                },
                view,
                effort,
                size,
                since_the_last,
                reveals,
            },
            one_frame_in,
            rests_after,
        }
    }
}
