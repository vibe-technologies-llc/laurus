mod carried;
mod playing;
mod unheard;

use std::{collections::BTreeMap, mem, time::Duration};

use bevy_ecs::{
    entity::Entity, hierarchy::Children, query::Without, resource::Resource, world::World,
};
use laurus_audio::{Beat, Meter as AudioMeter, MeterChange, When};
use laurus_scene::{Clock, EvenAtRest, Id, Kind, Part, Value, is_out_of_play};
use laurus_script::{
    Call, Gives, Hook, Refusal, Refuses, Said, Takes, Verb, a_script_wrote, scripts_answer,
};

pub use self::{
    carried::{Carried, what_is_carried_goes_on},
    playing::{Heard, Playing},
    unheard::Unheard,
};
use crate::{cutscenes::Over, net::Net, regions::Afar};

pub const MUSIC: &str = "music";

const NOW: &str = "now";
const BEAT: &str = "beat";
const BAR: &str = "bar";
const END: &str = "end";
const WHENS: [&str; 4] = [NOW, BEAT, BAR, END];

const LONGEST: f64 = 1e9;
const LONGEST_FADE: f64 = 600.0;
const DECIBELS: Kind = Kind::number(-100.0, 60.0, "dB");
const FADES_OVER: Kind = Kind::number(0.0, LONGEST_FADE, "s");
const MOST_BEATS_TOLD_AT_ONCE: usize = 16;
const UNHEARD_ONCE_NOBODY_LISTENS_FOR: Duration = Duration::from_secs(1);
const BEFORE_ANY_BEAT: f64 = -1.0;

laurus_scene::part! {
    "music" => Music says "A piece of music, heard everywhere, made of the layers that hang from it; one piece plays at a time." {
        plays: bool = true, Kind::Flag, "Whether it is playing. One that begins goes over from the one that plays.";
        loops: bool = true, Kind::Flag, "Whether it begins again when it ends.";
        tempo: f32 = 120.0, Kind::number(1.0, 1000.0, "bpm"), "How many beats there are in a minute; the first falls where its files begin.";
        beats: u32 = 4, Kind::number(1.0, 64.0, ""), "How many beats there are in a bar.";
        loops_from: f64 = 0.0, Kind::number(0.0, LONGEST, "s"), "Where the loop begins; 0 is the beginning.";
        loops_to: f64 = 0.0, Kind::number(0.0, LONGEST, "s"), "Where the loop ends; 0 is the end of the piece.";
        decibels: f32 = 0.0, DECIBELS, "How loud all of it is; 0 is as it was recorded.";
        comes: String = BAR.to_owned(), Kind::OneOf(&WHENS), "When it comes in where another piece plays: now, on that one's next beat, on its next bar or at its end.";
        over: f32 = 0.0, FADES_OVER, "How many seconds it comes in over as the one before it goes, and goes over once it is stopped; 0 changes at once.";
        stinger: String = String::new(), Kind::Text, "A sound laid over the change as it comes in, begun with it to the sample.";
        rests: bool = false, Kind::Flag, "Whether it rests while the game is paused; music plays on unless it does.";
        carries: bool = false, Kind::Flag, "Whether it plays on into the scene gone to from this one, or into this one started over, until a piece there takes over.";
        seconds: f64 = 0.0, Kind::number(0.0, LONGEST, "s"), "Where in it it is, in seconds.";
    },
    shown: {
        "" [
            plays as "Playing",
            loops,
            seconds as "At" in 0.0 .. 600.0,
            rests as "Pauses too",
            carries as "Into next scene",
        ]
        "Beat" [
            tempo in 40.0 .. 240.0,
            beats as "Beats a bar",
            loops_from as "Loop from" in 0.0 .. 600.0,
            loops_to as "Loop to" in 0.0 .. 600.0,
        ]
        "Coming in" [
            comes as "Comes in on",
            over as "Over" in 0.0 .. 10.0,
            stinger,
        ]
        "Loudness" [
            decibels as "Volume" in -60.0 .. 20.0,
        ]
    }
}

laurus_scene::part! {
    "meter" => MeterChangePart says "A change of the music's tempo and beats from the bar it hangs on." {
        bar: u32 = 1, Kind::number(1.0, LONGEST, ""), "The bar from which this tempo and count of beats hold, counted from 1.";
        tempo: f32 = 120.0, Kind::number(1.0, 1000.0, "bpm"), "How many beats there are in a minute from this bar.";
        beats: u32 = 4, Kind::number(1.0, 64.0, ""), "How many beats there are in a bar from this bar.";
    },
    shown: {
        "" [
            bar as "From bar",
            tempo,
            beats as "Beats a bar",
        ]
    }
}

laurus_scene::part! {
    "layer" => Layer says "One file of the music it hangs from, heard in step with the others there." {
        file: String = String::new(), Kind::Text, "The layer's file, found beside the scene or among the sources, as long as the others and at the same rate.";
        share: f32 = 1.0, Kind::number(0.0, 1.0, ""), "How much of it is heard, from nothing at 0 to all of it at 1; what a follows beside it shows is taken of that.";
        over: f32 = 1.0, FADES_OVER, "How many seconds it takes to come in or to go.";
        decibels: f32 = 0.0, DECIBELS, "How loud it is beside the others; 0 is as it was recorded.";
        mind: String = String::new(), Kind::Entity, "Whose mind brings it in, while it is in the state said below.";
        state: String = String::new(), Kind::Text, "The state of that mind it is heard in.";
    },
    shown: {
        "" [
            file,
            share in 0.0 .. 1.0,
            over as "Fades over" in 0.0 .. 10.0,
            decibels as "Volume" in -60.0 .. 20.0,
        ]
        "Mind" [
            mind,
            state,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Struck {
    pub of: Entity,
    pub bar: u64,
    pub beat: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stands {
    pub seconds: f64,
    pub plays: bool,
}

const IS_OVER: Stands = Stands {
    seconds: 0.0,
    plays: false,
};

#[derive(Clone, Debug, Default, PartialEq, Resource)]
pub struct HeardOfMusic {
    pub leads: Option<Entity>,
    pub stands: BTreeMap<Entity, Stands>,
    pub meters: BTreeMap<Entity, AudioMeter>,
    pub over: Vec<Entity>,
    pub struck: Vec<Struck>,
    unheard_for: Duration,
}

pub(crate) fn meter_changes(world: &World, of: Entity) -> Vec<(String, MeterChange)> {
    let mut changes = world
        .get::<Children>(of)
        .into_iter()
        .flatten()
        .filter_map(|child| {
            let change = world.get::<MeterChangePart>(*child)?;
            let id = world
                .get::<Id>(*child)
                .map_or_else(|| format!("{child:?}"), |id| id.as_str().to_owned());

            Some((
                id,
                MeterChange {
                    bar: u64::from(change.bar),
                    tempo: f64::from(change.tempo),
                    beats: change.beats,
                },
            ))
        })
        .collect::<Vec<_>>();

    changes.sort_by(|(one, _), (other, _)| one.cmp(other));
    changes.sort_by_key(|(_, change)| change.bar);
    changes.truncate(laurus_audio::MOST_METER_CHANGES);
    changes
}

pub(crate) fn meter_of(world: &World, of: Entity, music: &Music) -> AudioMeter {
    if let Some(meter) = world.resource::<HeardOfMusic>().meters.get(&of) {
        return *meter;
    }

    let changes = meter_changes(world, of);
    let changes = changes
        .iter()
        .map(|(_, change)| *change)
        .collect::<Vec<_>>();

    AudioMeter::of(f64::from(music.tempo), music.beats).with_changes(&changes)
}

const PIECE: (&str, Takes) = ("music", Takes::Entity);

pub const VERBS: &[Verb] = &[
    Verb {
        name: "go_over",
        takes: &[PIECE, ("when", Takes::Text), ("seconds", Takes::Number)],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::Without, Refuses::Part],
        says: "Goes over from the music that plays to another: now, on the next beat or bar, or at its end, over so many seconds.",
        example: "let battle = make();\n\nbattle.music = #{ plays: false, tempo: 140.0 };\ngo_over(battle, \"bar\", 0.5);",
        does: go_over,
    },
    Verb {
        name: "beat_of",
        takes: &[PIECE],
        gives: Gives::OrNothing(&Gives::Table(&[
            ("bar", Gives::Count),
            ("beat", Gives::Count),
            ("into", Gives::Number),
        ])),
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Which bar a piece of music is in and which beat of it, both from 1, and how far into that beat it is, from 0 to 1; () while it does not play.",
        example: "let song = make();\n\nsong.music = #{};\n\nlet at = beat_of(song);\n\nif at != () && at.into < 0.2 {\n    print(`on beat ${at.beat} of bar ${at.bar}`);\n}",
        does: |world, call| {
            let entity = the_music(world, call)?;
            let music = world
                .get::<Music>(entity)
                .ok_or(Refusal::Without { part: Music::NAME })?;

            if !music.plays {
                return Ok(Said::Nothing);
            }

            let meter = meter_of(world, entity, music);
            let Beat { bar, beat, into } = meter.beat_at(music.seconds);

            Ok(Said::Table(
                [
                    ("bar", counted(bar)),
                    ("beat", counted(beat)),
                    ("into", Said::Number(into)),
                ]
                .map(|(name, said)| (name.to_owned(), said))
                .into(),
            ))
        },
    },
];

fn counted(count: u64) -> Said {
    Said::Count(i64::try_from(count).unwrap_or(i64::MAX))
}

fn when_of(comes: &str) -> When {
    match comes {
        NOW => When::AtOnce,
        BEAT => When::OnTheBeat,
        END => When::AtTheEnd,
        _ => When::OnTheBar,
    }
}

impl Music {
    pub fn meter(&self) -> AudioMeter {
        AudioMeter::of(f64::from(self.tempo), self.beats)
    }

    fn when(&self) -> When {
        when_of(&self.comes)
    }
}

fn the_music(world: &World, call: &Call<'_>) -> Result<Entity, Refusal> {
    let entity = call.entity(0)?;

    if world.get_entity(entity).is_err() {
        return Err(Refusal::Gone);
    }

    if world.get::<Music>(entity).is_none() {
        return Err(Refusal::Without { part: Music::NAME });
    }

    Ok(entity)
}

fn go_over(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let to = the_music(world, call)?;
    let when = Value::Text(call.text(1)?.to_owned());
    let over = Value::Number(call.number(2)?);

    let of_music = |source| Refusal::Part {
        part: Music::NAME,
        source,
    };

    let mut goes = world
        .get::<Music>(to)
        .cloned()
        .ok_or(Refusal::Without { part: Music::NAME })?;

    goes.set("comes", &when).map_err(of_music)?;
    goes.set("over", &over).map_err(of_music)?;
    goes.plays = true;

    let leads = world.resource::<HeardOfMusic>().leads;
    let mut all = world.query_filtered::<(Entity, &Music), EvenAtRest>();

    let waited: Vec<Entity> = all
        .iter(world)
        .filter(|(of, music)| music.plays && *of != to && Some(*of) != leads)
        .map(|(of, _)| of)
        .collect();

    world.entity_mut(to).insert(goes);
    a_script_wrote(world, to, Music::NAME, &["plays", "comes", "over"]);

    for waited in waited {
        if let Some(mut music) = world.get_mut::<Music>(waited) {
            music.plays = false;
        }

        a_script_wrote(world, waited, Music::NAME, &["plays"]);
    }

    Ok(Said::Nothing)
}

fn beats_between(meter: AudioMeter, lasts: f64, after: f64, until: f64) -> Vec<Beat> {
    if !meter.has_changes() && meter.loop_to() <= 0.0 {
        return old_beats_between(meter, lasts, after, until);
    }

    let mut struck = Vec::new();
    let mut at = after.max(0.0);

    if after < 0.0 && until >= 0.0 {
        struck.push(meter.beat_at(0.0));
        at = 1e-6;
    }

    while struck.len() < MOST_BEATS_TOLD_AT_ONCE {
        let next = meter.next_elapsed(When::OnTheBeat, at, lasts);

        if next > until || next <= at {
            break;
        }

        let beat = if meter.loop_to() > meter.loop_from() {
            meter.beat_at(meter.source_at(next))
        } else {
            meter.beat_at(next)
        };

        struck.push(beat);
        at = next;
    }

    struck
}

fn old_beats_between(meter: AudioMeter, lasts: f64, after: f64, until: f64) -> Vec<Beat> {
    let mut struck = Vec::new();
    let mut pass = (after.max(0.0) / lasts).floor();

    while pass * lasts <= until && struck.len() < MOST_BEATS_TOLD_AT_ONCE {
        let begins = pass * lasts;
        let first = (after - begins).max(0.0);
        let mut begun = meter.beats_begun_by(first);

        while struck.len() < MOST_BEATS_TOLD_AT_ONCE {
            let at = begun as f64 * meter.seconds_a_beat();

            if at >= lasts - meter.seconds_a_beat() * 1e-6 || begins + at > until {
                break;
            }

            if begins + at > after {
                struck.push(meter.beat(begun));
            }

            begun += 1;
        }

        pass += 1.0;
    }

    struck
}

impl HeardOfMusic {
    pub fn is_heard_by_someone(&mut self) {
        self.unheard_for = Duration::ZERO;
    }

    fn strikes(&mut self, of: Entity, beats: impl IntoIterator<Item = Beat>) {
        self.struck
            .extend(
                beats
                    .into_iter()
                    .map(|Beat { bar, beat, .. }| Struck { of, bar, beat }),
            );
        self.struck
            .drain(..self.struck.len().saturating_sub(MOST_BEATS_TOLD_AT_ONCE));
    }
}

fn stands_at(world: &mut World, of: Entity, stands: Stands) {
    if let Some(mut music) = world.get_mut::<Music>(of)
        && (music.seconds != stands.seconds || music.plays != stands.plays)
    {
        music.seconds = stands.seconds;
        music.plays = stands.plays;
    }
}

fn is_put(world: &mut World, of: Entity, stands: Stands) {
    stands_at(world, of, stands);
    world
        .resource_mut::<HeardOfMusic>()
        .stands
        .insert(of, stands);
}

fn is_over(world: &mut World, of: Entity) {
    if is_out_of_play(world, of) {
        world.resource_mut::<HeardOfMusic>().meters.remove(&of);
        return;
    }

    is_put(world, of, IS_OVER);

    let mut heard = world.resource_mut::<HeardOfMusic>();

    heard.meters.remove(&of);
    heard.over.push(of);
    world.get_resource_or_init::<Over>().hears_of(of);
}

pub(crate) fn is_as_on_the_tape(world: &mut World, taped: &HeardOfMusic) {
    for (of, stands) in &taped.stands {
        stands_at(world, *of, *stands);
    }

    for of in &taped.over {
        world.get_resource_or_init::<Over>().hears_of(*of);
    }

    world.insert_resource(HeardOfMusic {
        stands: BTreeMap::new(),
        over: Vec::new(),
        ..taped.clone()
    });
}

pub(crate) fn is_told(world: &mut World) -> HeardOfMusic {
    let mut heard = world.resource_mut::<HeardOfMusic>();

    let told = heard.clone();

    heard.stands.clear();
    heard.over.clear();

    told
}

fn plays_in_turn(world: &mut World) -> Vec<(Entity, Music)> {
    let mut all = world.query_filtered::<(Entity, Option<&Id>, &Music), Without<Afar>>();

    let mut playing: Vec<_> = all.iter(world).filter(|(.., music)| music.plays).collect();

    playing.sort_by(|(one, first_named, first), (other, then_named, then)| {
        then.seconds
            .total_cmp(&first.seconds)
            .then_with(|| first_named.cmp(then_named))
            .then_with(|| one.cmp(other))
    });
    playing
        .into_iter()
        .map(|(of, _, music)| (of, music.clone()))
        .collect()
}

fn is_told_by_a_host(world: &World) -> bool {
    world.get_resource::<Net>().is_some_and(Net::is_joined)
}

pub fn music_goes_on_unheard(world: &mut World) {
    if is_told_by_a_host(world) {
        return;
    }

    let clock = *world.resource::<Clock>();
    let mut heard = world.resource_mut::<HeardOfMusic>();

    let was_unheard_for = heard.unheard_for;

    heard.unheard_for += clock.passed_outside;

    if heard.unheard_for < UNHEARD_ONCE_NOBODY_LISTENS_FOR {
        return;
    }

    let passed = if was_unheard_for < UNHEARD_ONCE_NOBODY_LISTENS_FOR {
        heard.unheard_for
    } else {
        clock.passed_outside
    };
    let led = heard.leads;

    let playing = plays_in_turn(world);
    let next = playing
        .iter()
        .rfind(|(of, _)| Some(*of) != led)
        .or(playing.first())
        .cloned();

    for (of, _) in &playing {
        if next.as_ref().is_some_and(|(next, _)| next != of) {
            stands_at(world, *of, IS_OVER);
            world.get_resource_or_init::<Over>().hears_of(*of);
        }
    }

    world.resource_mut::<HeardOfMusic>().leads = next.as_ref().map(|(of, _)| *of);

    let Some((of, music)) = next else {
        return;
    };

    if clock.is_paused && music.rests {
        return;
    }

    let until = music.seconds + passed.as_secs_f64();
    let begins = Some(of) != led && music.seconds <= 0.0;
    let after = if begins {
        BEFORE_ANY_BEAT
    } else {
        music.seconds
    };
    let meter = meter_of(world, of, &music);

    if !clock.is_paused {
        world
            .resource_mut::<HeardOfMusic>()
            .strikes(of, beats_between(meter, f64::MAX, after, until));
    }

    stands_at(
        world,
        of,
        Stands {
            seconds: until.min(LONGEST),
            plays: true,
        },
    );
}

pub fn scripts_hear_the_beat(world: &mut World) {
    let struck = mem::take(&mut world.resource_mut::<HeardOfMusic>().struck);

    for Struck { of, bar, beat } in struck {
        scripts_answer(
            world,
            Hook::Beats,
            &[Said::Entity(of), counted(bar), counted(beat)],
        );
    }
}

#[cfg(test)]
mod tests;
