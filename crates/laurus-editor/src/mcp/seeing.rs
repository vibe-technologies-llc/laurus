use std::{
    collections::{BTreeSet, VecDeque},
    mem,
    time::{Duration, Instant},
};

use glam::{DVec3, Vec3};
use laurus_platform::Size;
use laurus_render::{Gpu, View};
use laurus_runtime::{
    Census, Changed, EffectAlone, EffectPictured, Folders, FramesOf, Game, LineAt, MeasuredOn,
    Metering, Net, NetworkConditions, OnShow, Player, Roots, Scenario, SeenAlone, Stage, Tape,
    Validation, Wish, Wished, Wound, an_effect_pictured, asks_what_is_heard, settled_picture,
    without_a_window_beside,
};
use laurus_scene::{
    Id, Known, Registry, Scene, Standing, Unled, Written,
    ecs::{entity::Entity, world::World},
};
use laurus_script::{Faults, Script, Scripts, script_keeps};
use serde_json::{Map, Value, json};

use self::company::Company;
use super::{
    changing::Tried,
    hands::Hands,
    held::{Halt, Open},
    refusal::{AllOf, Near, Refusal, Result},
    telling,
};
use crate::{document::Document, log::Messages};

mod company;

const MOST_LINES_SAID: usize = 200;
const AHEAD_OF_THE_FIRST_STEP: Duration = Duration::from_micros(100);
const FRAMES_OF_A_PICTURE: u32 = 64;
const LONGEST_WAITED: Duration = Duration::from_secs(300);
const GIVEN: &str = "the-script-given";
const GIVEN_FILE: &str = "the-script-given.rhai";
const NEEDS_WHAT_MODELS_BRING: [&str; 10] = [
    "terrain", "strewn", "motion", "grip", "ragdoll", "region", "cloth", "soft", "breaks", "shard",
];
const SOLID: &str = "solid";
const SHAPE: &str = "shape";
const SHAPES_OF_A_MODEL: [&str; 2] = ["hull", "mesh"];
const STRAIGHT_UP_OR_DOWN: f32 = 0.999;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    AsAsked,
    TookTooLong,
    ByTheGame,
}

#[derive(Default)]
pub struct Seeing {
    seen: Option<Seen>,
    gpu: Option<Gpu>,
}

struct Seen {
    scene: String,
    stage: Stage,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct From<'a> {
    pub view: Option<&'a str>,
    pub from: Option<[f64; 3]>,
    pub at: Option<[f64; 3]>,
}

#[derive(Clone, Copy, Debug)]
pub struct Shot<'a> {
    pub from: From<'a>,
    pub size: Size,
    pub shows: Option<OnShow>,
    pub after: Duration,
}

#[derive(Debug)]
pub struct Picture {
    pub png: Vec<u8>,
    pub told: Value,
}

#[derive(Clone, Copy, Debug)]
pub struct Play<'a> {
    pub lasts: Duration,
    pub script: Option<&'a str>,
    pub reads: &'a BTreeSet<Id>,
    pub changes: Option<(&'a Tried, Duration)>,
    pub hands: &'a Hands,
    pub looks: &'a [LookAt<'a>],
    pub size: Size,
    pub costs: bool,
    pub messages: &'a Messages,
    pub others: &'a [Other<'a>],
}

#[derive(Debug)]
pub struct Other<'a> {
    pub network: NetworkConditions,
    pub hands: Hands,
    pub looks: Vec<LookAt<'a>>,
}

#[derive(Clone, Copy, Debug)]
pub struct LookAt<'a> {
    pub step: u32,
    pub from: From<'a>,
    pub shows: Option<OnShow>,
}

#[derive(Debug)]
pub struct Played {
    pub told: Value,
    pub pictures: Vec<Vec<u8>>,
}

struct Run {
    played: u32,
    end: End,
    wishes: Vec<(u32, Wish)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    Before(u32),
    After(u32),
}

enum Playing<'a> {
    OnAStage(&'a mut Stage),
    Alone(&'a mut Scenario),
}

impl End {
    const fn says(self) -> &'static str {
        match self {
            Self::AsAsked => "after the seconds asked for",
            Self::TookTooLong => "early, as playing took too long",

            Self::ByTheGame => {
                "early, as the game asked to be left, begun again or to go elsewhere"
            }
        }
    }
}

impl Playing<'_> {
    const fn game(&mut self) -> &mut Game {
        match self {
            Self::OnAStage(stage) => &mut stage.game,
            Self::Alone(scenario) => &mut scenario.game,
        }
    }

    fn goes_on(&mut self, passed: Duration, metering: Option<&mut Metering>) -> Result<()> {
        match (self, metering) {
            (Self::OnAStage(stage), Some(metering)) => metering.plays_a_frame(stage, passed)?,

            (Self::OnAStage(stage), None) => {
                stage.advance(passed);
                stage.hears_in_silence(passed);
                stage.wait_for_what_is_coming();
            }

            (Self::Alone(scenario), Some(metering)) => {
                metering.plays_a_frame_alone(|| scenario.advance(passed, &[]));
            }

            (Self::Alone(scenario), None) => scenario.advance(passed, &[]),
        }

        Ok(())
    }

    fn eye(&self) -> Option<View> {
        match self {
            Self::OnAStage(stage) => stage.watched(),
            Self::Alone(scenario) => scenario.seen_from(),
        }
    }

    fn where_one_is(&mut self) -> Map<String, Value> {
        let mut told = Map::new();

        let player = match self.game().world.get_resource::<Net>() {
            Some(net) if !net.hosts() => net.plays_as(),
            Some(_) | None => Some(Player::FIRST),
        };

        if let Some(standing) = player.and_then(|player| self.game().stands_player(player)) {
            told.insert("stands".to_owned(), telling::stands(&standing));
        }

        if let Some(view) = self.eye() {
            told.insert("eye".to_owned(), json!(view.position.to_array()));
            told.insert("looking_toward".to_owned(), json!(view.toward.to_array()));
        }

        told
    }

    fn takes_what_is_changed(&mut self, tried: &Tried) -> Result<Vec<Unled>> {
        Ok(match self {
            Self::OnAStage(stage) => {
                stage.change(&tried.scene, &tried.changed)?;
                stage.take_what_was_not_led()
            }

            Self::Alone(scenario) => scenario.change(&tried.scene, &tried.changed)?,
        })
    }

    fn takes_wishes(&mut self) -> Vec<Wish> {
        let wishes = std::mem::take(&mut self.game().world.resource_mut::<Wished>().0);

        for wish in &wishes {
            if let Wish::MakeReady { scene } = wish {
                match self {
                    Self::OnAStage(stage) => stage.makes_ready(scene),
                    Self::Alone(scenario) => scenario.makes_nothing_ready(),
                }
            }
        }

        wishes
    }
}

const fn ends_the_game(wish: &Wish) -> bool {
    matches!(wish, Wish::GoTo { .. } | Wish::StartOver | Wish::Leave)
}

fn wished(wish: &Wish) -> String {
    match wish {
        Wish::GoTo { scene } => format!("to go to {scene}"),
        Wish::MakeReady { scene } => format!("to make {scene} ready"),
        Wish::LetSceneGo => "to let go of the scene made ready".to_owned(),
        Wish::StartOver => "to start over".to_owned(),
        Wish::Leave => "to be left".to_owned(),
        Wish::FillTheScreen { fills: true } => "to fill the screen".to_owned(),
        Wish::FillTheScreen { fills: false } => "to leave the screen".to_owned(),
        Wish::OpenSettings => "to open its settings".to_owned(),
        Wish::Host(_) => "to be opened to others over the network".to_owned(),
        Wish::Join(_) => "to join another's game over the network".to_owned(),
        Wish::GoOnAlone => "to go on alone".to_owned(),
        Wish::Save { slot, .. } => format!("to be saved as {slot}"),
        Wish::Load { slot, .. } | Wish::LoadAllTheSame { slot, .. } => format!("to load {slot}"),
        Wish::BeginAnew => "to begin the game anew".to_owned(),
    }
}

fn needs_a_stage(scene: &Scene) -> bool {
    scene.entities.values().any(|written| {
        let is_shaped_by_its_model = written
            .parts
            .get(SOLID)
            .and_then(|solid| solid.get(SHAPE)?.as_str())
            .is_some_and(|shape| SHAPES_OF_A_MODEL.contains(&shape));

        is_shaped_by_its_model
            || NEEDS_WHAT_MODELS_BRING
                .iter()
                .any(|part| written.parts.contains_key(*part))
    })
}

fn follows(
    stage: &mut Stage,
    scene: &Scene,
    script: Option<&str>,
    document: &Document,
) -> Result<()> {
    if let Some(script) = script {
        knows_the_script(&mut stage.game, script)?;
    }

    if let Some(before) = stage.written() {
        let changed: BTreeSet<Id> = before
            .entities
            .keys()
            .chain(scene.entities.keys())
            .filter(|id| before.entities.get(*id) != scene.entities.get(*id))
            .cloned()
            .collect();
        let whole = before.whole != scene.whole;

        stage.change(
            scene,
            &Changed {
                entities: changed,
                whole,
                ..Changed::default()
            },
        )?;
    }

    stage.game.world.insert_resource(document.prefabs().clone());
    stage.advance(Duration::ZERO);

    Ok(())
}

fn looked(view: View, from: From<'_>) -> View {
    let position = from.from.map_or(view.position, DVec3::from);

    if view.flat.is_some() {
        let middle = from.at.map_or(position, DVec3::from);

        return View {
            position: DVec3::new(middle.x, middle.y, view.position.z),
            ..view
        };
    }

    if from.from.is_none() && from.at.is_none() {
        return view;
    }

    let toward = from.at.map_or(view.toward, |at| {
        (DVec3::from(at) - position)
            .normalize_or(view.toward.as_dvec3())
            .as_vec3()
    });
    let up = if toward.y.abs() > STRAIGHT_UP_OR_DOWN {
        Vec3::NEG_Z
    } else {
        Vec3::Y
    };

    View {
        position,
        toward,
        up,
        ..view.without_a_lens()
    }
}

fn seen_from(stage: &mut Stage, from: From<'_>) -> Result<View> {
    let view = match from.view {
        None => match stage.watched() {
            Some(watched) => watched,
            None => stage.view(None)?,
        },

        Some(name) => {
            let views = stage.views();

            views
                .iter()
                .find(|named| named.name == name)
                .map(|named| named.view)
                .ok_or_else(|| Refusal::NoSuchView {
                    name: name.to_owned(),
                    near: Near::to(name, views.iter().map(|named| named.name.as_str())),
                })?
        }
    };

    Ok(looked(stage.as_the_scene_sees(view), from))
}

const fn is_only_of_a_played_game(shown: Option<OnShow>) -> bool {
    matches!(
        shown,
        Some(OnShow::Sketches | OnShow::Solids | OnShow::Sounds)
    )
}

fn shows(stage: &mut Stage, shown: Option<OnShow>) -> Result<()> {
    stage.reveals(shown.and_then(OnShow::reveal));
    stage.shows_where_one_walks(shown == Some(OnShow::Navigation))?;

    Ok(())
}

fn in_hundredths(value: f32) -> f64 {
    (f64::from(value) * 100.0).round() / 100.0
}

fn in_thousandths(seconds: f64) -> f64 {
    (seconds * 1000.0).round() / 1000.0
}

fn pictured(
    gpu: &Gpu,
    stage: &mut Stage,
    (shot, played): (&Shot<'_>, Duration),
    halt: &Halt,
) -> Result<Picture> {
    stage.wait_for_what_is_coming();

    let view = seen_from(stage, shot.from)?;

    stage.waits_for_all_in_sight_of(&view, shot.size);
    halt.goes_on()?;
    shows(stage, shot.shows)?;

    let drawn = settled_picture(gpu, stage, view, shot.size, FRAMES_OF_A_PICTURE);

    shows(stage, None)?;

    let (png, spent) = drawn?;

    let mut told = json!({
        "width": shot.size.width,
        "height": shot.size.height,
        "seen_from": view.position.to_array(),
        "looking_toward": view.toward.to_array(),
        "played_seconds": played.as_secs_f64(),
        "frames": spent.frames,
    });

    if let Some(shown) = shot.shows {
        told["aspect"] = Value::from(shown.name());
        told["aspect_shows"] = Value::from(shown.said());
    }

    if let Some(grain) = spent.grain {
        told["grain_left_in_steps_of_255"] = Value::from(in_hundredths(grain));
    }

    let missing = stage.missing();

    if !missing.is_empty() {
        told["files_that_could_not_be_brought"] = Value::from(Vec::from_iter(missing));
    }

    Ok(Picture { png, told })
}

fn plays_on(
    playing: &mut Playing<'_>,
    steps: u32,
    (halt, mut metering): (&Halt, Option<&mut Metering>),
    mut turns: impl FnMut(&mut Playing<'_>, Turn) -> Result<()>,
) -> Result<Run> {
    let began = Instant::now();
    let mut wishes = Vec::new();

    for step in 0..steps {
        halt.goes_on()?;

        if began.elapsed() > LONGEST_WAITED {
            return Ok(Run {
                played: step,
                end: End::TookTooLong,
                wishes,
            });
        }

        turns(playing, Turn::Before(step))?;
        playing.goes_on(Tape::STEP, metering.as_deref_mut())?;
        turns(playing, Turn::After(step))?;

        let wished = playing.takes_wishes();
        let is_over = wished.iter().any(ends_the_game);

        wishes.extend(wished.into_iter().map(|wish| (step + 1, wish)));

        if is_over {
            return Ok(Run {
                played: step + 1,
                end: End::ByTheGame,
                wishes,
            });
        }
    }

    turns(playing, Turn::Before(steps))?;

    Ok(Run {
        played: steps,
        end: End::AsAsked,
        wishes,
    })
}

fn seconds_at(step: u32) -> f64 {
    Tape::STEP.saturating_mul(step).as_secs_f64()
}

fn said_at(step: u32) -> String {
    format!("{:.2}s", seconds_at(step))
}

#[derive(Default)]
struct Lines {
    shown: BTreeSet<LineAt>,
    said: VecDeque<Value>,
    left_out: usize,
}

impl Lines {
    fn hears(&mut self, game: &mut Game, seconds: f64) {
        let shown = game.lines_shown();

        for line in shown.iter().filter(|line| !self.shown.contains(&line.at)) {
            let mut said = json!({
                "at": in_thousandths(seconds),
                "says": telling::text(&line.says, false),
            });

            if !line.who.is_empty() {
                said["who"] = telling::text(&line.who, false);
            }

            if self.said.len() == MOST_LINES_SAID {
                self.said.pop_front();
                self.left_out += 1;
            }

            self.said.push_back(said);
        }

        self.shown = shown.into_iter().map(|line| line.at).collect();
    }

    fn tells(&mut self, told: &mut Value) {
        if !self.said.is_empty() {
            told["said"] = Value::from(Vec::from(mem::take(&mut self.said)));
        }

        if self.left_out > 0 {
            told["said_earlier_left_out"] = Value::from(self.left_out);
        }
    }
}

struct Controls<'a> {
    hands: &'a Hands,
    looks: &'a [LookAt<'a>],
    wound: Wound,
    choosing: Vec<(Entity, &'a Id)>,
    not_chosen: Vec<String>,
    seen: Vec<Value>,
    lines: Lines,
}

#[derive(Clone, Copy)]
struct Looking<'a> {
    gpu: Option<&'a Gpu>,
    size: Size,
    halt: &'a Halt,
}

impl<'a> Controls<'a> {
    fn of(hands: &'a Hands, looks: &'a [LookAt<'a>]) -> Self {
        Self {
            hands,
            looks,
            wound: Wound::of(hands.tape.clone()),
            choosing: Vec::new(),
            not_chosen: Vec::new(),
            seen: Vec::new(),
            lines: Lines::default(),
        }
    }

    fn does_what_is_due(&mut self, game: &mut Game, step: u32) -> Result<()> {
        for asked in self.hands.asked.iter().filter(|one| one.step == step) {
            game.action_asked(&asked.name, asked.asks)
                .map_err(|refusal| refused_action(game, &asked.name, refusal))?;
        }

        self.wound.asks_what_is_due_at(step, game);

        for chooses in self.hands.chooses.iter().filter(|one| one.step == step) {
            let buttons = game.buttons();
            let button =
                buttons
                    .get(&chooses.id)
                    .copied()
                    .ok_or_else(|| Refusal::NoSuchButton {
                        id: chooses.id.as_str().to_owned(),
                        near: Near::to(chooses.id.as_str(), buttons.keys().map(Id::as_str)),
                    })?;

            game.chooses_button(button);
            self.choosing.push((button, &chooses.id));
        }

        Ok(())
    }

    fn hears_what_was_chosen(&mut self, game: &mut Game, step: u32) {
        for (button, id) in self.choosing.drain(..) {
            if !game.has_chosen(button) {
                self.not_chosen.push(format!("{} {id}", said_at(step)));
            }
        }
    }

    fn looks_at(
        &mut self,
        playing: &mut Playing<'_>,
        step: u32,
        looking: Looking<'_>,
        pictures: &mut Vec<Vec<u8>>,
    ) -> Result<()> {
        for look in self.looks.iter().filter(|look| look.step == step) {
            let mut told = playing.where_one_is();

            told.insert(
                "at".to_owned(),
                json!(in_thousandths(seconds_at(look.step))),
            );

            if let (Some(gpu), Playing::OnAStage(stage)) = (looking.gpu, &mut *playing) {
                let shot = Shot {
                    from: look.from,
                    size: looking.size,
                    shows: look.shows,
                    after: Duration::ZERO,
                };
                let played = Tape::STEP.saturating_mul(look.step);

                let picture = pictured(gpu, stage, (&shot, played), looking.halt)?;

                pictures.push(picture.png);
                told.insert("picture_number".to_owned(), json!(pictures.len()));
                told.insert("picture".to_owned(), picture.told);
            }

            self.seen.push(Value::Object(told));
        }

        Ok(())
    }

    fn not_reached(&self, played: u32) -> (Vec<String>, Vec<String>) {
        let hands = self
            .hands
            .asked
            .iter()
            .map(|asked| (asked.step, asked.name.as_str()))
            .chain(
                self.hands
                    .chooses
                    .iter()
                    .map(|chooses| (chooses.step, chooses.id.as_str())),
            )
            .filter(|(step, _)| *step >= played)
            .map(|(step, name)| format!("{} {name}", said_at(step)))
            .collect();
        let looks = self
            .looks
            .iter()
            .filter(|look| look.step > played)
            .map(|look| said_at(look.step))
            .collect();

        (hands, looks)
    }

    fn tells(&mut self, told: &mut Value, played: u32) {
        let (hands_left, looks_left) = self.not_reached(played);

        for (key, all) in [
            ("buttons_not_chosen", mem::take(&mut self.not_chosen)),
            ("hands_not_reached", hands_left),
            ("looks_not_reached", looks_left),
        ] {
            if !all.is_empty() {
                told[key] = Value::from(all);
            }
        }

        self.lines.tells(told);

        if !self.seen.is_empty() {
            told["looks"] = Value::from(mem::take(&mut self.seen));
        }
    }
}

struct Course<'a> {
    play: &'a Play<'a>,
    gpu: Option<&'a Gpu>,
    halt: &'a Halt,
    steps: u32,
    controls: Controls<'a>,
    company: Vec<Company<'a>>,
    changes_at: Option<(u32, &'a Tried)>,
    taken: Option<(&'a Tried, Vec<Unled>)>,
    pictures: Vec<Vec<u8>>,
    is_unheard: bool,
}

impl<'a> Course<'a> {
    fn of(
        play: &'a Play<'a>,
        gpu: Option<&'a Gpu>,
        halt: &'a Halt,
        company: Vec<Company<'a>>,
    ) -> Self {
        let steps = Tape::steps_in(play.lasts);
        let changes_at = play
            .changes
            .filter(|(_, after)| *after <= play.lasts)
            .map(|(tried, after)| (Tape::steps_in(after).min(steps), tried));

        Self {
            play,
            gpu,
            halt,
            steps,
            controls: Controls::of(play.hands, play.looks),
            company,
            changes_at,
            taken: None,
            pictures: Vec::new(),
            is_unheard: false,
        }
    }

    const fn looking(&self) -> Looking<'a> {
        Looking {
            gpu: self.gpu,
            size: self.play.size,
            halt: self.halt,
        }
    }

    fn turns(&mut self, playing: &mut Playing<'_>, turn: Turn) -> Result<()> {
        match turn {
            Turn::Before(step) => self.before(playing, step),
            Turn::After(step) => self.after(playing, step),
        }
    }

    fn before(&mut self, playing: &mut Playing<'_>, step: u32) -> Result<()> {
        let looking = self.looking();

        self.play
            .messages
            .is_at(Some(Tape::STEP.saturating_mul(step)));

        if let Some((_, tried)) = self.changes_at.filter(|(at, _)| *at == step) {
            self.taken = Some((tried, playing.takes_what_is_changed(tried)?));
        }

        if step == 0 {
            self.controls.lines.hears(playing.game(), 0.0);
        }

        self.controls
            .looks_at(playing, step, looking, &mut self.pictures)?;

        if step < self.steps {
            self.controls.does_what_is_due(playing.game(), step)?;
        } else {
            for one in &mut self.company {
                one.looks_at(step, looking, &mut self.pictures)?;
            }
        }

        Ok(())
    }

    fn after(&mut self, playing: &mut Playing<'_>, step: u32) -> Result<()> {
        let looking = self.looking();
        let changes = self
            .changes_at
            .filter(|(at, _)| *at == step)
            .map(|(_, tried)| tried);

        self.controls.hears_what_was_chosen(playing.game(), step);
        self.controls
            .lines
            .hears(playing.game(), seconds_at(step + 1));

        for one in &mut self.company {
            self.play.messages.is_by(Some(one.number));

            let went = one.takes_a_step(step, changes, looking, &mut self.pictures);

            self.play.messages.is_by(None);
            went?;
            one.is_measured_against(playing.game(), step);
        }

        Ok(())
    }
}

fn refused_action(game: &Game, name: &str, refusal: laurus_script::Refusal) -> Refusal {
    if !matches!(refusal, laurus_script::Refusal::NoSuchAction { .. }) {
        return Refusal::AskedOtherwise(refusal);
    }

    let actions = game.actions();

    Refusal::NoSuchAction {
        name: name.to_owned(),
        near: Near::to(name, actions.keys().map(String::as_str)),
        there_are: AllOf(
            actions
                .iter()
                .map(|(action, hand)| format!("{action} ({hand})"))
                .collect(),
        ),
    }
}

fn read_after(world: &World, registry: &Registry, id: &Id) -> Value {
    let found = world.resource::<Known>().entity(id);

    let Some((entity, written)) =
        found.and_then(|entity| Some((entity, Written::of(world, registry, entity)?)))
    else {
        return json!({ "id": id.as_str(), "is_there": false });
    };

    let mut told = telling::entity(id.as_str(), &written, false);

    if let Some(standing) = world.get::<Standing>(entity) {
        told["stands_in_the_scene"] = telling::stands(standing);
    }

    let keeps = script_keeps(world, entity);

    if !keeps.is_empty() {
        told["script_keeps"] = telling::kept(&keeps);
    }

    told
}

fn told_of_faults(world: &World) -> Vec<Value> {
    world
        .resource::<Faults>()
        .0
        .iter()
        .map(|(entity, error)| {
            json!({
                "entity": world.get::<Id>(*entity).map(Id::as_str),
                "says": telling::said(error),
            })
        })
        .collect()
}

fn costs_of(
    metering: &Metering,
    playing: &mut Playing<'_>,
    gpu: Option<&Gpu>,
    size: Size,
) -> Value {
    let (census, on) = match (playing, gpu) {
        (Playing::OnAStage(stage), Some(gpu)) => (
            metering.census_of_a_stage(gpu, stage),
            MeasuredOn::of_a_stage(gpu, stage, size, FramesOf::Played),
        ),

        (playing, _) => (
            Census::of(&mut playing.game().world),
            MeasuredOn::alone(FramesOf::Played),
        ),
    };

    metering.report(census, on).as_json()
}

fn told_of(
    playing: &mut Playing<'_>,
    registry: &Registry,
    mut course: Course<'_>,
) -> Result<Played> {
    let play = course.play;
    let halt = course.halt;

    if *play.hands != Hands::default() || !course.company.is_empty() {
        playing.goes_on(AHEAD_OF_THE_FIRST_STEP, None)?;

        for one in &mut course.company {
            play.messages.is_by(Some(one.number));

            let went = one.playing().goes_on(AHEAD_OF_THE_FIRST_STEP, None);

            play.messages.is_by(None);
            went?;
        }
    }

    let mut metering = match (play.costs, course.gpu, &*playing) {
        (false, ..) => None,

        (true, Some(gpu), Playing::OnAStage(_)) => Some(Metering::begins_drawing(gpu, play.size)?),

        (true, ..) => Some(Metering::begins()),
    };

    let steps = course.steps;
    let Run {
        played,
        end,
        wishes,
    } = plays_on(
        playing,
        steps,
        (halt, metering.as_mut()),
        |playing, turn| course.turns(playing, turn),
    )?;

    let costs = metering.map(|metering| costs_of(&metering, playing, course.gpu, play.size));
    let lasted = match end {
        End::AsAsked => play.lasts.as_secs_f64(),
        End::TookTooLong | End::ByTheGame => seconds_at(played),
    };
    let at_the_end = playing.where_one_is();
    let has_a_stage = matches!(playing, Playing::OnAStage(_));
    let world = &playing.game().world;

    let mut told = json!({
        "played_seconds": lasted,
        "ended": end.says(),
        "models_and_grounds_were_brought": has_a_stage,
        "script_faults": told_of_faults(world),
    });

    if let Some(costs) = costs {
        told["costs"] = costs;
    }

    if play.changes.is_some() {
        told["took_the_changes"] = Value::from(course.taken.is_some());
    }

    if let Some((tried, unled)) = &course.taken {
        told["entities_each_made_or_renamed"] = tried.made.clone();

        if !unled.is_empty() {
            told["changes_not_taken"] = unled
                .iter()
                .map(ToString::to_string)
                .map(Value::from)
                .collect();
        }
    }

    if !wishes.is_empty() {
        told["the_game_asked"] = wishes
            .iter()
            .map(|(step, wish)| Value::from(format!("{} {}", said_at(*step), wished(wish))))
            .collect();
    }

    if !play.reads.is_empty() {
        told["entities_after"] = play
            .reads
            .iter()
            .map(|id| read_after(world, registry, id))
            .collect();
    }

    if !play.looks.is_empty() && course.gpu.is_none() {
        told["pictures_not_taken"] = Value::from("there is no graphics card to draw them with");
    }

    if course.is_unheard {
        told["what_is_heard_not_answered"] =
            Value::from("there is no graphics card to follow the sounds with");
    }

    course.controls.tells(&mut told, played);

    if !course.company.is_empty() {
        told["others"] = course
            .company
            .iter_mut()
            .map(|one| one.told(play.messages, played))
            .collect();
    }

    if !at_the_end.is_empty() {
        told["at_the_end"] = Value::Object(at_the_end);
    }

    Ok(Played {
        told,
        pictures: course.pictures,
    })
}

fn shows_what_is_looked_at(game: &mut Game, looks: &[LookAt<'_>]) {
    let shows = |aspect| looks.iter().any(|look| look.shows == Some(aspect));

    game.shows_sketches(shows(OnShow::Sketches));
    game.shows_solids(shows(OnShow::Solids));
    game.shows_sounds(shows(OnShow::Sounds));
}

fn knows_the_script(game: &mut Game, script: &str) -> Result<()> {
    game.world
        .resource_mut::<Scripts>()
        .read(GIVEN_FILE, script)
        .map_err(|source| Refusal::ScriptNotRead {
            source: Box::new(source),
        })
}

fn with_the_script(open: &Open, script: &str) -> Result<(Scene, Game)> {
    let mut game = Game::default();
    let mut scene = open.document.scene().clone();
    let id = open.document.unused(GIVEN).ok_or(Refusal::NoIdLeft)?;

    knows_the_script(&mut game, script)?;

    scene.entities.insert(
        id,
        Written::default().with(&Script {
            file: GIVEN_FILE.to_owned(),
            ..Script::default()
        }),
    );

    Ok((scene, game))
}

fn device<'a>(gpu: &'a mut Option<Gpu>, folders: &Folders) -> Result<&'a Gpu> {
    let held = match gpu.take() {
        Some(held) => held,
        None => without_a_window_beside(folders, Validation::of_this_build())?,
    };

    Ok(gpu.insert(held))
}

impl Seeing {
    pub fn lets_go(&mut self) {
        self.seen = None;
        self.gpu = None;
    }

    pub(super) fn stage_of(
        &mut self,
        (named, document): (&str, &Document),
        (scene, script): (&Scene, Option<&str>),
        folders: &Folders,
    ) -> Result<(&Gpu, &mut Stage)> {
        let gpu = device(&mut self.gpu, folders)?;

        let seen = match self.seen.take().filter(|seen| seen.scene == named) {
            Some(seen) => seen,

            None => Seen {
                scene: named.to_owned(),
                stage: Stage::open_to_edit(gpu, document.path(), folders, Game::default())?,
            },
        };
        let seen = self.seen.insert(seen);

        follows(&mut seen.stage, scene, script, document)?;

        Ok((gpu, &mut seen.stage))
    }

    pub(super) fn starts_over_after<T>(&mut self, went: Result<T>) -> Result<T> {
        if matches!(went, Err(Refusal::Engine { .. })) {
            self.seen = None;
        }

        went
    }

    pub fn captures(
        &mut self,
        open: &Open,
        folders: &Folders,
        shot: &Shot<'_>,
        halt: &Halt,
    ) -> Result<Picture> {
        let went = self.captured(open, folders, shot, halt);

        self.starts_over_after(went)
    }

    fn captured(
        &mut self,
        open: &Open,
        folders: &Folders,
        shot: &Shot<'_>,
        halt: &Halt,
    ) -> Result<Picture> {
        let (gpu, stage) = self.stage_of(
            (&open.scene, &open.document),
            (open.document.scene(), None),
            folders,
        )?;

        if shot.after.is_zero() && !is_only_of_a_played_game(shot.shows) {
            return pictured(gpu, stage, (shot, Duration::ZERO), halt);
        }

        let lasts = OnShow::played_for(shot.shows, shot.after);

        let mut game = Game::default();

        game.shows_sketches(shot.shows == Some(OnShow::Sketches));
        game.shows_solids(shot.shows == Some(OnShow::Solids));
        game.shows_sounds(shot.shows == Some(OnShow::Sounds));
        stage.play(game)?;

        let steps = Tape::steps_in(lasts);
        let playing = &mut Playing::OnAStage(stage);

        let went = plays_on(playing, steps, (halt, None), |_, _| Ok(())).and_then(
            |Run { played, end, .. }| {
                let played = match end {
                    End::AsAsked => lasts,
                    End::TookTooLong | End::ByTheGame => Tape::STEP.saturating_mul(played),
                };

                pictured(gpu, stage, (shot, played), halt)
            },
        );

        stage.stop();

        went
    }

    pub fn plays(
        &mut self,
        open: &Open,
        (folders, registry): (&Folders, &Registry),
        play: &Play<'_>,
        halt: &Halt,
    ) -> Result<Played> {
        play.messages.is_at(Some(Duration::ZERO));

        let went = self.played(open, (folders, registry), play, halt);

        play.messages.is_at(None);
        play.messages.is_by(None);

        self.starts_over_after(went)
    }

    fn played(
        &mut self,
        open: &Open,
        (folders, registry): (&Folders, &Registry),
        play: &Play<'_>,
        halt: &Halt,
    ) -> Result<Played> {
        let (scene, mut game) = match play.script {
            Some(script) => with_the_script(open, script)?,
            None => (open.document.scene().clone(), Game::default()),
        };

        let is_shaped_by_models = needs_a_stage(&scene)
            || play
                .changes
                .is_some_and(|(tried, _)| needs_a_stage(&tried.scene));
        let without_one = if is_shaped_by_models {
            "no graphics card brings models and grounds in, so nothing stands on them"
        } else {
            "no graphics card draws what is looked at or follows what is heard"
        };
        let is_looked_at =
            !play.looks.is_empty() || play.others.iter().any(|other| !other.looks.is_empty());

        let prefabs = open.document.prefabs();
        let is_listened_to = [
            Some((&scene, play.script)),
            play.changes.map(|(tried, _)| (&tried.scene, None)),
        ]
        .into_iter()
        .flatten()
        .any(|(scene, given)| {
            asks_what_is_heard(
                open.document.path(),
                (folders, registry),
                (scene, prefabs),
                given,
            )
        });
        let needs_a_device = is_shaped_by_models || play.costs || is_looked_at || is_listened_to;

        if needs_a_device && self.has_a_device(folders, without_one) {
            let (gpu, stage) = self.stage_of(
                (&open.scene, &open.document),
                (&scene, play.script),
                folders,
            )?;

            shows_what_is_looked_at(&mut game, play.looks);
            stage.play(game)?;

            let went = company::on_stages(gpu, stage, (open, folders), play).and_then(|company| {
                let course = Course::of(play, Some(gpu), halt, company);

                told_of(&mut Playing::OnAStage(stage), registry, course)
            });

            stage.stop();

            return went;
        }

        let mut scenario = Scenario::of_what_is_edited(
            open.document.path(),
            &scene,
            open.document.prefabs(),
            folders,
            game,
        )?;

        let company = company::alone(&mut scenario, (&scene, open, folders), play)?;

        told_of(
            &mut Playing::Alone(&mut scenario),
            registry,
            Course {
                is_unheard: is_listened_to,
                ..Course::of(play, None, halt, company)
            },
        )
    }

    pub fn pictures_an_effect(
        &mut self,
        (folders, roots): (&Folders, &Roots),
        shown: (&EffectAlone, SeenAlone),
    ) -> Result<Option<EffectPictured>> {
        if !self.has_a_device(folders, "an effect is told and not drawn") {
            return Ok(None);
        }

        let gpu = device(&mut self.gpu, folders)?;

        Ok(Some(an_effect_pictured(
            gpu,
            (&folders.library, roots),
            shown,
        )?))
    }

    fn has_a_device(&mut self, folders: &Folders, otherwise: &'static str) -> bool {
        device(&mut self.gpu, folders)
            .inspect_err(|refusal| {
                tracing::warn!(error = refusal as &dyn std::error::Error, "{otherwise}");
            })
            .is_ok()
    }
}
