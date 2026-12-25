use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
    path::{Path, PathBuf},
    sync::Arc,
};

use glam::{EulerRot, Quat, Vec3};
use laurus_asset::{
    Between, Clip, Keys as KeysOfATrack, LaidKeys, Rig, Stance, Stretch, Swapping, Swaps, Weighing,
    files,
};
use laurus_scene::{
    Began, Channel, Curve, Keyed, KeyedPiece, Keys, MOST_OF_A_WEIGHT, MadeClip, MarkOfAClip,
    Onward, Swapped, TakenFrom, folder_of_the_clips_of, name_of_a_made_clip,
};

use crate::{
    error::{Error, Result},
    motion::{ALIKE, HOW_IT_IS_ENTERED, Mark},
    roots::Roots,
};

const MOST_BYTES_OF_A_MADE_CLIP: u64 = 4 << 20;
const MOST_CLIPS_MADE_OF_A_MODEL: usize = 1024;
const MOMENTS_A_SECOND: f64 = 60.0;
const MOST_MOMENTS_OF_A_CLIP: f64 = (1 << 20) as f64;

pub type OrWhyNot<T> = std::result::Result<Arc<T>, Arc<Error>>;
pub type HeldOver = BTreeMap<String, Option<Arc<MadeClip>>>;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Unworn {
    pub piece: String,
    pub picture: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    pub clip: Clip,
    pub gone: BTreeSet<String>,
    pub unworn: BTreeSet<Unworn>,
    pub unshaped: BTreeSet<String>,
}

#[derive(Clone, Debug)]
struct Laid {
    of: Arc<MadeClip>,
    is: OrWhyNot<Made>,
}

#[derive(Clone, Debug)]
pub struct ClipsOfAModel {
    model: String,
    as_it_came: Arc<Rig>,
    written: BTreeMap<String, OrWhyNot<MadeClip>>,
    others: BTreeMap<String, OrWhyNot<Rig>>,
    over: HeldOver,
    laid: BTreeMap<String, Laid>,
}

pub struct FilesOfClips {
    pub folders: Vec<PathBuf>,
    pub files: BTreeMap<String, PathBuf>,
}

pub fn turned_by_degrees(degrees: [f64; 3]) -> Quat {
    let [x, y, z] = degrees.map(|part| (part % 360.0).to_radians() as f32);

    Quat::from_euler(EulerRot::YXZ, y, x, z)
}

pub fn in_degrees(turned: Quat) -> [f64; 3] {
    let (y, x, z) = turned.normalize().to_euler(EulerRot::YXZ);

    [x, y, z].map(|part| f64::from(part).to_degrees())
}

pub fn stance_by_a_key(
    channel: Channel,
    value: [f64; 3],
    (beneath, adds): (Stance, bool),
) -> Stance {
    let mut stance = beneath;

    match (channel, adds) {
        (Channel::Turn, true) => stance.turn = beneath.turn * turned_by_degrees(value),
        (Channel::Turn, false) => stance.turn = turned_by_degrees(value),
        (Channel::Place, true) => stance.place = beneath.place + laid_out(value),
        (Channel::Place, false) => stance.place = laid_out(value),
        (Channel::Size, true) => stance.size = beneath.size * laid_out(value),
        (Channel::Size, false) => stance.size = laid_out(value),
    }

    stance
}

pub fn key_for_a_stance(
    channel: Channel,
    stance: Stance,
    (beneath, adds): (Stance, bool),
) -> [f64; 3] {
    let far = |three: Vec3| three.to_array().map(f64::from);

    match (channel, adds) {
        (Channel::Turn, true) => in_degrees(beneath.turn.inverse() * stance.turn),
        (Channel::Turn, false) => in_degrees(stance.turn),
        (Channel::Place, true) => far(stance.place - beneath.place),
        (Channel::Place, false) => far(stance.place),
        (Channel::Size, true) => far(stance.size / beneath.size),
        (Channel::Size, false) => far(stance.size),
    }
}

fn three_of(keyed: &Keyed) -> [f64; 3] {
    match keyed {
        Keyed::Three(three) => *three,
        Keyed::Number(number) => [*number; 3],
        Keyed::Flag(_) | Keyed::Text(_) => [0.0; 3],
    }
}

fn laid_out(three: [f64; 3]) -> Vec3 {
    Vec3::from(three.map(|part| part as f32))
}

struct Sampled<V> {
    seconds: Vec<f32>,
    values: Vec<V>,
}

impl<V> Sampled<V> {
    fn takes(&mut self, at: f64, value: V) {
        let at = at as f32;

        while self.seconds.last().is_some_and(|last| *last >= at) {
            self.seconds.pop();
            self.values.pop();
        }

        self.seconds.push(at);
        self.values.push(value);
    }

    fn of(
        keys: &Keys,
        (lasts, apart): (f64, f64),
        between: impl Fn([f64; 3], [f64; 3], f64) -> V,
    ) -> Self {
        let mut sampled = Self {
            seconds: Vec::new(),
            values: Vec::new(),
        };
        let itself = |keyed: &Keyed| between(three_of(keyed), three_of(keyed), 0.0);

        for (key, from) in keys.iter().enumerate() {
            if from.at >= lasts {
                break;
            }

            sampled.takes(from.at, itself(&from.is));

            let Some(to) = keys.get(key + 1) else {
                break;
            };
            let until = to.at.min(lasts);

            match from.goes {
                Onward::Eases(Curve::Linear) => {}

                way @ (Onward::Eases(_) | Onward::Bends(_)) => {
                    let moments = (1..)
                        .map(|step| from.at + f64::from(step) * apart)
                        .take_while(|at| *at < until);

                    for at in moments {
                        let share = way.share((at - from.at) / (to.at - from.at));

                        sampled.takes(at, between(three_of(&from.is), three_of(&to.is), share));
                    }
                }

                Onward::Holds => {
                    let just_before = f64::from((until as f32).next_down());

                    if just_before > from.at {
                        sampled.takes(just_before, itself(&from.is));
                    }
                }
            }
        }

        let goes_on_past_the_end = keys.iter().last().is_some_and(|last| last.at >= lasts);

        if goes_on_past_the_end && let Some((from, to, share)) = keys.between(lasts) {
            sampled.takes(lasts, between(three_of(&from), three_of(&to), share));
        } else if let (Some(first), true) = (keys.get(0), sampled.seconds.is_empty()) {
            sampled.takes(0.0, itself(&first.is));
        }

        sampled
    }
}

fn laid_keys(
    keys: &Keys,
    channel: Channel,
    (joint, adds): (usize, bool),
    over: (f64, f64),
) -> LaidKeys {
    let straight = |from: [f64; 3], to: [f64; 3], share: f64| {
        laid_out(from).lerp(laid_out(to), share as f32).to_array()
    };

    let (seconds, keys) = match channel {
        Channel::Turn => {
            let sampled = Sampled::of(keys, over, |from, to, share| {
                turned_by_degrees(from)
                    .slerp(turned_by_degrees(to), share as f32)
                    .to_array()
            });

            (sampled.seconds, KeysOfATrack::Turns(sampled.values))
        }

        Channel::Place => {
            let sampled = Sampled::of(keys, over, straight);

            (sampled.seconds, KeysOfATrack::Places(sampled.values))
        }

        Channel::Size => {
            let sampled = Sampled::of(keys, over, |from, to, share| {
                let [x, y, z] = straight(from, to, share).map(f64::from);

                laid_out(channel.held([x, y, z])).to_array()
            });

            (sampled.seconds, KeysOfATrack::Sizes(sampled.values))
        }
    };

    LaidKeys {
        joint,
        adds,
        seconds,
        keys,
    }
}

fn taken_from(taken: &TakenFrom, (model, own): (&str, &Rig), other: Option<&Rig>) -> Result<Clip> {
    let theirs = other.unwrap_or(own);
    let named = if other.is_some() { &taken.file } else { model };

    let clip = theirs
        .clip_named(&taken.clip)
        .ok_or_else(|| Error::NoClipToMakeItFrom {
            model: named.to_owned(),
            clip: taken.clip.clone(),
        })?;

    if other.is_none() {
        return Ok(theirs.clips[clip].clone());
    }

    let pairing = own.paired_with(theirs);

    own.worn(theirs, &pairing, clip)
        .filter(|worn| !worn.tracks.is_empty() || !worn.weighings.is_empty())
        .ok_or_else(|| Error::NoJointInCommon {
            model: named.to_owned(),
            wearer: model.to_owned(),
        })
}

fn begun_as(
    name: &str,
    of: &MadeClip,
    (model, own): (&str, &Rig),
    other: Option<&Rig>,
) -> Result<Clip> {
    let mut clip = match &of.origin {
        Began::Nothing { lasts } => Clip::at_rest(name, *lasts as f32),

        Began::Clip(taken) => {
            let whole = taken_from(taken, (model, own), other)?;
            let cut = whole.stretched(Stretch {
                begins: (taken.begins as f32).min(whole.seconds),
                ends: taken
                    .ends
                    .map_or(whole.seconds, |ends| (ends as f32).min(whole.seconds)),
                pace: taken.pace as f32,
            });

            if taken.mirrored {
                own.mirrored(&cut, &own.sides(&of.pairs))
            } else {
                cut
            }
        }
    };

    name.clone_into(&mut clip.name);

    Ok(clip)
}

fn swapped_by<T>(
    keys: &Keys,
    lasts: f64,
    understood: impl Fn(&Keyed) -> Option<T>,
) -> Option<(Vec<f32>, Vec<T>)> {
    let mut sampled = Sampled {
        seconds: Vec::new(),
        values: Vec::new(),
    };

    for key in keys.iter() {
        if key.at > lasts && !sampled.seconds.is_empty() {
            break;
        }

        if let Some(is) = understood(&key.is) {
            sampled.takes(key.at.min(lasts), is);
        }
    }

    (!sampled.seconds.is_empty()).then_some((sampled.seconds, sampled.values))
}

fn swaps_a_piece(
    clip: &mut Clip,
    rig: &Rig,
    (name, keyed): (&str, &KeyedPiece),
) -> BTreeSet<Unworn> {
    let Some(at) = rig.piece_named(name) else {
        return BTreeSet::from([Unworn {
            piece: name.to_owned(),
            picture: None,
        }]);
    };

    let lasts = f64::from(clip.seconds);
    let piece = &rig.pieces[at];

    let orders = swapped_by(&keyed.order, lasts, |is| match is {
        Keyed::Number(order) => Some(*order as i32),
        Keyed::Flag(_) | Keyed::Three(_) | Keyed::Text(_) => None,
    })
    .map(|(seconds, keys)| (seconds, Swaps::Orders(keys)));

    let pictures = swapped_by(&keyed.shows, lasts, |is| match is {
        Keyed::Text(picture) => piece.picture_named(picture),
        Keyed::Flag(_) | Keyed::Number(_) | Keyed::Three(_) => None,
    })
    .map(|(seconds, keys)| (seconds, Swaps::Pictures(keys)));

    for (seconds, swaps) in [orders, pictures].into_iter().flatten() {
        clip.swappings.retain(|before| {
            before.piece as usize != at
                || mem::discriminant(&before.swaps) != mem::discriminant(&swaps)
        });
        clip.swappings.push(Swapping {
            piece: at as u32,
            seconds,
            swaps,
        });
    }

    keyed
        .keys(Swapped::Picture)
        .iter()
        .filter_map(|key| match &key.is {
            Keyed::Text(picture) if piece.picture_named(picture).is_none() => Some(Unworn {
                piece: name.to_owned(),
                picture: Some(picture.to_string()),
            }),

            _ => None,
        })
        .collect()
}

fn weighs_a_shape(
    clip: &mut Clip,
    rig: &Rig,
    (name, keys): (&str, &Keys),
    over: (f64, f64),
) -> bool {
    let morphs: Vec<u32> = (0..)
        .zip(&rig.morphs)
        .filter(|(_, morph)| morph.name == name)
        .map(|(at, _)| at)
        .collect();

    if morphs.is_empty() {
        return false;
    }

    let sampled = Sampled::of(keys, over, |from, to, share| {
        let weight = from[0] + (to[0] - from[0]) * share;

        weight.clamp(-MOST_OF_A_WEIGHT, MOST_OF_A_WEIGHT) as f32
    });

    if !sampled.seconds.is_empty() {
        clip.weighings
            .retain(|weighing| !morphs.contains(&weighing.morph));
        clip.weighings.extend(morphs.iter().map(|&morph| Weighing {
            morph,
            between: Between::Straight,
            seconds: sampled.seconds.clone(),
            keys: sampled.values.clone(),
        }));
    }

    true
}

pub fn made(
    name: &str,
    of: &MadeClip,
    (model, own): (&str, &Rig),
    other: Option<&Rig>,
) -> Result<Made> {
    let mut gone = BTreeSet::new();
    let mut clip = begun_as(name, of, (model, own), other)?;

    let lasts = f64::from(clip.seconds);
    let shaped = own
        .morphs
        .iter()
        .filter(|morph| of.shapes.contains_key(&morph.name))
        .count();
    let runs =
        clip.tracks.len() + clip.weighings.len() + of.joints.len() * Channel::ALL.len() + shaped;

    let apart = (lasts * runs as f64 / MOST_MOMENTS_OF_A_CLIP).max(MOMENTS_A_SECOND.recip());

    for (joint, keyed) in &of.joints {
        let Some(at) = own.joint_named(joint) else {
            gone.insert(joint.clone());

            continue;
        };

        for channel in Channel::ALL {
            let keys = keyed.keys(channel);

            if keys.count() > 0 {
                let laid = laid_keys(keys, channel, (at, keyed.adds), (lasts, apart));

                own.lays_keys_over(&mut clip, laid, apart as f32);
            }
        }
    }

    let unworn = of
        .pieces
        .iter()
        .flat_map(|(piece, keyed)| swaps_a_piece(&mut clip, own, (piece, keyed)))
        .collect();

    let unshaped = of
        .shapes
        .iter()
        .filter(|(shape, keys)| !weighs_a_shape(&mut clip, own, (shape, keys), (lasts, apart)))
        .map(|(shape, _)| shape.clone())
        .collect();

    let travels = own.joint_named(&of.travels);

    if travels.is_none() && !of.travels.is_empty() {
        gone.insert(of.travels.clone());
    }

    let clip = own.joined(&clip, of.joins_over as f32, travels, apart as f32);

    if !own.holds(&clip) {
        return Err(Error::ClipOutOfBounds {
            clip: name.to_owned(),
        });
    }

    Ok(Made {
        clip,
        gone,
        unworn,
        unshaped,
    })
}

fn are_one(was: &Option<Arc<MadeClip>>, is: &Option<Arc<MadeClip>>) -> bool {
    match (was, is) {
        (Some(was), Some(is)) => Arc::ptr_eq(was, is),
        (None, None) => true,
        _ => false,
    }
}

fn mark_of(clip: &str, mark: &MarkOfAClip) -> Mark {
    let entered = HOW_IT_IS_ENTERED
        .into_iter()
        .find(|choice| *choice == mark.entered)
        .unwrap_or(ALIKE);

    Mark {
        clip: clip.to_owned(),
        seconds: mark.seconds as f32,
        tells: mark.tells.clone(),
        lasts: mark.lasts as f32,
        entered: entered.to_owned(),
    }
}

pub fn read_a_made_clip(path: &Path) -> Result<MadeClip> {
    let reading = |source| Error::ReadingAMadeClip {
        path: path.to_owned(),
        source,
    };

    let bytes = files::bytes_of(path).map_err(reading)?;

    if bytes > MOST_BYTES_OF_A_MADE_CLIP {
        return Err(Error::MadeClipTooLarge {
            path: path.to_owned(),
            bytes,
        });
    }

    let text = files::read_to_string(path).map_err(reading)?;

    MadeClip::read(&text).map_err(|source| Error::MadeClip {
        path: path.to_owned(),
        source,
    })
}

impl FilesOfClips {
    pub fn beside(model: &str, roots: &Roots) -> Self {
        let folder = folder_of_the_clips_of(model);
        let folders = roots.places_of(&folder);
        let mut files = BTreeMap::new();

        for folder in &folders {
            for name in files::names_in(folder) {
                let path = folder.join(name);

                if files.len() < MOST_CLIPS_MADE_OF_A_MODEL
                    && let Some(clip) = name_of_a_made_clip(&path)
                {
                    files.entry(clip.to_owned()).or_insert(path);
                }
            }
        }

        Self { folders, files }
    }

    pub fn all(&self) -> Vec<PathBuf> {
        self.folders
            .iter()
            .chain(self.files.values())
            .cloned()
            .collect()
    }

    pub fn read(&self) -> BTreeMap<String, OrWhyNot<MadeClip>> {
        self.files
            .iter()
            .map(|(name, path)| {
                let clip = read_a_made_clip(path).map(Arc::new).map_err(|error| {
                    tracing::error!(
                        error = &error as &dyn std::error::Error,
                        "a clip made of a model is left out"
                    );

                    Arc::new(error)
                });

                (name.clone(), clip)
            })
            .collect()
    }
}

impl ClipsOfAModel {
    pub(crate) fn of(
        model: &str,
        as_it_came: Arc<Rig>,
        written: BTreeMap<String, OrWhyNot<MadeClip>>,
    ) -> Self {
        Self {
            model: model.to_owned(),
            as_it_came,
            written,
            others: BTreeMap::new(),
            over: HeldOver::new(),
            laid: BTreeMap::new(),
        }
    }

    fn there_are(&self, over: &HeldOver) -> BTreeMap<String, Arc<MadeClip>> {
        let mut there_are: BTreeMap<String, Arc<MadeClip>> = self
            .written
            .iter()
            .filter_map(|(name, clip)| Some((name.clone(), Arc::clone(clip.as_ref().ok()?))))
            .collect();

        for (name, held) in over {
            match held {
                Some(held) => there_are.insert(name.clone(), Arc::clone(held)),
                None => there_are.remove(name),
            };
        }

        there_are
    }

    fn model_it_is_from<'a>(&self, clip: &'a MadeClip) -> Option<&'a str> {
        clip.taken()
            .map(|taken| taken.file.as_str())
            .filter(|file| !file.is_empty() && *file != self.model)
    }

    pub(super) fn lacks(&self, over: &HeldOver) -> BTreeSet<String> {
        self.there_are(over)
            .values()
            .filter_map(|clip| self.model_it_is_from(clip))
            .filter(|file| !self.others.contains_key(*file))
            .map(str::to_owned)
            .collect()
    }

    pub(super) fn knows(&mut self, other: String, rig: OrWhyNot<Rig>) {
        self.others.insert(other, rig);
    }

    pub(super) fn are_laid_with(&self, over: &HeldOver) -> bool {
        self.over.len() == over.len()
            && self
                .over
                .iter()
                .zip(over)
                .all(|((name, was), (named, is))| name == named && are_one(was, is))
    }

    pub(super) fn shares_what_came_with(&mut self, before: &Self) {
        if self.as_it_came == before.as_it_came {
            self.as_it_came = Arc::clone(&before.as_it_came);
        }
    }

    pub(crate) fn lays(&mut self, over: &HeldOver) {
        let there_are = self.there_are(over);

        self.over.clone_from(over);

        let mut laid_before = mem::take(&mut self.laid);

        for (name, of) in there_are {
            let was = laid_before.remove(&name);

            if let Some(was) = &was
                && (Arc::ptr_eq(&was.of, &of) || was.of == of)
            {
                self.laid.insert(name, was.clone());

                continue;
            }

            let waits_for_another = self
                .model_it_is_from(&of)
                .is_some_and(|file| !self.others.contains_key(file));

            if waits_for_another {
                self.laid.extend(was.map(|was| (name, was)));

                continue;
            }

            let before = was.and_then(|was| was.is.ok());
            let is = self.made(&name, &of);

            if let Ok(made) = &is
                && before.as_ref().map(|before| &before.gone) != Some(&made.gone)
                && !made.gone.is_empty()
            {
                tracing::warn!(
                    model = self.model,
                    clip = name,
                    joints = ?made.gone,
                    "a clip keys joints its model does not have, and they are passed over"
                );
            }

            if let Ok(made) = &is
                && before.as_ref().map(|before| &before.unworn) != Some(&made.unworn)
                && !made.unworn.is_empty()
            {
                tracing::warn!(
                    model = self.model,
                    clip = name,
                    pieces = ?made.unworn,
                    "a clip swaps pieces or pictures its model does not have, and they are \
                     passed over"
                );
            }

            if let Ok(made) = &is
                && before.as_ref().map(|before| &before.unshaped) != Some(&made.unshaped)
                && !made.unshaped.is_empty()
            {
                tracing::warn!(
                    model = self.model,
                    clip = name,
                    shapes = ?made.unshaped,
                    "a clip keys shapes its model does not have, and they are passed over"
                );
            }

            self.laid.insert(name, Laid { of, is });
        }
    }

    fn other_model_of(&self, of: &MadeClip) -> std::result::Result<Option<Arc<Rig>>, Arc<Error>> {
        self.model_it_is_from(of)
            .and_then(|file| self.others.get(file))
            .cloned()
            .transpose()
    }

    pub fn beneath_the_keys_of(&self, of: &MadeClip) -> Option<Clip> {
        let other = self.other_model_of(of).ok()?;

        begun_as("", of, (&self.model, &self.as_it_came), other.as_deref()).ok()
    }

    pub fn clips_to_begin_as(&self, of: &str) -> Option<&Arc<Rig>> {
        if of.is_empty() || of == self.model {
            Some(&self.as_it_came)
        } else {
            self.others.get(of)?.as_ref().ok()
        }
    }

    fn made(&self, name: &str, of: &MadeClip) -> OrWhyNot<Made> {
        let other = self.other_model_of(of)?;

        made(name, of, (&self.model, &self.as_it_came), other.as_deref())
            .map(Arc::new)
            .map_err(|error| {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    model = self.model,
                    clip = name,
                    "a clip made of a model is left out"
                );

                Arc::new(error)
            })
    }

    pub(crate) fn rig(&self) -> Arc<Rig> {
        let mut made = self
            .laid
            .values()
            .filter_map(|laid| Some(laid.is.as_ref().ok()?.clip.clone()))
            .peekable();

        if made.peek().is_none() {
            return Arc::clone(&self.as_it_came);
        }

        Arc::new(self.as_it_came.with_clips(made))
    }

    pub(super) fn marks(&self) -> Vec<Mark> {
        self.laid
            .iter()
            .filter(|(_, laid)| laid.is.is_ok())
            .flat_map(|(name, laid)| laid.of.marks.iter().map(|mark| mark_of(name, mark)))
            .collect()
    }

    pub const fn as_it_came(&self) -> &Arc<Rig> {
        &self.as_it_came
    }

    pub const fn written(&self) -> &BTreeMap<String, OrWhyNot<MadeClip>> {
        &self.written
    }

    pub fn laid(&self, clip: &str) -> Option<&OrWhyNot<Made>> {
        self.laid.get(clip).map(|laid| &laid.is)
    }
}

#[cfg(test)]
pub(crate) mod tests;
