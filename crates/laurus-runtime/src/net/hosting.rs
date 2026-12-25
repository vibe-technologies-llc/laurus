use std::{collections::BTreeSet, sync::Arc, time::Duration};

use bevy_ecs::{
    entity::Entity,
    world::{Mut, World},
};
use glam::DVec3;
use laurus_input::{Controls, Player};
use laurus_interface::Language;
use laurus_net::{Channel, LARGEST_MESSAGE, PART_BYTES, PeerId, PublicKey};
use laurus_physics::{Body, Softened, Tracks, rests};
use laurus_scene::{Clock, Packs, Registry, Tide, is_out_of_play};

use super::{
    CHANGES, CUTS, DRIVEN, JOLTS, LIMBS, MOVES, Net, ROLLS, SEAT, STANDS, STEPS, Side, THAT_IS_ALL,
    TIDE, TRACKS, WORDS,
};
use crate::{
    companions::last_who_is_someone,
    cutscenes::{Rollings, what_rolls},
    game::{Bound, STEP},
    jolts::Jolts,
    net::{
        cut_to::{ToldCut, cuts_written},
        driven::{DrivenToTell, DrivenToldTo, driven_written, what_is_driven},
        files::Compared,
        input::{self, Holds, seat_written},
        jolted::{ToldJolt, jolts_written},
        leading::{Led, StepsOfEach, driven_and_towed_by, person_of},
        limbs::{LimbsToTell, LimbsToldTo, limbs_written, who_lies_limp},
        moves::Moves,
        queued::Queued,
        rolls::{Roll, RollsToldTo, rolls_written},
        stood::{Stood, stood_written},
        talk::{Allowance, KnownBy},
        telling::{ToTell, ToldTo},
        tides::{self, tide_of},
        trodden::{TracksToTell, TracksToldTo, tracks_written},
        voiced::HeardBy,
    },
    panning::CutsAsked,
    record::Contents,
    regions::{AlsoLooked, where_it_truly_is},
    talkover::Talkover,
};

const BYTES_TOLD_AHEAD: usize = LARGEST_MESSAGE;
const A_GREETING_IS_WAITED_FOR: Duration = Duration::from_secs(3);
pub(super) const A_SCENE_IS_WAITED_FOR: Duration = Duration::from_secs(30);
const JOLTS_IN_A_MESSAGE: usize = 16;
const TELLINGS_BETWEEN_THOSE_OF_WHAT_RESTS: u32 = 8;
const TELLINGS_BETWEEN_THOSE_OF_THE_TIME_ALONE: u32 = 5;

struct ToSend {
    to: PeerId,
    told: ToTell,
    limbs: LimbsToTell,
    driven: DrivenToTell,
    rolls: Vec<(Entity, Roll)>,
    tracks: Option<TracksToTell>,
    stands: Option<Stands>,
    cuts: Vec<ToldCut>,
}

struct Stands {
    after: u32,
    all: Vec<Stood>,
}

impl Peer {
    pub(super) fn met(at: Duration, key: PublicKey, stay: u32) -> Self {
        Self {
            met_at: at,
            key,
            told_stay: stay,
            stands_in: stay,
            went_at: at,
            held_words: Vec::new(),
            is_greeted: false,
            plays: None,
            holds: Holds::new(),
            queued: Queued::default(),
            told: ToldTo::default(),
            limp: LimbsToldTo::default(),
            driven: DrivenToldTo::default(),
            rolls: RollsToldTo::default(),
            tracks: TracksToldTo::default(),
            tellings: 0,
            files: Compared::default(),
            recorded: Arc::default(),
            voiced: None,
            voices_told: None,
            talks: Allowance::from(at),
            who_plays_told: None,
        }
    }

    pub(super) fn goes_on(&self) -> Self {
        Self {
            met_at: self.met_at,
            key: self.key,
            told_stay: self.told_stay,
            stands_in: self.stands_in,
            went_at: self.went_at,
            held_words: Vec::new(),
            is_greeted: self.is_greeted,
            plays: self.plays,
            holds: self.holds.clone(),
            queued: Queued::default(),
            told: ToldTo::default(),
            limp: LimbsToldTo::default(),
            driven: DrivenToldTo::default(),
            rolls: RollsToldTo::default(),
            tracks: TracksToldTo::default(),
            tellings: 0,
            files: Compared::default(),
            recorded: Arc::clone(&self.recorded),
            voiced: self.voiced,
            voices_told: self.voices_told.clone(),
            talks: self.talks,
            who_plays_told: self.who_plays_told.clone(),
        }
    }
}

pub(super) struct Peer {
    pub(super) met_at: Duration,
    pub(super) key: PublicKey,
    pub(super) told_stay: u32,
    pub(super) stands_in: u32,
    pub(super) went_at: Duration,
    pub(super) held_words: Vec<String>,
    pub(super) is_greeted: bool,
    pub(super) plays: Option<Player>,
    pub(super) holds: Holds,
    pub(super) queued: Queued,
    pub(super) told: ToldTo,
    pub(super) limp: LimbsToldTo,
    pub(super) driven: DrivenToldTo,
    pub(super) rolls: RollsToldTo,
    pub(super) tracks: TracksToldTo,
    pub(super) tellings: u32,
    pub(super) files: Compared,
    pub(super) recorded: Arc<Contents>,
    pub(super) voiced: Option<Option<Language>>,
    pub(super) voices_told: Option<HeardBy>,
    pub(super) talks: Allowance,
    pub(super) who_plays_told: Option<KnownBy>,
}

fn presses_anew(before: &Holds, now: &Holds) -> bool {
    now.iter()
        .any(|(action, from)| before.get(action).map_or(0, |before| before.presses) != from.presses)
}

fn said_who_plays(peer: PeerId, plays: Option<Player>) {
    match plays {
        Some(player) => tracing::info!(?peer, player = player.number(), "joined and plays"),
        None => tracing::info!(
            ?peer,
            "joined past the most players the game asks for, and plays nothing until there is room and they press"
        ),
    }
}

fn what_is_felt(world: &mut World) -> Vec<ToldJolt> {
    let tide = *world.resource::<Tide>();

    world
        .resource_mut::<Jolts>()
        .take_what_is_to_be_told(&tide)
        .into_iter()
        .filter_map(|(seconds_ago, jolted)| ToldJolt::of(seconds_ago, jolted))
        .collect()
}

fn what_is_cut(world: &mut World) -> Vec<(f64, Entity)> {
    let tide = *world.resource::<Tide>();

    world
        .get_resource_or_init::<CutsAsked>()
        .take_what_is_to_be_told(&tide)
}

fn who_and_what_is_told(
    world: &World,
    person: Option<Entity>,
    led: &[Entity],
    telling: u32,
) -> Vec<Entity> {
    let theirs: Vec<Entity> = person
        .into_iter()
        .flat_map(|person| {
            driven_and_towed_by(world, person)
                .into_iter()
                .chain([person])
        })
        .collect();
    let is_theirs = |entity| theirs.contains(&entity);
    let rests = |entity| {
        world
            .get::<Softened>(entity)
            .is_some_and(Softened::is_at_rest)
            || world.get::<Body>(entity).is_some() && rests(world, entity)
    };
    let says_what_rests = telling.is_multiple_of(TELLINGS_BETWEEN_THOSE_OF_WHAT_RESTS);

    let mut told: Vec<Entity> = led
        .iter()
        .copied()
        .filter(|entity| !is_out_of_play(world, *entity))
        .filter(|entity| says_what_rests || is_theirs(*entity) || !rests(*entity))
        .collect();

    told.sort_by_key(|entity| (!is_theirs(*entity), rests(*entity)));
    told
}

impl Net {
    pub(super) fn tells_the_world(&mut self, world: &mut World) {
        let clock = world.resource::<Clock>();
        let since_the_last_step = STEP.mul_f32(clock.share_of_a_step);
        let at = self
            .line
            .passed()
            .saturating_sub(since_the_last_step)
            .as_millis();
        let at = u32::try_from(at).unwrap_or(u32::MAX);
        let jolts = what_is_felt(world);
        let cuts = what_is_cut(world);
        let Side::Hosts { peers, teller } = &mut self.side else {
            return;
        };

        let stay = self.stay;

        if peers
            .values()
            .all(|peer| !peer.is_greeted || peer.stands_in != stay)
        {
            world.insert_resource(AlsoLooked::default());

            return;
        }

        let stir = teller.looks(world);
        let limp = who_lies_limp(world);
        let driven = what_is_driven(world);
        let rolls = what_rolls(world);
        let films_from = world.resource::<Rollings>().films_from;
        let mut also_looked = Vec::new();
        let mut to_send = Vec::new();

        let standing = peers
            .iter_mut()
            .filter(|(_, peer)| peer.is_greeted && peer.stands_in == stay);

        for (id, peer) in standing {
            let person = peer.plays.and_then(|player| person_of(world, player));
            let led = peer
                .plays
                .map_or_else(Vec::new, |player| world.resource::<Led>().things_of(player));

            let from: Vec<DVec3> = person
                .iter()
                .chain(&led)
                .map(|entity| where_it_truly_is(world, *entity))
                .chain(
                    peer.plays
                        .and_then(|player| world.resource::<Led>().flies(player)),
                )
                .chain(films_from.filter(|_| person.is_some()))
                .collect();
            let room = BYTES_TOLD_AHEAD.saturating_sub(self.line.bytes_ahead(*id));

            let to_tell = world.resource_scope(|world, registry: Mut<'_, Registry>| {
                teller.to_tell(world, &registry, &stir, &mut peer.told, &from, room)
            });
            let all = who_and_what_is_told(world, person, &led, peer.tellings)
                .into_iter()
                .filter_map(|entity| Stood::of(world, entity, |entity| teller.number_of(entity)))
                .collect();

            let tracks = peer.told.has_heard_it_all.then(|| {
                let shows = |entity| peer.told.number_told(entity).is_some();
                let moves = |entity| {
                    led.contains(&entity)
                        || person.is_some_and(|person| {
                            driven_and_towed_by(world, person).contains(&entity)
                        })
                };

                peer.tracks.tells(world.resource::<Tracks>(), shows, moves)
            });

            let says_where_they_stand = peer.plays.is_some()
                || peer
                    .tellings
                    .is_multiple_of(TELLINGS_BETWEEN_THOSE_OF_THE_TIME_ALONE);

            peer.tellings = peer.tellings.wrapping_add(1);
            also_looked.extend(from);
            to_send.push(ToSend {
                to: *id,
                told: to_tell,
                limbs: peer
                    .limp
                    .tells(&limp, |entity| peer.told.number_told(entity)),
                driven: peer
                    .driven
                    .tells(&driven, |entity| peer.told.number_told(entity)),
                rolls: peer
                    .rolls
                    .to_tell(at, &rolls, |entity| peer.told.number_told(entity)),
                tracks,
                cuts: cuts
                    .iter()
                    .filter_map(|(seconds_ago, eyes)| {
                        let number = peer.told.number_told(*eyes)?;

                        Some(ToldCut::of(*seconds_ago, number))
                    })
                    .collect(),
                stands: says_where_they_stand.then_some(Stands {
                    after: peer.queued.last_taken.number,
                    all,
                }),
            });
        }

        world.insert_resource(AlsoLooked(also_looked));

        let tide = tide_of(world).map(|seconds| tides::Stood { at, seconds }.written());

        for one in to_send {
            if let Some(tide) = &tide {
                self.sends(one.to, Channel::Unreliable, TIDE, tide);
            }

            for jolts in jolts.chunks(JOLTS_IN_A_MESSAGE) {
                self.sends(one.to, Channel::Reliable, JOLTS, &jolts_written(at, jolts));
            }

            self.tells_one(at, one);
        }
    }

    fn tells_one(&mut self, at: u32, one: ToSend) {
        let ToSend {
            to: id,
            told: to_tell,
            limbs,
            driven,
            rolls,
            tracks,
            stands,
            cuts,
        } = one;
        let mut stamp = Vec::new();
        let mut is_told_it_all = true;

        stamp.pack_count(at.into());

        if !rolls.is_empty() {
            let all: Vec<Roll> = rolls.iter().map(|(_, roll)| *roll).collect();

            if self.sends(id, Channel::Reliable, ROLLS, &rolls_written(at, &all))
                && let Side::Hosts { peers, .. } = &mut self.side
                && let Some(peer) = peers.get_mut(&id)
            {
                peer.rolls.were_told(at, rolls);
            }
        }

        if let Some(tracks) = tracks {
            let are_told = tracks_written(at, &tracks.all)
                .iter()
                .all(|message| self.sends(id, Channel::Reliable, TRACKS, message));

            if are_told
                && let Side::Hosts { peers, .. } = &mut self.side
                && let Some(peer) = peers.get_mut(&id)
            {
                peer.tracks.were_told(&tracks);
            }
        }

        let is_all_there_is = to_tell.is_all_there_is;

        for piece in to_tell.pieces {
            is_told_it_all = is_told_it_all
                && self.sends(
                    id,
                    Channel::Reliable,
                    CHANGES,
                    &[stamp.as_slice(), piece.bytes.as_slice()].concat(),
                );

            if let Some(told) = self.told_to(id) {
                if is_told_it_all {
                    told.was_told(piece);
                } else {
                    told.was_not_told(&piece);
                }
            }
        }

        if !cuts.is_empty() {
            self.sends(id, Channel::Reliable, CUTS, &cuts_written(at, &cuts));
        }

        for message in Moves::written(at, &to_tell.moves) {
            self.sends(id, Channel::Unreliable, MOVES, &message);
        }

        for (channel, limp) in [
            (Channel::Unreliable, limbs.falling),
            (Channel::Reliable, limbs.resting),
        ] {
            for message in limbs_written(at, &limp) {
                self.sends(id, channel, LIMBS, &message);
            }
        }

        for (channel, driven) in [
            (Channel::Unreliable, driven.changing),
            (Channel::Reliable, driven.settled),
        ] {
            for message in driven_written(at, &driven) {
                self.sends(id, channel, DRIVEN, &message);
            }
        }

        if let Some(Stands { after, all }) = stands {
            let written = stood_written(after, &all, PART_BYTES - 1 - stamp.len());

            self.sends(id, Channel::Sequenced, STANDS, &[stamp, written].concat());
        }

        let has_heard_it_all = self.told_to(id).is_none_or(|told| told.has_heard_it_all);

        if is_told_it_all
            && is_all_there_is
            && !has_heard_it_all
            && self.sends(id, Channel::Reliable, THAT_IS_ALL, &[])
            && let Some(told) = self.told_to(id)
        {
            told.has_heard_it_all = true;
        }
    }

    fn told_to(&mut self, id: PeerId) -> Option<&mut ToldTo> {
        match &mut self.side {
            Side::Hosts { peers, .. } => peers.get_mut(&id).map(|peer| &mut peer.told),
            Side::Joins(_) | Side::Seeking | Side::Alone => None,
        }
    }

    pub(super) fn lets_go_of_who_is_waited_for_no_longer(&mut self, world: &mut World) {
        let passed = self.line.passed();
        let stay = self.stay;
        let Side::Hosts { peers, .. } = &mut self.side else {
            return;
        };

        let waited_for: Vec<PeerId> = peers
            .iter()
            .filter(|(_, peer)| {
                let has_not_greeted = !peer.is_greeted
                    && passed.saturating_sub(peer.met_at) > A_GREETING_IS_WAITED_FOR;
                let has_not_arrived = peer.is_greeted
                    && peer.stands_in != stay
                    && peer.told_stay == stay
                    && passed.saturating_sub(peer.went_at) > A_SCENE_IS_WAITED_FOR;

                has_not_greeted || has_not_arrived
            })
            .map(|(id, _)| *id)
            .collect();

        for id in waited_for {
            if let Some(peer) = peers.remove(&id) {
                if peer.is_greeted {
                    tracing::warn!(
                        ?id,
                        "one who joined did not come along to the scene and is not played with"
                    );
                }

                if let Some(player) = peer.plays {
                    world.resource_mut::<Talkover>().has_left(player);
                }
            }

            self.line.leave(id);
        }
    }

    pub(super) fn is_seated(&mut self, peer: PeerId, world: &mut World) {
        let most = last_who_is_someone(world);
        let controls = &mut world.resource_mut::<Bound>().0;

        if controls.most_players() < most {
            controls.ask_for_players(most);
        }

        let plays = controls.seat_one_from_afar();

        if let Side::Hosts { peers, .. } = &mut self.side
            && let Some(known) = peers.get_mut(&peer)
        {
            known.plays = plays;
        }

        said_who_plays(peer, plays);
        self.sends(peer, Channel::Reliable, SEAT, &seat_written(plays));
    }

    pub(super) fn host_heard(&mut self, peer: PeerId, kind: u8, rest: &[u8], world: &mut World) {
        match kind {
            STEPS => match input::read(rest) {
                Ok(steps) => {
                    let Side::Hosts { peers, .. } = &mut self.side else {
                        return;
                    };
                    let (Some(known), Some(newest)) = (peers.get_mut(&peer), steps.last()) else {
                        return;
                    };

                    let wants_a_seat =
                        known.plays.is_none() && presses_anew(&known.holds, &newest.holds);

                    known.holds.clone_from(&newest.holds);
                    known.queued.hears(steps);

                    if wants_a_seat {
                        self.is_seated_by_a_press(peer, world);
                    }
                }

                Err(garbled) => {
                    tracing::warn!(?peer, ?garbled, "what one who joined holds was not read");
                }
            },

            WORDS => self.hears_words(Some(peer), rest),
            _ => {}
        }
    }

    fn is_seated_by_a_press(&mut self, peer: PeerId, world: &mut World) {
        let controls = &mut world.resource_mut::<Bound>().0;
        let Side::Hosts { peers, .. } = &mut self.side else {
            return;
        };
        let Some(known) = peers.get_mut(&peer) else {
            return;
        };
        let Some(player) = controls.seat_one_from_afar() else {
            return;
        };

        known.plays = Some(player);
        known.queued.starts_over();
        controls.hear_from_afar(player, known.holds.clone());
        said_who_plays(peer, Some(player));
        self.sends(peer, Channel::Reliable, SEAT, &seat_written(Some(player)));
    }

    pub(super) fn seats_kept(&mut self, world: &mut World) {
        let Side::Hosts { peers, .. } = &mut self.side else {
            return;
        };
        let controls = &mut world.resource_mut::<Bound>().0;
        let mut let_go = Vec::new();

        for (id, peer) in peers.iter_mut() {
            if let Some(player) = peer.plays
                && !controls.plays_from_afar(player)
            {
                peer.plays = None;
                let_go.push(*id);
                tracing::info!(
                    peer = ?id,
                    player = player.number(),
                    "one who joined was let go by the game and plays nothing until they press"
                );
            }
        }

        let held: BTreeSet<Player> = peers.values().filter_map(|peer| peer.plays).collect();

        for stray in controls.who_plays_from_afar() {
            if !held.contains(&stray) {
                controls.send_away(stray);
            }
        }

        for id in let_go {
            self.sends(id, Channel::Reliable, SEAT, &seat_written(None));
        }
    }

    pub(super) fn steps_of_who_joined(&mut self, controls: &mut Controls) -> StepsOfEach {
        let Side::Hosts { peers, .. } = &mut self.side else {
            return StepsOfEach::new();
        };

        peers
            .values_mut()
            .filter_map(|peer| {
                let player = peer.plays?;
                let steps = peer.queued.takes();

                if let Some(last) = steps.last() {
                    controls.hear_from_afar(player, last.holds.clone());
                }

                Some((player, steps))
            })
            .collect()
    }
}
