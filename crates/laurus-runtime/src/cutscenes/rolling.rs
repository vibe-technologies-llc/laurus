use std::collections::BTreeSet;

use bevy_ecs::{
    entity::{Entity, EntityHashMap},
    query::With,
    world::{Mut, World},
};
use laurus_physics::Walker;
use laurus_scene::{
    Between, Clock, Day, Id, Keyed, Keys, Kind, Model, Part, Place, Registry, Sky, Value, Whole,
};

use super::{
    laid::{Happens, Laid, named},
    parts::{Act, Lane, Prompt},
    voices::Voices,
};
use crate::{
    day::SkySetByLanes,
    films::{Playhead, Video},
    game::STEP,
    motion::{Acted, Latecomers, LedByAnAct, Motion, Posture, Rigs, SetAt, carried, has_acted},
    music::Music,
    sound::{IsCutShort, SentTo, Sound, TurnIsCounted},
    verbs::{tells, tells_it_and_all_above},
};

const NOTHING_HAS_PASSED: f64 = -1.0;
const MOST_STEPS_AN_ACT_IS_LATE: f64 = 1.5;

#[derive(Clone, Debug)]
struct Acting {
    of: Entity,
    act: Act,
    left: Option<Place>,
    since: f64,
}

#[derive(Clone, Debug)]
pub struct Rolling {
    pub roll: u32,
    pub voices: Voices,
    pub before: f64,
    pub seconds: f64,
    passed: f64,
    acting: Vec<Acting>,
    cued: Vec<(Entity, Entity)>,
    keys: EntityHashMap<(String, Keys)>,
    eased: Vec<Entity>,
    left_out: BTreeSet<Entity>,
    set: BTreeSet<Entity>,
    sky_held: BTreeSet<(Entity, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Until {
    seconds: f64,
    now: f64,
    is_skipped: bool,
}

fn is_heard_or_seen(world: &mut World, of: Entity, plays: bool) {
    if let Some(mut sound) = world.get_mut::<Sound>(of)
        && sound.plays != plays
    {
        sound.plays = plays;
    }

    if let Some(mut video) = world.get_mut::<Video>(of)
        && video.plays != plays
    {
        video.plays = plays;
    }

    if let Some(mut music) = world.get_mut::<Music>(of)
        && music.plays != plays
    {
        music.plays = plays;
    }

    if !plays && let Ok(mut there) = world.get_entity_mut(of) {
        there.remove::<SentTo>();
    }
}

fn takes_the_turn(world: &mut World, of: Entity, turn: u32) -> bool {
    let is_told_apart = world.get::<Sound>(of).is_some_and(Sound::is_told_apart);

    if is_told_apart
        && let Some(mut sound) = world.get_mut::<Sound>(of)
        && sound.turn != turn
    {
        sound.turn = turn;
    }

    is_told_apart
}

fn is_over_for_the_turn(world: &mut World, of: Entity, turn: u32) {
    if takes_the_turn(world, of, turn.wrapping_add(1)) {
        world.entity_mut(of).insert(TurnIsCounted);
    }
}

fn is_cued_from(world: &mut World, (of, turn): (Entity, u32), seconds: f64) {
    let goes_on_as_it_is = world.get::<Music>(of).is_some_and(|music| music.plays);

    takes_the_turn(world, of, turn);
    is_heard_or_seen(world, of, true);

    if seconds <= STEP.as_secs_f64() {
        return;
    }

    if !goes_on_as_it_is && let Some(mut music) = world.get_mut::<Music>(of) {
        music.seconds = seconds;
    }

    if world.get::<Sound>(of).is_some() {
        world.entity_mut(of).insert(SentTo(seconds));
    }

    if world.get::<Video>(of).is_some() {
        let playhead = world.get::<Playhead>(of).copied().unwrap_or_default();

        world.entity_mut(of).insert(Playhead {
            sought: Some(seconds),
            ..playhead
        });
    }
}

fn is_the_same(held: &Value, wanted: &Keyed) -> bool {
    let same = |one: f64, other: f64| one as f32 == other as f32;

    match (held, wanted) {
        (Value::Flag(held), Keyed::Flag(wanted)) => held == wanted,
        (Value::Number(held), Keyed::Number(wanted)) => same(*held, *wanted),
        (Value::Text(held), Keyed::Text(wanted)) => **held == **wanted,

        (Value::Three(held), Keyed::Three(wanted)) => held
            .iter()
            .zip(wanted)
            .all(|(held, wanted)| same(*held, *wanted)),

        _ => false,
    }
}

pub fn whose_field(world: &mut World, asking: Entity, lane: &Lane) -> Option<Entity> {
    if lane.of.is_empty() {
        let mut whole = world.query_filtered::<Entity, With<Whole>>();

        whole.iter(world).next()
    } else {
        named(world, asking, &lane.of)
    }
}

fn kind_set(world: &World, sets: &str) -> Option<Kind> {
    let (part, field) = sets.split_once('.')?;

    world
        .resource::<Registry>()
        .part(part)?
        .fields
        .iter()
        .find(|known| known.name == field)
        .map(|known| known.kind)
}

pub fn is_set(world: &mut World, of: Entity, sets: &str, wanted: &Keyed) -> bool {
    let Some((part, field)) = sets.split_once('.') else {
        return false;
    };

    world.resource_scope(|world, registry: Mut<'_, Registry>| {
        let Some(part) = registry.part(part) else {
            return false;
        };
        let Ok(mut there) = world.get_entity_mut(of) else {
            return false;
        };

        let held = part.get(there.as_readonly(), field);

        held.is_some_and(|held| is_the_same(&held, wanted))
            || matches!(part.set(&mut there, field, &wanted.value()), Some(Ok(())))
    })
}

impl Rolling {
    pub fn from_its_start() -> Self {
        Self {
            roll: 0,
            voices: Voices::default(),
            before: 0.0,
            seconds: 0.0,
            passed: NOTHING_HAS_PASSED,
            acting: Vec::new(),
            cued: Vec::new(),
            keys: EntityHashMap::default(),
            eased: Vec::new(),
            left_out: BTreeSet::new(),
            set: BTreeSet::new(),
            sky_held: BTreeSet::new(),
        }
    }

    pub fn taken_up_at(world: &mut World, laid: &Laid, seconds: f64) -> Self {
        let mut rolling = Self::from_its_start();

        if seconds <= 0.0 {
            return rolling;
        }

        rolling.before = seconds;
        rolling.seconds = seconds;
        rolling.passed = seconds;

        for (act, said) in laid.acts.iter().filter(|(_, act)| act.begins <= seconds) {
            let Some(of) = named(world, *act, &said.of) else {
                continue;
            };
            let plays_it = world
                .get::<Motion>(of)
                .is_some_and(|motion| motion.clip == said.clip);

            rolling.acting.retain(|acting| acting.of != of);
            rolling.acting.push(Acting {
                of,
                act: said.clone(),
                left: None,
                since: seconds,
            });

            if !plays_it {
                is_played(world, of, said);
                rolling.rests(world, of, seconds, 0.0);
            }

            is_led(world, of);
        }

        for (cue, said) in laid.cues_on_at(seconds) {
            if let Some(of) = named(world, *cue, &said.of) {
                rolling.cued.push((*cue, of));
                is_cued_from(
                    world,
                    (of, laid.turn_of(world, *cue)),
                    seconds - said.begins,
                );
            }
        }

        rolling
    }

    pub fn steps(&mut self, world: &mut World, laid: &Laid, lasts: f64) -> bool {
        self.goes_on_by(world, laid, lasts, STEP.as_secs_f64())
    }

    pub fn plays_through(&mut self, world: &mut World, laid: &Laid, lasts: f64, by: f64) -> bool {
        let is_over = self.goes_on_by(world, laid, lasts, by);

        if !is_over {
            let acting: Vec<Entity> = self.acting.iter().map(|acting| acting.of).collect();

            for of in acting {
                self.rests(world, of, self.seconds, 0.0);
            }
        }

        is_over
    }

    pub fn goes_on_by(&mut self, world: &mut World, laid: &Laid, lasts: f64, by: f64) -> bool {
        let now = self.seconds + by;
        let is_over = now >= lasts;

        self.goes(
            world,
            laid,
            Until {
                seconds: now.min(lasts),
                now,
                is_skipped: false,
            },
        );

        if is_over {
            self.lands(world, laid, now);
        }

        is_over
    }

    pub fn lands_at_its_end(&mut self, world: &mut World, laid: &Laid, lasts: f64) {
        self.goes(
            world,
            laid,
            Until {
                seconds: lasts,
                now: lasts,
                is_skipped: true,
            },
        );
        self.lands(world, laid, lasts);
    }

    pub fn skips(&mut self, world: &mut World, laid: &Laid, lasts: f64) {
        self.lands_at_its_end(world, laid, lasts);

        for (cue, said) in laid.cues.iter().filter(|(_, said)| !said.goes_on) {
            if let Some(of) = named(world, *cue, &said.of) {
                world.entity_mut(of).insert(IsCutShort);
            }
        }
    }

    fn goes(&mut self, world: &mut World, laid: &Laid, until: Until) {
        for (at, happens) in laid.happens(self.passed, until.seconds) {
            let ago = until.now - at;

            match happens {
                Happens::ActBegins(act) => {
                    self.begins(world, &laid.acts[act], ago, until.is_skipped)
                }

                Happens::CueBegins(cue) => self.cues(world, (laid, cue), ago, until),

                Happens::CueEnds(cue) => {
                    let (cue, said) = &laid.cues[cue];

                    self.cued.retain(|(cued, _)| cued != cue);

                    if let Some(of) = named(world, *cue, &said.of) {
                        is_heard_or_seen(world, of, false);
                        is_over_for_the_turn(world, of, laid.turn_of(world, *cue));
                    }
                }

                Happens::Told(prompt) => is_told(world, &laid.prompts[prompt]),
            }
        }

        self.before = self.seconds;
        self.seconds = until.seconds;
        self.passed = until.seconds;

        self.leads(world, until.seconds, until.is_skipped);
        self.sets(world, laid, until.seconds);
    }

    fn begins(
        &mut self,
        world: &mut World,
        (act, said): &(Entity, Act),
        ago: f64,
        is_skipped: bool,
    ) {
        let Some(of) = named(world, *act, &said.of) else {
            self.leaves_out(
                world,
                *act,
                "an act of a cutscene names no one who is there",
            );

            return;
        };

        let before = self.acting.iter().position(|acting| acting.of == of);
        let already_went_as_told =
            before.is_none() && !is_skipped && ago > STEP.as_secs_f64() * MOST_STEPS_AN_ACT_IS_LATE;

        if let Some(before) = before {
            self.moves(world, before, said.begins, is_skipped);
            self.acting.remove(before);
        }

        is_played(world, of, said);
        is_late(world, of, ago);

        let (left, since) = if already_went_as_told {
            (None, said.begins + ago)
        } else {
            (world.get::<Place>(of).cloned(), said.begins)
        };

        self.acting.push(Acting {
            of,
            act: said.clone(),
            left,
            since,
        });

        if is_led(world, of) {
            self.eases(world, of);
        }
    }

    fn cues(&mut self, world: &mut World, (laid, cue): (&Laid, usize), ago: f64, until: Until) {
        let (cue, said) = &laid.cues[cue];
        let turn = laid.turn_of(world, *cue);
        let is_over_already = until.is_skipped
            && (!said.goes_on || said.ends().is_some_and(|ends| ends <= until.now));

        if is_over_already {
            if let Some(of) = named(world, *cue, &said.of) {
                is_over_for_the_turn(world, of, turn);
            }

            return;
        }

        if let Some(of) = named(world, *cue, &said.of) {
            self.cued.push((*cue, of));
            is_cued_from(world, (of, turn), ago);
        } else {
            self.leaves_out(world, *cue, "a cue of a cutscene names no one who is there");
        }
    }

    fn leaves_out(&mut self, world: &World, left_out: Entity, why: &'static str) {
        if self.left_out.insert(left_out) {
            let id = world.get::<Id>(left_out).map(ToString::to_string);

            tracing::warn!(id, "{why}");
        }
    }

    fn eases(&mut self, world: &mut World, of: Entity) {
        if world.get::<Between>(of).is_none()
            && let Some(before) = world.get::<Place>(of).cloned()
        {
            world.entity_mut(of).insert(Between { before });
            self.eased.push(of);
        }
    }

    fn leads(&mut self, world: &mut World, seconds: f64, is_skipped: bool) {
        self.acting.retain(|acting| {
            let plays_it = world
                .get::<Motion>(acting.of)
                .is_some_and(|motion| motion.clip == acting.act.clip);

            if !plays_it && let Ok(mut there) = world.get_entity_mut(acting.of) {
                there.remove::<LedByAnAct>();
            }

            plays_it
        });

        for acting in 0..self.acting.len() {
            self.moves(world, acting, seconds, is_skipped);
        }
    }

    fn moves(&mut self, world: &mut World, acting: usize, seconds: f64, is_skipped: bool) {
        let Acting {
            of,
            act,
            left,
            since,
        } = &mut self.acting[acting];
        let walks = world.get::<Walker>(*of).is_some();

        if walks && !is_skipped {
            *since = seconds;
            return;
        }

        let Some(place) = world.get::<Place>(*of).cloned() else {
            return;
        };

        if walks {
            *left = None;
        }

        let from = match left {
            Some(left) => left.clone(),

            None => match has_acted(world, *of, &acted(act, *since)) {
                Some(went) if went.has_carried => {
                    let from = carried(&place, went.gone.back());

                    *left = Some(from.clone());
                    from
                }

                _ => return,
            },
        };

        let Some(went) = has_acted(world, *of, &acted(act, seconds)) else {
            return;
        };

        if went.has_carried {
            let to = carried(&from, went.gone);

            if to != place {
                world.entity_mut(*of).insert(to);
            }
        }
    }

    fn rests(&self, world: &mut World, of: Entity, seconds: f64, ago: f64) {
        let went = self
            .acting
            .iter()
            .find(|acting| acting.of == of)
            .and_then(|acting| has_acted(world, of, &acted(&acting.act, seconds)));
        let Some(went) = went else {
            return;
        };

        if let Some(mut motion) = world.get_mut::<Motion>(of) {
            motion.seconds = went.seconds;
            motion.plays = !went.has_ended;
        }

        is_late(world, of, ago);
    }

    fn sets(&mut self, world: &mut World, laid: &Laid, seconds: f64) {
        for (lane, said) in &laid.lanes {
            let is_read = self
                .keys
                .get(lane)
                .is_some_and(|(text, _)| *text == said.keys);

            if !is_read {
                let keys = Keys::read(&said.keys).unwrap_or_default();

                self.keys.insert(*lane, (said.keys.clone(), keys));
            }

            let kind = kind_set(world, &said.sets);
            let Some(wanted) = self
                .keys
                .get(lane)
                .and_then(|(_, keys)| keys.held_at(seconds, kind))
            else {
                continue;
            };
            let Some(of) = whose_field(world, *lane, said) else {
                self.leaves_out(
                    world,
                    *lane,
                    "a lane of a cutscene names no one who is there",
                );

                continue;
            };

            if said
                .sets
                .split_once('.')
                .is_some_and(|(part, _)| part == Place::NAME)
            {
                self.eases(world, of);
            }

            self.set.insert(of);
            self.holds_the_sky(world, of, &said.sets);

            if !is_set(world, of, &said.sets, &wanted) {
                self.leaves_out(
                    world,
                    *lane,
                    "a lane of a cutscene sets nothing that is there",
                );
            }
        }
    }

    fn lands(&mut self, world: &mut World, laid: &Laid, now: f64) {
        let ago = (now - self.seconds).max(0.0);

        for of in self
            .acting
            .iter()
            .map(|acting| acting.of)
            .collect::<Vec<_>>()
        {
            self.rests(world, of, self.seconds, ago);
        }

        for (cue, said) in &laid.cues {
            if said.begins <= self.seconds
                && !said.goes_on
                && let Some(of) = named(world, *cue, &said.of)
            {
                is_heard_or_seen(world, of, false);
                is_over_for_the_turn(world, of, laid.turn_of(world, *cue));
            }
        }

        self.gives_back_the_sky(world);
        self.lets_go(world);
    }

    fn holds_the_sky(&mut self, world: &mut World, of: Entity, sets: &str) {
        let Some((part, field)) = sets.split_once('.') else {
            return;
        };

        if part != Sky::NAME || world.get::<Day>(of).is_none() {
            return;
        }

        if let Ok(mut there) = world.get_entity_mut(of) {
            there
                .entry::<SkySetByLanes>()
                .or_default()
                .into_mut()
                .0
                .insert(field.to_owned());
            self.sky_held.insert((of, field.to_owned()));
        }
    }

    fn gives_back_the_sky(&mut self, world: &mut World) {
        for (of, field) in std::mem::take(&mut self.sky_held) {
            if let Some(mut held) = world.get_mut::<SkySetByLanes>(of) {
                held.0.remove(&field);
            }
        }
    }

    pub fn stops(&mut self, world: &mut World) {
        for (_, of) in self.cued.drain(..) {
            is_heard_or_seen(world, of, false);
        }

        self.gives_back_the_sky(world);
        self.lets_go(world);
    }

    fn lets_go(&mut self, world: &mut World) {
        for of in self.eased.drain(..) {
            if let Ok(mut there) = world.get_entity_mut(of) {
                there.remove::<Between>();
            }
        }

        for acting in self.acting.drain(..) {
            if let Ok(mut there) = world.get_entity_mut(acting.of) {
                there.remove::<LedByAnAct>();
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct StoodAt {
    pub touched: BTreeSet<Entity>,
    pub lacks: bool,
}

fn waits_for_its_posture(world: &World, of: Entity) -> bool {
    let has_a_rig = world
        .get::<Model>(of)
        .is_some_and(|model| world.resource::<Rigs>().of(&model.file).is_some());

    has_a_rig && world.get::<Posture>(of).is_none()
}

pub fn stands_at(world: &mut World, cutscene: Entity, seconds: f64) -> StoodAt {
    let laid = Laid::on(world, cutscene);

    let mut rolling = Rolling::from_its_start();
    let mut stood = StoodAt::default();

    for (at, happens) in laid.happens(NOTHING_HAS_PASSED, seconds) {
        if let Happens::ActBegins(act) = happens {
            rolling.begins(world, &laid.acts[act], seconds - at, true);
        }
    }

    rolling.leads(world, seconds, true);

    for acting in 0..rolling.acting.len() {
        let of = rolling.acting[acting].of;

        stood.touched.insert(of);
        stood.lacks |= waits_for_its_posture(world, of);
        rolling.rests(world, of, seconds, 0.0);
    }

    rolling.sets(world, &laid, seconds);
    stood.touched.extend(rolling.set.iter());
    rolling.lets_go(world);
    world.resource_mut::<Latecomers>().0.clear();

    stood
}

fn acted(act: &Act, seconds: f64) -> Acted<'_> {
    Acted {
        clip: &act.clip,
        from: act.seconds,
        pace: act.pace,
        loops: act.loops,
        for_seconds: (seconds - act.begins).max(0.0),
    }
}

pub fn is_played(world: &mut World, of: Entity, act: &Act) {
    let held = world.get::<Motion>(of).cloned().unwrap_or_default();

    let begun = Motion {
        clip: act.clip.clone(),
        plays: true,
        loops: act.loops,
        pace: act.pace,
        seconds: act.seconds,
        blends_over: act.blends_over,
        next: String::new(),
        ..held
    };

    world.entity_mut(of).insert(begun);
}

fn is_late(world: &mut World, of: Entity, ago: f64) {
    let steps = world.resource::<Clock>().steps;

    world.resource_mut::<Latecomers>().0.insert(
        of,
        SetAt {
            steps,
            ago: ago.clamp(0.0, STEP.as_secs_f64()),
        },
    );
}

fn is_led(world: &mut World, of: Entity) -> bool {
    let is_carried = world
        .get::<Motion>(of)
        .is_some_and(|motion| !motion.carries.is_empty());
    let is_led = is_carried && world.get::<Walker>(of).is_none();

    if is_led {
        world.entity_mut(of).insert(LedByAnAct);
    }

    is_led
}

fn is_told(world: &mut World, (prompt, said): &(Entity, Prompt)) {
    if said.to.is_empty() {
        tells_it_and_all_above(world, *prompt, &said.tells);
    } else if let Some(to) = named(world, *prompt, &said.to) {
        tells(world, to, &said.tells, *prompt);
    }
}
