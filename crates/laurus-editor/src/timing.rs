mod keying;
mod ringing;
mod typing;

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use laurus_core::MOST_POINTS;
use laurus_runtime::{
    Act, Cue, Cutscene, Dolly, Lane, Line, Prompt, Recording, Shot, Sound, Video,
};
use laurus_scene::{
    Id, Key, Keyed, Keys, Kind, LONGEST_CUTSCENE, Onward, Part, Parts, Place, Point, Standing,
    Unkeyed, Value, View as Seen, Written,
};

use self::ringing::Spoken;
pub use self::{keying::Keying, ringing::Rings, typing::AtTheMoment};
use crate::{
    bending,
    camera::rounded,
    document::{Document, Hand},
    graphing::{called, hung_from},
    moving::{CLIP, MOTION},
    panels::inspector::names_a_file,
};

pub const MAKES_A_CUTSCENE: &str = "make a cutscene";
pub const ADDS_A_SHOT: &str = "add a shot";
pub const ADDS_AN_ACT: &str = "add an act";
pub const ADDS_A_CUE: &str = "add a cue";
pub const ADDS_A_LINE: &str = "add a line";
pub const ADDS_A_PROMPT: &str = "add a prompt";
pub const ADDS_A_LANE: &str = "add a lane";
pub const ADDS_A_DOLLY: &str = "add a dolly";
pub const ADDS_A_POINT: &str = "add a point";
pub const MOVES_ON_THE_TIMELINE: &str = "move on the timeline";
pub const TRIMS: &str = "trim";
pub const SETS_THE_END: &str = "set the end of the cutscene";
pub const SETS_A_KEY: &str = "set a key";
pub const MOVES_A_KEY: &str = "move a key";
pub const SMOOTHS_A_KEY: &str = "smooth a key";
pub const BENDS_A_KEY: &str = "bend a key";
pub const REMOVES_A_KEY: &str = "remove a key";
const BEGINS: &str = "begins";
const LASTS: &str = "lasts";
const KEYS: &str = "keys";
const PARTS_LAID: [&str; 5] = [Shot::NAME, Act::NAME, Cue::NAME, Line::NAME, Prompt::NAME];
const PARTS_OF_A_TIMELINE: [&str; 9] = [
    Cutscene::NAME,
    Shot::NAME,
    Dolly::NAME,
    Point::NAME,
    Act::NAME,
    Cue::NAME,
    Line::NAME,
    Prompt::NAME,
    Lane::NAME,
];
const A_LINE_SAYS: &str = "What is said";
const A_PROMPT_TELLS: &str = "now";
const LEAST_SECONDS: f64 = 0.05;
const MILLISECONDS: f64 = 1000.0;
const TENTHS: f64 = 10.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Track {
    Shots,
    Lines,
    Acts(String),
    Cues(String),
    Prompts,
    Lane(Id),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ends {
    ByItself,
    WithWhatItPlays,
    WithTheNext(Id),
    WithTheCutscene,
    AtOnce,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Played {
    by: String,
    sound: Box<Sound>,
    recordings: Recordings,
}

pub type Recordings = BTreeMap<String, Arc<Recording>>;

#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub id: Id,
    pub part: &'static str,
    pub named: String,
    pub from: f64,
    pub to: f64,
    pub eases_over: f64,
    pub ends: Ends,
    pub depth: u16,
    pub plays: Option<Played>,
    pub rings: Option<Rings>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub track: Track,
    pub named: String,
    pub bars: Vec<Bar>,
    pub keys: Result<Keys, Unkeyed>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Timeline {
    pub cutscene: Id,
    pub lasts: f64,
    pub comes_back_over: f64,
    pub rows: Vec<Row>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Begins,
    Ends,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyOfALane {
    pub lane: Id,
    pub thousandths: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Lays {
    Shot(Standing, Seen),
    Act { of: Id, clip: String },
    Cue { of: Id },
    Line,
    Prompt,
    Lane { of: Option<Id>, sets: Sets },
    Dolly(Vec<Standing>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sets {
    pub part: String,
    pub field: String,
}

impl KeyOfALane {
    pub fn new(lane: &Id, at: f64) -> Self {
        Self {
            lane: lane.clone(),
            thousandths: (at * MILLISECONDS).round() as u32,
        }
    }

    pub fn is_at(&self, at: f64) -> bool {
        (at * MILLISECONDS).round() as u32 == self.thousandths
    }

    pub fn within(&self, keys: &Keys) -> Option<usize> {
        keys.iter().position(|key| self.is_at(key.at))
    }

    pub fn goes_where_it_is_written(&mut self, document: &Document, written: &Value) {
        let Value::Text(written) = written else {
            return;
        };
        let (Some(held), Ok(keys)) = (keys_held(document, &self.lane), Keys::read(written)) else {
            return;
        };

        let is_new = |key: &&Key| held.iter().all(|held| held.at != key.at);

        if self.within(&keys).is_none()
            && let Some(moved) = keys.iter().find(is_new)
        {
            *self = Self::new(&self.lane, moved.at);
        }
    }
}

impl Row {
    fn of_bars(track: Track, named: String, bars: Vec<Bar>) -> Self {
        Self {
            track,
            named,
            bars: apart(bars),
            keys: Ok(Keys::default()),
        }
    }

    pub fn deep(&self) -> u16 {
        self.bars.iter().map(|bar| bar.depth + 1).max().unwrap_or(1)
    }
}

impl Played {
    fn of((id, written): (&Id, &Written), turn: u32, recordings: &Recordings) -> Option<Self> {
        let sound = written
            .part::<Sound>()
            .filter(|sound| !sound.file.is_empty())
            .or_else(|| {
                let video = written.part::<Video>()?;

                Some(Sound {
                    file: video.file,
                    loops: video.loops,
                    ..Sound::default()
                })
            })?;

        Some(Self {
            by: id.to_string(),
            recordings: sound
                .files()
                .each()
                .filter_map(|file| Some((file.to_owned(), Arc::clone(recordings.get(file)?))))
                .collect(),
            sound: Box::new(sound.at_turn(turn)),
        })
    }

    fn heard_at(&self, seconds: f64) -> Option<(&Recording, Sound, f64)> {
        let come = self.sound.come_to(&self.by, seconds, |file| {
            self.recordings.get(file).map(|recording| recording.lasts)
        })?;

        Some((
            self.recordings.get(&come.sound.file)?,
            come.sound,
            come.seconds,
        ))
    }

    fn lasts_as_named_and_as_heard(&self) -> Option<(f64, f64)> {
        let (recording, sound, _) = self.heard_at(0.0)?;
        let pace = f64::from(sound.pitch);

        Some((recording.lasts_as_named / pace, recording.lasts / pace))
    }

    fn lasts(&self) -> Option<f64> {
        if self.sound.loops {
            return None;
        }

        self.lasts_as_named_and_as_heard()
            .map(|(as_named, _)| as_named)
    }

    pub fn is_as_loud_as(&self, from: f64, to: f64) -> f32 {
        let Some((recording, sound, since)) = self.heard_at(from) else {
            return 0.0;
        };
        let Some(envelope) = recording
            .envelope
            .as_ref()
            .filter(|envelope| envelope.loudest() > 0.0)
        else {
            return 0.0;
        };
        let pace = f64::from(sound.pitch);

        let begins = if sound.loops {
            (since * pace).rem_euclid(recording.lasts)
        } else {
            since * pace
        };
        let ends = begins + (to - from) * pace;

        envelope.loudest_between(begins, ends) / envelope.loudest()
    }
}

impl Bar {
    pub fn has_an_end_to_trim(&self) -> bool {
        match self.ends {
            Ends::ByItself | Ends::WithWhatItPlays | Ends::WithTheNext(_) => true,
            Ends::WithTheCutscene => self.part == Cue::NAME,
            Ends::AtOnce => false,
        }
    }
}

fn apart(mut bars: Vec<Bar>) -> Vec<Bar> {
    let mut taken: Vec<f64> = Vec::new();

    for bar in &mut bars {
        let free = taken.iter().position(|until| *until <= bar.from);
        let depth = free.unwrap_or_else(|| {
            taken.push(0.0);
            taken.len() - 1
        });

        taken[depth] = bar.to.max(bar.from + LEAST_SECONDS);
        bar.depth = depth as u16;
    }

    bars
}

pub fn exact(seconds: f64) -> f64 {
    (seconds * MILLISECONDS).round() / MILLISECONDS
}

pub fn to_a_tenth(seconds: f64) -> f64 {
    (seconds * TENTHS).round() / TENTHS
}

fn said_or(said: &str, otherwise: &str) -> String {
    if said.is_empty() {
        otherwise.to_owned()
    } else {
        said.to_owned()
    }
}

fn name_of(id: &Id, written: &Written) -> String {
    written.name.clone().unwrap_or_else(|| id.to_string())
}

fn found<'a>(document: &'a Document, asking: &Id, name: &str) -> Option<(Id, &'a Written)> {
    let entities = &document.scene().entities;

    Id::new(name)?
        .may_mean_to(Some(asking))
        .find_map(|id| entities.get_key_value(&id))
        .map(|(id, written)| (id.clone(), written))
}

fn lying<'a, T: Part>(
    document: &'a Document,
    below: &[&'a Id],
    begins: impl Fn(&T) -> f64,
) -> Vec<(&'a Id, &'a Written, T)> {
    let entities = &document.scene().entities;
    let mut lying: Vec<_> = below
        .iter()
        .filter_map(|id| {
            let written = entities.get(*id)?;

            Some((*id, written, written.part::<T>()?))
        })
        .collect();

    lying.sort_by(|(one_id, _, one), (other_id, _, other)| {
        begins(one)
            .total_cmp(&begins(other))
            .then_with(|| one_id.cmp(other_id))
    });

    lying
}

fn until_the_next(mut bars: Vec<Bar>, lasts: f64) -> Vec<Bar> {
    for at in 0..bars.len() {
        let next = bars.get(at + 1).map(|next| (next.from, next.id.clone()));

        (bars[at].to, bars[at].ends) = match next {
            Some((begins, id)) => (begins, Ends::WithTheNext(id)),
            None => (lasts.max(bars[at].from), Ends::WithTheCutscene),
        };
    }

    bars
}

pub fn cutscenes(document: &Document) -> impl Iterator<Item = (&Id, &Written)> {
    document
        .scene()
        .entities
        .iter()
        .filter(|(_, written)| written.parts.contains_key(Cutscene::NAME))
}

pub fn cutscene_of(document: &Document, id: &Id) -> Option<Id> {
    let entities = &document.scene().entities;
    let mut next = Some(id);

    while let Some(id) = next {
        let written = entities.get(id)?;

        if written.parts.contains_key(Cutscene::NAME) {
            return Some(id.clone());
        }

        next = written.parent.as_ref();
    }

    None
}

pub fn dolly_of(document: &Document, id: &Id) -> Option<Id> {
    let entities = &document.scene().entities;
    let written = entities.get(id)?;

    if written.parts.contains_key(Dolly::NAME) {
        return Some(id.clone());
    }

    if written.parts.contains_key(Point::NAME) {
        let parent = written.parent.as_ref()?;

        return dolly_of_the_very(entities.get(parent)?).then(|| parent.clone());
    }

    let shot = written.part::<Shot>()?;
    let (dolly, written) = found(document, id, &shot.along)?;

    dolly_of_the_very(written).then_some(dolly)
}

fn dolly_of_the_very(written: &Written) -> bool {
    written.parts.contains_key(Dolly::NAME)
}

pub fn has(document: &Document, id: &Id, part: &str) -> bool {
    document
        .scene()
        .entities
        .get(id)
        .is_some_and(|written| written.parts.contains_key(part))
}

pub fn is_of_a_timeline(part: &str) -> bool {
    PARTS_OF_A_TIMELINE.contains(&part)
}

pub const fn can_be_keyed(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Flag
            | Kind::Number { .. }
            | Kind::Place
            | Kind::Turn
            | Kind::Size
            | Kind::Colour
            | Kind::Channels { .. }
    )
}

fn named_after(document: &Document, asking: &Id, name: &str, otherwise: &str) -> String {
    match found(document, asking, name) {
        Some((id, written)) => name_of(&id, written),
        None => said_or(name, otherwise),
    }
}

impl Timeline {
    pub fn of(document: &Document, cutscene: &Id, recordings: &Recordings) -> Option<Self> {
        let said = document
            .scene()
            .entities
            .get(cutscene)?
            .part::<Cutscene>()?;
        let children = document.children();
        let below = children.get(&Some(cutscene)).cloned().unwrap_or_default();
        let lasts = said.lasts;

        let bar = |id: &Id, part, named, from, to, ends| Bar {
            id: id.clone(),
            part,
            named,
            from,
            to,
            eases_over: 0.0,
            ends,
            depth: 0,
            plays: None,
            rings: None,
        };
        let mut rows = Vec::new();

        let shots: Vec<Bar> = lying(document, &below, |shot: &Shot| shot.begins)
            .into_iter()
            .map(|(id, written, shot)| Bar {
                eases_over: shot.eases_over,
                ..bar(
                    id,
                    Shot::NAME,
                    name_of(id, written),
                    shot.begins,
                    lasts,
                    Ends::WithTheCutscene,
                )
            })
            .collect();
        let lines: Vec<Bar> = lying(document, &below, |line: &Line| line.begins)
            .into_iter()
            .map(|(id, _, line)| {
                bar(
                    id,
                    Line::NAME,
                    said_or(&line.says, &line.key),
                    line.begins,
                    line.begins + line.lasts,
                    Ends::ByItself,
                )
            })
            .collect();
        let prompts: Vec<Bar> = lying(document, &below, |prompt: &Prompt| prompt.begins)
            .into_iter()
            .map(|(id, _, prompt)| {
                bar(
                    id,
                    Prompt::NAME,
                    prompt.tells,
                    prompt.begins,
                    prompt.begins,
                    Ends::AtOnce,
                )
            })
            .collect();

        let mut acts: BTreeMap<String, Vec<Bar>> = BTreeMap::new();
        let mut cues: BTreeMap<String, Vec<Bar>> = BTreeMap::new();
        let mut turns: BTreeMap<Id, u32> = BTreeMap::new();

        for (id, _, act) in lying(document, &below, |act: &Act| act.begins) {
            acts.entry(act.of).or_default().push(Bar {
                eases_over: f64::from(act.blends_over),
                ..bar(
                    id,
                    Act::NAME,
                    said_or(&act.clip, "no clip"),
                    act.begins,
                    lasts,
                    Ends::WithTheCutscene,
                )
            });
        }

        let mut spoken = Vec::new();

        for (id, written, cue) in lying(document, &below, |cue: &Cue| cue.begins) {
            let plays = found(document, cutscene, &cue.of).and_then(|(id, written)| {
                let turn = turns.entry(id.clone()).or_default();
                let plays = Played::of((&id, written), *turn, recordings);

                *turn += 1;
                plays.map(|plays| (id, plays))
            });

            spoken.extend(plays.as_ref().and_then(|(of, plays)| {
                Spoken::of(document, (id, written), (of, plays), (&cue, lasts))
            }));

            let plays = plays.map(|(_, plays)| plays);

            let is_over = plays
                .as_ref()
                .and_then(Played::lasts)
                .map(|lasts| cue.begins + lasts)
                .filter(|over| cue.goes_on || *over < lasts);
            let (to, ends) = match (cue.ends(), is_over) {
                (Some(ends), _) => (ends, Ends::ByItself),
                (None, Some(over)) => (over, Ends::WithWhatItPlays),
                (None, None) => (lasts.max(cue.begins), Ends::WithTheCutscene),
            };

            cues.entry(cue.of).or_default().push(Bar {
                plays,
                ..bar(id, Cue::NAME, name_of(id, written), cue.begins, to, ends)
            });
        }

        if !shots.is_empty() {
            rows.push(Row::of_bars(
                Track::Shots,
                "Shots".to_owned(),
                until_the_next(shots, lasts),
            ));
        }

        if !lines.is_empty() {
            rows.push(Row::of_bars(Track::Lines, "Lines".to_owned(), lines));
        }

        for (of, bars) in acts {
            let named = named_after(document, cutscene, &of, "No one");

            rows.push(Row::of_bars(
                Track::Acts(of),
                named,
                until_the_next(bars, lasts),
            ));
        }

        for (of, bars) in cues {
            let named = named_after(document, cutscene, &of, "Nothing");

            rows.push(Row::of_bars(Track::Cues(of), named, bars));
        }

        if !prompts.is_empty() {
            rows.push(Row::of_bars(Track::Prompts, "Prompts".to_owned(), prompts));
        }

        for (id, _, lane) in lying(document, &below, |_: &Lane| 0.0) {
            let of = if lane.of.is_empty() {
                "Scene".to_owned()
            } else {
                named_after(document, cutscene, &lane.of, "Nothing")
            };

            rows.push(Row {
                track: Track::Lane(id.clone()),
                named: format!("{of} {}", said_or(&lane.sets, "nothing")),
                bars: Vec::new(),
                keys: Keys::read(&lane.keys),
            });
        }

        ringing::marks(rows.iter_mut().flat_map(|row| &mut row.bars), &spoken);

        Some(Self {
            cutscene: cutscene.clone(),
            lasts,
            comes_back_over: said.comes_back_over.min(lasts),
            rows,
        })
    }

    pub fn bars(&self) -> impl Iterator<Item = &Bar> {
        self.rows.iter().flat_map(|row| &row.bars)
    }

    pub fn bar(&self, id: &Id) -> Option<&Bar> {
        self.bars().find(|bar| bar.id == *id)
    }

    pub fn files_played(&self) -> BTreeSet<String> {
        self.bars()
            .filter_map(|bar| bar.plays.as_ref())
            .flat_map(|plays| {
                let files: Vec<String> = plays.sound.files().each().map(str::to_owned).collect();

                files
            })
            .collect()
    }

    pub fn keys_of(&self, lane: &Id) -> Option<&Keys> {
        self.rows
            .iter()
            .find(|row| row.track == Track::Lane(lane.clone()))
            .and_then(|row| row.keys.as_ref().ok())
    }

    pub fn edge_near(
        &self,
        at: f64,
        near: f64,
        playhead: Option<f64>,
        but: impl Fn(&Id, f64) -> bool,
    ) -> Option<f64> {
        let bars = || self.bars().filter(|bar| !but(&bar.id, bar.from));
        let begins = bars().map(|bar| bar.from);
        let ends = bars()
            .filter(|bar| matches!(bar.ends, Ends::ByItself | Ends::WithWhatItPlays))
            .map(|bar| bar.to);
        let keys = self.rows.iter().flat_map(|row| {
            let lane = match &row.track {
                Track::Lane(lane) => Some(lane),
                _ => None,
            };

            lane.zip(row.keys.as_ref().ok())
                .into_iter()
                .flat_map(|(lane, keys)| keys.iter().map(move |key| (lane, key.at)))
        });
        let keys = keys
            .filter(|(lane, key)| !but(lane, *key))
            .map(|(_, key)| key);

        begins
            .chain(ends)
            .chain(keys)
            .chain(playhead)
            .chain([0.0, self.lasts])
            .filter(|edge| (edge - at).abs() <= near)
            .min_by(|one, other| (one - at).abs().total_cmp(&(other - at).abs()))
    }
}

fn changed(document: &Document, id: &Id, part: &str, fields: &[(&str, Value)]) -> Option<Written> {
    let mut written = document.scene().entities.get(id)?.clone();
    let known = document.registry().part(part)?;
    let mut table = written.parts.get(part)?.clone();

    for (field, value) in fields {
        table = known.with(&table, field, value).ok()?;
    }

    written.parts.insert(part.to_owned(), table);

    Some(written)
}

fn puts(
    document: &mut Document,
    named: &'static str,
    hand: Option<Hand>,
    changed: Vec<(Id, Written)>,
) {
    document.edit(named, hand, |editing| {
        for (id, written) in changed {
            editing.put(&id, written);
        }
    });
}

fn begin(document: &Document, id: &Id) -> Option<(&'static str, f64)> {
    let written = document.scene().entities.get(id)?;
    let part = PARTS_LAID
        .into_iter()
        .find(|part| written.parts.contains_key(*part))?;
    let known = document.registry().part(part)?;

    match known.within(&written.parts[part], BEGINS)? {
        Value::Number(begins) => Some((part, begins)),
        _ => None,
    }
}

pub fn makes_a_cutscene(document: &mut Document) -> Option<Id> {
    let id = document.unused(Cutscene::NAME)?;

    document.edit(MAKES_A_CUTSCENE, None, |editing| {
        editing.put(&id, Written::default().with(&Cutscene::default()));
    });

    Some(id)
}

pub fn begins_of<'a>(document: &Document, ids: impl IntoIterator<Item = &'a Id>) -> Vec<(Id, f64)> {
    ids.into_iter()
        .filter_map(|id| Some((id.clone(), begin(document, id)?.1)))
        .collect()
}

pub fn moves(document: &mut Document, stood: &[(Id, f64)], by: f64, hand: Hand) {
    let first = stood
        .iter()
        .map(|(_, begins)| *begins)
        .fold(f64::INFINITY, f64::min);
    let last = stood.iter().map(|(_, begins)| *begins).fold(0.0, f64::max);

    if !first.is_finite() {
        return;
    }

    let by = by.max(-first).min(LONGEST_CUTSCENE - last);
    let moved = stood
        .iter()
        .filter_map(|(id, begins)| {
            let (part, _) = begin(document, id)?;
            let to = Value::Number(exact(begins + by));

            Some((id.clone(), changed(document, id, part, &[(BEGINS, to)])?))
        })
        .collect();

    puts(document, MOVES_ON_THE_TIMELINE, Some(hand), moved);
}

pub fn trims(document: &mut Document, bar: &Bar, edge: Edge, to: f64, hand: Hand) {
    let to = exact(to.clamp(0.0, LONGEST_CUTSCENE));

    let (id, fields) = match (edge, &bar.ends) {
        (Edge::Begins, Ends::ByItself) => {
            let begins = to.min(bar.to - LEAST_SECONDS).max(0.0);

            (
                &bar.id,
                vec![
                    (BEGINS, Value::Number(exact(begins))),
                    (LASTS, Value::Number(exact(bar.to - begins))),
                ],
            )
        }

        (Edge::Begins, _) => (&bar.id, vec![(BEGINS, Value::Number(to))]),

        (Edge::Ends, Ends::WithTheNext(next)) => {
            let begins = exact(to.max(bar.from + LEAST_SECONDS));

            (next, vec![(BEGINS, Value::Number(begins))])
        }

        (Edge::Ends, _) if bar.has_an_end_to_trim() => {
            let lasts = exact((to - bar.from).max(LEAST_SECONDS));

            (&bar.id, vec![(LASTS, Value::Number(lasts))])
        }

        (Edge::Ends, _) => return,
    };

    if let Some(trimmed) = changed(document, id, bar.part, &fields) {
        puts(document, TRIMS, Some(hand), vec![(id.clone(), trimmed)]);
    }
}

pub fn ends_at(document: &mut Document, cutscene: &Id, to: f64, hand: Hand) {
    let lasts = exact(to.clamp(LEAST_SECONDS, LONGEST_CUTSCENE));
    let fields = [(LASTS, Value::Number(lasts))];

    if let Some(ended) = changed(document, cutscene, Cutscene::NAME, &fields) {
        puts(
            document,
            SETS_THE_END,
            Some(hand),
            vec![(cutscene.clone(), ended)],
        );
    }
}

pub fn writes_keys(
    document: &mut Document,
    named: &'static str,
    lane: &Id,
    keys: &Keys,
    hand: Option<Hand>,
) {
    let fields = [(KEYS, Value::Text(keys.written()))];

    if let Some(keyed) = changed(document, lane, Lane::NAME, &fields) {
        puts(document, named, hand, vec![(lane.clone(), keyed)]);
    }
}

pub fn cuts_in_a_key(document: &mut Document, lane: &Id, keys: &Keys, at: f64, is: Keyed) -> bool {
    let mut keys = keys.clone();

    let is_put = keys.cut_in(at, is, None).is_some();

    if is_put {
        writes_keys(document, SETS_A_KEY, lane, &keys, None);
    }

    is_put
}

pub fn smooths_a_key(document: &mut Document, key: &KeyOfALane) -> bool {
    let Some(keys) = keys_held(document, &key.lane) else {
        return false;
    };
    let Some(smooth) = key
        .within(&keys)
        .and_then(|at| bending::smoothed(&keys, at, false))
    else {
        return false;
    };

    writes_keys(document, SMOOTHS_A_KEY, &key.lane, &smooth, None);

    smooth != keys
}

pub fn puts_a_key(
    document: &mut Document,
    lane: &Id,
    keys: &Keys,
    key: Key,
    hand: Option<Hand>,
) -> bool {
    let mut keys = keys.clone();

    let is_put = keys.put(key).is_some();

    if is_put {
        writes_keys(document, SETS_A_KEY, lane, &keys, hand);
    }

    is_put
}

pub fn moves_a_key(
    document: &mut Document,
    lane: &Id,
    keys: &Keys,
    key: usize,
    to: f64,
    hand: Hand,
) -> Option<f64> {
    let mut keys = keys.clone();

    let moved = keys.take(key)?;
    let at = exact(to.clamp(0.0, LONGEST_CUTSCENE));

    if keys.iter().any(|held| held.at == at) {
        return None;
    }

    keys.put(Key { at, ..moved })?;
    writes_keys(document, MOVES_A_KEY, lane, &keys, Some(hand));

    Some(at)
}

fn keys_held(document: &Document, lane: &Id) -> Option<Keys> {
    let said = document.scene().entities.get(lane)?.part::<Lane>()?;

    Keys::read(&said.keys).ok()
}

pub fn removes_a_key(document: &mut Document, key: &KeyOfALane) -> bool {
    let Some(mut keys) = keys_held(document, &key.lane) else {
        return false;
    };
    let Some(at) = key.within(&keys) else {
        return false;
    };

    keys.take(at);
    writes_keys(document, REMOVES_A_KEY, &key.lane, &keys, None);

    true
}

pub fn kind_of(document: &Document, sets: &str) -> Option<Kind> {
    let (part, field) = sets.split_once('.')?;

    document
        .registry()
        .part(part)?
        .fields
        .iter()
        .find(|known| known.name == field)
        .map(|field| field.kind)
}

pub fn value_written(document: &Document, asking: &Id, lane: &Lane) -> Option<Value> {
    let (part, field) = lane.sets.split_once('.')?;
    let scene = document.scene();
    let parts = if lane.of.is_empty() {
        &scene.whole
    } else {
        &found(document, asking, &lane.of)?.1.parts
    };
    let unsaid = Default::default();

    document
        .registry()
        .part(part)?
        .within(parts.get(part).unwrap_or(&unsaid), field)
}

pub fn value_at(document: &Document, lane: &Id, keys: &Keys, at: f64) -> Option<Keyed> {
    let said = || document.scene().entities.get(lane)?.part::<Lane>();
    let kind = said().and_then(|said| kind_of(document, &said.sets));

    if let Some(value) = keys
        .held_at(at, kind)
        .or_else(|| Some(keys.get(0)?.is.clone()))
    {
        return Some(value);
    }

    let said = said()?;

    Keyed::of(&value_written(document, lane, &said)?)
}

fn put_under(document: &Document, under: &Id, stands: &Standing) -> Place {
    rounded(&document.standing(under).place_of(stands))
}

fn point_at(document: &Document, dolly: &Id, stands: &Standing, rank: i32) -> Written {
    let at = Place {
        at: put_under(document, dolly, stands).at,
        ..Place::default()
    };

    hung_from(dolly, Point::NAME, &Point { rank }).with(&at)
}

pub fn lane_of(
    document: &Document,
    timeline: &Timeline,
    of: Option<&Id>,
    sets: &Sets,
) -> Option<Id> {
    let entities = &document.scene().entities;

    timeline.rows.iter().find_map(|row| {
        let Track::Lane(lane) = &row.track else {
            return None;
        };
        let said = entities.get(lane)?.part::<Lane>()?;
        let is_of_it = said.of == of.map(ToString::to_string).unwrap_or_default();

        (is_of_it && said.sets == sets.to_string()).then(|| lane.clone())
    })
}

impl std::fmt::Display for Sets {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}.{}", self.part, self.field)
    }
}

impl Lays {
    const fn deed(&self) -> &'static str {
        match self {
            Self::Shot(..) => ADDS_A_SHOT,
            Self::Act { .. } => ADDS_AN_ACT,
            Self::Cue { .. } => ADDS_A_CUE,
            Self::Line => ADDS_A_LINE,
            Self::Prompt => ADDS_A_PROMPT,
            Self::Lane { .. } => ADDS_A_LANE,
            Self::Dolly(_) => ADDS_A_DOLLY,
        }
    }
}

pub fn lays(document: &mut Document, timeline: &Timeline, lays: &Lays, at: f64) -> Option<Id> {
    let under = &timeline.cutscene;
    let begins = exact(at.clamp(0.0, timeline.lasts));

    let (like, written) = match lays {
        Lays::Shot(stands, seen) => {
            let shot = Shot {
                begins,
                ..Shot::default()
            };

            (
                Shot::NAME.to_owned(),
                hung_from(under, Shot::NAME, &shot)
                    .with(&put_under(document, under, stands))
                    .with(seen),
            )
        }

        Lays::Act { of, clip } => {
            let act = Act {
                begins,
                of: of.to_string(),
                clip: clip.clone(),
                ..Act::default()
            };

            (
                called(&[of.as_str(), clip]),
                hung_from(under, Act::NAME, &act),
            )
        }

        Lays::Cue { of } => {
            let cue = Cue {
                begins,
                of: of.to_string(),
                ..Cue::default()
            };

            (
                called(&[of.as_str(), Cue::NAME]),
                hung_from(under, Cue::NAME, &cue),
            )
        }

        Lays::Line => {
            let line = Line {
                begins,
                says: A_LINE_SAYS.to_owned(),
                ..Line::default()
            };

            (Line::NAME.to_owned(), hung_from(under, Line::NAME, &line))
        }

        Lays::Prompt => {
            let prompt = Prompt {
                begins,
                tells: A_PROMPT_TELLS.to_owned(),
                ..Prompt::default()
            };

            (
                Prompt::NAME.to_owned(),
                hung_from(under, Prompt::NAME, &prompt),
            )
        }

        Lays::Lane { of, sets } => {
            let mut lane = Lane {
                of: of.as_ref().map(ToString::to_string).unwrap_or_default(),
                sets: sets.to_string(),
                keys: String::new(),
            };

            let is = Keyed::of(&value_written(document, under, &lane)?)?;
            let mut keys = Keys::default();

            keys.put(Key {
                at: begins,
                is,
                goes: Onward::default(),
            })?;
            lane.keys = keys.written();

            let of = of.as_ref().map_or("scene", Id::as_str);

            (
                called(&[of, &sets.field]),
                hung_from(under, Lane::NAME, &lane),
            )
        }

        Lays::Dolly(_) => (
            Dolly::NAME.to_owned(),
            hung_from(under, Dolly::NAME, &Dolly::default()),
        ),
    };

    let id = document.unused(&like)?;
    let points = match lays {
        Lays::Dolly(points) => points_of(document, under, &id, points)?,
        _ => Vec::new(),
    };

    document.edit(lays.deed(), None, |editing| {
        editing.put(&id, written);

        for (point, written) in points {
            editing.put(&point, written);
        }
    });

    Some(id)
}

fn points_of(
    document: &Document,
    cutscene: &Id,
    dolly: &Id,
    stand: &[Standing],
) -> Option<Vec<(Id, Written)>> {
    let mut points = Vec::new();

    for (at, stands) in stand.iter().enumerate() {
        let id = Id::new(&format!("{dolly}-{}", at + 1))
            .filter(|id| !document.scene().entities.contains_key(id))?;
        let written = Written {
            parent: Some(dolly.clone()),
            ..point_at(document, cutscene, stands, at as i32 + 1)
        };

        points.push((id, written));
    }

    Some(points)
}

pub fn adds_a_point(
    document: &mut Document,
    dolly: &Id,
    after: Option<&Id>,
    stands: &Standing,
) -> Option<Id> {
    let children = document.children();
    let below = children.get(&Some(dolly)).cloned().unwrap_or_default();

    let mut points: Vec<(Id, i32)> = lying(document, &below, |point: &Point| f64::from(point.rank))
        .into_iter()
        .map(|(id, _, point)| (id.clone(), point.rank))
        .collect();

    if points.len() >= MOST_POINTS {
        return None;
    }

    let id = document.unused(&format!("{dolly}-{}", points.len() + 1))?;
    let at = after
        .and_then(|after| points.iter().position(|(point, _)| point == after))
        .map_or(points.len(), |at| at + 1);
    let rank = at
        .checked_sub(1)
        .and_then(|before| points.get(before))
        .map_or(1, |(_, rank)| rank.saturating_add(1));

    let mut least = rank;
    let mut follow = Vec::new();

    for (point, rank) in points.drain(at..) {
        least = least.saturating_add(1);

        if rank >= least {
            break;
        }

        let moved = [("rank", Value::Number(f64::from(least)))];

        follow.push((
            point.clone(),
            changed(document, &point, Point::NAME, &moved)?,
        ));
    }

    follow.push((id.clone(), point_at(document, dolly, stands, rank)));
    puts(document, ADDS_A_POINT, None, follow);

    Some(id)
}

pub fn holders_of(document: &Document, parts: &[&str]) -> Vec<(Id, String)> {
    document
        .scene()
        .entities
        .iter()
        .filter(|(_, written)| parts.iter().any(|part| written.parts.contains_key(*part)))
        .map(|(id, written)| (id.clone(), name_of(id, written)))
        .collect()
}

pub fn clip_of(document: &Document, figure: &Id) -> String {
    let entities = &document.scene().entities;

    entities
        .get(figure)
        .and_then(|written| written.parts.get(MOTION)?.get(CLIP)?.as_str())
        .unwrap_or_default()
        .to_owned()
}

pub fn fields_to_key(document: &Document, parts: &Parts) -> Vec<(String, Vec<&'static str>)> {
    parts
        .keys()
        .filter(|part| !is_of_a_timeline(part))
        .filter_map(|part| {
            let fields: Vec<&'static str> = document
                .registry()
                .part(part)?
                .fields
                .iter()
                .filter(|field| {
                    can_be_keyed(field.kind) || names_a_file(part, field.name).is_some()
                })
                .map(|field| field.name)
                .collect();

            (!fields.is_empty()).then(|| (part.clone(), fields))
        })
        .collect()
}

pub fn chosen_on_it<'a>(timeline: &'a Timeline, chosen: &'a BTreeSet<Id>) -> Vec<&'a Id> {
    chosen
        .iter()
        .filter(|id| timeline.bar(id).is_some())
        .collect()
}

#[cfg(test)]
mod tests;
