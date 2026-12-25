use bevy_ecs::{entity::Entity, world::World};
use glam::{DVec3, Vec3};
use laurus_interface::{Given, Interface, Label, Panel, Speech, Values, Words};
use laurus_render::{Area, Gpu, Overlay, View};
use laurus_scene::{Place, Standing};

use crate::{
    error::Result,
    interface::{
        Screen, inked,
        rows::{holds_as_many, says},
    },
    sliced::{Sight, Sliced},
    solid_lines::Segment,
    sound::told::{Ended, HeardSound, MOST_SOUNDS_TOLD, Muted, WhyNot},
    speech::{
        engine::{EngineWords, said_by_the_name},
        is_spoken_in,
    },
};

const FARTHEST_SHOWN: f32 = 2000.0;
const TIMES_AS_WIDE_AS_A_LINE: f32 = 1.5;
const DRAWN_AHEAD_OF_THE_EARS: f64 = 1.0;
const DRAWN_BELOW_THE_EARS: f64 = 0.45;
const POINTS_OF_A_DASH: f64 = 8.0;
const MOST_DASHES: usize = 48;
const POINTS_OF_A_TICK: f64 = 9.0;
const POINTS_OF_THE_SOFTEST_MARK: f64 = 5.0;
const POINTS_OF_THE_LOUDEST_MARK: f64 = 18.0;
const DECIBELS_OF_THE_SOFTEST: f32 = -60.0;
const SIZE_OF_THE_SOFTEST_WORDS: f32 = 14.0;
const SIZE_OF_THE_LOUDEST_WORDS: f32 = 22.0;
const SIZE_OF_WHAT_A_TICK_SAYS: f32 = 13.0;
const WIDTH_OF_A_LETTER_FOR_ITS_SIZE: f32 = 0.55;
const HEIGHT_OF_A_LINE_FOR_ITS_SIZE: f32 = 1.6;
const AROUND_WORDS: f32 = 6.0;
const ROUND: f32 = 6.0;
const BACKING: [f32; 3] = [0.012, 0.015, 0.021];
const BACKED_BY: f32 = 0.8;

const ROW: EngineWords = EngineWords::by("engine.making.heard.row");
const UNKNOWN: EngineWords = EngineWords::by("engine.making.heard.unnamed");
const HUM: EngineWords = EngineWords::by("engine.making.heard.hum");
const DECIBELS: EngineWords = EngineWords::by("engine.making.heard.decibels");
const AWAY: EngineWords = EngineWords::by("engine.making.heard.away");
const LOST_BY_DISTANCE: EngineWords = EngineWords::by("engine.making.heard.lost-by-distance");
const LOST_BETWEEN: EngineWords = EngineWords::by("engine.making.heard.lost-between");
const LOST_AT_THE_FACE: EngineWords = EngineWords::by("engine.making.heard.lost-at-the-face");
const LOST_BY_FACING: EngineWords = EngineWords::by("engine.making.heard.lost-by-facing");
const ROUND_IT: EngineWords = EngineWords::by("engine.making.heard.round");
const THROUGH: EngineWords = EngineWords::by("engine.making.heard.through");
const MET: EngineWords = EngineWords::by("engine.making.heard.met");
const NOT_HEARD: EngineWords = EngineWords::by("engine.making.heard.not-heard");
const MORE: EngineWords = EngineWords::by("engine.making.heard.more");
const NONE: EngineWords = EngineWords::by("engine.making.heard.none");
const NOT_PLAYING: EngineWords = EngineWords::by("engine.making.heard.why.not-playing");
const RAN_OUT: EngineWords = EngineWords::by("engine.making.heard.why.ran-out");
const FADED_AND_STOPPED: EngineWords = EngineWords::by("engine.making.heard.why.faded-and-stopped");
const TOO_SOON: EngineWords = EngineWords::by("engine.making.heard.why.too-soon");
const MISSING: EngineWords = EngineWords::by("engine.making.heard.why.missing");
const NAMES_NO_FILE: EngineWords = EngineWords::by("engine.making.heard.why.names-no-file");
const NOTHING_OF_THE_STORM: EngineWords =
    EngineWords::by("engine.making.heard.why.nothing-of-the-storm");
const BEING_READ: EngineWords = EngineWords::by("engine.making.heard.why.being-read");
const VIDEO_PAUSED: EngineWords = EngineWords::by("engine.making.heard.why.video-paused");
const WORLD_PAUSED: EngineWords = EngineWords::by("engine.making.heard.why.world-paused");
const TIME_STOPPED: EngineWords = EngineWords::by("engine.making.heard.why.time-stopped");
const ALL_TURNED_DOWN: EngineWords = EngineWords::by("engine.making.heard.why.all-turned-down");
const GROUP_TURNED_DOWN: EngineWords = EngineWords::by("engine.making.heard.why.group-turned-down");
const PLAY_MUTED: EngineWords = EngineWords::by("engine.making.heard.why.play-muted");
const ONLY_UNDER_WATER: EngineWords = EngineWords::by("engine.making.heard.why.only-under-water");
const FADED_OUT: EngineWords = EngineWords::by("engine.making.heard.why.faded-out");
const TOO_QUIET: EngineWords = EngineWords::by("engine.making.heard.why.too-quiet");
const AT_ONCE: EngineWords = EngineWords::by("engine.making.heard.why.at-once");
const LOUDER_TOOK_THE_VOICES: EngineWords =
    EngineWords::by("engine.making.heard.why.louder-took-the-voices");
const NO_VOICE_FREE: EngineWords = EngineWords::by("engine.making.heard.why.no-voice-free");
const NOT_BROUGHT_IN: EngineWords = EngineWords::by("engine.making.heard.why.not-brought-in");
const WAITS_TO_COME_IN: EngineWords = EngineWords::by("engine.making.heard.why.waits-to-come-in");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeardInk {
    Heard,
    ShutOff,
    Silent,
    Met,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ears {
    pub at: DVec3,
    pub ahead: Vec3,
    pub up: Vec3,
}

struct Placed {
    at: DVec3,
    says: String,
    size: f32,
    ink: HeardInk,
}

const fn coloured(ink: HeardInk) -> [f32; 3] {
    match ink {
        HeardInk::Heard => [0.1, 0.9, 0.35],
        HeardInk::ShutOff => [1.0, 0.45, 0.02],
        HeardInk::Silent => [0.45, 0.5, 0.6],
        HeardInk::Met => [0.9, 0.9, 0.95],
    }
}

fn filled(words: EngineWords, speech: &Speech, values: &[(&str, String)]) -> String {
    let values: Values = values
        .iter()
        .map(|(name, said)| ((*name).to_owned(), Given::Text(said.clone())))
        .collect();

    words.said_with(speech, &values)
}

fn in_tenths(number: impl Into<f64>) -> String {
    let number: f64 = number.into();

    format!("{number:.1}")
}

pub fn why_in_words(speech: &Speech, why: WhyNot) -> String {
    let plain = match why {
        WhyNot::NotPlaying => NOT_PLAYING,
        WhyNot::Ended(Ended::RanOut) => RAN_OUT,
        WhyNot::Ended(Ended::FadedOut) => FADED_AND_STOPPED,

        WhyNot::Ended(Ended::TooSoon { apart }) => {
            return filled(TOO_SOON, speech, &[("seconds", in_tenths(apart))]);
        }

        WhyNot::Ended(Ended::Missing) => MISSING,
        WhyNot::NamesNoFile => NAMES_NO_FILE,
        WhyNot::NothingOfTheStorm => NOTHING_OF_THE_STORM,
        WhyNot::BeingRead => BEING_READ,
        WhyNot::VideoPaused => VIDEO_PAUSED,
        WhyNot::WorldPaused => WORLD_PAUSED,
        WhyNot::TimeStopped => TIME_STOPPED,
        WhyNot::Muted(Muted::Everything) => ALL_TURNED_DOWN,
        WhyNot::Muted(Muted::ItsGroup) => GROUP_TURNED_DOWN,
        WhyNot::Muted(Muted::ThePlay) => PLAY_MUTED,
        WhyNot::OnlyUnderWater => ONLY_UNDER_WATER,
        WhyNot::FadedOut => FADED_OUT,
        WhyNot::TooQuiet => TOO_QUIET,

        WhyNot::AtOnce { most } => {
            return filled(AT_ONCE, speech, &[("most", most.to_string())]);
        }

        WhyNot::LouderTookTheVoices => LOUDER_TOOK_THE_VOICES,
        WhyNot::NoVoiceFree => NO_VOICE_FREE,
        WhyNot::NotBroughtIn => NOT_BROUGHT_IN,
        WhyNot::WaitsToComeIn => WAITS_TO_COME_IN,
    };

    plain.said_by(speech)
}

fn stuff_of(speech: &Speech, named: &str) -> String {
    said_by_the_name(speech, "making.heard.stuff", named).unwrap_or_else(|| named.to_owned())
}

fn file_of(speech: &Speech, row: &HeardSound) -> String {
    if row.file.is_empty() {
        HUM.said_by(speech)
    } else {
        row.file.lines().next().unwrap_or_default().to_owned()
    }
}

fn state_of(speech: &Speech, row: &HeardSound) -> Option<String> {
    let decibels = row
        .decibels
        .map(|decibels| filled(DECIBELS, speech, &[("decibels", in_tenths(decibels))]));

    match row.why_not {
        Some(why) => Some(filled(
            NOT_HEARD,
            speech,
            &[("why", why_in_words(speech, why))],
        )),
        None => decibels,
    }
}

pub fn said_of_a_sound(speech: &Speech, row: &HeardSound) -> String {
    let who = row
        .id
        .as_ref()
        .map_or_else(|| UNKNOWN.said_by(speech), ToString::to_string);
    let mut said = vec![filled(
        ROW,
        speech,
        &[("who", who), ("file", file_of(speech, row))],
    )];

    if let Some(stood) = row.stood {
        said.push(filled(AWAY, speech, &[("metres", in_tenths(stood.metres))]));
    }

    if row.why_not.is_some()
        && let Some(decibels) = row.decibels
    {
        said.push(filled(
            DECIBELS,
            speech,
            &[("decibels", in_tenths(decibels))],
        ));
    }

    said.extend(state_of(speech, row));

    if let Some(losses) = row.losses {
        let lost = [
            (LOST_BY_DISTANCE, losses.by_distance),
            (LOST_BETWEEN, losses.by_what_lies_between),
            (LOST_AT_THE_FACE, losses.by_the_waters_face),
            (LOST_BY_FACING, losses.by_facing),
        ];

        said.extend(
            lost.into_iter()
                .filter(|(_, decibels)| decibels.abs() >= 0.05)
                .map(|(words, decibels)| {
                    filled(words, speech, &[("decibels", in_tenths(decibels))])
                }),
        );
    }

    if row.round.is_some() {
        said.push(ROUND_IT.said_by(speech));
    }

    if !row.between.is_empty() {
        let met: Vec<String> = row
            .between
            .iter()
            .map(|between| {
                let thing = between
                    .thing
                    .as_ref()
                    .map_or_else(|| UNKNOWN.said_by(speech), ToString::to_string);

                filled(
                    MET,
                    speech,
                    &[
                        ("thing", thing),
                        ("stuff", stuff_of(speech, between.stuff.name())),
                    ],
                )
            })
            .collect();

        said.push(filled(THROUGH, speech, &[("things", met.join(", "))]));
    }

    said.join(", ")
}

pub fn said_of_sounds(speech: &Speech, rows: &[HeardSound]) -> Vec<String> {
    if rows.is_empty() {
        return vec![NONE.said_by(speech)];
    }

    let mut said: Vec<String> = rows
        .iter()
        .take(MOST_SOUNDS_TOLD)
        .map(|row| said_of_a_sound(speech, row))
        .collect();

    said.extend(more_than_told(speech, rows.len()));
    said
}

fn more_than_told(speech: &Speech, many: usize) -> Option<String> {
    let more = many.saturating_sub(MOST_SOUNDS_TOLD);

    (more > 0).then(|| filled(MORE, speech, &[("count", more.to_string())]))
}

pub fn rows_of_the_corner(speech: &Speech, rows: &[HeardSound]) -> Vec<String> {
    rows.iter()
        .take(MOST_SOUNDS_TOLD)
        .filter(|row| row.stood.is_none())
        .map(|row| said_of_a_sound(speech, row))
        .chain(more_than_told(speech, rows.len()))
        .collect()
}

fn share_of_loudness(row: &HeardSound) -> f32 {
    let decibels = row
        .why_not
        .is_none()
        .then_some(row.decibels)
        .flatten()
        .unwrap_or(DECIBELS_OF_THE_SOFTEST);

    1.0 - (decibels / DECIBELS_OF_THE_SOFTEST).clamp(0.0, 1.0)
}

fn ink_of(row: &HeardSound) -> HeardInk {
    if row.why_not.is_none() {
        HeardInk::Heard
    } else {
        HeardInk::Silent
    }
}

fn dashed([from, to]: Segment, metres: f64, into: &mut Vec<(Segment, HeardInk)>) {
    let long = from.distance(to);
    let dashes = ((long / metres.max(f64::EPSILON) / 2.0).ceil() as usize).clamp(1, MOST_DASHES);
    let each = 1.0 / (dashes * 2 - 1) as f64;

    into.extend((0..dashes).map(|dash| {
        let begins = (dash * 2) as f64 * each;

        (
            [begins, begins + each].map(|share| from.lerp(to, share.min(1.0))),
            HeardInk::ShutOff,
        )
    }));
}

fn cross(at: DVec3, half: f64, ink: HeardInk, into: &mut Vec<(Segment, HeardInk)>) {
    let arms = [DVec3::new(1.0, 1.0, 0.0), DVec3::new(1.0, -1.0, 0.0)];

    into.extend(
        arms.map(|arm| ([at - arm * half, at + arm * half], ink))
            .into_iter()
            .chain([([at - DVec3::Z * half, at + DVec3::Z * half], ink)]),
    );
}

fn diamond(at: DVec3, half: f64, into: &mut Vec<(Segment, HeardInk)>) {
    let corners = [
        DVec3::X,
        DVec3::Y,
        DVec3::Z,
        -DVec3::X,
        -DVec3::Y,
        -DVec3::Z,
    ];

    for (first, one) in corners.iter().enumerate() {
        for other in &corners[first + 1..] {
            if (*one + *other).length_squared() > 0.0 {
                into.push(([at + *one * half, at + *other * half], HeardInk::Heard));
            }
        }
    }
}

pub fn lines_of_heard(
    rows: &[HeardSound],
    ears: Ears,
    metres_a_point: &dyn Fn(DVec3) -> f64,
) -> Vec<(Segment, HeardInk)> {
    let start = ears.at + ears.ahead.as_dvec3().normalize_or_zero() * DRAWN_AHEAD_OF_THE_EARS
        - ears.up.as_dvec3().normalize_or_zero() * DRAWN_BELOW_THE_EARS;
    let mut lines = Vec::new();

    for row in rows.iter().take(MOST_SOUNDS_TOLD) {
        let Some(stood) = row.stood else {
            continue;
        };
        let source = stood.at;
        let ink = ink_of(row);

        if row.decibels.is_some() {
            if let Some(round) = row.round {
                lines.push(([source, round], ink));
                lines.push(([round, start], ink));
            } else {
                let mut met: Vec<DVec3> = row.between.iter().map(|between| between.at).collect();

                met.sort_by(|one, other| {
                    one.distance_squared(source)
                        .total_cmp(&other.distance_squared(source))
                });

                match met.split_first() {
                    None => lines.push(([source, start], ink)),

                    Some((first, rest)) => {
                        lines.push(([source, *first], HeardInk::Heard));

                        let shut: Vec<DVec3> = [*first]
                            .into_iter()
                            .chain(rest.iter().copied())
                            .chain([start])
                            .collect();

                        for ends in shut.windows(2) {
                            let metres = POINTS_OF_A_DASH * metres_a_point(ends[0]);

                            dashed([ends[0], ends[1]], metres, &mut lines);
                        }
                    }
                }
            }
        }

        for between in &row.between {
            let half = POINTS_OF_A_TICK / 2.0 * metres_a_point(between.at);

            cross(between.at, half, HeardInk::Met, &mut lines);
        }

        let loud = f64::from(share_of_loudness(row));
        let points = POINTS_OF_THE_SOFTEST_MARK
            + (POINTS_OF_THE_LOUDEST_MARK - POINTS_OF_THE_SOFTEST_MARK) * loud;
        let half = points * metres_a_point(source);

        if row.why_not.is_none() {
            diamond(source, half, &mut lines);
        } else {
            cross(source, half, HeardInk::Silent, &mut lines);
        }
    }

    lines
}

fn labels_of(speech: &Speech, rows: &[HeardSound]) -> Vec<Placed> {
    let mut of_sounds = Vec::new();
    let mut of_what_is_met = Vec::new();

    for row in rows.iter().take(MOST_SOUNDS_TOLD) {
        let Some(stood) = row.stood else {
            continue;
        };
        let loud = share_of_loudness(row);
        let state = state_of(speech, row).unwrap_or_default();

        of_sounds.push(Placed {
            at: stood.at,
            says: format!("{} · {state}", file_of(speech, row)),
            size: SIZE_OF_THE_SOFTEST_WORDS
                + (SIZE_OF_THE_LOUDEST_WORDS - SIZE_OF_THE_SOFTEST_WORDS) * loud,
            ink: ink_of(row),
        });
        of_what_is_met.extend(row.between.iter().map(|between| Placed {
            at: between.at,
            says: stuff_of(speech, between.stuff.name()),
            size: SIZE_OF_WHAT_A_TICK_SAYS,
            ink: HeardInk::Met,
        }));
    }

    of_sounds.extend(of_what_is_met);
    of_sounds
}

pub fn kept_apart(boxes: &[[f32; 4]]) -> Vec<bool> {
    let mut kept: Vec<[f32; 4]> = Vec::new();

    boxes
        .iter()
        .map(|&[left, top, right, bottom]| {
            let is_clear = kept.iter().all(|&[from, above, to, below]| {
                right <= from || left >= to || bottom <= above || top >= below
            });

            if is_clear {
                kept.push([left, top, right, bottom]);
            }

            is_clear
        })
        .collect()
}

fn room_of(label: &Placed, [across, down]: [f32; 2], larger: f32) -> [f32; 4] {
    let size = label.size * larger;
    let wide = label.says.chars().count() as f32 * size * WIDTH_OF_A_LETTER_FOR_ITS_SIZE;
    let high = size * HEIGHT_OF_A_LINE_FOR_ITS_SIZE;

    [across - wide / 2.0, down - high, across + wide / 2.0, down]
}

pub struct Audibly {
    lines: Sliced,
    screen: Screen,
    world: World,
    labels: Vec<Entity>,
}

impl Audibly {
    pub fn new(gpu: &Gpu, screen: Screen) -> Self {
        let mut world = World::new();

        world.insert_resource(Interface::default());

        Self {
            lines: Sliced::new(gpu),
            screen,
            world,
            labels: Vec::new(),
        }
    }

    pub fn follow(
        &mut self,
        rows: Option<&[HeardSound]>,
        ears: Ears,
        metres_a_point: &dyn Fn(DVec3) -> f64,
        (world_in, view): (Area, &View),
        (speech, larger): (&Speech, f32),
    ) -> Result<()> {
        self.lines.shows(rows.is_some())?;

        let Some(rows) = rows else {
            return Ok(());
        };

        let mut sight = Sight::of(view, world_in, FARTHEST_SHOWN);

        for (ends, ink) in lines_of_heard(rows, ears, metres_a_point) {
            sight.adds_a_line(ends, TIMES_AS_WIDE_AS_A_LINE, inked(coloured(ink)));
        }

        self.lines.takes(sight);
        is_spoken_in(&mut self.world, speech.clone());
        self.world.resource_mut::<Interface>().writes_larger(larger);
        self.writes_in_the_world(labels_of(speech, rows), (world_in, view), larger);
        self.screen.shows(&mut self.world, world_in, view)
    }

    fn writes_in_the_world(
        &mut self,
        labels: Vec<Placed>,
        (world_in, view): (Area, &View),
        larger: f32,
    ) {
        let seen: Vec<(Placed, [f32; 2])> = labels
            .into_iter()
            .filter_map(|label| {
                let on_screen = view.on_screen(label.at, world_in.size)?;

                Some((label, on_screen.at))
            })
            .collect();
        let rooms: Vec<[f32; 4]> = seen
            .iter()
            .map(|(label, at)| room_of(label, *at, larger))
            .collect();

        let written: Vec<Placed> = seen
            .into_iter()
            .zip(kept_apart(&rooms))
            .filter_map(|((label, _), is_kept)| is_kept.then_some(label))
            .collect();

        holds_as_many(
            &mut self.world,
            &mut self.labels,
            written.len(),
            |world, _| {
                let backed = Panel {
                    stands: "bottom".to_owned(),
                    within: AROUND_WORDS,
                    colour: BACKING,
                    opacity: BACKED_BY,
                    round: ROUND,
                    ..Panel::default()
                };

                world.spawn((backed, Label::default())).id()
            },
        );

        for (entity, label) in self.labels.iter().zip(written) {
            let standing = Standing::default().with(&Place {
                at: label.at.to_array(),
                ..Place::default()
            });

            self.world.entity_mut(*entity).insert(standing);
            says(
                &mut self.world,
                *entity,
                Words {
                    says: label.says,
                    size: label.size,
                    colour: coloured(label.ink),
                    wraps: false,
                    ..Words::default()
                },
            );
        }
    }

    pub fn overlays(&self) -> impl Iterator<Item = Overlay<'_>> {
        let lines = self.lines.overlay();
        let words = lines.is_some().then(|| self.screen.overlay());

        lines.into_iter().chain(words)
    }
}
