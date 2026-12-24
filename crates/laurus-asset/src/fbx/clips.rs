use std::collections::{BTreeMap, BTreeSet};

use fbx_rs::{BakeOptions, BakedAnimation, BakedKey, Scene};
use glam::DQuat;
use laurus_core::span;

use super::{
    Hierarchy,
    morphs::{Morphed, shares_at},
};
use crate::{
    brought::told::Told,
    error::Result,
    gltf::document::{Animation, Channel, Interpolation, Sampler, Target, TargetExtensions},
};

const WEIGHS: &[u8] = b"DeformPercent";
const WHOLE: f64 = 100.0;
const AFTER_THE_OBJECT: char = '|';
const THE_ONLY_LAYER: &str = "BaseLayer";
const AS_AT_REST_WITHIN: f64 = 1e-7;
const MOST_PROPERTIES_TOLD: usize = 8;

pub struct Clips<'a> {
    pub scene: &'a Scene,
    pub hierarchy: &'a Hierarchy,
    pub morphed: &'a [Morphed],
    pub model: &'a str,
}

struct Range {
    from: f64,
    lasts: f64,
}

struct Keyed<const N: usize> {
    seconds: Vec<f32>,
    keys: Vec<[f32; N]>,
}

struct Laying<'a> {
    told: &'a mut Told,
    animation: Animation,
    lasts_so_far: f32,
}

fn between<const N: usize>(one: &BakedKey<N>, other: &BakedKey<N>, at: f64) -> [f64; N] {
    let span = other.time - one.time;
    let share = if span > 0.0 {
        ((at - one.time) / span).clamp(0.0, 1.0)
    } else {
        0.0
    };

    std::array::from_fn(|part| one.value[part] + (other.value[part] - one.value[part]) * share)
}

fn value_at<const N: usize>(keys: &[BakedKey<N>], at: f64) -> Option<[f64; N]> {
    let after = keys.partition_point(|key| key.time <= at);

    match (
        after.checked_sub(1).and_then(|before| keys.get(before)),
        keys.get(after),
    ) {
        (Some(before), Some(after)) => Some(between(before, after, at)),
        (Some(only), None) | (None, Some(only)) => Some(only.value),
        (None, None) => None,
    }
}

impl Range {
    fn of(baked: &BakedAnimation) -> Self {
        if baked.playback_duration > 0.0 {
            Self {
                from: baked.playback_time_begin,
                lasts: baked.playback_duration,
            }
        } else {
            Self {
                from: baked.key_time_min,
                lasts: (baked.key_time_max - baked.key_time_min).max(0.0),
            }
        }
    }

    const fn ends(&self) -> f64 {
        self.from + self.lasts
    }

    fn cut<const N: usize>(&self, keys: &[BakedKey<N>]) -> Keyed<N> {
        let mut keyed = Keyed {
            seconds: Vec::new(),
            keys: Vec::new(),
        };

        let mut takes = |at: f64, value: [f64; N]| {
            let second = (at - self.from) as f32;

            if keyed.seconds.last().is_none_or(|last| second > *last) {
                keyed.seconds.push(second);
                keyed.keys.push(value.map(|part| part as f32));
            }
        };

        for at in [self.from, self.ends()] {
            if at > self.from {
                for key in keys
                    .iter()
                    .filter(|key| key.time > self.from && key.time < self.ends())
                {
                    takes(key.time, key.value);
                }
            }

            if let Some(value) = value_at(keys, at) {
                takes(at, value);
            }
        }

        keyed
    }
}

impl<const N: usize> Keyed<N> {
    fn is_always_nearly(&self, value: [f64; N]) -> bool {
        self.keys.iter().all(|key| {
            key.iter()
                .zip(value)
                .all(|(one, other)| (f64::from(*one) - other).abs() < AS_AT_REST_WITHIN)
        })
    }

    fn once_where_nothing_changes(mut self) -> Self {
        if let Some(first) = self.keys.first().copied()
            && self.keys.iter().all(|key| *key == first)
        {
            self.seconds.truncate(1);
            self.keys.truncate(1);
        }

        self
    }
}

impl Laying<'_> {
    fn sampler(&mut self, seconds: &[f32], output: usize) -> usize {
        let times: Vec<[f32; 1]> = seconds.iter().map(|second| [*second]).collect();

        self.lasts_so_far = seconds
            .last()
            .copied()
            .unwrap_or(0.0)
            .max(self.lasts_so_far);
        self.animation.samplers.push(Sampler {
            input: self.told.floats(&times),
            output,
            interpolation: Interpolation::Linear,
        });

        self.animation.samplers.len() - 1
    }

    fn channel(&mut self, node: usize, path: &str, sampler: usize) {
        self.animation.channels.push(Channel {
            sampler,
            target: Target {
                node: Some(node),
                path: path.to_owned(),
                extensions: TargetExtensions::default(),
            },
        });
    }

    fn track<const N: usize>(
        &mut self,
        node: usize,
        path: &str,
        keyed: Keyed<N>,
        at_rest: [f64; N],
    ) {
        if keyed.keys.is_empty() || keyed.is_always_nearly(at_rest) {
            return;
        }

        let keyed = keyed.once_where_nothing_changes();
        let output = self.told.floats(&keyed.keys);

        let sampler = self.sampler(&keyed.seconds, output);

        self.channel(node, path, sampler);
    }

    fn lasts(&mut self, seconds: f64, scene: &Scene, hierarchy: &Hierarchy) {
        let seconds = seconds as f32;
        let Some(node) = scene.nodes().get(hierarchy.first) else {
            return;
        };

        if self.lasts_so_far >= seconds {
            return;
        }

        let is_moved = self
            .animation
            .channels
            .iter()
            .any(|channel| channel.target.node == Some(0) && channel.target.path == "scale");

        if is_moved {
            return;
        }

        let scale = node.local_transform().scale.map(|part| part as f32);
        let output = self.told.floats(&[scale; 2]);
        let sampler = self.sampler(&[0.0, seconds], output);

        self.channel(0, "scale", sampler);
    }
}

fn short_name(name: &str) -> &str {
    let name = name
        .strip_suffix(THE_ONLY_LAYER)
        .and_then(|name| name.strip_suffix(AFTER_THE_OBJECT))
        .unwrap_or(name);

    name.rsplit(AFTER_THE_OBJECT)
        .find(|part| !part.is_empty())
        .unwrap_or(name)
}

impl Clips<'_> {
    fn names(&self) -> Vec<String> {
        let whole: Vec<&str> = self
            .scene
            .animation_stacks()
            .iter()
            .map(|stack| stack.name.as_str())
            .collect();
        let mut taken: BTreeMap<&str, usize> = BTreeMap::new();

        for name in &whole {
            *taken.entry(short_name(name)).or_default() += 1;
        }

        whole
            .iter()
            .map(|name| {
                let short = short_name(name);

                if taken[short] == 1 { short } else { name }.to_owned()
            })
            .collect()
    }

    fn weigh(&self, baked: &BakedAnimation, range: &Range, laying: &mut Laying<'_>) {
        let channels = self.scene.blend_channels();
        let keys_of = |channel: usize| {
            let id = channels[channel].source_id?;

            baked
                .properties
                .iter()
                .find(|property| property.source_id == id && property.name == WEIGHS)
                .map(|property| &property.keys[..])
        };

        for Morphed { node, steps } in self.morphed {
            let keyed: BTreeMap<usize, Keyed<3>> = steps
                .iter()
                .filter(|step| step.step == 0)
                .filter_map(|step| {
                    let targets = steps_of(self.scene, step.channel);
                    let keys = with_the_steps_met(keys_of(step.channel)?, &targets);

                    Some((step.channel, range.cut(&keys)))
                })
                .collect();

            if keyed.is_empty() {
                continue;
            }

            let mut seconds: Vec<f32> = keyed
                .values()
                .flat_map(|keyed| keyed.seconds.iter().copied())
                .collect();

            seconds.sort_by(f32::total_cmp);
            seconds.dedup();

            let shares: BTreeMap<usize, Vec<Vec<f64>>> = steps
                .iter()
                .filter(|step| step.step == 0)
                .map(|step| {
                    let targets = steps_of(self.scene, step.channel);
                    let at_rest = channels[step.channel].weight;

                    let shares = seconds
                        .iter()
                        .map(|second| {
                            let weight = keyed
                                .get(&step.channel)
                                .map_or(at_rest, |keyed| keyed.weight_at(*second));

                            shares_at(&targets, weight)
                        })
                        .collect();

                    (step.channel, shares)
                })
                .collect();
            let weights: Vec<[f32; 1]> = (0..seconds.len())
                .flat_map(|at| steps.iter().map(move |step| (at, step.channel, step.step)))
                .map(|(at, channel, step)| [shares[&channel][at][step] as f32])
                .collect();

            let output = laying.told.floats(&weights);
            let sampler = laying.sampler(&seconds, output);

            laying.channel(*node, "weights", sampler);
        }
    }

    fn left_out(&self, baked: &BakedAnimation) -> BTreeSet<String> {
        baked
            .properties
            .iter()
            .filter(|property| !property.constant_value && property.name != WEIGHS)
            .map(|property| String::from_utf8_lossy(&property.name).into_owned())
            .take(MOST_PROPERTIES_TOLD)
            .collect()
    }

    pub fn told(&self, told: &mut Told) -> Result<()> {
        let _bakes = span("bake the clips of an FBX");

        let nodes = self.scene.nodes();

        for (stack, name) in self.names().into_iter().enumerate() {
            let baked = match self
                .scene
                .bake_animation(Some(stack), &BakeOptions::default())
            {
                Ok(baked) => baked,

                Err(error) => {
                    tracing::warn!(
                        error = &error as &dyn std::error::Error,
                        model = self.model,
                        clip = name,
                        "a clip is left out"
                    );

                    continue;
                }
            };
            let left_out = self.left_out(&baked);

            if !left_out.is_empty() {
                tracing::warn!(
                    model = self.model,
                    clip = name,
                    ?left_out,
                    "a clip moves what is not moved here"
                );
            }

            let range = Range::of(&baked);
            let mut laying = Laying {
                told,
                animation: Animation {
                    name: (!name.is_empty()).then_some(name),
                    channels: Vec::new(),
                    samplers: Vec::new(),
                },
                lasts_so_far: 0.0,
            };

            for moved in &baked.nodes {
                if moved.node < self.hierarchy.first {
                    continue;
                }

                let number = self.hierarchy.number(moved.node);
                let at_rest = nodes[moved.node].local_transform();
                let turned = DQuat::from_array(at_rest.rotation).normalize().to_array();

                laying.track(
                    number,
                    "translation",
                    range.cut(&moved.translation_keys),
                    at_rest.translation,
                );
                laying.track(number, "rotation", range.cut(&moved.rotation_keys), turned);
                laying.track(number, "scale", range.cut(&moved.scale_keys), at_rest.scale);
            }

            self.weigh(&baked, &range, &mut laying);
            laying.lasts(range.lasts, self.scene, self.hierarchy);

            let animation = laying.animation;

            told.document.animations.push(animation);
        }

        Ok(())
    }
}

impl Keyed<3> {
    fn weight_at(&self, second: f32) -> f64 {
        let after = self.seconds.partition_point(|held| *held <= second);
        let value = |at: usize| f64::from(self.keys[at][0]) / WHOLE;

        if after == 0 {
            return value(0);
        }

        if after == self.seconds.len() {
            return value(after - 1);
        }

        let [from, to] = [after - 1, after].map(|at| f64::from(self.seconds[at]));

        let share = (f64::from(second) - from) / (to - from);

        value(after - 1) + (value(after) - value(after - 1)) * share
    }
}

fn steps_of(scene: &Scene, channel: usize) -> Vec<f64> {
    scene.blend_channels()[channel]
        .keyframes
        .iter()
        .map(|keyframe| keyframe.target_weight)
        .collect()
}

fn with_the_steps_met(keys: &[BakedKey<3>], steps: &[f64]) -> Vec<BakedKey<3>> {
    let mut whole: Vec<BakedKey<3>> = Vec::with_capacity(keys.len());

    for key in keys {
        if let Some(before) = whole.last().copied() {
            let [from, to] = [before.value[0], key.value[0]];

            let mut met: Vec<f64> = steps
                .iter()
                .chain(&[0.0])
                .map(|step| (step * WHOLE - from) / (to - from))
                .filter(|share| *share > 0.0 && *share < 1.0)
                .collect();

            met.sort_by(f64::total_cmp);
            whole.extend(met.into_iter().map(|share| {
                let mut met = before;

                met.time += (key.time - before.time) * share;
                met.value = [from + (to - from) * share; 3];

                met
            }));
        }

        whole.push(*key);
    }

    whole
}
