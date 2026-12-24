#[cfg(test)]
mod tests;

use std::{collections::BTreeMap, mem, time::Duration};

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

#[derive(Default)]
pub struct Sizes(BTreeMap<EyeId, Sized>);

#[derive(Clone, Copy)]
struct Sized {
    asked: Size,
    drawn: Size,
}

impl Sizes {
    pub fn once_they_stay(&mut self, asked: impl IntoIterator<Item = (EyeId, Size)>) {
        let before = mem::take(&mut self.0);

        self.0.extend(asked.into_iter().map(|(eye, asked)| {
            let drawn = match before.get(&eye) {
                Some(sized) if sized.asked != asked => sized.drawn,
                _ => asked,
            };

            (eye, Sized { asked, drawn })
        }));
    }

    pub fn of(&self, eye: EyeId) -> Option<Size> {
        self.0.get(&eye).map(|sized| sized.drawn)
    }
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
            world: None,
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
