use std::sync::Arc;

use fbx_rs::{BlendShape, Mesh, Scene};
use glam::Vec3;
use rayon::prelude::*;

use super::shape::places_of;
use crate::brought::{polygon::facing, smoothed::angle_at, welded::Welded};

struct Step<'a> {
    name: String,
    at_rest: f32,
    shape: &'a BlendShape,
}

#[derive(Clone, Copy, Debug)]
pub struct StepOf {
    pub channel: usize,
    pub step: usize,
}

pub struct Morphs<'a> {
    steps: Vec<Step<'a>>,
    pub of: Vec<StepOf>,
}

pub struct Morphed {
    pub node: usize,
    pub steps: Vec<StepOf>,
}

pub struct Shifted {
    pub places: Vec<Vec3>,
    turned: Vec<Vec3>,
    group_of: Arc<Vec<u32>>,
}

struct Turning<'a> {
    mesh: &'a Mesh,
    group_of: Arc<Vec<u32>>,
    groups: usize,
}

pub fn shares_at(steps: &[f64], weight: f64) -> Vec<f64> {
    let mut shares = vec![0.0; steps.len()];
    let below = steps.partition_point(|step| *step < 0.0);
    let [mut before, mut after] = [None; 2];

    if weight > 0.0 {
        for (at, step) in steps.iter().enumerate().skip(below) {
            before = after;
            after = Some(at);

            if *step > weight {
                break;
            }
        }
    } else {
        for at in (0..below).rev() {
            before = after;
            after = Some(at);

            if steps[at] < weight {
                break;
            }
        }
    }

    let [from, to] = [before, after].map(|at| at.map_or(0.0, |at: usize| steps[at]));

    if to != from {
        let share = (weight - from) / (to - from);

        if let Some(before) = before {
            shares[before] = 1.0 - share;
        }

        if let Some(after) = after {
            shares[after] = share;
        }
    }

    shares
}

impl<'a> Morphs<'a> {
    pub fn of(scene: &'a Scene, mesh: &Mesh) -> Self {
        let mut morphs = Self {
            steps: Vec::new(),
            of: Vec::new(),
        };
        let channels = mesh
            .blend_deformers()
            .iter()
            .filter_map(|deformer| scene.blend_deformers().get(*deformer))
            .flat_map(|deformer| deformer.channels.iter().copied());

        for number in channels {
            let Some(channel) = scene.blend_channels().get(number) else {
                continue;
            };
            let last = channel.keyframes.len().saturating_sub(1);

            for (step, keyframe) in channel.keyframes.iter().enumerate() {
                let Some(shape) = scene.blend_shapes().get(keyframe.shape) else {
                    continue;
                };

                morphs.steps.push(Step {
                    name: if step == last {
                        channel.name.clone()
                    } else {
                        format!("{} {:.0}", channel.name, keyframe.target_weight * 100.0)
                    },
                    at_rest: keyframe.effective_weight as f32,
                    shape,
                });
                morphs.of.push(StepOf {
                    channel: number,
                    step,
                });
            }
        }

        morphs
    }

    pub fn names(&self) -> Vec<&str> {
        self.steps.iter().map(|step| step.name.as_str()).collect()
    }

    pub fn at_rest(&self) -> Vec<f32> {
        self.steps.iter().map(|step| step.at_rest).collect()
    }

    pub fn shifted(&self, mesh: &Mesh, normals: &[[f32; 3]]) -> Vec<Shifted> {
        if self.steps.is_empty() {
            return Vec::new();
        }

        let places = places_of(mesh);
        let turning = Turning::of(mesh, normals);

        let before = turning.sums(&places);

        self.steps
            .par_iter()
            .map(|step| {
                let shifts = shifts_of(step.shape, places.len());
                let stood: Vec<Vec3> = places
                    .iter()
                    .zip(&shifts)
                    .map(|(place, shift)| *place + *shift)
                    .collect();

                Shifted {
                    turned: turning
                        .sums(&stood)
                        .into_iter()
                        .zip(&before)
                        .map(|(after, before)| after - *before)
                        .collect(),
                    group_of: Arc::clone(&turning.group_of),
                    places: shifts,
                }
            })
            .collect()
    }
}

fn shifts_of(shape: &BlendShape, places: usize) -> Vec<Vec3> {
    let mut shifts = vec![Vec3::ZERO; places];

    for (at, place) in shape.offset_vertices.iter().enumerate() {
        let share = shape.offset_weights.get(at).copied().unwrap_or(1.0);

        if let (Some(shift), Some(offset)) = (
            shifts.get_mut(*place as usize),
            shape.position_offsets.get(at),
        ) {
            *shift += Vec3::from(offset.map(|part| (part * share) as f32));
        }
    }

    shifts
}

impl<'a> Turning<'a> {
    fn of(mesh: &'a Mesh, normals: &[[f32; 3]]) -> Self {
        let places = mesh.positions().indices();
        let mut welded = Welded::over(places.iter().copied());

        let group_of: Vec<u32> = places
            .iter()
            .zip(normals)
            .map(|(place, normal)| welded.corner(*place, (*place, *normal)))
            .collect();

        Self {
            mesh,
            group_of: Arc::new(group_of),
            groups: welded.corners.len(),
        }
    }

    fn sums(&self, places: &[Vec3]) -> Vec<Vec3> {
        let of_the_corners = self.mesh.positions().indices();
        let mut sums = vec![Vec3::ZERO; self.groups];
        let mut around: Vec<Vec3> = Vec::new();

        for face in self.mesh.faces() {
            let corners = face.begin as usize..(face.begin + face.count) as usize;

            around.clear();
            around.extend(
                of_the_corners[corners.clone()]
                    .iter()
                    .map(|place| places[*place as usize]),
            );

            let count = around.len();
            let faces = facing(&around).normalize_or_zero();

            for (at, corner) in corners.enumerate() {
                let angle = angle_at(
                    around[(at + count - 1) % count],
                    around[at],
                    around[(at + 1) % count],
                );

                sums[self.group_of[corner] as usize] += faces * angle;
            }
        }

        for sum in &mut sums {
            *sum = sum.normalize_or_zero();
        }

        sums
    }
}

impl Shifted {
    pub fn normal(&self, corner: u32) -> [f32; 3] {
        self.turned[self.group_of[corner as usize] as usize].to_array()
    }
}

#[cfg(test)]
mod tests {
    use super::shares_at;

    #[test]
    fn a_weight_between_two_steps_is_shared_by_them_and_one_beyond_the_last_goes_on() {
        let steps = [0.5, 1.0];

        assert_eq!(shares_at(&steps, 0.0), [0.0, 0.0]);
        assert_eq!(shares_at(&steps, 0.25), [0.5, 0.0]);
        assert_eq!(shares_at(&steps, 0.5), [1.0, 0.0]);
        assert_eq!(shares_at(&steps, 0.75), [0.5, 0.5]);
        assert_eq!(shares_at(&steps, 1.0), [0.0, 1.0]);
        assert_eq!(shares_at(&steps, 1.5), [-1.0, 2.0]);
        assert_eq!(shares_at(&[-1.0, 1.0], -0.5), [0.5, 0.0]);
        assert_eq!(shares_at(&[1.0], -0.5), [0.0]);
    }
}
