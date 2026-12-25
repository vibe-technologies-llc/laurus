use std::{
    collections::{BTreeMap, VecDeque},
    time::Duration,
};

use bevy_ecs::{
    entity::{Entity, EntityHashSet},
    world::{Mut, World},
};
use laurus_input::{Controls, FromAfar, Input, Player, Word};
use laurus_net::{Channel, PeerId};
use laurus_scene::Clock;

use super::{
    CHANGES, CUTS, DRIVEN, GOES, JOLTS, LIMBS, MOVES, Net, RECORDED, ROLLS, SEAT, STANDS, STEPS,
    Side, THAT_IS_ALL, TIDE, TRACKS, WORDS,
};
use crate::{
    game::{Bound, STEP, Seat},
    net::{
        cut_to::cuts_read,
        driven::driven_read,
        files::Compared,
        following::{Follower, stamp_read},
        going::Goes,
        input::{self, Answered, Stepped, seat_read},
        jolted::jolts_read,
        leading::{Led, StepsOfEach, eyes_of, person_of, walks_by_themselves},
        limbs::limbs_read,
        moves::{Garbled, Moves},
        righting::{After, Answer, Taken},
        rolls::rolls_read,
        stood::{Stood, stood_read},
        talk::{Allowance, KnownBy},
        tides,
        trodden::tracks_read,
        voiced::HeardBy,
    },
    person::ON_FOOT,
    record::Record,
    verbs::SCRIPTED,
};

pub(super) struct Joined {
    pub(super) server: PeerId,
    pub(super) is_met: bool,
    pub(super) is_greeted: bool,
    pub(super) is_answered: bool,
    pub(super) is_told_the_scene: bool,
    pub(super) goes: Option<Goes>,
    pub(super) has_arrived_to_say: bool,
    pub(super) plays: Option<Player>,
    pub(super) presses: BTreeMap<Word, u8>,
    pub(super) steps: VecDeque<Stepped>,
    pub(super) steps_taken: u32,
    pub(super) steps_told: u32,
    pub(super) steps_answered: u32,
    pub(super) answers: Option<Answered>,
    pub(super) has_stepped: bool,
    pub(super) since_a_step: Duration,
    pub(super) figure: Option<Entity>,
    pub(super) follower: Option<Follower>,
    pub(super) has_said_what_is_left_out: bool,
    pub(super) files: Compared,
    pub(super) voices: HeardBy,
    pub(super) voices_told: Option<HeardBy>,
    pub(super) known_by: KnownBy,
    pub(super) talks: BTreeMap<Player, Allowance>,
}

fn led_here(world: &mut World, plays: Option<Player>) -> EntityHashSet {
    let Some(player) = plays else {
        return EntityHashSet::new();
    };

    let person = person_of(world, player).filter(|person| walks_by_themselves(world, *person));
    let eyes = person_of(world, player).and_then(|person| eyes_of(world, person));

    world
        .resource::<Led>()
        .things_of(player)
        .into_iter()
        .chain(person)
        .chain(eyes)
        .collect()
}

pub fn what_is_told_is_shown(world: &mut World) {
    let Some(mut net) = world.remove_resource::<Net>() else {
        return;
    };

    if let Side::Joins(joined) = &mut net.side
        && joined.is_greeted
        && let Some(follower) = &mut joined.follower
    {
        let passed = world.resource::<Clock>().passed_outside;
        let led = led_here(world, joined.plays);

        follower.is_shown(world, passed, &led);
    }

    world.insert_resource(net);
}

fn stood_as_told(bytes: &[u8]) -> Result<(u32, (u32, Vec<Stood>)), Garbled> {
    let (at, stood) = stamp_read(bytes)?;

    Ok((at, stood_read(stood)?))
}

fn actions_of(controls: &Controls, context: &str) -> Vec<Word> {
    controls
        .context(context)
        .into_iter()
        .flat_map(|context| context.actions())
        .map(|action| Word::from(action.to_owned()))
        .collect()
}

fn not_played_here(world: &World, asked: Vec<Word>) -> Vec<Word> {
    let controls = &world.resource::<Bound>().0;

    if !controls.is_in(ON_FOOT) {
        return asked;
    }

    let has_a_figure = world
        .get_resource::<Net>()
        .is_some_and(Net::plays_their_own_figure);

    if has_a_figure {
        return asked;
    }

    asked
        .into_iter()
        .chain(actions_of(controls, ON_FOOT))
        .collect()
}

pub fn asked_of_a_step(world: &mut World) -> Input {
    let steps = if world.contains_resource::<Net>() {
        world.resource_scope(|world, mut net: Mut<'_, Net>| {
            net.steps_of_who_joined(&mut world.resource_mut::<Bound>().0)
        })
    } else {
        StepsOfEach::new()
    };
    let input = world.resource_mut::<Bound>().0.since_the_last_step();

    world.resource_mut::<Led>().steps = steps;

    if !world.get_resource::<Net>().is_some_and(Net::joins) {
        return input;
    }

    let asked = actions_of(&world.resource::<Bound>().0, SCRIPTED);
    let steps = world.resource_mut::<Net>().takes_a_step(&asked, &input);
    let theirs = not_played_here(world, asked);

    world.resource_mut::<Led>().steps = steps;

    input.kept(|action| !theirs.iter().any(|of_the_game| of_the_game == action))
}

pub fn asked_of_a_frame(world: &mut World, passed: Duration) -> Input {
    let input = world.resource_mut::<Bound>().0.since_the_last_frame();

    if !world.get_resource::<Net>().is_some_and(Net::joins) {
        return input;
    }

    let asked = actions_of(&world.resource::<Bound>().0, SCRIPTED);

    world
        .resource_mut::<Net>()
        .holds_while_nothing_steps(&asked, &input, passed);

    let theirs = not_played_here(world, asked);

    input.kept(|action| !theirs.iter().any(|of_the_game| of_the_game == action))
}

impl Net {
    pub(super) fn joiner_heard(
        &mut self,
        (channel, kind): (Channel, u8),
        rest: &[u8],
        world: &mut World,
    ) {
        let Side::Joins(joined) = &mut self.side else {
            return;
        };

        match kind {
            GOES => match Goes::read(rest) {
                Ok(goes) if goes.stay != self.stay => joined.goes = Some(goes),
                Ok(_) => {}

                Err(garbled) => {
                    tracing::warn!(?garbled, "where the host says it has gone was not read");
                }
            },

            CHANGES => {
                let led = led_here(world, joined.plays);

                if let Some(follower) = &mut joined.follower
                    && let Err(error) = follower.hears_changes(world, rest, &led)
                {
                    tracing::warn!(
                        error = &error as &dyn std::error::Error,
                        "what the host told was not followed"
                    );
                }
            }

            MOVES => match (Moves::read(rest), &mut joined.follower) {
                (Ok(moves), Some(follower)) => follower.hears_moves(world, moves),
                (Ok(_), None) => {}

                (Err(garbled), _) => {
                    tracing::warn!(?garbled, "what the host said moves was not read");
                }
            },

            LIMBS => match (limbs_read(rest), &mut joined.follower) {
                (Ok((at, limp)), Some(follower)) => {
                    follower.hears_limbs(at, limp, channel == Channel::Reliable);
                }

                (Ok(_), None) => {}

                (Err(garbled), _) => {
                    tracing::warn!(?garbled, "how the host says figures lie was not read");
                }
            },

            DRIVEN => match (driven_read(rest), &mut joined.follower) {
                (Ok((at, driven)), Some(follower)) => follower.hears_driven(at, driven),
                (Ok(_), None) => {}

                (Err(garbled), _) => {
                    tracing::warn!(?garbled, "how the host says others drive was not read");
                }
            },

            ROLLS => match (rolls_read(rest), &mut joined.follower) {
                (Ok((at, rolls)), Some(follower)) => follower.hears_rolls(world, at, &rolls),
                (Ok(_), None) => {}

                (Err(garbled), _) => {
                    tracing::warn!(?garbled, "which cutscenes the host says roll was not read");
                }
            },

            JOLTS => match (jolts_read(rest), &mut joined.follower) {
                (Ok((at, jolts)), Some(follower)) => follower.hears_jolts(at, &jolts),
                (Ok(_), None) => {}

                (Err(garbled), _) => {
                    tracing::warn!(?garbled, "what the host says jolts the view was not read");
                }
            },

            CUTS => match (cuts_read(rest), &mut joined.follower) {
                (Ok((at, cuts)), Some(follower)) => follower.hears_cuts(at, &cuts),
                (Ok(_), None) => {}

                (Err(garbled), _) => {
                    tracing::warn!(?garbled, "what the host says is cut to was not read");
                }
            },

            TRACKS => match (tracks_read(rest), &mut joined.follower) {
                (Ok((at, tracks)), Some(follower)) => follower.hears_tracks(at, &tracks),
                (Ok(_), None) => {}

                (Err(garbled), _) => {
                    tracing::warn!(
                        ?garbled,
                        "what the host says is trodden into snow was not read"
                    );
                }
            },

            TIDE => match (tides::Stood::read(rest), &mut joined.follower) {
                (Ok(stood), Some(follower)) => follower.hears_the_tide(stood),
                (Ok(_), None) => {}

                (Err(garbled), _) => {
                    tracing::warn!(
                        ?garbled,
                        "how far the host says its sea has come was not read"
                    );
                }
            },

            STANDS => match (stood_as_told(rest), &mut joined.follower) {
                (Ok((at, (after, stood))), Some(follower)) => {
                    joined.steps_answered = after;
                    follower.hears_the_time(at);

                    let answers: Vec<Answer> = stood
                        .into_iter()
                        .filter_map(|stood| {
                            Some(Answer {
                                entity: follower.entity(world, stood.number)?,
                                sits_in: stood
                                    .sits_in
                                    .and_then(|seat| follower.entity(world, seat)),
                                rope: stood.walks.and_then(|walks| {
                                    walks.on_a_rope(|number| follower.entity(world, number))
                                }),
                                stood,
                            })
                        })
                        .collect();

                    Taken::is_answered(world, After { at, number: after }, &answers);
                }

                (Ok(_), None) => {}

                (Err(garbled), _) => {
                    tracing::warn!(?garbled, "where the host says one stands was not read");
                }
            },

            THAT_IS_ALL => {
                if let Some(follower) = &mut joined.follower {
                    follower.has_been_told_it_all(world);
                }
            }

            SEAT => match seat_read(rest) {
                Ok(seat) => {
                    joined.plays = seat;
                    joined.steps_answered = joined.steps_taken;
                    joined.figure = None;
                    Led::is_let_go(world);

                    match seat {
                        Some(player) => tracing::info!(
                            player = player.number(),
                            "the host plays what is held here as this player"
                        ),
                        None => tracing::info!(
                            "the host has no room for another player; what is held here plays nothing"
                        ),
                    }
                }

                Err(garbled) => {
                    tracing::warn!(?garbled, "the seat the host told was not read");
                }
            },

            RECORDED => {
                if let Err(why) = world.resource_mut::<Record>().is_told(rest) {
                    tracing::warn!(?why, "what the host recorded was not read");
                }
            }

            WORDS => self.hears_words(None, rest),
            _ => {}
        }
    }

    pub(super) fn joiner_takes_their_seat(&mut self, world: &mut World) {
        let Side::Joins(joined) = &mut self.side else {
            return;
        };

        let figure = joined
            .plays
            .filter(|_| joined.is_greeted)
            .and_then(|player| person_of(world, player));

        world.resource_mut::<Led>().own = joined.plays.filter(|_| joined.is_greeted);

        if figure == joined.figure {
            return;
        }

        joined.figure = figure;

        if let Some(eyes) = figure.and_then(|figure| eyes_of(world, figure)) {
            world.insert_resource(Seat {
                watches: Some(eyes),
                holds_the_pointer: true,
            });
        }
    }

    const fn plays_their_own_figure(&self) -> bool {
        matches!(&self.side, Side::Joins(joined) if joined.figure.is_some())
    }

    fn takes_a_step(&mut self, asked: &[Word], input: &Input) -> StepsOfEach {
        let Side::Joins(joined) = &mut self.side else {
            return StepsOfEach::new();
        };

        joined.has_stepped = true;
        joined.since_a_step = Duration::ZERO;

        let step = joined.stepped(asked, input);

        match joined.plays.filter(|_| joined.is_greeted) {
            Some(player) => vec![(player, vec![step])],
            None => StepsOfEach::new(),
        }
    }

    fn holds_while_nothing_steps(&mut self, asked: &[Word], input: &Input, passed: Duration) {
        let Side::Joins(joined) = &mut self.side else {
            return;
        };

        if std::mem::take(&mut joined.has_stepped) {
            return;
        }

        joined.since_a_step += passed;

        if joined.since_a_step >= STEP {
            joined.since_a_step = Duration::ZERO;
            joined.stepped(asked, input);
        }
    }

    pub(crate) fn answers(&mut self, answered: Answered) {
        if let Side::Joins(joined) = &mut self.side {
            joined.answers = Some(answered);
        }
    }

    pub(super) fn did(&mut self, step: &Stepped) {
        if let Side::Joins(joined) = &mut self.side
            && let Some(last) = joined.steps.back_mut()
            && last.number == step.number
        {
            last.clone_from(step);
        }
    }

    pub(super) fn tells_the_steps_taken(&mut self) {
        let Side::Joins(joined) = &mut self.side else {
            return;
        };

        if !joined.is_greeted || joined.steps_taken == joined.steps_told {
            return;
        }

        let written = input::written(joined.steps.make_contiguous());

        if written.left_out > 0 && !joined.has_said_what_is_left_out {
            joined.has_said_what_is_left_out = true;
            tracing::warn!(
                left_out = written.left_out,
                "some actions are not told to the host: their names are too long, or there are too many"
            );
        }

        joined.steps_told = joined.steps_taken;

        let server = joined.server;

        self.sends(server, Channel::Sequenced, STEPS, &written.bytes);
    }
}

impl Joined {
    pub(super) fn with(server: PeerId) -> Self {
        Self {
            server,
            is_met: false,
            is_greeted: false,
            is_answered: false,
            is_told_the_scene: false,
            goes: None,
            has_arrived_to_say: false,
            plays: None,
            presses: BTreeMap::new(),
            steps: VecDeque::new(),
            answers: None,
            steps_taken: 0,
            steps_told: 0,
            steps_answered: 0,
            has_stepped: false,
            since_a_step: Duration::ZERO,
            figure: None,
            follower: None,
            has_said_what_is_left_out: false,
            files: Compared::default(),
            voices: HeardBy::new(),
            voices_told: None,
            known_by: KnownBy::new(),
            talks: BTreeMap::new(),
        }
    }

    pub(super) fn goes_on(&self) -> Self {
        Self {
            server: self.server,
            is_met: self.is_met,
            is_greeted: self.is_greeted,
            is_answered: self.is_answered,
            is_told_the_scene: self.is_told_the_scene,
            goes: None,
            has_arrived_to_say: true,
            plays: self.plays,
            presses: self.presses.clone(),
            steps: VecDeque::new(),
            answers: None,
            steps_taken: self.steps_taken,
            steps_told: self.steps_taken,
            steps_answered: self.steps_taken,
            has_stepped: false,
            since_a_step: Duration::ZERO,
            figure: None,
            follower: None,
            has_said_what_is_left_out: self.has_said_what_is_left_out,
            files: Compared::default(),
            voices: self.voices.clone(),
            voices_told: self.voices_told.clone(),
            known_by: self.known_by.clone(),
            talks: self.talks.clone(),
        }
    }

    fn stepped(&mut self, asked: &[Word], input: &Input) -> Stepped {
        self.presses.retain(|action, _| asked.contains(action));

        let holds = asked
            .iter()
            .map(|action| {
                let now = input.now(action);
                let count = self.presses.entry(action.clone()).or_default();

                *count = count.wrapping_add(u8::from(now.pressed));

                (
                    action.clone(),
                    FromAfar {
                        held: now.held,
                        presses: *count,
                        by: now.by,
                    },
                )
            })
            .collect();

        self.steps_taken += 1;

        let step = Stepped {
            number: self.steps_taken,
            holds,
            answers: self.answers.take(),
            ..Stepped::default()
        };

        if step.answers.is_some() {
            for earlier in &mut self.steps {
                earlier.answers = None;
            }
        }

        self.steps.push_back(step.clone());

        self.lets_go_of_steps_told_enough();

        step
    }

    fn lets_go_of_steps_told_enough(&mut self) {
        let before_the_last_few = self
            .steps_taken
            .saturating_sub(input::MOST_STEPS_TOLD as u32);
        let answered = self.steps_answered;

        self.steps.retain(|step| {
            step.number > before_the_last_few || step.must_be_heard() && step.number > answered
        });

        while self.steps.len() > input::MOST_STEPS_TOLD + input::MOST_TOLD_UNTIL_HEARD {
            self.steps.pop_front();
        }
    }
}
