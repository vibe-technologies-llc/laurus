use std::{collections::BTreeSet, time::Duration};

use bevy_ecs::{entity::Entity, hierarchy::Children, world::World};
use laurus_audio::{Desk, Enters, From, MeterChange, Piece, Score, ScoreId, When};
use laurus_interface::Interface;
use laurus_scene::{Clock, is_out_of_play};

use super::{
    BEFORE_ANY_BEAT, HeardOfMusic, Layer, MUSIC, MeterChangePart, Music, Stands, beats_between,
    is_over, is_put, is_told_by_a_host, plays_in_turn,
};
use crate::{
    cutscenes::named,
    minds::Mind,
    preferences::Volumes,
    sound::{
        Sounds,
        told::{HeardSound, Muted, Telling, WhyNot, decibels_of, muted},
        ways::group_of,
    },
};

const BEGINS_WITHIN: Duration = Duration::from_secs(1);
const TOLD_ANEW_WITHIN: Duration = Duration::from_millis(250);
const PUT_RIGHT_AT_ONCE_FROM: f64 = 0.15;
const PUT_RIGHT_OVER: f64 = 0.1;
const LEFT_BETWEEN_TWO_WHO_PLAY_TOGETHER: f64 = 0.25;
const A_HOST_IS_GIVEN_TO_GO_OVER_TOO: Duration = Duration::from_secs(1);
const JUST_BEFORE: f64 = 1e-6;
const READ_FROM_AS_EARLY_AS: f64 = 0.1;

#[derive(Clone, Copy)]
pub struct Heard {
    pub volume: f32,
    pub passed: Duration,
    pub is_held: bool,
}

#[derive(Clone, Copy, PartialEq)]
struct Loud {
    gain: f32,
    rests: bool,
}

pub struct MadeOf {
    music: Music,
    layers: Vec<(Entity, Piece)>,
    changes: Vec<(Entity, MeterChangePart)>,
    stinger: Option<Piece>,
}

struct Put {
    of: Entity,
    made_of: MadeOf,
    takes: Vec<Entity>,
    score: Score,
    shares: Vec<f32>,
    loud: Loud,
    id: Option<ScoreId>,
}

struct Told {
    seconds: f64,
    since: Duration,
}

struct Led {
    put: Put,
    gone: f64,
    written: f64,
    struck_until: f64,
    told: Told,
}

struct Coming {
    of: Entity,
    put: Option<Put>,
    enters: Option<(f64, When, f32)>,
    since: Duration,
}

fn meter_of(put: &Put) -> laurus_audio::Meter {
    if put.score.has_custom_meter() {
        put.score.meter_for_piece()
    } else {
        put.score.meter()
    }
}

#[derive(Default)]
pub struct Playing {
    led: Option<Led>,
    coming: Option<Coming>,
    known: BTreeSet<Entity>,
    left: Option<(Entity, Duration)>,
    from_the_scene_before: Option<ScoreId>,
}

pub enum Gathered {
    Reading,
    Nothing,
    Here(MadeOf),
}

impl MadeOf {
    fn is_another(&self, other: &Self) -> bool {
        let are_the_same = |one: &Piece, other: &Piece| one.is_the_very(other);

        let layers_are_the_same = self.layers.len() == other.layers.len()
            && self
                .layers
                .iter()
                .zip(&other.layers)
                .all(|((of, one), (by, other))| of == by && are_the_same(one, other));
        let goes_the_same = self.music.tempo == other.music.tempo
            && self.music.beats == other.music.beats
            && self.music.loops == other.music.loops
            && self.music.loops_from == other.music.loops_from
            && self.music.loops_to == other.music.loops_to
            && self.changes == other.changes;

        !layers_are_the_same || !goes_the_same
    }

    fn stings_the_same(&self, other: &Self) -> bool {
        match (&self.stinger, &other.stinger) {
            (Some(one), Some(other)) => one.is_the_very(other),
            (None, None) => true,
            _ => false,
        }
    }
}

pub fn gathered(world: &World, sounds: &mut Sounds, (of, music): (Entity, &Music)) -> Gathered {
    let hung: Vec<(Entity, String, Option<MeterChangePart>)> = world
        .get::<Children>(of)
        .into_iter()
        .flatten()
        .filter_map(|child| {
            let file = world
                .get::<Layer>(*child)
                .map_or_else(String::new, |layer| layer.file.clone());
            let change = world.get::<MeterChangePart>(*child).cloned();

            Some((*child, file, change))
                .filter(|(_, file, change)| !file.is_empty() || change.is_some())
        })
        .collect();

    let mut is_reading = false;
    let mut layers = Vec::new();

    let mut changes = Vec::new();

    for (layer, file, change) in hung {
        if let Some(change) = change {
            changes.push((layer, change));
        }

        if file.is_empty() {
            continue;
        }

        match sounds.came(&file) {
            Some(Some(piece)) => layers.push((layer, piece)),
            Some(None) => {}
            None => is_reading = true,
        }
    }

    let stinger = if music.stinger.is_empty() {
        None
    } else {
        let came = sounds.came(&music.stinger);

        is_reading |= came.is_none();
        came.flatten()
    };

    if is_reading {
        Gathered::Reading
    } else if layers.is_empty() {
        Gathered::Nothing
    } else {
        Gathered::Here(MadeOf {
            music: music.clone(),
            layers,
            changes,
            stinger,
        })
    }
}

pub fn share_of(world: &World, of: Entity) -> f32 {
    let Some(layer) = world.get::<Layer>(of) else {
        return 0.0;
    };
    let followed = world
        .get_resource::<Interface>()
        .and_then(|interface| interface.share_followed_by(of))
        .unwrap_or(1.0);

    let minded = if layer.mind.is_empty() {
        true
    } else {
        named(world, of, &layer.mind)
            .and_then(|minded| world.get::<Mind>(minded))
            .is_some_and(|mind| mind.state == layer.state)
    };

    if minded { layer.share * followed } else { 0.0 }
}

fn gain_of(world: &World, of: Entity) -> f32 {
    let decibels = world.get::<Layer>(of).map_or(0.0, |layer| layer.decibels);

    share_of(world, of) * 10.0_f32.powf(decibels / 20.0)
}

fn loud(world: &World, music: &Music, heard: Heard) -> Loud {
    let volumes = *world.resource::<Volumes>();
    let is_paused = world.resource::<Clock>().is_paused;

    Loud {
        gain: 10.0_f32.powf(music.decibels / 20.0)
            * volumes.share(MUSIC)
            * heard.volume
            * heard.volume,
        rests: heard.is_held || is_paused && music.rests,
    }
}

fn loop_bounds(music: &Music, lasts: f64) -> (f64, f64) {
    let from = music.loops_from;

    if from == 0.0 && music.loops_to == 0.0 {
        return (0.0, 0.0);
    }

    let to = if music.loops_to > 0.0 {
        music.loops_to
    } else {
        lasts
    };

    let makes_sense = lasts > 0.0
        && from.is_finite()
        && to.is_finite()
        && from < to
        && to <= lasts
        && to - from >= 0.1;

    if !makes_sense {
        if music.loops && (from != 0.0 || music.loops_to != 0.0) {
            tracing::warn!("music loop bounds make no sense, using the whole piece");
        }

        (0.0, lasts)
    } else {
        (from, to)
    }
}

impl Put {
    fn of(world: &World, of: Entity, made_of: MadeOf, heard: Heard) -> Self {
        let mut ordered = made_of.changes.clone();

        ordered.sort_by_key(|(entity, change)| (change.bar, *entity));

        let changes: Vec<MeterChange> = ordered
            .iter()
            .take(laurus_audio::MOST_METER_CHANGES)
            .map(|(_, change)| MeterChange {
                bar: u64::from(change.bar),
                tempo: f64::from(change.tempo),
                beats: change.beats,
            })
            .collect();

        let lasts = made_of
            .layers
            .iter()
            .map(|(_, piece)| piece.lasts().as_secs_f64())
            .fold(0.0, f64::max);
        let (loops_from, loops_to) = loop_bounds(&made_of.music, lasts);

        let mut score = Score::new(
            made_of.music.meter().with_changes(&changes),
            made_of.music.loops,
        )
        .loops_between(loops_from, loops_to)
        .of_group(group_of(MUSIC));
        let mut takes = Vec::new();

        for (layer, piece) in &made_of.layers {
            match score.takes(piece.clone()) {
                Ok(()) => takes.push(*layer),

                Err(error) => {
                    let file = world.get::<Layer>(*layer).map(|layer| layer.file.as_str());

                    tracing::error!(
                        error = &error as &dyn std::error::Error,
                        file,
                        "a layer of music is left out"
                    );
                }
            }
        }

        if let Some(stinger) = &made_of.stinger {
            score.begins_with(stinger.clone());
        }

        Self {
            of,
            shares: takes.iter().map(|layer| gain_of(world, *layer)).collect(),
            loud: loud(world, &made_of.music, heard),
            made_of,
            takes,
            score,
            id: None,
        }
    }

    fn lasts(&self) -> f64 {
        self.score.lasts().as_secs_f64()
    }

    fn tells(&self, world: &World, telling: &mut Telling, waits: Option<WhyNot>) {
        let volumes = *world.resource::<Volumes>();

        for (layer, share) in self.takes.iter().zip(&self.shares) {
            let file = world
                .get::<Layer>(*layer)
                .map_or("", |layer| layer.file.as_str());
            let loudness = self.loud.gain * share;

            let why_not = waits.or_else(|| {
                if *share <= 0.0 {
                    Some(WhyNot::NotBroughtIn)
                } else if self.loud.rests {
                    Some(WhyNot::WorldPaused)
                } else if loudness <= 0.0 {
                    let muted = muted(volumes, MUSIC, 1.0).unwrap_or(Muted::ThePlay);

                    Some(WhyNot::Muted(muted))
                } else {
                    None
                }
            });
            let row = HeardSound::silent(world, *layer, file, WhyNot::NotPlaying);

            telling.takes(HeardSound {
                why_not,
                decibels: decibels_of(loudness),
                ..row
            });
        }
    }

    fn is_performed(&mut self, desk: &mut Desk, from: From, when: When, over: f32) -> bool {
        let id = desk.performs(
            &self.score,
            &self.shares,
            Enters {
                from,
                when,
                over,
                gain: self.loud.gain,
                rests: self.loud.rests,
            },
        );

        self.id = id.or(self.id);

        id.is_some()
    }

    fn is_heard_as_it_is_to_be(&mut self, world: &World, desk: Option<&mut Desk>, heard: Heard) {
        let Some(music) = world.get::<Music>(self.of) else {
            return;
        };
        let loud = loud(world, music, heard);
        let wanted: Vec<f32> = self
            .takes
            .iter()
            .map(|layer| gain_of(world, *layer))
            .collect();

        let Some((desk, id)) = desk.zip(self.id) else {
            self.loud = loud;
            self.shares = wanted;

            return;
        };

        if loud != self.loud && desk.hear_the_score(id, loud.gain, loud.rests) {
            self.loud = loud;
        }

        for (index, (layer, wanted)) in self.takes.iter().zip(wanted).enumerate() {
            let over = world.get::<Layer>(*layer).map_or(0.0, |layer| layer.over);

            if self.shares[index] != wanted && desk.layer(id, index, wanted, over) {
                self.shares[index] = wanted;
            }
        }
    }
}

impl Led {
    fn from(put: Put, gone: f64, begins: bool) -> Self {
        Self {
            struck_until: if begins { BEFORE_ANY_BEAT } else { gone },
            put,
            gone,
            written: f64::NAN,
            told: Told {
                seconds: f64::NAN,
                since: Duration::ZERO,
            },
        }
    }

    fn within(&self) -> f64 {
        self.put.score.source_seconds(self.gone)
    }

    fn goes_on(&mut self, told: Option<f64>, passed: Duration) {
        let was = self.gone;

        self.gone += passed.as_secs_f64();

        let Some(told) = told else {
            self.told.since += passed;

            return;
        };

        if told == self.told.seconds {
            self.told.since += passed;
        } else {
            self.told = Told {
                seconds: told,
                since: Duration::ZERO,
            };
        }

        if self.told.since > TOLD_ANEW_WITHIN {
            return;
        }

        let lasts = self.put.lasts();
        let off_by = told - self.gone;

        let off_by = off_by - (off_by / lasts).round() * lasts;

        if off_by.abs() > PUT_RIGHT_AT_ONCE_FROM {
            self.gone = (self.gone + off_by).max(0.0);
            self.struck_until = self.struck_until.min(self.gone);
        } else {
            let share = 1.0 - (-passed.as_secs_f64() / PUT_RIGHT_OVER).exp();

            self.gone = (self.gone + off_by * share).max(was);
        }
    }

    fn has_ended(&self) -> bool {
        !self.put.made_of.music.loops && self.gone >= self.put.lasts()
    }

    fn has_been_sent_elsewhere(&self, asked: f64, is_told_by_a_host: bool) -> bool {
        if !is_told_by_a_host {
            return asked != self.written;
        }

        let lasts = self.put.lasts();
        let apart = (asked - self.gone).rem_euclid(lasts);

        apart.min(lasts - apart) > LEFT_BETWEEN_TWO_WHO_PLAY_TOGETHER
    }
}

impl Playing {
    pub fn is_silent(&self) -> bool {
        self.led.is_none() && self.coming.is_none() && self.from_the_scene_before.is_none()
    }

    pub fn lets_go_of_what_leads(&mut self) -> Option<ScoreId> {
        self.led.take()?.put.id
    }

    pub const fn goes_on_from(&mut self, before: Option<ScoreId>) {
        self.from_the_scene_before = before;
    }

    pub fn is_of_another_scene(&mut self, world: &World, desk: Option<&mut Desk>) {
        let is_carried = world
            .get_resource::<HeardOfMusic>()
            .is_some_and(|heard| heard.leads.is_some());
        let goes_on = is_carried.then(|| self.lets_go_of_what_leads()).flatten();

        self.falls_silent(desk);
        self.goes_on_from(goes_on);
    }

    fn place_come_to_since(&self, desk: Option<&Desk>) -> Option<f64> {
        let (leads, seconds) = desk?.leads()?;

        (Some(leads) == self.from_the_scene_before).then_some(seconds)
    }

    fn gives_way(&mut self, desk: Option<&mut Desk>) {
        let is_replaced = self
            .led
            .as_ref()
            .is_some_and(|led| led.put.id.is_some() || desk.is_none());
        let is_followed_by_nothing = self.led.is_none() && self.coming.is_none();

        if is_followed_by_nothing
            && let (Some(before), Some(desk)) = (self.from_the_scene_before, desk)
        {
            desk.stops(before, 0.0);
        }

        if is_replaced || is_followed_by_nothing {
            self.from_the_scene_before = None;
        }
    }

    pub fn falls_silent(&mut self, desk: Option<&mut Desk>) {
        let performed = [
            self.led.take().and_then(|led| led.put.id),
            self.coming.take().and_then(|coming| coming.put?.id),
            self.from_the_scene_before.take(),
        ]
        .into_iter()
        .flatten();

        if let Some(desk) = desk {
            for id in performed {
                desk.stops(id, 0.0);
            }
        }

        *self = Self::default();
    }

    pub(crate) fn tells(&self, world: &World, telling: &mut Telling) {
        if let Some(led) = &self.led {
            led.put.tells(world, telling, None);
        }

        match self.coming.as_ref() {
            Some(Coming { put: Some(put), .. }) => {
                put.tells(world, telling, Some(WhyNot::WaitsToComeIn));
            }

            Some(Coming { of, put: None, .. }) => {
                telling.takes(HeardSound::silent(world, *of, "", WhyNot::BeingRead));
            }

            None => {}
        }
    }

    pub fn hears(
        &mut self,
        world: &mut World,
        sounds: &mut Sounds,
        mut desk: Option<&mut Desk>,
        heard: Heard,
    ) {
        world
            .get_resource_or_init::<HeardOfMusic>()
            .is_heard_by_someone();

        let playing = plays_in_turn(world);

        if playing.is_empty() && self.is_silent() {
            self.known.clear();

            return;
        }

        if let Some(desk) = &mut desk {
            desk.tidy();
        }

        self.left = self
            .left
            .map(|(of, since)| (of, since + heard.passed))
            .filter(|(_, since)| *since < A_HOST_IS_GIVEN_TO_GO_OVER_TOO);

        self.chooses(world, desk.as_deref_mut(), playing);
        self.brings(world, sounds, desk.as_deref_mut(), heard);
        self.leads(world, sounds, desk.as_deref_mut(), heard);
        self.gives_way(desk.as_deref_mut());

        if let Some(put) = self.coming.as_mut().and_then(|coming| coming.put.as_mut()) {
            put.is_heard_as_it_is_to_be(world, desk.as_deref_mut(), heard);
        }

        if let Some(led) = &mut self.led {
            led.put.is_heard_as_it_is_to_be(world, desk, heard);
        }

        let is_still_to_go_on = self
            .from_the_scene_before
            .and(self.coming.as_ref())
            .map(|coming| coming.of);

        world.resource_mut::<HeardOfMusic>().leads = self
            .led
            .as_ref()
            .map(|led| led.put.of)
            .or(is_still_to_go_on);

        if let Some(led) = &self.led {
            world
                .resource_mut::<HeardOfMusic>()
                .meters
                .insert(led.put.of, meter_of(&led.put));
        }
    }

    fn led_is(&self, of: Entity) -> bool {
        self.led.as_ref().is_some_and(|led| led.put.of == of)
    }

    fn chooses(
        &mut self,
        world: &mut World,
        mut desk: Option<&mut Desk>,
        playing: Vec<(Entity, Music)>,
    ) {
        let is_told = is_told_by_a_host(world);
        let just_left = self.left.filter(|_| is_told).map(|(of, _)| of);

        let plays: BTreeSet<Entity> = playing
            .iter()
            .map(|(of, _)| *of)
            .filter(|of| Some(*of) != just_left)
            .collect();

        if self
            .coming
            .as_ref()
            .is_some_and(|coming| !plays.contains(&coming.of))
        {
            let waited = self.coming.take().and_then(|coming| coming.put?.id);

            if let (Some(id), Some(desk)) = (waited, &mut desk) {
                desk.stops(id, 0.0);
            }
        }

        self.known.retain(|of| plays.contains(of));

        if self.led.is_none() && self.coming.is_some() {
            return;
        }

        let newly: Vec<Entity> = playing
            .iter()
            .map(|(of, _)| *of)
            .filter(|of| plays.contains(of) && !self.known.contains(of) && !self.led_is(*of))
            .collect();

        let next = if self.led.is_some() {
            newly.last()
        } else {
            let leads = world.resource::<HeardOfMusic>().leads;

            newly
                .iter()
                .find(|of| Some(**of) == leads)
                .or(newly.first())
        }
        .copied();

        if let Some(next) = next {
            let waited = self.coming.replace(Coming {
                of: next,
                put: None,
                enters: None,
                since: Duration::ZERO,
            });
            let give_way = waited
                .map(|coming| coming.of)
                .into_iter()
                .chain(newly.iter().copied().filter(|_| self.led.is_some()))
                .filter(|of| *of != next);

            for of in give_way.collect::<Vec<_>>() {
                is_put(world, of, super::IS_OVER);
                self.known.remove(&of);
            }

            self.known.insert(next);
        }

        let is_stopped = self
            .led
            .as_ref()
            .is_some_and(|led| !plays.contains(&led.put.of));

        if is_stopped && self.coming.is_none() {
            self.goes(world, desk);
        }
    }

    fn goes(&mut self, world: &mut World, desk: Option<&mut Desk>) {
        let Some(Led { put, .. }) = self.led.take() else {
            return;
        };

        let over = if is_out_of_play(world, put.of) {
            0.0
        } else {
            put.made_of.music.over
        };

        if let (Some(id), Some(desk)) = (put.id, desk) {
            desk.stops(id, over);
        }

        self.left = Some((put.of, Duration::ZERO));
        self.known.remove(&put.of);
        is_over(world, put.of);
    }

    fn is_led_by(&mut self, world: &mut World, put: Put, gone: f64, begins: bool) {
        if let Some(Led { put: before, .. }) = self.led.replace(Led::from(put, gone, begins)) {
            self.left = Some((before.of, Duration::ZERO));
            self.known.remove(&before.of);
            is_over(world, before.of);
        }
    }

    fn brings(
        &mut self,
        world: &mut World,
        sounds: &mut Sounds,
        mut desk: Option<&mut Desk>,
        heard: Heard,
    ) {
        let Some(mut coming) = self.coming.take() else {
            return;
        };
        let Some(music) = world.get::<Music>(coming.of).cloned() else {
            return;
        };
        let leads = desk.as_ref().and_then(|desk| desk.leads());
        let is_carried = self.from_the_scene_before.is_some();
        let come_to = self.place_come_to_since(desk.as_deref());

        if let Some(put) = coming
            .put
            .take_if(|put| put.id.is_some() && put.id == leads.map(|(id, _)| id))
        {
            let gone = leads.map_or(0.0, |(_, gone)| gone - heard.passed.as_secs_f64());
            let gone = gone.max(0.0);

            self.is_led_by(world, put, gone, music.seconds <= 0.0);

            return;
        }

        match gathered(world, sounds, (coming.of, &music)) {
            Gathered::Reading => {}

            Gathered::Nothing => {
                self.known.remove(&coming.of);
                is_over(world, coming.of);

                return;
            }

            Gathered::Here(mut made_of) => {
                if is_carried {
                    made_of.stinger = None;
                }

                let is_as_it_was = coming.put.as_ref().is_some_and(|put| {
                    !put.made_of.is_another(&made_of) && put.made_of.stings_the_same(&made_of)
                });

                if !is_as_it_was {
                    coming.put = Some(Put::of(world, coming.of, made_of, heard));
                    coming.enters = None;
                }
            }
        }

        let Some(put) = &mut coming.put else {
            self.coming = Some(coming);

            return;
        };

        let ended_meanwhile = is_carried && put.id.is_none() && come_to.is_none() && desk.is_some();

        if !music.loops && (music.seconds >= put.lasts() || ended_meanwhile) {
            self.known.remove(&coming.of);
            is_put(world, coming.of, super::IS_OVER);

            return;
        }

        let from = music.seconds % put.lasts();
        let when = if self.led.is_some() {
            music.when()
        } else {
            When::AtOnce
        };

        let (begins_at, over) = come_to.map_or((From::Seconds(from), music.over), |seconds| {
            let as_early_as = (seconds - READ_FROM_AS_EARLY_AS).max(0.0);

            (From::WhereTheOneBeforeIs(as_early_as), 0.0)
        });
        let enters = (from, when, music.over);
        let the_one_before_is_heard = self
            .led
            .as_ref()
            .is_none_or(|led| led.put.id.is_some() && led.put.id == leads.map(|(id, _)| id));

        if let Some(desk) = &mut desk
            && the_one_before_is_heard
            && coming.enters != Some(enters)
            && put.is_performed(desk, begins_at, when, over)
        {
            coming.enters = Some(enters);
            coming.since = Duration::ZERO;
        }

        coming.since += heard.passed;

        let is_heard = desk.is_some()
            && match &self.led {
                None => coming.since <= BEGINS_WITHIN,
                Some(led) => led.told.since <= TOLD_ANEW_WITHIN,
            };

        let gone_past = match &self.led {
            None => Some(0.0),

            Some(led) if led.put.loud.rests => Some(0.0),

            Some(led) => {
                let within = led.within();
                let next = meter_of(&led.put).next(when, within, led.put.lasts());
                let passed = heard.passed.as_secs_f64();

                (next - within <= passed).then_some(passed - (next - within))
            }
        };

        if !is_heard
            && let Some(past) = gone_past
            && let Some(put) = coming.put.take()
        {
            self.is_led_by(world, put, from + past, from <= 0.0);

            return;
        }

        self.coming = Some(coming);
    }

    fn leads(
        &mut self,
        world: &mut World,
        sounds: &mut Sounds,
        mut desk: Option<&mut Desk>,
        heard: Heard,
    ) {
        let is_told = is_told_by_a_host(world);
        let is_paused = world.resource::<Clock>().is_paused;

        let Some(led) = &mut self.led else {
            return;
        };
        let performed = led.put.id;

        if let Some(music) = world.get::<Music>(led.put.of).cloned() {
            led.put.made_of.music.over = music.over;

            if music.plays
                && !led.written.is_nan()
                && led.has_been_sent_elsewhere(music.seconds, is_told)
            {
                led.gone = music.seconds % led.put.lasts();
                led.struck_until = led.gone - JUST_BEFORE;

                if let Some(desk) = &mut desk {
                    led.put
                        .is_performed(desk, From::Seconds(led.gone), When::AtOnce, 0.0);
                }
            }

            if let Gathered::Here(made_of) = gathered(world, sounds, (led.put.of, &music))
                && led.put.made_of.is_another(&made_of)
            {
                let within = led.within();
                let mut put = Put::of(
                    world,
                    led.put.of,
                    MadeOf {
                        stinger: None,
                        ..made_of
                    },
                    heard,
                );

                put.id = led.put.id;

                if let Some(desk) = &mut desk {
                    let from = (within - READ_FROM_AS_EARLY_AS).max(0.0);

                    put.is_performed(desk, From::WhereTheOneBeforeIs(from), When::AtOnce, 0.0);
                }

                led.gone = within;
                led.struck_until = within;
                led.told.seconds = f64::NAN;
                led.put = put;
            }
        }

        if let Some(desk) = &mut desk
            && led.put.id.is_none()
        {
            let from = led.within();

            led.gone = from;
            led.put
                .is_performed(desk, From::Seconds(from), When::AtOnce, 0.0);
        }

        if led.put.id != performed
            && let Some(coming) = &mut self.coming
        {
            coming.enters = None;
        }

        if !led.put.loud.rests {
            let told = desk
                .as_ref()
                .and_then(|desk| desk.leads())
                .filter(|(id, _)| Some(*id) == led.put.id)
                .map(|(_, seconds)| seconds);

            led.goes_on(told, heard.passed);
        }

        let (of, until) = (led.put.of, led.gone);

        if is_paused || heard.is_held {
            led.struck_until = until;
        } else {
            let struck =
                beats_between(meter_of(&led.put), led.put.lasts(), led.struck_until, until);

            led.struck_until = until;
            world.resource_mut::<HeardOfMusic>().strikes(of, struck);
        }

        if led.has_ended() {
            self.goes(world, desk);

            return;
        }

        let stands = Stands {
            seconds: led.within(),
            plays: world.get::<Music>(of).is_some_and(|music| music.plays),
        };

        led.written = stands.seconds;
        is_put(world, of, stands);
    }
}
