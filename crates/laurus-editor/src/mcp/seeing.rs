use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

use glam::{DVec3, Vec3};
use laurus_platform::Size;
use laurus_render::{Gpu, View};
use laurus_runtime::{
    Changed, EffectAlone, EffectPictured, Folders, Game, OnShow, Roots, Scenario, SeenAlone, Stage,
    Validation, Wish, Wished, an_effect_pictured, settled_picture, without_a_window_beside,
};
use laurus_scene::{Id, Known, Registry, Scene, Standing, Unled, Written, ecs::world::World};
use laurus_script::{Faults, Script, Scripts, script_keeps};
use serde_json::{Value, json};

use super::{
    changing::Tried,
    held::{Halt, Open},
    refusal::{Near, Refusal, Result},
    telling,
};
use crate::document::Document;

const FRAME: Duration = Duration::from_nanos(16_666_667);
const FRAMES_OF_A_PICTURE: u32 = 64;
const LONGEST_WAITED: Duration = Duration::from_secs(300);
const GIVEN: &str = "the-script-given";
const GIVEN_FILE: &str = "the-script-given.rhai";
const NEEDS_WHAT_MODELS_BRING: [&str; 9] = [
    "terrain", "strewn", "motion", "grip", "ragdoll", "region", "cloth", "breaks", "shard",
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
}

enum Playing<'a> {
    OnAStage(&'a mut Stage),
    Alone(Box<Scenario>),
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

    fn goes_on(&mut self) {
        match self {
            Self::OnAStage(stage) => {
                stage.advance(FRAME);
                stage.hears_in_silence(FRAME);
                stage.wait_for_what_is_coming();
            }

            Self::Alone(scenario) => scenario.advance(FRAME, &[]),
        }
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
        std::mem::take(&mut self.game().world.resource_mut::<Wished>().0)
    }
}

const fn ends_the_game(wish: &Wish) -> bool {
    matches!(wish, Wish::GoTo { .. } | Wish::StartOver | Wish::Leave)
}

fn wished(wish: &Wish) -> String {
    match wish {
        Wish::GoTo { scene } => format!("to go to {scene}"),
        Wish::StartOver => "to start over".to_owned(),
        Wish::Leave => "to be left".to_owned(),
        Wish::FillTheScreen { fills: true } => "to fill the screen".to_owned(),
        Wish::FillTheScreen { fills: false } => "to leave the screen".to_owned(),
        Wish::OpenSettings => "to open its settings".to_owned(),
        Wish::Host(_) => "to be opened to others over the network".to_owned(),
        Wish::Join(_) => "to join another's game over the network".to_owned(),
        Wish::GoOnAlone => "to go on alone".to_owned(),
        Wish::Save { slot, .. } => format!("to be saved as {slot}"),
        Wish::Load { slot, .. } => format!("to load {slot}"),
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

fn shows(stage: &mut Stage, shown: Option<OnShow>) -> Result<()> {
    stage.reveals(shown.and_then(OnShow::reveal));
    stage.shows_where_one_walks(shown == Some(OnShow::Navigation))?;

    Ok(())
}

fn in_hundredths(value: f32) -> f64 {
    (f64::from(value) * 100.0).round() / 100.0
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
    lasts: Duration,
    halt: &Halt,
) -> Result<(Duration, End, Vec<Wish>)> {
    let began = Instant::now();
    let mut wishes = Vec::new();
    let mut played = Duration::ZERO;

    while played < lasts {
        halt.goes_on()?;

        if began.elapsed() > LONGEST_WAITED {
            return Ok((played, End::TookTooLong, wishes));
        }

        playing.goes_on();
        played += FRAME;
        wishes.extend(playing.takes_wishes());

        if wishes.iter().any(ends_the_game) {
            return Ok((played, End::ByTheGame, wishes));
        }
    }

    Ok((lasts, End::AsAsked, wishes))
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

fn told_of(
    playing: &mut Playing<'_>,
    (registry, play): (&Registry, &Play<'_>),
    halt: &Halt,
) -> Result<Value> {
    let (tried, first) = play
        .changes
        .filter(|(_, after)| *after <= play.lasts)
        .unzip();
    let first = first.unwrap_or(play.lasts);

    let (mut played, mut end, mut wishes) = plays_on(playing, first, halt)?;
    let mut taken = None;

    if let Some(tried) = tried.filter(|_| end == End::AsAsked) {
        taken = Some((tried, playing.takes_what_is_changed(tried)?));

        let (more, ended, wished) = plays_on(playing, play.lasts - first, halt)?;

        played += more;
        end = ended;
        wishes.extend(wished);
    }

    let has_a_stage = matches!(playing, Playing::OnAStage(_));
    let world = &playing.game().world;

    let mut told = json!({
        "played_seconds": played.as_secs_f64(),
        "ended": end.says(),
        "models_and_grounds_were_brought": has_a_stage,
        "script_faults": told_of_faults(world),
    });

    if play.changes.is_some() {
        told["took_the_changes"] = Value::from(taken.is_some());
    }

    if let Some((tried, unled)) = taken {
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
        told["the_game_asked"] = wishes.iter().map(wished).map(Value::from).collect();
    }

    if !play.reads.is_empty() {
        told["entities_after"] = play
            .reads
            .iter()
            .map(|id| read_after(world, registry, id))
            .collect();
    }

    Ok(told)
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

        if shot.after.is_zero() && shot.shows != Some(OnShow::Sketches) {
            return pictured(gpu, stage, (shot, Duration::ZERO), halt);
        }

        let lasts = OnShow::played_for(shot.shows, shot.after);

        let mut game = Game::default();

        game.shows_sketches(shot.shows == Some(OnShow::Sketches));
        stage.play(game)?;

        let went = plays_on(&mut Playing::OnAStage(stage), lasts, halt)
            .and_then(|(played, ..)| pictured(gpu, stage, (shot, played), halt));

        stage.stop();

        went
    }

    pub fn plays(
        &mut self,
        open: &Open,
        (folders, registry): (&Folders, &Registry),
        play: &Play<'_>,
        halt: &Halt,
    ) -> Result<Value> {
        let went = self.played(open, (folders, registry), play, halt);

        self.starts_over_after(went)
    }

    fn played(
        &mut self,
        open: &Open,
        (folders, registry): (&Folders, &Registry),
        play: &Play<'_>,
        halt: &Halt,
    ) -> Result<Value> {
        let (scene, game) = match play.script {
            Some(script) => with_the_script(open, script)?,
            None => (open.document.scene().clone(), Game::default()),
        };

        let is_shaped_by_models = needs_a_stage(&scene)
            || play
                .changes
                .is_some_and(|(tried, _)| needs_a_stage(&tried.scene));

        if is_shaped_by_models && self.has_what_brings_models(folders) {
            let (_, stage) = self.stage_of(
                (&open.scene, &open.document),
                (&scene, play.script),
                folders,
            )?;

            stage.play(game)?;

            let went = told_of(&mut Playing::OnAStage(stage), (registry, play), halt);

            stage.stop();

            return went;
        }

        let scenario = Scenario::of_what_is_edited(
            open.document.path(),
            &scene,
            open.document.prefabs(),
            folders,
            game,
        )?;

        told_of(
            &mut Playing::Alone(Box::new(scenario)),
            (registry, play),
            halt,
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

    fn has_what_brings_models(&mut self, folders: &Folders) -> bool {
        self.has_a_device(
            folders,
            "no graphics card brings models and grounds in, so nothing stands on them",
        )
    }
}
