use std::{
    collections::BTreeMap,
    ffi::CString,
    mem,
    ops::ControlFlow,
    panic,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{Receiver, channel},
    },
    thread::{Builder, JoinHandle},
    time::{Duration, Instant},
};

use bevy_ecs::{entity::Entity, world::Mut};
use laurus_asset::Wanted;
use laurus_audio::{Desk, Microphones, ScoreId, desk_and_mixer};
use laurus_color::ImageDescription;
use laurus_core::{Asking, Reading, span, waiting};
use laurus_input::{Player, Source};
use laurus_interface::Interface;
use laurus_platform::{
    Board, Event, Gamepads as _, Key, PadId, PointerPicture, Request, Rumble, Scale, Size, Wait,
    Window as _,
};
use laurus_render::{
    Area, Complaints, Cover, Drawn, Eye, Eyes, Gpu, Likeness, LikenessId, Outlines, Overlay,
    Presents, Renderer, Seen, Shot, Showing, Sounded, Validation, View,
};
use laurus_scene::Clock;
use parking_lot::Mutex;

use crate::{
    ahead::{
        Ahead, GoesAlong, HowReady, Meant, WhyNotReady, could_not_open,
        readying::{Coming, LettingGo, MakesDo, Readying, Taken},
    },
    backend::{Microphones as OfTheSystem, Pads, Sink, Window},
    capture::SDR,
    course::{FillsTheScreen, Makes, Wish, Wished},
    crashes::{self, Crashes, Lookout},
    cuts::Cuts,
    error::{Error, Result},
    game::{Asked, Bound, Game, Seat},
    interface::{Pointing, Strokes, hears_what_was_seen, looked_for, menu::Menu},
    late::Conditions,
    latency::{Lags, Latency},
    lights::Lighting,
    mods::{OthersThan, Trying, lays_the_mods_anew, lays_the_mods_of},
    music::Carried,
    net::{
        Meets, Net, Opens, Reaches, Whom,
        meets::{Met, Where},
        talk::talk_goes_on_while_the_game_stands,
        with_others::WithOthers,
    },
    overseer::{Around, Nobody, Overseer, Pointed, Snapshot, Watched},
    pace::{A_SIXTIETH, Pace, Took},
    person::stands_where_one_flew,
    project::Opened,
    reading::Aloud,
    rumble::{Shaking, felt_by_one},
    saves::Saved,
    screen::FILLS_THE_SCREEN,
    settings::{FULL, LATENCY, RUMBLE, TEARS, opens},
    stage::{Begins, Folders, Looks, OpenedTo, Stage},
    telling::{Drew, Teller},
    upscaling::{Unavailable, UpscaledBy, upscalers_for},
    waiting::{Progress, Tidings, Waiting},
    walk::{Walk, asked_to_stand_at},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Drew(Drawn),
    Closed,
}

struct Behind {
    playing: Box<Playing>,
    meant: Meant,
}

struct Opening {
    behind: Option<Behind>,
    stage: JoinHandle<Result<(Stage, View)>>,
    wanted: Wanted,
    since: Instant,
    progress: Progress,
    told: Receiver<Waiting>,
    waiting: Option<Box<Waiting>>,
    share: f32,
    music: Option<ScoreId>,
    along: Option<Box<GoesAlong>>,
}

struct MadeAhead {
    scene: Readying<(Stage, View)>,
    before: MakesDo,
}

struct Following {
    scene: Readying<(Stage, View)>,
    net: Box<Net>,
}

impl MadeAhead {
    fn unless_it_failed(self) -> Option<Self> {
        let named = self.scene.scene().to_string_lossy().into_owned();
        let followed = self.scene.follows();

        followed
            .inspect_err(|error| {
                HowReady::failed(&named, error);
            })
            .ok()
            .map(|(scene, _)| Self {
                scene,
                before: self.before,
            })
    }
}

impl Opening {
    fn follows(&mut self, is_ready_for_worlds: bool) {
        if let Ok(waiting) = self.told.try_recv() {
            self.waiting = Some(Box::new(waiting));
        }

        self.share = self.share.max(self.progress.share(is_ready_for_worlds));
    }

    fn shows_its_panel(&mut self, world_in: Area) -> Result<Option<Overlay<'_>>> {
        let Some(waiting) = &mut self.waiting else {
            return Ok(None);
        };

        waiting.shows(self.share, world_in)?;

        Ok(waiting.draws().then(|| waiting.overlay()))
    }
}

enum Shown {
    Pattern,
    Opening(Opening),
    Playing(Box<Playing>),
}

pub(crate) struct Playing {
    pub(crate) stage: Stage,
    eye: Eye,
    others: Eyes,
    pub(crate) cuts: Cuts,
    pub(crate) walk: Walk,
    is_heard: bool,
    menu: Option<Menu>,
    found: Option<Option<Pointed>>,
    met: Vec<Sounded>,
    awaits_what_is_pasted: bool,
    awaits_what_is_selected: Option<[f32; 2]>,
    watched_before_it_stood: Option<(Option<Entity>, Option<View>)>,
    held_eye: Option<View>,
}

struct Sounding {
    desk: Desk,
    _sink: Sink,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mods {
    AsTheyAre,
    Anew,
}

#[derive(Clone)]
struct Played {
    folders: Folders,
    makes: Makes,
    opened_to: OpenedTo,
}

pub struct Session {
    shown: Shown,
    played: Option<Played>,
    meets: Meets,
    begins_with: Option<Net>,
    is_left: bool,
    sounding: Option<Sounding>,
    microphones: Option<Arc<dyn Microphones>>,
    aloud: Option<Aloud>,
    renderer: Renderer,
    upscaler_unavailable: Option<Unavailable>,
    window: Window,
    pads: Pads,
    shaking: Shaking,
    lighting: Lighting,
    is_focused: bool,
    keeps_the_screen_lit: bool,
    events: Vec<Event>,
    pace: Pace,
    is_unpaced: bool,
    latency: Option<Latency>,
    lags: Lags,
    not_declarable: Option<ImageDescription>,
    snapping: Snapping,
    teller: Teller,
    looked_out_for: Option<Lookout>,
    ahead: Option<MadeAhead>,
    following: Option<Following>,
    letting_go: LettingGo,
    tries_its_mods: Arc<Mutex<Trying>>,
    frames_played: u32,
}

const FRAMES_UNTIL_ITS_MODS_WENT_WELL: u32 = 30;

pub(crate) const OPENS_A_SCENE: &str = "laurus-scene";

enum Granted {
    Here,
    Fills(bool),
    Settings,
    Leaves,
    MakesReady(String),
    LetsSceneGo,
    GoesTo(PathBuf),
    Elsewhere { path: PathBuf, saved: Box<Saved> },
    Hosts(Opens),
    Joins(Whom),
    Alone,
    BeginsAnew,
    AsksWhetherToLoad(OthersThan),
}

fn another_with_its_network(makes: &Makes, before: &Game) -> Result<Game> {
    let mut game = makes.another_after(before)?;

    game.keeps_the_hushed_and_the_sides_of(before);

    let net = before
        .world
        .get_resource::<Net>()
        .map(Net::goes_elsewhere)
        .transpose()?
        .flatten();

    if let Some(net) = net {
        game.world.insert_resource(net);
    }

    Ok(game)
}

fn granted(playing: &mut Playing, wish: &Wish, makes: &Makes) -> Result<Granted> {
    let stage = &mut playing.stage;

    match wish {
        Wish::Leave => return Ok(Granted::Leaves),

        Wish::GoTo { scene } => {
            return Ok(Granted::GoesTo(stage.found(scene)?));
        }

        Wish::MakeReady { scene } => return Ok(Granted::MakesReady(scene.clone())),
        Wish::LetSceneGo => return Ok(Granted::LetsSceneGo),

        Wish::OpenSettings => return Ok(Granted::Settings),
        Wish::FillTheScreen { fills } => return Ok(Granted::Fills(*fills)),
        Wish::Host(opens) => return Ok(Granted::Hosts(*opens)),
        Wish::Join(whom) => return Ok(Granted::Joins(*whom)),
        Wish::GoOnAlone => return Ok(Granted::Alone),

        Wish::StartOver => {
            stage.start_over(another_with_its_network(makes, &stage.game)?)?;
            playing.eye.jumps();
        }

        Wish::Save { slot, by, says } => stage.save_saying(slot, Some(*by), says.as_ref())?,

        Wish::BeginAnew => return Ok(Granted::BeginsAnew),

        Wish::Load { slot, .. } | Wish::LoadAllTheSame { slot, .. } => {
            if matches!(wish, Wish::Load { .. })
                && let Some(others) = stage.others_than_in(slot)
            {
                return Ok(Granted::AsksWhetherToLoad(others));
            }

            let (path, saved) = stage.saved(slot)?;

            if !stage.is_of(&path) {
                return Ok(Granted::Elsewhere {
                    path,
                    saved: Box::new(saved),
                });
            }

            stage.comes_back(path, saved, another_with_its_network(makes, &stage.game)?)?;
            playing.eye.jumps();
        }
    }

    Ok(Granted::Here)
}

#[derive(Default)]
struct Snapping {
    asked: Option<LikenessId>,
    taken: Option<Snapshot>,
}

impl Snapping {
    fn hears(&mut self, likeness: &Likeness) {
        if self.asked == Some(likeness.id) {
            self.asked = None;
            self.taken = Some(Snapshot {
                size: likeness.size,
                pixels: likeness.pixels(),
            });
        }
    }
}

fn shows_its_likenesses(stage: &Stage, renderer: &mut Renderer, snapping: &mut Snapping) {
    for likeness in renderer.take_likenesses() {
        snapping.hears(&likeness);
        stage.is_shown(likeness);
    }
}

impl Shown {
    fn whose(&self, pad: PadId) -> Option<Player> {
        match self {
            Self::Playing(playing) => playing.stage.game.world.resource::<Bound>().0.whose(pad),
            Self::Pattern | Self::Opening(_) => Some(Player::FIRST),
        }
    }
}

impl Playing {
    pub(crate) fn from(stage: Stage, view: View) -> Self {
        Self {
            stage,
            eye: Eye::new(),
            others: Eyes::new(),
            cuts: Cuts::default(),
            walk: Walk::from(view),
            is_heard: true,
            menu: None,
            found: None,
            met: Vec::new(),
            awaits_what_is_pasted: false,
            awaits_what_is_selected: None,
            watched_before_it_stood: None,
            held_eye: None,
        }
    }

    pub(crate) fn hears(
        &mut self,
        mut desk: Option<&mut Desk>,
        is_heard: bool,
        (steady, passed): (&View, Duration),
    ) {
        if self.is_heard != is_heard {
            self.is_heard = is_heard;
            self.stage.lets_its_voices_go(desk.as_deref_mut());
        }

        self.stage.hear(desk.filter(|_| is_heard), steady, passed);
    }

    fn settings(&mut self, gpu: &Gpu, events: &[Event], area: Area, passed: Duration) -> bool {
        if let Some(menu) = &mut self.menu {
            self.stage.learns_how_pads_rest(events);

            if !menu.hear(&mut self.stage, events, area, passed) {
                self.menu = None;
            }

            return true;
        }

        if self.stage.written().is_some()
            || self.stage.is_its_console_open()
            || !events.iter().filter_map(Source::struck).any(opens)
        {
            return false;
        }

        self.opens_the_settings(gpu);

        true
    }

    fn is_asked(&mut self, asking: Asking) {
        let Some(menu) = &mut self.menu else {
            self.stage.is_asked(&asking);

            return;
        };

        if !menu.is_asked(&mut self.stage, &asking) {
            self.menu = None;
        }
    }

    fn reads(&self, title: String) -> Reading {
        let mut reading = match &self.menu {
            Some(menu) => menu.reads(&self.stage, title),
            None => self.stage.reads(title),
        };

        self.stage.is_told_with_its_microphone(&mut reading);

        reading
    }

    fn opens_the_settings(&mut self, gpu: &Gpu) {
        self.stage.closes_its_console();
        self.stage.lets_the_game_go();
        self.menu = Some(Menu::new(self.stage.screen_for_settings(gpu), &self.stage));
    }

    fn asks_whether_to_load(&mut self, gpu: &Gpu, wish: Wish, others: OthersThan) {
        self.opens_the_settings(gpu);

        if let Some(menu) = &mut self.menu {
            menu.asks_whether_to_load(&self.stage, wish, others);
        }
    }

    pub(crate) fn plays(
        &mut self,
        gpu: &Gpu,
        events: &[Event],
        (world_in, passed): (Area, Duration),
        spells: &dyn Fn(Key) -> Option<char>,
    ) {
        let left = self.stage.its_console_hears(events, world_in, spells);

        self.follow(left.as_deref().unwrap_or(events), world_in, passed, spells);

        let view = self.looks().view;

        if self.stage.opens_its_console_as_wished(gpu, &view) {
            self.stage.lets_the_game_go();
        }
    }

    fn follow(
        &mut self,
        events: &[Event],
        world_in: Area,
        passed: Duration,
        spells: &dyn Fn(Key) -> Option<char>,
    ) {
        if self.stage.stands_still().is_some() && !self.stage.looks_back() {
            self.stage.advance(passed);

            if self.stage.stands_still().is_some() {
                return;
            }
        }

        if self.stage.keeps_still() || self.stage.looks_back() {
            self.looks_about_while_held(events, passed);

            return;
        }

        if !self.stage.is_held() {
            self.held_eye = None;
        }

        self.stage.follow_the_mouse();
        self.stage.follow_the_stick();
        self.stage.follow_the_motion();
        self.stage.follow_how_one_crouches();
        self.stage.follow_who_keeps_to_the_keyboard();
        self.stage.follow_how_much_the_view_moves();
        self.stage.follow_how_the_interface_is_read();

        self.stage.game.hear(events, world_in, spells);

        let before_it_stood = self
            .watched_before_it_stood
            .take()
            .filter(|_| !self.stage.is_still());
        let (watched, seen) = before_it_stood.unwrap_or_else(|| {
            let watched = self.stage.game.world.resource::<Seat>().watches;

            (watched, self.stage.watched())
        });

        self.stage.looks_from(self.walk.view().position);
        self.stage.advance(passed);

        if self.stage.stands_still().is_some() {
            self.watched_before_it_stood = Some((watched, seen));

            return;
        }

        let watches = self.stage.game.world.resource::<Seat>().watches;

        match (watched, watches) {
            (None, Some(eyes)) => {
                stands_where_one_flew(&mut self.stage.game.world, eyes, &self.walk.view());
                self.stage.advance(Duration::ZERO);
            }

            (Some(_), None) => self.walk.stand_at(seen.unwrap_or_else(|| self.walk.view())),
            _ => {}
        }

        if watches.is_some() {
            return;
        }

        let asked = self
            .stage
            .game
            .world
            .resource::<Asked>()
            .0
            .of(Player::FIRST)
            .clone();

        if let Some(view) = asked_to_stand_at(&asked)
            && let Some(named) = self.stage.views().into_iter().nth(view)
        {
            self.walk.stand_at(named.view);
        }

        self.walk.step(&asked, passed);
    }

    fn looks_about_while_held(&mut self, events: &[Event], passed: Duration) {
        if self.held_eye.is_none() {
            let eye = self.stage.watched().unwrap_or_else(|| self.walk.view());

            self.walk.stand_at(eye);
            self.held_eye = Some(eye);
        }

        self.stage.follow_the_mouse();
        self.stage.follow_the_stick();
        self.stage.follow_the_motion();

        let controls = &mut self.stage.game.world.resource_mut::<Bound>().0;

        for event in events {
            controls.hear(event);
        }

        let asked = controls.since_the_last_frame();

        self.walk.step(&asked, passed);
        self.stage.advance(passed);
    }

    fn takes_what_was_pasted(
        &mut self,
        pasted: &mut Option<String>,
        selected: &mut Option<String>,
    ) {
        let strokes = &mut self.stage.typed_into().resource_mut::<Strokes>();

        if self.awaits_what_is_pasted
            && let Some(text) = pasted.take()
        {
            self.awaits_what_is_pasted = false;
            strokes.pastes(&text);
        }

        if let Some(at) = self.awaits_what_is_selected
            && let Some(text) = selected.take()
        {
            self.awaits_what_is_selected = None;
            strokes.pastes_at(at, &text);
        }

        self.stage.takes_what_was_pasted_into_its_console();
    }

    fn copies_and_pastes(&mut self, window: &mut Window) {
        let world = self.stage.typed_into();

        if let Some(text) = world.resource_mut::<Interface>().take_what_is_copied() {
            window.copy(Board::Clipboard, &text);
        }

        let selected = world.resource_scope(|world, mut interface: Mut<'_, Interface>| {
            interface.take_what_is_selected(world)
        });

        if let Some(text) = selected {
            window.copy(Board::Primary, &text);
        }

        if world.resource_mut::<Strokes>().takes_the_wish_to_paste()
            && world.resource::<Interface>().typed_in().is_some()
        {
            self.awaits_what_is_pasted = true;
            window.ask_to_paste(Board::Clipboard);
        }

        if world
            .resource_mut::<Strokes>()
            .takes_the_wish_to_paste_the_selection()
        {
            let over_a_field = world
                .resource::<Pointing>()
                .at
                .filter(|at| world.resource::<Interface>().is_over_a_field(world, *at));

            if let Some(at) = over_a_field {
                self.awaits_what_is_selected = Some(at);
                window.ask_to_paste(Board::Primary);
            }
        }
    }

    fn draws_the_pointer(&mut self, scale: Scale) -> Option<Arc<PointerPicture>> {
        let is_over_what_the_game_shows = self.menu.is_none();

        self.stage
            .draws_the_pointer(is_over_what_the_game_shows, scale)
    }

    pub(crate) fn looks(&self) -> Looks {
        let flown = self.walk.view();

        match self.held_eye {
            Some(eye) if eye != flown => self.stage.looks_from_aside(flown),
            _ => self.stage.looks_or(flown),
        }
    }

    fn is_being_played(&self) -> bool {
        let clock = self.stage.game.world.resource::<Clock>();
        let goes_on = !clock.is_paused && clock.pace > 0.0;

        goes_on
            && self.menu.is_none()
            && !self.stage.is_still()
            && !self.stage.is_held()
            && self.stage.stands_still().is_none()
    }

    pub(crate) fn holds_the_pointer(&self) -> bool {
        self.stage.holds_the_pointer()
            || self.stage.takes_the_pointer_to_look_around() && self.walk.is_turning()
    }
}

impl Session {
    pub fn open(request: &Request, validation: Validation, folders: &Folders) -> Result<Self> {
        let window = Window::open(request).map_err(|source| Error::Window { source })?;

        Self::over(window, &request.application, validation, Some(folders))
    }

    pub fn over(
        window: Window,
        application: &str,
        validation: Validation,
        folders: Option<&Folders>,
    ) -> Result<Self> {
        let application = CString::new(application.replace('\0', "")).unwrap_or_default();
        let renderer = Renderer::new(
            &window,
            &application,
            validation,
            folders.map(|folders| folders.library.as_path()),
        )
        .map_err(|source| Error::Render { source })?;

        crashes::notes_the_device(renderer.gpu().description());

        Ok(Self {
            shown: Shown::Pattern,
            played: None,
            meets: Meets::default(),
            begins_with: None,
            is_left: false,
            sounding: None,
            microphones: None,
            aloud: None,
            renderer,
            upscaler_unavailable: None,
            window,
            pads: Pads::default(),
            shaking: Shaking::default(),
            lighting: Lighting::default(),
            is_focused: false,
            keeps_the_screen_lit: false,
            events: Vec::new(),
            pace: Pace::from(Instant::now()),
            is_unpaced: false,
            latency: None,
            lags: Lags::default(),
            not_declarable: None,
            snapping: Snapping::default(),
            teller: Teller::default(),
            looked_out_for: None,
            ahead: None,
            following: None,
            letting_go: LettingGo::default(),
            tries_its_mods: Arc::default(),
            frames_played: 0,
        })
    }

    pub fn upscaled_by(mut self, asked: Option<UpscaledBy>, folders: &Folders) -> Result<Self> {
        let renderer = &mut self.renderer;
        let upscalers = upscalers_for(asked, renderer.vendor(), folders)?;

        renderer.ask_for_the_model(upscalers.model);

        self.upscaler_unavailable = upscalers
            .started(|brand, folder| renderer.upscale_with(brand, folder))
            .map_err(|source| Error::Render { source })?;

        Ok(self)
    }

    #[must_use]
    pub fn with_sound(mut self, application: &str) -> Self {
        let (desk, mixer) = desk_and_mixer();

        self.microphones = Some(Arc::new(OfTheSystem::of(application, None)));

        match Sink::open(application, None, mixer) {
            Ok(sink) => self.sounding = Some(Sounding { desk, _sink: sink }),

            Err(error) => tracing::warn!(
                error = &error as &dyn std::error::Error,
                "nothing will be heard"
            ),
        }

        self
    }

    #[must_use]
    pub fn told_to_a_screen_reader(mut self, title: &str) -> Self {
        match Aloud::open(title) {
            Ok(aloud) => self.aloud = Some(aloud),

            Err(error) => tracing::warn!(
                error = &error as &dyn std::error::Error,
                "nothing will be told to a screen reader"
            ),
        }

        self
    }

    #[must_use]
    pub const fn unpaced(mut self) -> Self {
        self.is_unpaced = true;

        self
    }

    #[must_use]
    pub const fn with_latency(mut self, asked: Option<Latency>) -> Self {
        self.latency = asked;

        self
    }

    #[must_use]
    pub const fn reaching(mut self, reaches: Reaches) -> Self {
        self.meets.reaching(reaches);

        self
    }

    #[must_use]
    pub fn begins_with(mut self, net: Net) -> Self {
        self.begins_with = Some(net);

        self
    }

    pub const fn lags(&self) -> &Lags {
        &self.lags
    }

    pub fn forgets_lags(&mut self) {
        self.lags.forget();
    }

    fn lowers_latency(&self) -> bool {
        if self.is_unpaced {
            return false;
        }

        if let Some(asked) = self.latency {
            return asked == Latency::Low;
        }

        let chosen = match &self.shown {
            Shown::Playing(playing) => playing.stage.setting(LATENCY),
            Shown::Pattern | Shown::Opening(_) => LATENCY.default,
        };

        chosen != 0.0
    }

    pub fn play(
        &mut self,
        scene: &Path,
        view: Option<&str>,
        folders: Folders,
        makes: impl Into<Makes>,
    ) -> Result<()> {
        let makes = makes.into();

        self.looked_out_for = crashes::looked_out_for(Crashes::of_the_game_of(scene, &folders));
        self.tries_its_mods = Arc::new(Mutex::new(lays_the_mods_of(scene, &folders, || {
            Ok(makes.another()?.registry().clone())
        })?));
        self.opens_anew(
            scene,
            view,
            Played {
                folders,
                makes,
                opened_to: OpenedTo::Play,
            },
        )
    }

    pub fn edit(&mut self, scene: &Path, folders: Folders, makes: impl Into<Makes>) -> Result<()> {
        self.opens_anew(
            scene,
            None,
            Played {
                folders,
                makes: makes.into(),
                opened_to: OpenedTo::Edit,
            },
        )
    }

    fn opens_anew(&mut self, scene: &Path, view: Option<&str>, played: Played) -> Result<()> {
        let mut game = played.makes.another()?;

        if let Some(net) = self.begins_with.take() {
            game.world.insert_resource(net);
        }

        if played.opened_to == OpenedTo::Play && !game.is_being_taped() {
            WithOthers::may_be_played(&mut game.world);
        }

        self.opens(scene, view, &played, (game, None), (Mods::AsTheyAre, None))?;
        self.played = Some(played);

        Ok(())
    }

    fn opens(
        &mut self,
        scene: &Path,
        view: Option<&str>,
        played: &Played,
        game: (Game, Option<Saved>),
        (mods, meant): (Mods, Option<Meant>),
    ) -> Result<()> {
        let music = match &mut self.shown {
            Shown::Playing(playing) if game.0.world.contains_resource::<Carried>() => {
                playing.stage.lets_its_music_go_on()
            }

            _ => None,
        };

        if let Some(net) = game.0.world.get_resource::<Net>() {
            self.meets.keeps_up(net);
        }

        let behind = self.sets_aside_for(meant);

        self.lets_go_what_is_made_ready();
        self.lets_go_what_is_followed_to();

        let gone_first = self.letting_go.taken();
        let wanted = Wanted::default();
        let heeded = wanted.clone();
        let progress = Progress::default();
        let (tells, told) = channel();
        let gpu = self.renderer.gpu().clone();
        let scene = scene.to_owned();
        let view = view.map(str::to_owned);
        let (folders, opened_to) = (played.folders.clone(), played.opened_to);
        let tries_its_mods = Arc::clone(&self.tries_its_mods);

        let tidings = Tidings {
            progress: progress.clone(),
            waiting: (opened_to == OpenedTo::Play).then_some(tells),
            gives_way: None,
        };

        let opening = move || {
            gone_first.waits();

            let _opens = span("open a scene");
            let (mut game, saved) = game;

            if mods == Mods::Anew {
                *tries_its_mods.lock() =
                    lays_the_mods_anew(&scene, &folders, || Ok(game.registry().clone()))?;
            }

            if opened_to == OpenedTo::Play {
                game.keeps_the_record_of_this_person(&scene, &folders);
            }

            let mut stage = Stage::open_while(
                &heeded,
                &tidings,
                &gpu,
                &scene,
                &folders,
                (game, Begins::AtOnce(saved.map(Box::new))),
                opened_to,
            )?;

            let view = stage.view(view.as_deref())?;

            Ok((stage, view))
        };
        let stage = Builder::new().name(OPENS_A_SCENE.to_owned()).spawn(opening);
        let stage = match stage {
            Ok(stage) => stage,

            Err(source) => {
                if let Some(behind) = behind {
                    self.shown = Shown::Playing(behind.playing);
                }

                return Err(Error::NoThreadToReadOn { source });
            }
        };

        self.shown = Shown::Opening(Opening {
            behind,
            stage,
            wanted,
            since: Instant::now(),
            progress,
            told,
            waiting: None,
            share: 0.0,
            music,
            along: None,
        });

        Ok(())
    }

    fn sets_aside_for(&mut self, meant: Option<Meant>) -> Option<Behind> {
        match meant {
            Some(meant) => self
                .sets_aside_what_is_shown()
                .map(|playing| Behind { playing, meant }),

            None => {
                self.give_up_what_is_shown();

                None
            }
        }
    }

    fn lets_go_what_is_made_ready(&mut self) {
        if let Some(MadeAhead { scene, .. }) = self.ahead.take() {
            scene.lets_go(&mut self.letting_go);
        }
    }

    fn lets_go_what_is_followed_to(&mut self) {
        if let Some(Following { scene, .. }) = self.following.take() {
            scene.lets_go(&mut self.letting_go);
        }
    }

    fn makes_ready(&mut self, named: &str) -> Result<()> {
        let (Shown::Playing(playing), Some(played)) = (&mut self.shown, self.played.clone()) else {
            return Ok(());
        };
        let before = playing.stage.makes_do();

        let scene = match playing.stage.found(named) {
            Ok(scene) => scene,

            Err(error) => {
                Ahead::stands(
                    &mut playing.stage.game.world,
                    HowReady::failed(named, &error),
                );
                self.lets_go_what_is_made_ready();

                return Ok(());
            }
        };

        if self
            .ahead
            .as_ref()
            .is_some_and(|ahead| ahead.scene.is_of(&scene))
        {
            return Ok(());
        }

        self.lets_go_what_is_made_ready();

        self.ahead = Some(MadeAhead {
            scene: self.readies(&scene, played)?,
            before,
        });

        Ok(())
    }

    fn readies(&mut self, scene: &Path, played: Played) -> Result<Readying<(Stage, View)>> {
        let gpu = self.renderer.gpu().clone();
        let path = scene.to_owned();

        let opens = move |wanted: &Wanted, tidings: &Tidings| {
            let _opens = span("make a scene ready");

            let mut stage = Stage::open_while(
                wanted,
                tidings,
                &gpu,
                &path,
                &played.folders,
                (played.makes.another()?, Begins::OnceGoneOverTo),
                OpenedTo::Play,
            )?;

            let view = stage.view(None)?;

            Ok((stage, view))
        };

        Readying::begins(scene, self.letting_go.taken(), opens)
    }

    fn follows_the_host(&mut self, scene: &Path, net: Box<Net>, played: Played) {
        self.lets_go_what_is_made_ready();
        self.lets_go_what_is_followed_to();

        match self.readies(scene, played) {
            Ok(scene) => {
                scene.waits_for_nobodys_room();
                self.following = Some(Following { scene, net });
            }

            Err(error) => self.goes_on_unless_it_went(Err(error), &Meant::Following),
        }
    }

    fn follow_what_the_host_went_to(&mut self) {
        let Some(Following { scene, net }) = self.following.take() else {
            return;
        };

        let is_overtaken = matches!(
            &self.shown,
            Shown::Playing(playing) if net.is_overtaken_in(&playing.stage.game.world)
        );

        if is_overtaken {
            scene.lets_go(&mut self.letting_go);

            return;
        }

        let went = match scene.follows() {
            Ok((scene, HowReady::Ready)) => self.goes_over_after_the_host(scene, *net),

            Ok((scene, _)) => {
                self.following = Some(Following { scene, net });

                Ok(())
            }

            Err(error) => Err(error),
        };

        self.goes_on_unless_it_went(went, &Meant::Following);
    }

    fn goes_over_after_the_host(&mut self, scene: Readying<(Stage, View)>, net: Net) -> Result<()> {
        let Shown::Playing(playing) = &self.shown else {
            return Ok(());
        };
        let along = GoesAlong::after_the_host(&playing.stage.game, net);

        self.goes_over_to(scene, along, Meant::Following)
    }

    fn follow_what_is_made_ready(&mut self) {
        let Shown::Playing(playing) = &mut self.shown else {
            return;
        };
        let Some(MadeAhead { scene, before }) = self.ahead.take() else {
            return;
        };

        if playing.stage.makes_do().is_worse_than(before) {
            tracing::warn!("a scene made ready is let go, as the one played has too little room");
            Ahead::is_lost(&mut playing.stage.game.world, WhyNotReady::NoRoom);
            scene.lets_go(&mut self.letting_go);

            return;
        }

        let named = scene.scene().to_string_lossy().into_owned();
        let stands = match scene.follows() {
            Ok((scene, stands)) => {
                self.ahead = Some(MadeAhead { scene, before });

                stands
            }

            Err(error) => HowReady::failed(&named, &error),
        };

        Ahead::stands(&mut playing.stage.game.world, stands);
    }

    fn goes_over_to_what_was_made_ready(&mut self, made: MadeAhead, meant: Meant) -> Result<()> {
        let Shown::Playing(playing) = &self.shown else {
            return Ok(());
        };
        let along = GoesAlong::out_of(&playing.stage.game)?;

        self.goes_over_to(made.scene, along, meant)
    }

    fn goes_over_to(
        &mut self,
        scene: Readying<(Stage, View)>,
        along: GoesAlong,
        meant: Meant,
    ) -> Result<()> {
        let _goes = span("go over to a scene made ready");
        let Shown::Playing(playing) = &mut self.shown else {
            return Ok(());
        };

        match scene.taken() {
            Taken::Here(here) => {
                let (mut stage, _) = *here;

                let carries_music = along.carries_music();

                stage.is_gone_over_to(along);

                match stage.view(None) {
                    Ok(view) => {
                        let music = carries_music
                            .then(|| playing.stage.lets_its_music_go_on())
                            .flatten();

                        if let Some(net) = stage.game.world.get_resource::<Net>() {
                            self.meets.keeps_up(net);
                        }

                        self.give_up_what_is_shown();
                        self.plays(stage, view, music);
                    }

                    Err(error) => {
                        self.letting_go.lets_go(stage);
                        could_not_open(&mut playing.stage.game.world, &meant, &error);
                    }
                }
            }

            Taken::Coming(Coming {
                opens,
                wanted,
                progress,
                told,
                share,
                ..
            }) => {
                let music = along
                    .carries_music()
                    .then(|| playing.stage.lets_its_music_go_on())
                    .flatten();

                if let Some(net) = along.net() {
                    self.meets.keeps_up(net);
                }

                let behind = self.sets_aside_for(Some(meant));

                self.shown = Shown::Opening(Opening {
                    behind,
                    stage: opens,
                    wanted,
                    since: Instant::now(),
                    progress,
                    told,
                    waiting: None,
                    share,
                    music,
                    along: Some(Box::new(along)),
                });
            }
        }

        Ok(())
    }

    fn plays(&mut self, mut stage: Stage, view: View, music: Option<ScoreId>) {
        stage.upscaling.running = self.renderer.upscaled_by();
        stage.upscaling.failure = self.upscaler_unavailable.or(stage.upscaling.failure);
        stage.goes_on_with_the_music(music);
        stage.speaks_through(self.microphones.clone());
        self.pace.starts_over(Instant::now());
        self.teller.starts_over();
        self.frames_played = 0;

        self.shown = Shown::Playing(Box::new(Playing::from(stage, view)));
    }

    fn give_up_what_is_shown(&mut self) {
        if let Some(playing) = self.sets_aside_what_is_shown() {
            let Playing { stage, .. } = *playing;

            self.letting_go.lets_go(stage);
        }
    }

    fn sets_aside_what_is_shown(&mut self) -> Option<Box<Playing>> {
        self.window.hold_the_pointer(false);
        self.shaking.lets_go(&mut self.pads);

        match mem::replace(&mut self.shown, Shown::Pattern) {
            Shown::Pattern => None,

            Shown::Opening(opening) => {
                opening.wanted.give_up();
                opening.stage.join().ok();

                if let Some((music, sounding)) = opening.music.zip(self.sounding.as_mut()) {
                    sounding.desk.stops(music, 0.0);
                }

                opening.behind.map(|behind| behind.playing)
            }

            Shown::Playing(mut playing) => {
                playing.stage.keep_what_is_preferred();

                if let Err(error) = self.renderer.wait_for_likenesses() {
                    tracing::warn!(
                        error = &error as &dyn std::error::Error,
                        "what was saved last has no picture"
                    );
                }

                shows_its_likenesses(&playing.stage, &mut self.renderer, &mut self.snapping);
                playing
                    .stage
                    .is_heard_no_more(self.sounding.as_mut().map(|sounding| &mut sounding.desk));

                if let Err(error) = playing.stage.wait_for_its_saves() {
                    tracing::error!(
                        error = &error as &dyn std::error::Error,
                        "what was saved last is not on the disk"
                    );
                }

                Some(playing)
            }
        }
    }

    fn goes_back_to(&mut self, behind: Behind, music: Option<ScoreId>, error: &Error) {
        let Behind { mut playing, meant } = behind;

        playing.stage.goes_on_with_the_music(music);
        playing.stage.is_noted_again();
        could_not_open(&mut playing.stage.game.world, &meant, error);

        if let Meant::Wished(wish) = &meant {
            playing.stage.says_it_could_not(wish);
        }

        self.meets.has_opened();
        self.pace.starts_over(Instant::now());
        self.teller.starts_over();
        self.shown = Shown::Playing(playing);
    }

    fn grants(&mut self) -> Result<()> {
        let Shown::Playing(playing) = &mut self.shown else {
            return Ok(());
        };

        let goes_after_the_host = playing
            .stage
            .game
            .world
            .get_resource::<Net>()
            .is_some_and(|net| net.told_to_go().is_some());

        if playing.stage.written().is_some() || self.played.is_none() || goes_after_the_host {
            return Ok(());
        }

        for wish in playing.stage.take_wishes() {
            if self.grants_one(&wish)?.is_break() {
                break;
            }
        }

        Ok(())
    }

    fn grants_one(&mut self, wish: &Wish) -> Result<ControlFlow<()>> {
        let (Shown::Playing(playing), Some(played)) = (&mut self.shown, self.played.clone()) else {
            return Ok(ControlFlow::Break(()));
        };
        let begins_anew = matches!(
            wish,
            Wish::StartOver | Wish::Load { .. } | Wish::LoadAllTheSame { .. }
        );

        if begins_anew {
            self.teller.starts_over();
        }

        match granted(playing, wish, &played.makes) {
            Ok(Granted::Here) => {
                if begins_anew {
                    self.lets_go_what_is_made_ready();
                }
            }

            Ok(Granted::Fills(fills)) => {
                self.window.fill_the_screen(fills);
                playing.stage.prefers_the_screen_filled(fills);
            }

            Ok(Granted::Settings) => playing.opens_the_settings(self.renderer.gpu()),

            Ok(Granted::Leaves) => {
                self.is_left = true;

                return Ok(ControlFlow::Break(()));
            }

            Ok(Granted::MakesReady(scene)) => self.makes_ready(&scene)?,
            Ok(Granted::LetsSceneGo) => self.lets_go_what_is_made_ready(),

            Ok(Granted::GoesTo(path)) => {
                let made = self
                    .ahead
                    .take_if(|ahead| ahead.scene.is_of(&path))
                    .and_then(MadeAhead::unless_it_failed);
                let meant = Meant::Wished(wish.clone());

                let went = match made {
                    Some(made) => self.goes_over_to_what_was_made_ready(made, meant.clone()),
                    None => self.goes_elsewhere(&path, None, &played, meant.clone()),
                };

                self.goes_on_unless_it_went(went, &meant);

                return Ok(ControlFlow::Break(()));
            }

            Ok(Granted::Elsewhere { path, saved }) => {
                let meant = Meant::Wished(wish.clone());
                let went = self.goes_elsewhere(&path, Some(*saved), &played, meant.clone());

                self.goes_on_unless_it_went(went, &meant);

                return Ok(ControlFlow::Break(()));
            }

            Ok(Granted::Hosts(opens)) => {
                let scene = playing.stage.scene_played().to_owned();
                let at = Where {
                    scene: &scene,
                    folders: &played.folders,
                };

                self.meets.hosts(&mut playing.stage.game, opens, at);
            }

            Ok(Granted::Joins(whom)) => {
                let scene = playing.stage.scene_played().to_owned();
                let at = Where {
                    scene: &scene,
                    folders: &played.folders,
                };

                self.meets.joins(&mut playing.stage.game, whom, at);
            }

            Ok(Granted::BeginsAnew) => {
                let meant = Meant::Wished(wish.clone());
                let went = self.begins_anew(&played, meant.clone());

                self.goes_on_unless_it_went(went, &meant);

                return Ok(ControlFlow::Break(()));
            }

            Ok(Granted::AsksWhetherToLoad(others)) => {
                playing.asks_whether_to_load(self.renderer.gpu(), wish.clone(), others);
            }

            Ok(Granted::Alone) => self.meets.goes_on_alone(&mut playing.stage.game),

            Err(error) => {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "the game goes on as it is"
                );
                playing.stage.says_it_could_not(wish);
            }
        }

        Ok(ControlFlow::Continue(()))
    }

    fn goes_on_unless_it_went(&mut self, went: Result<()>, meant: &Meant) {
        if let (Err(error), Shown::Playing(playing)) = (went, &mut self.shown) {
            could_not_open(&mut playing.stage.game.world, meant, &error);

            if let Meant::Wished(wish) = meant {
                playing.stage.says_it_could_not(wish);
            }
        }
    }

    fn begins_anew(&mut self, played: &Played, meant: Meant) -> Result<()> {
        let Shown::Playing(playing) = &mut self.shown else {
            return Ok(());
        };
        let first = Opened::around(playing.stage.scene_played())
            .map(|opened| opened.first_scene())
            .transpose()?
            .unwrap_or_else(|| playing.stage.scene_played().to_owned());

        self.meets.goes_on_alone(&mut playing.stage.game);

        let mut game = played.makes.another()?;

        game.has_the_players_of(&playing.stage.game);

        if !game.is_being_taped() {
            WithOthers::may_be_played(&mut game.world);
        }

        self.opens(
            &first,
            None,
            played,
            (game, None),
            (Mods::Anew, Some(meant)),
        )
    }

    fn its_mods_went_well(&mut self) {
        self.tries_its_mods.lock().went_well();
    }

    fn is_closed_while_played(&mut self) {
        if self.is_playing() && self.frames_played > 0 {
            self.its_mods_went_well();
        }
    }

    fn goes_elsewhere(
        &mut self,
        path: &Path,
        saved: Option<Saved>,
        played: &Played,
        meant: Meant,
    ) -> Result<()> {
        let Shown::Playing(playing) = &mut self.shown else {
            return Ok(());
        };
        let along = GoesAlong::out_of(&playing.stage.game)?;
        let along = if saved.is_some() {
            along.without_its_music()
        } else {
            along
        };
        let mut game = played.makes.another()?;

        along.goes_into(&mut game);

        self.opens(
            path,
            None,
            played,
            (game, saved),
            (Mods::AsTheyAre, Some(meant)),
        )
    }

    fn meets_others(&mut self, passed: Duration) -> Result<()> {
        let playing = match &mut self.shown {
            Shown::Playing(playing) => playing,

            Shown::Opening(_) => {
                self.meets.while_a_scene_opens(passed);

                return Ok(());
            }

            Shown::Pattern => return Ok(()),
        };

        self.meets.has_opened();

        let Some(played) = self
            .played
            .as_ref()
            .filter(|played| played.opened_to == OpenedTo::Play)
        else {
            return Ok(());
        };

        let scene = playing.stage.scene_played().to_owned();
        let at = Where {
            scene: &scene,
            folders: &played.folders,
        };

        let Some(Met {
            scene,
            net,
            follows,
        }) = self
            .meets
            .follows(&mut playing.stage.game, at, &played.makes, passed)
        else {
            return Ok(());
        };

        let played = played.clone();

        if follows {
            self.follows_the_host(&scene, net, played);

            return Ok(());
        }

        let meant = Meant::Joining;

        let went = self.joins_the_host(&scene, *net, &played, meant.clone());

        self.goes_on_unless_it_went(went, &meant);

        Ok(())
    }

    fn joins_the_host(
        &mut self,
        scene: &Path,
        net: Net,
        played: &Played,
        meant: Meant,
    ) -> Result<()> {
        let Shown::Playing(playing) = &self.shown else {
            return Ok(());
        };
        let before = &playing.stage.game;

        let mut game = played.makes.another_after(before)?;

        game.world.insert_resource(net);
        game.has_what_was_kept_in(before);
        game.has_the_time_played_of(before);
        game.has_the_music_of(before);

        self.opens(
            scene,
            None,
            played,
            (game, None),
            (Mods::AsTheyAre, Some(meant)),
        )
    }

    pub fn closes(&mut self) {
        self.give_up_what_is_shown();
        self.lets_go_what_is_made_ready();
        self.lets_go_what_is_followed_to();
        self.letting_go.taken().waits();
        self.played = None;
    }

    pub const fn take_the_snapshot(&mut self) -> Option<Snapshot> {
        self.snapping.taken.take()
    }

    pub const fn is_playing(&self) -> bool {
        matches!(self.shown, Shown::Playing(_))
    }

    pub const fn keeps_the_screen_lit(&self) -> bool {
        self.keeps_the_screen_lit
    }

    fn keeps_the_screen_lit_while_played(&mut self) {
        self.keeps_the_screen_lit = match &self.shown {
            Shown::Playing(playing) => self.is_focused && playing.is_being_played(),
            Shown::Pattern | Shown::Opening(_) => false,
        };

        self.window.keep_the_screen_lit(self.keeps_the_screen_lit);
    }

    fn follow_the_opening(&mut self) -> Result<()> {
        let is_ready = self
            .renderer
            .is_ready_for_worlds()
            .map_err(|source| Error::Render { source })?;

        match mem::replace(&mut self.shown, Shown::Pattern) {
            Shown::Opening(opening) if is_ready && opening.stage.is_finished() => {
                self.is_opened(opening)?;
            }

            Shown::Opening(mut opening) => {
                opening.follows(is_ready);
                self.shown = Shown::Opening(opening);
            }

            shown => self.shown = shown,
        }

        Ok(())
    }

    fn is_opened(&mut self, opening: Opening) -> Result<()> {
        let along = opening.along;

        let opened = opening
            .stage
            .join()
            .unwrap_or_else(|why| panic::resume_unwind(why))
            .and_then(|(mut stage, view)| match along {
                Some(along) => {
                    stage.is_gone_over_to(*along);

                    let view = stage.view(None)?;

                    Ok((stage, view))
                }

                None => Ok((stage, view)),
            });

        match (opened, opening.behind) {
            (Ok((stage, view)), behind) => {
                if let Some(Behind { playing, .. }) = behind {
                    let Playing { stage, .. } = *playing;

                    self.letting_go.lets_go(stage);
                }

                self.plays(stage, view, opening.music);
            }

            (Err(error), Some(behind)) => self.goes_back_to(behind, opening.music, &error),
            (Err(error), None) => return Err(error),
        }

        Ok(())
    }

    pub fn opened_as_far_as(&self) -> Option<f32> {
        match &self.shown {
            Shown::Opening(opening) => opening
                .waiting
                .as_ref()
                .filter(|waiting| waiting.draws())
                .map(|_| opening.share),

            Shown::Pattern | Shown::Playing(_) => None,
        }
    }

    pub fn events_of_the_last_frame(&self) -> &[Event] {
        &self.events
    }

    pub const fn frames_generated(&self) -> u64 {
        self.renderer.frames_generated()
    }

    pub const fn drawn_size(&self) -> Size {
        self.renderer.size()
    }

    pub fn complaints(&self) -> Complaints {
        self.renderer.complaints()
    }

    pub const fn gpu(&self) -> &Gpu {
        self.renderer.gpu()
    }

    pub const fn pixels(&self) -> &ImageDescription {
        self.renderer.pixels()
    }

    pub fn preferred(&self) -> ImageDescription {
        self.window.preferred()
    }

    fn follow_the_display(&mut self) -> Result<()> {
        let wanted = self.renderer.would_encode_for(&self.window.preferred());

        if wanted == *self.renderer.pixels() || self.not_declarable == Some(wanted) {
            return Ok(());
        }

        if let Err(error) = self.window.declare(&wanted) {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "the window could not be told of new pixels; they stay as they were"
            );
            self.not_declarable = Some(wanted);

            return Ok(());
        }

        self.renderer
            .encode_as(wanted)
            .map_err(|source| Error::Render { source })
    }

    fn least_time_of_a_frame(&self) -> Option<Duration> {
        match &self.shown {
            Shown::Playing(playing) if !self.is_unpaced => playing.stage.least_time_of_a_frame(),
            _ => None,
        }
    }

    fn meant_to_take(&self) -> Duration {
        if self.is_unpaced {
            return A_SIXTIETH;
        }

        self.pace
            .meant_to_take()
            .max(self.least_time_of_a_frame().unwrap_or_default())
    }

    fn watches_for_late_frames(&mut self, drawn: Drawn) {
        let watched = match &self.shown {
            Shown::Playing(playing)
                if playing.stage.is_being_made() && !playing.stage.is_still() =>
            {
                Some(playing)
            }

            _ => None,
        };

        if drawn == Drawn::Skipped {
            self.teller.starts_over();
        }

        let Some(playing) = watched else {
            self.teller.watches(None);
            return;
        };

        let stage = &playing.stage;
        let size = self.renderer.size();

        let conditions = Conditions {
            is_paused: stage.game.world.resource::<Clock>().is_paused || stage.is_held(),
            is_in_a_menu: playing.menu.is_some(),
            is_stopped_in_a_script: stage.stands_still().is_some(),
            is_focused: self.is_focused,
            size: [size.width, size.height],
            scale: self.window.scale().factor().to_bits(),
        };
        let scene = stage
            .scene_played()
            .file_stem()
            .map_or_else(Default::default, |stem| stem.to_string_lossy());

        self.teller.watches(Some((&scene, conditions)));
    }

    fn ends_a_frame(&mut self, drawn: Drawn) {
        self.watches_for_late_frames(drawn);

        let sound = self
            .sounding
            .as_ref()
            .and_then(|sounding| sounding.desk.most_of_its_time_taken());

        self.teller.ends_a_frame(Drew {
            meant_to_take: self.meant_to_take(),
            sound,
            run: self.renderer.run_drawn(),
            measured: self.renderer.measured(),
        });

        if let Shown::Playing(playing) = &mut self.shown {
            playing.stage.hears_of_late(self.teller.judge());
        }
    }

    fn hears_until_a_frame_is_due(&mut self) -> Result<()> {
        let _waits = waiting("wait until a frame is due");
        let limit = self.least_time_of_a_frame();
        let due = self.pace.begins_at(limit, Instant::now());

        loop {
            let left = due.map_or(Duration::ZERO, |due| {
                due.saturating_duration_since(Instant::now())
            });
            let wait = if left.is_zero() {
                Wait::Not
            } else {
                Wait::UpTo(left)
            };

            self.window
                .pump(wait, &mut self.events)
                .map_err(|source| Error::Window { source })?;

            if wait == Wait::Not {
                return Ok(());
            }
        }
    }

    fn presents_as_asked(&mut self) {
        let tears = match &self.shown {
            Shown::Playing(playing) => {
                playing.stage.setting(TEARS) != 0.0
                    && self
                        .played
                        .as_ref()
                        .is_some_and(|played| matches!(played.opened_to, OpenedTo::Play))
            }

            Shown::Pattern | Shown::Opening(_) => false,
        };

        self.renderer.presents(if self.is_unpaced {
            Presents::TheNewest
        } else if tears {
            Presents::AtOnce
        } else {
            Presents::InTurn
        });
        self.pace
            .shows_in_turn(self.renderer.presented() == Presents::InTurn);
        self.pace
            .shows_pictures_a_frame(self.renderer.pictures_a_frame());
    }

    pub fn frame(&mut self) -> Result<Step> {
        self.frame_under(&mut Nobody)
    }

    pub fn frame_under(&mut self, overseer: &mut dyn Overseer) -> Result<Step> {
        let step = self.passes_a_frame(overseer);

        if let Err(error) = &step
            && self.looked_out_for.is_some()
        {
            crashes::ends_the_run(self.looked_out_for.as_ref(), error);
        }

        step
    }

    fn passes_a_frame(&mut self, overseer: &mut dyn Overseer) -> Result<Step> {
        self.events.clear();

        if self.is_left {
            self.is_closed_while_played();

            return Ok(Step::Closed);
        }

        let lowers_latency = self.lowers_latency();

        self.renderer.lowers_latency(lowers_latency);
        self.pace.keeps_latency_low(lowers_latency);

        {
            let _waits = waiting("wait to keep latency low");

            self.renderer
                .waits_before_input(self.pace.frames_on_their_way())
                .map_err(|source| Error::Render { source })?;
        }

        self.hears_until_a_frame_is_due()?;

        for event in &self.events {
            match event {
                Event::CloseRequested => {
                    self.is_closed_while_played();

                    return Ok(Step::Closed);
                }

                Event::Focused(is_focused) => self.is_focused = *is_focused,
                Event::Resized { size, .. } => self.renderer.resize(*size),

                Event::Seen {
                    picture,
                    at,
                    refresh,
                } => {
                    self.pace.sees(*picture, *at, *refresh);
                    self.lags.seen(*picture, *at);
                }

                Event::NeverSeen { picture } => {
                    self.pace.never_sees(*picture);
                    self.lags.never_seen(*picture);
                }

                _ => {}
            }
        }

        self.pads.pump(self.is_focused, &mut self.events);
        self.shaking
            .hears(&self.events, |pad| self.shown.whose(pad));
        self.follow_the_display()?;

        self.follow_the_opening()?;
        self.follow_what_is_made_ready();
        self.follow_what_the_host_went_to();

        self.presents_as_asked();

        let begun = Instant::now();
        let passed = self.pace.begins(begun);

        let gpu = self.renderer.gpu().clone();
        let mut pasted = self.window.take_what_was_pasted(Board::Clipboard);
        let mut selected = self.window.take_what_was_pasted(Board::Primary);
        let picture_pasted = self.window.take_the_picture_pasted();

        if let Shown::Playing(playing) = &mut self.shown {
            playing.takes_what_was_pasted(&mut pasted, &mut selected);
        }

        let asked_aloud = self
            .aloud
            .as_mut()
            .filter(|_| overseer.tells_itself())
            .and_then(Aloud::is_asked_of_the_tree);

        let oversees = span("oversee the frame");
        let overseen = overseer.oversees(Around {
            gpu: &gpu,
            timed: self.renderer.timed(),
            culled: self.renderer.culled(),
            rays: self.renderer.rays(),
            account: self.renderer.account(),
            told: self.teller.take(),
            events: &self.events,
            size: self.renderer.wanted(),
            framing: self.window.framing(),
            points_a_pixel: 1.0 / self.window.scale().factor() as f32,
            display: *self.renderer.pixels(),
            passed,
            opens_for: match &self.shown {
                Shown::Opening(opening) => Some(opening.since.elapsed()),
                Shown::Pattern | Shown::Playing(_) => None,
            },
            spells: &|key| self.window.typed_by(key),
            caps: self.window.caps(),
            pasted,
            pasted_from_the_selection: selected,
            picture_pasted,
            asked_aloud,
            wired: self.pads.wired(),
            pads: self.pads.there(),
            desk: self.sounding.as_mut().map(|sounding| &mut sounding.desk),
            watched: match &mut self.shown {
                Shown::Playing(playing) => Some(Watched {
                    view: playing.looks().view,
                    found: playing.found.take(),
                    met: mem::take(&mut playing.met),
                    stage: &mut playing.stage,
                }),
                Shown::Pattern | Shown::Opening(_) => None,
            },
        })?;

        drop(oversees);

        let drawn_by_the_game = match &mut self.shown {
            Shown::Playing(playing) if overseen.lets_the_game_draw_the_pointer => {
                playing.draws_the_pointer(self.window.scale())
            }

            _ => None,
        };

        self.window.point_with(overseen.cursor);
        self.window.draw_the_pointer(drawn_by_the_game);

        let snaps = overseen.asks_for_a_snapshot;

        if let Some(steer) = overseen.steers {
            self.window.steer(steer);
        }

        self.renderer.accounts(overseen.asks_for_an_account);
        self.renderer.counts_rays(overseen.asks_for_rays);
        self.teller.is_asked(overseen.asks_for_spans);
        self.renderer.peeks_at(overseen.peeks_at);

        if let Some(text) = &overseen.copies {
            self.window.copy(Board::Clipboard, text);
        }

        if let Some(text) = &overseen.selects {
            self.window.copy(Board::Primary, text);
        }

        if overseen.asks_to_paste {
            self.window.ask_to_paste(Board::Clipboard);

            if let Shown::Playing(playing) = &mut self.shown {
                playing.awaits_what_is_pasted = false;
            }
        }

        if overseen.asks_to_paste_the_selection {
            self.window.ask_to_paste(Board::Primary);

            if let Shown::Playing(playing) = &mut self.shown {
                playing.awaits_what_is_selected = None;
            }
        }

        let mut writing = overseen.writes_at;
        let sights;

        let mut overlays = Vec::new();
        let mut rumble = Rumble::NOTHING;
        let mut of_one = BTreeMap::new();
        let mut outlines = Outlines::default();
        let mut glances = Vec::new();
        let mut helped = None;
        let mut is_asked_by_the_game = false;
        let mut microphone = None;
        let asked_aloud = self
            .aloud
            .as_mut()
            .filter(|_| !overseer.tells_itself())
            .map(Aloud::take_what_is_asked)
            .unwrap_or_default();

        let showing = match &mut self.shown {
            Shown::Pattern => Showing::Pattern,

            Shown::Opening(opening) => {
                let since = opening.since.elapsed();

                overlays.extend(opening.shows_its_panel(overseen.world_in)?);

                Showing::Waiting { since }
            }

            Shown::Playing(playing) => {
                if let Some(view) = overseen.stands_at {
                    playing.walk.stand_at(view);
                }

                if overseen.looks_through_the_game {
                    playing.held_eye = None;
                }

                let fills = self.window.fills_the_screen();

                playing
                    .stage
                    .game
                    .world
                    .insert_resource(FillsTheScreen(fills));

                let area = overseen.world_in;
                let before = playing.stage.setting(FULL);

                let rebound = playing.stage.follow_bindings();
                let others = playing.stage.pads_are_there(self.pads.wired());
                let is_another_board = playing.stage.caps_are(self.window.caps());
                let are_other_screens = playing.stage.screens_are(self.window.screens());

                playing
                    .stage
                    .game
                    .world
                    .resource_mut::<Bound>()
                    .0
                    .have_these_pads(self.pads.there());

                if (others || rebound || is_another_board || are_other_screens)
                    && let Some(menu) = &mut playing.menu
                {
                    menu.refresh(&playing.stage);
                }

                for asking in asked_aloud {
                    playing.is_asked(asking);
                }

                let in_settings = playing.settings(&gpu, &overseen.heard, area, passed);

                playing.stage.hears_who_speaks_here(
                    (!in_settings).then_some(&overseen.heard),
                    self.is_focused,
                    passed,
                );

                if playing.stage.follow_the_upscaler(&mut self.renderer) {
                    self.upscaler_unavailable = playing.stage.upscaling.failure;

                    if let Some(menu) = &mut playing.menu {
                        menu.refresh(&playing.stage);
                    }
                }

                let goes_after_the_host = playing
                    .stage
                    .game
                    .world
                    .get_resource::<Net>()
                    .is_some_and(|net| net.told_to_go().is_some());

                if in_settings || goes_after_the_host {
                    talk_goes_on_while_the_game_stands(&mut playing.stage.game.world, passed);
                } else {
                    let _plays = span("play the game");

                    playing.plays(&gpu, &overseen.heard, (area, passed), &|key| {
                        self.window.typed_by(key)
                    });
                    playing.copies_and_pastes(&mut self.window);

                    if let Some(another) = overseen.plays_another {
                        rumble = another.rumbles;
                    } else if self.is_focused
                        && !playing.stage.is_held()
                        && playing.stage.stands_still().is_none()
                    {
                        rumble = playing.stage.rumbles();
                        of_one = felt_by_one(
                            &playing.stage.game.world,
                            playing.stage.setting(RUMBLE),
                            self.pads.there(),
                        );
                    }
                }

                let lit = match overseen.plays_another {
                    Some(another) => {
                        let there = self.pads.there().iter();

                        there.map(|pad| (*pad, another.lit_as)).collect()
                    }

                    None => playing.stage.lights(self.pads.there()),
                };
                let is_felt = playing.stage.wants_motion()
                    || overseen
                        .plays_another
                        .is_some_and(|another| another.feels_motion);

                self.lighting.lights(&mut self.pads, &lit);
                self.pads.feel_motion(is_felt);

                if let Some(wirings) = playing.stage.take_what_pads_were_named() {
                    self.pads.are_wired_as(wirings);
                }

                if before != playing.stage.setting(FULL) {
                    self.window
                        .fill_the_screen(playing.stage.setting(FULL) != 0.0);
                }

                if self
                    .played
                    .as_ref()
                    .is_some_and(|played| played.opened_to == OpenedTo::Play)
                {
                    self.window.choose_the_screen(playing.stage.screen_chosen());
                }

                let world = &mut playing.stage.game.world;

                if !in_settings && world.resource::<Asked>().0.pressed(FILLS_THE_SCREEN) {
                    let wish = Wish::FillTheScreen { fills: !fills };

                    world.resource_mut::<Wished>().0.push(wish);
                }

                self.window.hold_the_pointer(
                    self.is_focused
                        && !in_settings
                        && match overseen.plays_another {
                            Some(another) => another.holds_the_pointer,
                            None => playing.holds_the_pointer() && !overseen.lets_the_pointer_go,
                        },
                );

                if playing.stage.is_about_to_be_saved() || snaps {
                    self.renderer.wants_a_likeness(SDR);
                }

                let Looks {
                    view,
                    steady,
                    looking,
                } = playing.looks();

                if playing.cuts.is_one_to(looking, passed) {
                    playing.eye.jumps();
                }

                playing.stage.also_shows(overseen.beside.iter().copied());
                playing.stage.is_seen_by(&view, self.renderer.size());
                playing.hears(
                    self.sounding.as_mut().map(|sounding| &mut sounding.desk),
                    overseen.plays_another.is_none(),
                    (&steady, passed),
                );

                playing.stage.lays_its_interface(overseen.world_in, &view)?;
                playing.stage.shows_its_microphone(
                    &gpu,
                    Area::whole(self.renderer.wanted()),
                    &view,
                )?;

                sights = looked_for(&mut playing.stage.game.world, overseen.world_in.size);

                let asked_by_the_game = overseen
                    .asks_what_is_at
                    .is_none()
                    .then(|| playing.stage.asks_what_is_at(overseen.world_in, &view))
                    .flatten();

                let points_at = overseen.asks_what_is_at.or(asked_by_the_game);

                is_asked_by_the_game = asked_by_the_game.is_some();

                let in_the_game = playing.stage.writes_at(area).filter(|_| !in_settings);

                writing = writing.or(in_the_game);

                if let Some(menu) = &mut playing.menu {
                    menu.show(area, &view)?;
                }

                if let Some(aloud) = self.aloud.as_mut().filter(|_| !overseer.tells_itself()) {
                    let _tells = span("tell a screen reader");

                    aloud.tells(|title| playing.reads(title));
                }

                let stage = &playing.stage;

                overlays.extend(stage.overlays());
                overlays.extend(playing.menu.as_ref().map(Menu::overlay));
                microphone = stage.overlay_of_its_microphone();

                outlines = stage.outlines(overseen.world_in.size.height);
                glances = stage.glances(passed);
                helped = stage.helps_to_see();

                if let Some(footage) = stage.footage_on_screen() {
                    Showing::Footage(footage)
                } else {
                    Showing::World(Box::new(Seen {
                        world: &stage.world,
                        eye: &mut playing.eye,
                        others: &mut playing.others,
                        shot: Shot {
                            scene: stage.scene_seen_from(view.position),
                            view,
                            effort: stage.fixed_quality(),
                            size: self.renderer.size(),
                            since_the_last: passed,
                            reveals: stage.revealed(),
                        },
                        points_at,
                        sights: &sights,
                        plumbs: overseen.asks_what_is_met.as_deref(),
                    }))
                }
            }
        };

        self.shaking
            .shakes(&mut self.pads, (rumble, &of_one), passed);

        if let Some(aloud) = &mut self.aloud {
            if let Some(trees) = overseen.tells {
                aloud.tells_trees(trees);
            }

            aloud.has_the_keyboard(self.is_focused);
        }

        self.window.takes_text(writing);

        let picture = self.window.ask_when_the_next_picture_is_seen();

        overlays.extend(overseer.overlays_beneath_it());
        overlays.extend(overseer.overlay());
        overlays.extend(microphone);
        glances.extend(overseer.glances(passed));

        let cover = Cover {
            world_in: overseen.world_in,
            overlays: &overlays,
            outlines,
            helped,
            glances: &glances,
        };
        let drawn = self
            .renderer
            .draw_under(showing, Some(&cover))
            .map_err(|source| Error::Render { source })?;

        if drawn == Drawn::Presented {
            let took = Took {
                waited: self.renderer.waited(),
                on_the_device: self.renderer.timed().iter().map(|timed| timed.took).sum(),
            };

            self.pace.drew(picture, Instant::now(), took);
            self.lags.begun(picture, begun);
        }

        if let Shown::Playing(playing) = &mut self.shown
            && let Some(seen) = self.renderer.take_what_was_seen()
        {
            hears_what_was_seen(&mut playing.stage.game.world, &seen);
        }

        if let Shown::Playing(playing) = &mut self.shown {
            playing.met.extend(self.renderer.take_what_was_met());
        }

        if drawn == Drawn::Skipped {
            self.renderer
                .wait_for_likenesses()
                .map_err(|source| Error::Render { source })?;
        }

        if let Shown::Playing(playing) = &mut self.shown {
            let drawn = self.renderer.likeness_drawn();

            playing.stage.is_pictured_as(drawn);

            if snaps {
                self.snapping.asked = drawn.or(self.snapping.asked);
            }

            shows_its_likenesses(&playing.stage, &mut self.renderer, &mut self.snapping);
        }

        if let (Shown::Playing(playing), Drawn::Presented) = (&mut self.shown, drawn)
            && is_asked_by_the_game
        {
            let found = self
                .renderer
                .found()
                .and_then(|found| playing.stage.named_by(found));

            playing.stage.is_found(found);
        }

        if let (Shown::Playing(playing), Drawn::Presented) = (&mut self.shown, drawn)
            && overseen.asks_what_is_at.is_some()
        {
            playing.found = Some(
                self.renderer
                    .found()
                    .and_then(|found| playing.stage.named_by(found)),
            );
        }

        self.keeps_the_screen_lit_while_played();
        self.grants()?;

        if self.is_playing() {
            self.frames_played = self.frames_played.saturating_add(1);

            if self.frames_played == FRAMES_UNTIL_ITS_MODS_WENT_WELL {
                self.its_mods_went_well();
            }
        }

        self.meets_others(passed)?;
        crashes::a_frame_passed();
        self.ends_a_frame(drawn);

        Ok(Step::Drew(drawn))
    }

    pub fn run(self) -> Result<()> {
        self.run_under(&mut Nobody)
    }

    pub fn run_under(mut self, overseer: &mut dyn Overseer) -> Result<()> {
        while self.frame_under(overseer)? != Step::Closed {}

        Ok(())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.renderer.gives_up_getting_ready();
        self.give_up_what_is_shown();
        self.lets_go_what_is_made_ready();
        self.lets_go_what_is_followed_to();
        self.letting_go.taken().waits();
    }
}
