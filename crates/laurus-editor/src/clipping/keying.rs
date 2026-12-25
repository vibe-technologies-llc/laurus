use std::{collections::BTreeSet, mem, sync::Arc};

use laurus_asset::{Clip, Rig, Stance};
use laurus_runtime::{
    ClipsOfAModel, in_degrees, key_for_a_stance, stance_by_a_key, turned_by_degrees,
};
use laurus_scene::{
    Began, Channel, Key, Keyed, KeyedJoint, Keys, LONGEST_CLIP, MOST_JOINTS_KEYED,
    MOST_MARKS_OF_A_CLIP, MOST_OF_A_WEIGHT, MadeClip, MarkOfAClip, Onward, Swapped, TakenFrom,
};

use super::{
    Kept, Whose, in_seconds,
    swapping::{piece_keyed, puts_a_swap},
    thousandths,
};
use crate::bending;

const WRITTEN_A_DEGREE: f64 = 1e2;
const HALF_A_THOUSANDTH: f64 = 0.0005;
const WRITTEN_A_METRE: f64 = 1e4;
const WRITTEN_A_WEIGHT: f64 = 1e3;

pub struct Beneath {
    pub(super) rig: Arc<Rig>,
    pub(super) clip: Clip,
}

fn tidied(channel: Channel, value: [f64; 3]) -> [f64; 3] {
    let written = match channel {
        Channel::Turn => WRITTEN_A_DEGREE,
        Channel::Place | Channel::Size => WRITTEN_A_METRE,
    };

    value.map(|part| (part * written).round() / written + 0.0)
}

const fn three(keyed: &Keyed) -> [f64; 3] {
    match keyed {
        Keyed::Three(three) => *three,
        Keyed::Number(number) => [*number; 3],
        Keyed::Flag(_) | Keyed::Text(_) => [0.0; 3],
    }
}

impl Beneath {
    pub fn of(clips: &ClipsOfAModel, made: &MadeClip) -> Option<Self> {
        Some(Self {
            rig: Arc::clone(clips.as_it_came()),
            clip: clips.beneath_the_keys_of(made)?,
        })
    }

    pub fn stance(&self, joint: &str, at: f64) -> Option<Stance> {
        let joint = self.rig.joint_named(joint)?;

        self.rig
            .stances_in(&self.clip, at as f32)
            .get(joint)
            .copied()
    }

    pub fn weight(&self, shape: &str, at: f64) -> Option<f64> {
        let morph = self.rig.morph_named(shape)?;

        self.rig
            .weights_in(&self.clip, at as f32)
            .get(morph)
            .map(|weight| f64::from(*weight))
    }
}

pub fn key_at(keys: &Keys, at: u32) -> Option<usize> {
    keys.iter().position(|key| thousandths(key.at) == at)
}

fn is_of(whose: &Whose, joint: &str) -> bool {
    match whose {
        Whose::All => true,
        Whose::Joint(named) => named == joint,
        Whose::Piece(_) | Whose::Shape(_) => false,
    }
}

fn is_of_a_piece(whose: &Whose, piece: &str) -> bool {
    match whose {
        Whose::All => true,
        Whose::Joint(_) | Whose::Shape(_) => false,
        Whose::Piece(named) => named == piece,
    }
}

fn is_of_a_shape(whose: &Whose, shape: &str) -> bool {
    match whose {
        Whose::All => true,
        Whose::Joint(_) | Whose::Piece(_) => false,
        Whose::Shape(named) => named == shape,
    }
}

fn keys_of<'a>(clip: &'a MadeClip, whose: &'a Whose) -> impl Iterator<Item = &'a Keys> {
    let of_joints = clip
        .joints
        .iter()
        .filter(|(joint, _)| is_of(whose, joint))
        .flat_map(|(_, keyed)| Channel::ALL.map(|channel| keyed.keys(channel)));
    let of_pieces = clip
        .pieces
        .iter()
        .filter(|(piece, _)| is_of_a_piece(whose, piece))
        .flat_map(|(_, keyed)| Swapped::ALL.map(|swapped| keyed.keys(swapped)));

    let of_shapes = clip
        .shapes
        .iter()
        .filter(|(shape, _)| is_of_a_shape(whose, shape))
        .map(|(_, keys)| keys);

    of_joints.chain(of_pieces).chain(of_shapes)
}

fn with_eased_keys(clip: &mut MadeClip, whose: &Whose, mut does: impl FnMut(&mut Keys)) {
    for (_, keyed) in clip
        .joints
        .iter_mut()
        .filter(|(joint, _)| is_of(whose, joint))
    {
        for channel in Channel::ALL {
            does(keyed.keys_mut(channel));
        }
    }

    for (_, keys) in clip
        .shapes
        .iter_mut()
        .filter(|(shape, _)| is_of_a_shape(whose, shape))
    {
        does(keys);
    }
}

fn with_keys(clip: &mut MadeClip, whose: &Whose, mut does: impl FnMut(&mut Keys)) {
    with_eased_keys(clip, whose, &mut does);

    for (_, keyed) in clip
        .pieces
        .iter_mut()
        .filter(|(piece, _)| is_of_a_piece(whose, piece))
    {
        for swapped in Swapped::ALL {
            does(keyed.keys_mut(swapped));
        }
    }
}

pub fn moments_of(clip: &MadeClip, whose: &Whose) -> Vec<f64> {
    let moments: BTreeSet<u32> = keys_of(clip, whose)
        .flat_map(Keys::iter)
        .map(|key| thousandths(key.at))
        .collect();

    moments.into_iter().map(in_seconds).collect()
}

pub fn moment_of(clip: &MadeClip, whose: &Whose, at: u32) -> Option<Onward> {
    keys_of(clip, whose)
        .find_map(|keys| key_at(keys, at).and_then(|key| keys.get(key)))
        .map(|key| key.goes)
}

fn lets_go_of_what_has_no_keys(clip: &mut MadeClip) {
    clip.joints.retain(|_, keyed| !keyed.has_no_keys());
    clip.pieces.retain(|_, keyed| !keyed.has_no_keys());
    clip.shapes.retain(|_, keys| keys.count() > 0);
}

pub fn moves_to(seconds: f64) -> f64 {
    in_seconds(thousandths(seconds.clamp(0.0, LONGEST_CLIP)))
}

pub fn moves_keys(clip: &mut MadeClip, whose: &Whose, at: u32, to: f64) {
    let to = moves_to(to);

    if thousandths(to) == at {
        return;
    }

    with_keys(clip, whose, |keys| {
        let Some(moved) = key_at(keys, at).and_then(|key| keys.take(key)) else {
            return;
        };

        if let Some(there) = key_at(keys, thousandths(to)) {
            keys.take(there);
        }

        keys.put(Key { at: to, ..moved });
    });
}

pub fn eases_keys(clip: &mut MadeClip, whose: &Whose, at: u32, goes: Onward) {
    with_eased_keys(clip, whose, |keys| {
        if let Some(held) = key_at(keys, at).and_then(|key| keys.get(key)).cloned() {
            keys.put(Key { goes, ..held });
        }
    });
}

pub fn smooths_keys(clip: &mut MadeClip, whose: &Whose, at: u32) {
    for (_, keyed) in clip
        .joints
        .iter_mut()
        .filter(|(joint, _)| is_of(whose, joint))
    {
        for channel in Channel::ALL {
            smooths_one(keyed.keys_mut(channel), at, channel == Channel::Turn);
        }
    }

    for (_, keys) in clip
        .shapes
        .iter_mut()
        .filter(|(shape, _)| is_of_a_shape(whose, shape))
    {
        smooths_one(keys, at, false);
    }
}

fn smooths_one(keys: &mut Keys, at: u32, turns: bool) {
    if let Some(smooth) = key_at(keys, at).and_then(|key| bending::smoothed(keys, key, turns)) {
        *keys = smooth;
    }
}

pub fn writes_a_channel(clip: &mut MadeClip, whose: &Whose, channel: Option<Channel>, keys: Keys) {
    match (whose, channel) {
        (Whose::Joint(joint), Some(channel)) => {
            if let Some(keyed) = clip.joints.get_mut(joint) {
                *keyed.keys_mut(channel) = keys;
            }
        }

        (Whose::Shape(shape), _) => {
            if let Some(held) = clip.shapes.get_mut(shape) {
                *held = keys;
            }
        }

        _ => {}
    }
}

pub fn keys_shown<'a>(clip: &'a MadeClip, whose: &Whose, channel: Channel) -> Option<&'a Keys> {
    match whose {
        Whose::Joint(joint) => clip.joints.get(joint).map(|keyed| keyed.keys(channel)),
        Whose::Shape(shape) => clip.shapes.get(shape),
        Whose::All | Whose::Piece(_) => None,
    }
}

pub fn keeps_the_other_channels(
    clip: &mut MadeClip,
    (joint, channel): (&str, Channel),
    changes: impl FnOnce(&mut MadeClip),
) {
    let kept = clip.joints.get(joint).cloned();

    changes(clip);

    let Some(mut kept) = kept else {
        return;
    };

    *kept.keys_mut(channel) = clip
        .joints
        .remove(joint)
        .map(|mut changed| mem::take(changed.keys_mut(channel)))
        .unwrap_or_default();

    clip.joints.insert(joint.to_owned(), kept);
    lets_go_of_what_has_no_keys(clip);
}

pub fn removes_keys(clip: &mut MadeClip, whose: &Whose, at: u32) {
    with_keys(clip, whose, |keys| {
        if let Some(key) = key_at(keys, at) {
            keys.take(key);
        }
    });
    lets_go_of_what_has_no_keys(clip);
}

fn puts(keys: &mut Keys, at: f64, is: Keyed, goes: Option<Onward>) {
    let at = moves_to(at);

    match key_at(keys, thousandths(at)).and_then(|key| keys.take(key)) {
        Some(there) => {
            let goes = goes.unwrap_or(there.goes);

            keys.put(Key { at, is, goes });
        }

        None => {
            keys.cut_in(at, is, goes);
        }
    }
}

const fn is_added_when_new(clip: &MadeClip) -> bool {
    matches!(clip.origin, Began::Clip(_))
}

fn joint_keyed<'a>(clip: &'a mut MadeClip, joint: &str, adds: bool) -> Option<&'a mut KeyedJoint> {
    if !clip.joints.contains_key(joint) && clip.joints.len() >= MOST_JOINTS_KEYED {
        return None;
    }

    Some(
        clip.joints
            .entry(joint.to_owned())
            .or_insert_with(|| KeyedJoint {
                adds,
                ..KeyedJoint::default()
            }),
    )
}

pub fn sets_a_key(
    clip: &mut MadeClip,
    (joint, channel): (&str, Channel),
    at: f64,
    value: [f64; 3],
) {
    let adds = is_added_when_new(clip);
    let value = tidied(channel, value);

    if channel.may_be(value)
        && let Some(keyed) = joint_keyed(clip, joint, adds)
    {
        puts(keyed.keys_mut(channel), at, Keyed::Three(value), None);
    }
}

fn shape_keyed<'a>(clip: &'a mut MadeClip, shape: &str) -> Option<&'a mut Keys> {
    if !clip.shapes.contains_key(shape) && clip.shapes.len() >= MOST_JOINTS_KEYED {
        return None;
    }

    Some(clip.shapes.entry(shape.to_owned()).or_default())
}

fn tidied_weight(weight: f64) -> f64 {
    let within = weight.clamp(-MOST_OF_A_WEIGHT, MOST_OF_A_WEIGHT);

    (within * WRITTEN_A_WEIGHT).round() / WRITTEN_A_WEIGHT + 0.0
}

pub fn sets_a_weight(clip: &mut MadeClip, shape: &str, at: f64, weight: f64) {
    if weight.is_finite()
        && let Some(keys) = shape_keyed(clip, shape)
    {
        puts(keys, at, Keyed::Number(tidied_weight(weight)), None);
    }
}

pub fn weight_shown(clip: &MadeClip, shape: &str, at: f64, beneath: Option<f64>) -> f64 {
    let is_keyed = clip.shapes.get(shape).and_then(|keys| {
        let first = keys.get(0)?;

        match keys.at(at).unwrap_or_else(|| first.is.clone()) {
            Keyed::Number(weight) => Some(weight),
            Keyed::Flag(_) | Keyed::Three(_) | Keyed::Text(_) => None,
        }
    });

    tidied_weight(is_keyed.or(beneath).unwrap_or(0.0))
}

pub fn keys_a_stance(clip: &mut MadeClip, kept: &Kept, at: f64, beneath: &Beneath) {
    let (joint, channel) = (kept.joint.as_str(), kept.channel);
    let adds = clip
        .joints
        .get(joint)
        .map_or(is_added_when_new(clip), |keyed| keyed.adds);

    if let Some(beneath) = beneath.stance(joint, at) {
        let value = key_for_a_stance(channel, kept.stance, (beneath, adds));

        sets_a_key(clip, (joint, channel), at, value);
    }
}

fn between(channel: Channel, [from, to]: [[f64; 3]; 2], share: f64) -> [f64; 3] {
    match channel {
        Channel::Turn if share != 0.0 => {
            let [from, to] = [from, to].map(turned_by_degrees);

            in_degrees(from.slerp(to, share as f32))
        }

        Channel::Turn => from,

        Channel::Place | Channel::Size => {
            channel.held([0, 1, 2].map(|axis| from[axis] + (to[axis] - from[axis]) * share))
        }
    }
}

pub fn value_keyed(keys: &Keys, channel: Channel, at: f64) -> Option<[f64; 3]> {
    let first = keys.get(0)?;

    if at < first.at {
        return Some(three(&first.is));
    }

    let (from, to, share) = keys.between(at)?;

    Some(between(channel, [three(&from), three(&to)], share))
}

pub fn value_shown(
    clip: &MadeClip,
    (joint, channel): (&str, Channel),
    at: f64,
    beneath: Option<Stance>,
) -> [f64; 3] {
    let keyed = clip.joints.get(joint);
    let adds = keyed.map_or(is_added_when_new(clip), |keyed| keyed.adds);
    let is_keyed = keyed.and_then(|keyed| value_keyed(keyed.keys(channel), channel, at));

    let shown = is_keyed.unwrap_or_else(|| match beneath {
        Some(beneath) if !adds => key_for_a_stance(channel, beneath, (beneath, false)),
        _ => channel.as_it_was(),
    });

    tidied(channel, shown)
}

pub fn stands_kept(clip: &mut MadeClip, joints: &[String], at: f64, beneath: Option<&Beneath>) {
    for joint in joints {
        let stance = beneath.and_then(|beneath| beneath.stance(joint, at));

        let keyed: Vec<Channel> = Channel::ALL
            .into_iter()
            .filter(|channel| {
                clip.joints
                    .get(joint)
                    .is_some_and(|keyed| keyed.keys(*channel).count() > 0)
            })
            .collect();
        let channels = if keyed.is_empty() {
            vec![Channel::Turn]
        } else {
            keyed
        };

        for channel in channels {
            let value = value_shown(clip, (joint, channel), at, stance);

            sets_a_key(clip, (joint, channel), at, value);
        }
    }
}

fn said_otherwise(
    channel: Channel,
    value: [f64; 3],
    stance: Option<Stance>,
    [were_added, are_added]: [bool; 2],
) -> [f64; 3] {
    let Some(beneath) = stance.filter(|_| were_added != are_added) else {
        return value;
    };
    let stood = stance_by_a_key(channel, value, (beneath, were_added));

    let said = tidied(
        channel,
        key_for_a_stance(channel, stood, (beneath, are_added)),
    );

    if channel.may_be(said) { said } else { value }
}

pub fn is_added_or_not(clip: &mut MadeClip, joint: &str, adds: bool, beneath: Option<&Beneath>) {
    let Some(keyed) = clip.joints.get_mut(joint) else {
        return;
    };
    let were_added = mem::replace(&mut keyed.adds, adds);

    for channel in Channel::ALL {
        let mut said = Keys::default();

        for key in keyed.keys(channel).iter() {
            let stance = beneath.and_then(|beneath| beneath.stance(joint, key.at));

            said.put(Key {
                is: Keyed::Three(said_otherwise(
                    channel,
                    three(&key.is),
                    stance,
                    [were_added, adds],
                )),
                ..key.clone()
            });
        }

        *keyed.keys_mut(channel) = said;
    }
}

pub fn copied_from(clip: &MadeClip, whose: &Whose, at: u32) -> Option<MadeClip> {
    let mut copied = MadeClip::from_nothing(1.0);

    for (joint, keyed) in clip.joints.iter().filter(|(joint, _)| is_of(whose, joint)) {
        for channel in Channel::ALL {
            let keys = keyed.keys(channel);

            if let Some(key) = key_at(keys, at).and_then(|key| keys.get(key))
                && let Some(into) = joint_keyed(&mut copied, joint, keyed.adds)
            {
                into.keys_mut(channel).put(Key {
                    at: 0.0,
                    ..key.clone()
                });
            }
        }
    }

    for (piece, keyed) in clip
        .pieces
        .iter()
        .filter(|(piece, _)| is_of_a_piece(whose, piece))
    {
        for swapped in Swapped::ALL {
            let keys = keyed.keys(swapped);

            if let Some(key) = key_at(keys, at).and_then(|key| keys.get(key))
                && let Some(into) = piece_keyed(&mut copied, piece)
            {
                puts_a_swap(into.keys_mut(swapped), 0.0, key.is.clone());
            }
        }
    }

    for (shape, keys) in clip
        .shapes
        .iter()
        .filter(|(shape, _)| is_of_a_shape(whose, shape))
    {
        if let Some(key) = key_at(keys, at).and_then(|key| keys.get(key))
            && let Some(into) = shape_keyed(&mut copied, shape)
        {
            into.put(Key {
                at: 0.0,
                ..key.clone()
            });
        }
    }

    let is_empty = copied.joints.is_empty() && copied.pieces.is_empty() && copied.shapes.is_empty();

    (!is_empty).then_some(copied)
}

pub fn pastes_keys(clip: &mut MadeClip, copied: &MadeClip, at: f64, beneath: Option<&Beneath>) {
    for (joint, keyed) in &copied.joints {
        let Some(into) = joint_keyed(clip, joint, keyed.adds) else {
            break;
        };

        for channel in Channel::ALL {
            for key in keyed.keys(channel).iter() {
                let to = moves_to(at + key.at);
                let stance = beneath.and_then(|beneath| beneath.stance(joint, to));
                let value =
                    said_otherwise(channel, three(&key.is), stance, [keyed.adds, into.adds]);

                puts(
                    into.keys_mut(channel),
                    to,
                    Keyed::Three(value),
                    Some(key.goes),
                );
            }
        }
    }

    for (shape, keys) in &copied.shapes {
        let Some(into) = shape_keyed(clip, shape) else {
            break;
        };

        for key in keys.iter() {
            puts(into, at + key.at, key.is.clone(), Some(key.goes));
        }
    }

    for (piece, keyed) in &copied.pieces {
        let Some(into) = piece_keyed(clip, piece) else {
            return;
        };

        for swapped in Swapped::ALL {
            for key in keyed.keys(swapped).iter() {
                puts_a_swap(into.keys_mut(swapped), at + key.at, key.is.clone());
            }
        }
    }
}

fn splits_a_bend(keys: &mut Keys, at: f64, value: impl FnOnce(Keyed, Keyed, f64) -> Keyed) {
    let after = keys.iter().take_while(|key| key.at < at).count();
    let is_cut_through = after
        .checked_sub(1)
        .and_then(|before| keys.get(before))
        .is_some_and(|before| matches!(before.goes, Onward::Bends(_)))
        && keys.get(after).is_some_and(|next| next.at > at);

    if is_cut_through && let Some((from, to, share)) = keys.between(at) {
        keys.cut_in(at, value(from, to, share), None);
    }
}

fn splits_what_is_cut(clip: &mut MadeClip, at: f64) {
    for keyed in clip.joints.values_mut() {
        for channel in Channel::ALL {
            splits_a_bend(keyed.keys_mut(channel), at, |from, to, share| {
                let value = between(channel, [three(&from), three(&to)], share);

                Keyed::Three(tidied(channel, value))
            });
        }
    }

    for keys in clip.shapes.values_mut() {
        splits_a_bend(keys, at, |from, to, share| {
            let [from, to] = [from, to].map(|is| three(&is)[0]);

            Keyed::Number(tidied_weight(from + (to - from) * share))
        });
    }
}

pub fn takes_otherwise(clip: &mut MadeClip, with: impl FnOnce(&mut TakenFrom)) {
    let Began::Clip(taken) = &mut clip.origin else {
        return;
    };
    let before = taken.clone();

    with(taken);

    let (begins, pace) = (taken.begins, taken.pace);

    let is_as_long =
        begins.total_cmp(&before.begins).is_eq() && pace.total_cmp(&before.pace).is_eq();

    if is_as_long {
        return;
    }

    let moved = |at: f64| (at * before.pace + before.begins - begins) / pace;
    let cut_at = (begins - before.begins) / before.pace;

    if cut_at > 0.0 {
        splits_what_is_cut(clip, cut_at);
    }

    with_keys(clip, &Whose::All, |keys| {
        let mut later = Keys::default();

        for key in keys.iter() {
            let to = moved(key.at);

            if (-HALF_A_THOUSANDTH..=LONGEST_CLIP).contains(&to) {
                later.put(Key {
                    at: moves_to(to),
                    ..key.clone()
                });
            }
        }

        *keys = later;
    });

    lets_go_of_what_has_no_keys(clip);
    clip.marks = mem::take(&mut clip.marks)
        .into_iter()
        .filter_map(|mark| {
            let seconds = moved(mark.seconds);

            (0.0..=LONGEST_CLIP)
                .contains(&seconds)
                .then(|| MarkOfAClip {
                    seconds: moves_to(seconds),
                    lasts: moves_to(mark.lasts * before.pace / pace),
                    ..mark
                })
        })
        .collect();
}

pub fn adds_a_mark(clip: &mut MadeClip, at: f64) -> Option<usize> {
    (clip.marks.len() < MOST_MARKS_OF_A_CLIP).then(|| {
        clip.marks.push(MarkOfAClip {
            seconds: moves_to(at),
            tells: "mark".to_owned(),
            ..MarkOfAClip::default()
        });

        clip.marks.len() - 1
    })
}

pub fn changes_a_mark(clip: &mut MadeClip, mark: usize, with: impl FnOnce(&mut MarkOfAClip)) {
    if let Some(mark) = clip.marks.get_mut(mark) {
        with(mark);
        mark.seconds = moves_to(mark.seconds);
        mark.lasts = moves_to(mark.lasts);
    }
}

pub fn removes_a_mark(clip: &mut MadeClip, mark: usize) {
    if mark < clip.marks.len() {
        clip.marks.remove(mark);
    }
}
