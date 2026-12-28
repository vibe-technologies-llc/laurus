#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::{self, Write as _},
    io, mem,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use bevy_ecs::{resource::Resource, world::World};
use laurus_asset::{files, write_whole};
use laurus_input::{Controls, Input, Now, Player, Reads, Source, is_a_word};
use laurus_scene::{Id, Step, headed, undated};
use parking_lot::Mutex;
use toml::{Table, Value};

use crate::{
    choices::{self, Ends},
    error::{Error, Result},
    game::{Bound, Game, STEP, Taped},
    interface::{
        Gesture, Gestures, KEYBOARD, LONGEST_SAID, MOST_GESTURES_IN_A_MOMENT, Pointing, Strokes,
        chord_of,
    },
    screen::WINDOW,
    sketches::MAKING,
    stories::Picks,
    talkover::TALKING,
};

pub const TAPE: &str = "tape";
const KIND: &str = TAPE;
const STEPS: &[Step] = &[];
const LASTS: &str = "steps";
const MOMENTS: &str = "moments";
const AT: &str = "at";
const HOLDS: &str = "holds";
const LETS_GO: &str = "lets_go";
const PUSHES: &str = "pushes";
const DOES: &str = "does";
const PRESSES: &str = "presses";
const PRESSES_TWICE: &str = "presses_twice";
const PRESSES_SECOND: &str = "presses_second";
const SAYS: &str = "says";
const STRIKES: &str = "strikes";
const TAKES_BACK: &str = "takes_back";
const ANSWERS: &str = "answers";
const GOES_ON: &str = "goes_on";
const BINDS: &str = "binds";
const GIVES_UP_BINDING: &str = "gives_up_binding";
const MOST_BYTES_OF_A_TAPE: u64 = 16 << 20;
const MOST_STEPS_OF_A_TAPE: u32 = 36_000;
const LONGEST_ACTION: usize = 64;
const LONGEST_SOURCE: usize = 64;
const PRESSED: [f32; 2] = [1.0, 0.0];

type By = BTreeMap<String, [f32; 2]>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moment {
    pub holds: By,
    pub lets_go: BTreeSet<String>,
    pub pushes: By,
    pub does: Vec<Gesture>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tape {
    pub steps: u32,
    pub moments: BTreeMap<u32, Moment>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unplayable {
    Lasts,
    NoMoments,
    Moment(usize),
    More,
}

impl fmt::Display for Unplayable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lasts => write!(
                formatter,
                "its steps are no whole number up to {MOST_STEPS_OF_A_TAPE}"
            ),
            Self::NoMoments => formatter.write_str("its moments are no list"),
            Self::Moment(number) => write!(formatter, "its moment {number} makes no sense"),
            Self::More => formatter.write_str("it says what no tape does"),
        }
    }
}

#[derive(Default)]
pub(crate) struct Held(BTreeSet<String>);

pub(crate) struct Winding {
    tape: Tape,
    began: Duration,
}

#[derive(Default)]
struct Recording {
    held: By,
    tape: Tape,
    has_left_out_a_secret: bool,
}

struct Heard<'a> {
    pushed: BTreeSet<&'a str>,
    passed_over: BTreeSet<&'a str>,
}

fn is_a_press(ends: Ends) -> bool {
    match ends {
        Ends::GivesUp => true,

        Ends::Picks(source) => source.parts().any(|part| {
            matches!(
                part,
                Source::Key(_) | Source::Button { .. } | Source::Pad(_)
            )
        }),
    }
}

fn number(value: &Value) -> Option<f32> {
    let number = value
        .as_float()
        .or_else(|| value.as_integer().map(|whole| whole as f64))? as f32;

    number.is_finite().then_some(number)
}

fn way(value: &Value) -> Option<[f32; 2]> {
    let [across, along] = value.as_array()?.as_slice() else {
        return None;
    };

    Some([number(across)?, number(along)?])
}

fn is_an_action(word: &str) -> bool {
    word.len() <= LONGEST_ACTION && is_a_word(word)
}

fn by_action(said: Option<Value>) -> Option<By> {
    let Some(said) = said else {
        return Some(By::new());
    };
    let Value::Table(said) = said else {
        return None;
    };

    said.into_iter()
        .map(|(action, by)| Some((action, way(&by)?)))
        .collect::<Option<By>>()
        .filter(|by| by.keys().all(|action| is_an_action(action)))
}

fn actions(said: Option<Value>) -> Option<BTreeSet<String>> {
    let Some(said) = said else {
        return Some(BTreeSet::new());
    };

    said.as_array()?
        .iter()
        .map(|action| {
            action
                .as_str()
                .filter(|action| is_an_action(action))
                .map(str::to_owned)
        })
        .collect()
}

fn count(said: Option<Value>) -> Option<u32> {
    u32::try_from(said?.as_integer()?).ok()
}

fn gesture(said: Value) -> Option<Gesture> {
    let Value::Table(mut said) = said else {
        return None;
    };
    let (key, value) = said
        .iter()
        .next()
        .map(|(key, _)| key.clone())
        .and_then(|key| {
            let value = said.remove(&key)?;

            Some((key, value))
        })?;

    if !said.is_empty() {
        return None;
    }

    let text = |value: Value| match value {
        Value::String(text) if text.len() <= LONGEST_SAID => Some(text),
        _ => None,
    };

    match key.as_str() {
        PRESSES => Some(Gesture::Presses(Id::new(&text(value)?)?)),
        PRESSES_TWICE => Some(Gesture::PressesTwice(Id::new(&text(value)?)?)),
        PRESSES_SECOND => Some(Gesture::PressesSecond(Id::new(&text(value)?)?)),
        SAYS => Some(Gesture::Says(text(value)?)),
        STRIKES => Some(Gesture::Strikes(
            text(value).filter(|name| chord_of(name).is_some())?,
        )),

        TAKES_BACK => {
            let [before, after] = value.as_array()?.as_slice() else {
                return None;
            };
            let count = |value: &Value| {
                usize::try_from(value.as_integer()?)
                    .ok()
                    .filter(|count| *count <= LONGEST_SAID)
            };

            Some(Gesture::TakesBack {
                before: count(before)?,
                after: count(after)?,
            })
        }

        ANSWERS => answers(value),
        GOES_ON => Some(Gesture::GoesOn(Id::new(&text(value)?)?)),
        BINDS => Some(Gesture::Binds(Source::named(
            &text(value).filter(|name| name.len() <= LONGEST_SOURCE)?,
        )?)),

        GIVES_UP_BINDING => value.as_bool()?.then_some(Gesture::GivesUpBinding),

        _ => None,
    }
}

fn answers(said: Value) -> Option<Gesture> {
    let Value::Array(said) = said else {
        return None;
    };
    let id = |value: &Value| Id::new(value.as_str()?);

    let (story, answer, by) = match said.as_slice() {
        [story, answer] => (story, answer, None),

        [story, answer, by] => {
            let by = u8::try_from(by.as_integer()?)
                .ok()
                .and_then(Player::numbered)?;

            (story, answer, Some(by))
        }

        _ => return None,
    };

    Some(Gesture::Answers {
        story: id(story)?,
        answer: id(answer)?,
        by,
    })
}

fn gestures(said: Option<Value>) -> Option<Vec<Gesture>> {
    let Some(said) = said else {
        return Some(Vec::new());
    };
    let Value::Array(said) = said else {
        return None;
    };

    (said.len() <= MOST_GESTURES_IN_A_MOMENT).then(|| said.into_iter().map(gesture).collect())?
}

fn gesture_written(gesture: &Gesture) -> Value {
    let (key, value) = match gesture {
        Gesture::Presses(id) => (PRESSES, Value::String(id.to_string())),
        Gesture::PressesTwice(id) => (PRESSES_TWICE, Value::String(id.to_string())),
        Gesture::PressesSecond(id) => (PRESSES_SECOND, Value::String(id.to_string())),
        Gesture::Says(says) => (SAYS, Value::String(says.clone())),
        Gesture::Strikes(name) => (STRIKES, Value::String(name.clone())),

        Gesture::TakesBack { before, after } => (
            TAKES_BACK,
            Value::Array(
                [before, after]
                    .map(|count| Value::Integer(i64::try_from(*count).unwrap_or(i64::MAX)))
                    .to_vec(),
            ),
        ),

        Gesture::Answers { story, answer, by } => {
            let said = [story, answer]
                .map(|id| Value::String(id.to_string()))
                .into_iter()
                .chain(by.map(|by| Value::Integer(by.number().into())));

            (ANSWERS, Value::Array(said.collect()))
        }

        Gesture::GoesOn(story) => (GOES_ON, Value::String(story.to_string())),
        Gesture::Binds(source) => (BINDS, Value::String(source.to_string())),
        Gesture::GivesUpBinding => (GIVES_UP_BINDING, Value::Boolean(true)),
    };

    Value::Table(Table::from_iter([(key.to_owned(), value)]))
}

fn moment(said: Value) -> Option<(u32, Moment)> {
    let Value::Table(mut said) = said else {
        return None;
    };

    let at = count(said.remove(AT))?;
    let moment = Moment {
        holds: by_action(said.remove(HOLDS))?,
        lets_go: actions(said.remove(LETS_GO))?,
        pushes: by_action(said.remove(PUSHES))?,
        does: gestures(said.remove(DOES))?,
    };

    said.is_empty().then_some((at, moment))
}

fn as_it_is_said(number: f32) -> Value {
    Value::Float(number.to_string().parse().unwrap_or(f64::from(number)))
}

fn by_action_written(by: &By) -> Value {
    Value::Table(
        by.iter()
            .map(|(action, by)| (action.clone(), Value::Array(by.map(as_it_is_said).to_vec())))
            .collect(),
    )
}

impl Moment {
    fn written(&self, at: u32) -> Value {
        let mut said = Table::from_iter([(AT.to_owned(), i64::from(at).into())]);

        for (key, by) in [(HOLDS, &self.holds), (PUSHES, &self.pushes)] {
            if !by.is_empty() {
                said.insert(key.to_owned(), by_action_written(by));
            }
        }

        if !self.lets_go.is_empty() {
            let lets_go = self.lets_go.iter().cloned().map(Value::String).collect();

            said.insert(LETS_GO.to_owned(), Value::Array(lets_go));
        }

        if !self.does.is_empty() {
            let does = self.does.iter().map(gesture_written).collect();

            said.insert(DOES.to_owned(), Value::Array(does));
        }

        Value::Table(said)
    }
}

impl Tape {
    pub fn in_text(text: &str) -> laurus_scene::Result<std::result::Result<Self, Unplayable>> {
        Ok(Self::of_table(undated(text, KIND, STEPS)?))
    }

    fn of_table(mut said: Table) -> std::result::Result<Self, Unplayable> {
        let steps = count(said.remove(LASTS))
            .filter(|steps| *steps <= MOST_STEPS_OF_A_TAPE)
            .ok_or(Unplayable::Lasts)?;
        let mut moments = BTreeMap::new();

        let Value::Array(all) = said
            .remove(MOMENTS)
            .unwrap_or_else(|| Value::Array(Vec::new()))
        else {
            return Err(Unplayable::NoMoments);
        };

        for (number, one) in (1..).zip(all) {
            let (at, moment) = moment(one)
                .filter(|(at, _)| *at < steps && !moments.contains_key(at))
                .ok_or(Unplayable::Moment(number))?;

            moments.insert(at, moment);
        }

        if !said.is_empty() {
            return Err(Unplayable::More);
        }

        Ok(Self { steps, moments })
    }

    pub fn read(path: &Path) -> Result<Self> {
        let reading = |source| Error::ReadingATape {
            path: path.to_owned(),
            source,
        };

        if files::bytes_of(path).map_err(reading)? > MOST_BYTES_OF_A_TAPE {
            return Err(reading(io::ErrorKind::FileTooLarge.into()));
        }

        let text = files::read_to_string(path).map_err(reading)?;

        Self::in_text(&text)
            .map_err(|source| Error::Tape {
                path: path.to_owned(),
                source,
            })?
            .map_err(|why| Error::NotToBePlayed {
                path: path.to_owned(),
                why,
            })
    }

    pub fn written(&self) -> String {
        let mut text = format!(
            "{}\n{LASTS} = {}\n{MOMENTS} = [\n",
            headed(KIND, STEPS),
            self.steps
        );

        for (at, moment) in &self.moments {
            writeln!(text, "    {},", moment.written(*at)).ok();
        }

        text.push_str("]\n");
        text
    }

    pub fn write(&self, path: &Path) -> Result<()> {
        write_whole(path, &[self.written().as_bytes()]).map_err(|source| Error::Asset { source })
    }

    pub fn of(recorded: &[Taped], controls: &Controls) -> Self {
        let mut recording = Recording::default();

        for frame in recorded {
            recording.takes(frame, controls);
        }

        recording.tape
    }
}

impl Held {
    pub(crate) fn notes(&mut self, action: &str, by: [f32; 2]) {
        if by == [0.0; 2] {
            self.0.remove(action);
        } else {
            self.0.insert(action.to_owned());
        }
    }

    pub(crate) fn are_let_go(&mut self, controls: &mut Controls) {
        for action in mem::take(&mut self.0) {
            controls.holds_by_name(&action, [0.0; 2]);
        }
    }

    fn is_asked(&mut self, moment: &Moment, controls: &mut Controls) {
        for (action, by) in &moment.holds {
            self.0.insert(action.clone());
            controls.holds_by_name(action, *by);
        }

        for action in &moment.lets_go {
            self.0.remove(action);
            controls.holds_by_name(action, [0.0; 2]);
        }

        for (action, by) in &moment.pushes {
            controls.pushes_by_name(action, *by);
        }
    }
}

impl Winding {
    pub(crate) const fn of(tape: Tape, began: Duration) -> Self {
        Self { tape, began }
    }

    fn at(&self, step: u32) -> Duration {
        self.began.saturating_add(STEP.saturating_mul(step))
    }

    pub(crate) fn end(&self) -> Duration {
        self.at(self.tape.steps)
    }

    pub(crate) fn next_moment(&self) -> Duration {
        self.tape
            .moments
            .first_key_value()
            .map_or_else(|| self.end(), |(step, _)| self.at(*step))
    }

    fn moment_due_by(&mut self, now: Duration) -> Option<Moment> {
        let step = *self.tape.moments.first_key_value()?.0;

        (self.at(step) <= now).then(|| self.tape.moments.remove(&step))?
    }

    pub(crate) fn asks_what_is_due_by(
        &mut self,
        now: Duration,
        held: &mut Held,
        world: &mut World,
    ) {
        while let Some(moment) = self.moment_due_by(now) {
            held.is_asked(&moment, &mut world.resource_mut::<Bound>().0);

            let mut strokes = world.get_resource_or_init::<Strokes>();

            for stroke in moment.does.iter().filter_map(Gesture::stroke) {
                strokes.makes(stroke);
            }

            for picked in moment.does.iter().filter_map(Gesture::picks) {
                Picks::takes(world, picked);
            }

            for ends in moment.does.iter().filter_map(Gesture::ends) {
                if choices::ends_a_listening(world, ends) && is_a_press(ends) {
                    world.resource_mut::<Pointing>().has_pressed = true;
                }
            }
        }
    }
}

impl<'a> Heard<'a> {
    fn over(controls: &'a Controls) -> Self {
        let mut pushed = BTreeSet::new();
        let mut passed_over = BTreeSet::new();

        for (name, context) in controls.contexts() {
            for action in context.actions() {
                if [WINDOW, MAKING, TALKING, KEYBOARD].contains(&name) {
                    passed_over.insert(action);
                }

                if matches!(
                    context.reads(action),
                    Some(Reads::Push { .. } | Reads::Wheel { .. } | Reads::Turn { .. })
                ) {
                    pushed.insert(action);
                }
            }
        }

        Self {
            pushed,
            passed_over,
        }
    }

    fn is_held(&self, action: &str) -> bool {
        is_an_action(action) && !self.passed_over.contains(action) && !self.pushed.contains(action)
    }

    fn is_pushed(&self, action: &str) -> bool {
        is_an_action(action) && !self.passed_over.contains(action) && self.pushed.contains(action)
    }
}

impl Recording {
    fn takes(&mut self, frame: &Taped, controls: &Controls) {
        let heard = Heard::over(controls);

        for step in &frame.steps {
            if self.is_full() {
                return;
            }

            self.takes_a_step(step, &heard);
        }

        if !self.is_full() {
            self.takes_a_frame(&frame.frame, &heard);
        }

        self.takes_what_was_done(&frame.gestures, frame.steps.is_empty());
    }

    fn takes_what_was_done(&mut self, done: &Gestures, has_no_step: bool) {
        self.has_left_out_a_secret |= done.has_left_out_a_secret;

        if done.made.is_empty() {
            return;
        }

        if has_no_step {
            if self.is_full() {
                return;
            }

            self.tape.steps += 1;
        }

        let Some(at) = self.tape.steps.checked_sub(1) else {
            return;
        };
        let does = &mut self.tape.moments.entry(at).or_default().does;
        let room = MOST_GESTURES_IN_A_MOMENT.saturating_sub(does.len());

        does.extend(done.made.iter().take(room).cloned());
    }

    const fn is_full(&self) -> bool {
        self.tape.steps == MOST_STEPS_OF_A_TAPE
    }

    fn is_asked(&mut self, action: &str, now: Now, moment: &mut Moment) {
        let by = if now.by == [0.0; 2] { PRESSED } else { now.by };

        if now.held {
            if self.held.insert(action.to_owned(), by) != Some(by) {
                moment.holds.insert(action.to_owned(), by);
            }

            return;
        }

        if self.held.remove(action).is_some() {
            moment.lets_go.insert(action.to_owned());
        } else if now.pressed {
            moment.holds.insert(action.to_owned(), by);
            moment.lets_go.insert(action.to_owned());
        }
    }

    fn takes_a_step(&mut self, asked: &Input, heard: &Heard<'_>) {
        let mut moment = Moment::default();

        for (action, now) in asked.actions() {
            if heard.is_held(action) {
                self.is_asked(action, now, &mut moment);
            }
        }

        if moment != Moment::default() {
            self.tape.moments.insert(self.tape.steps, moment);
        }

        self.tape.steps += 1;
    }

    fn takes_a_frame(&mut self, asked: &Input, heard: &Heard<'_>) {
        let Some(at) = self.tape.steps.checked_sub(1) else {
            return;
        };

        for (action, now) in asked.actions() {
            if now.by == [0.0; 2] || !heard.is_pushed(action) {
                continue;
            }

            let pushes = &mut self.tape.moments.entry(at).or_default().pushes;
            let all = pushes.entry(action.to_owned()).or_default();

            for (all, by) in all.iter_mut().zip(now.by) {
                *all += by;
            }
        }
    }
}

#[derive(Default)]
struct Spun {
    by: Option<u32>,
    recording: Recording,
}

#[derive(Clone, Default)]
pub struct Deck(Arc<Mutex<Spun>>);

#[derive(Resource)]
pub struct OnADeck {
    deck: Deck,
    game: u32,
}

impl Deck {
    pub fn tape(&self) -> Tape {
        self.0.lock().recording.tape.clone()
    }

    pub fn has_left_out_a_secret(&self) -> bool {
        self.0.lock().recording.has_left_out_a_secret
    }
}

impl Game {
    pub fn is_taped_on(&mut self, deck: &Deck) {
        static GAMES: AtomicU32 = AtomicU32::new(0);

        self.world.insert_resource(OnADeck {
            deck: deck.clone(),
            game: GAMES.fetch_add(1, Ordering::Relaxed),
        });
    }

    pub(crate) fn is_being_taped(&self) -> bool {
        self.world.contains_resource::<OnADeck>()
    }
}

pub fn a_deck_takes(world: &World, frame: &Taped) {
    let Some(OnADeck { deck, game }) = world.get_resource::<OnADeck>() else {
        return;
    };
    let mut spun = deck.0.lock();

    if spun.by.is_none() && !frame.steps.is_empty() {
        spun.by = Some(*game);
    }

    if spun.by == Some(*game) {
        let had_left_out = spun.recording.has_left_out_a_secret;

        spun.recording.takes(frame, &world.resource::<Bound>().0);

        if spun.recording.has_left_out_a_secret && !had_left_out {
            tracing::warn!("what is typed into a field that hides its letters is not on the tape");
        }
    }
}
