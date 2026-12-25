use std::{
    collections::BTreeMap,
    mem,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use bevy_ecs::{entity::Entity, world::World};
use laurus_interface::{Button, Interface, UNITS_DOWN_THE_SCREEN, Unpressable};
use laurus_net::Conditions;
use laurus_platform::{Button as PointerButton, Event, Modifiers, Position, Press, Scroll};
use laurus_scene::Id;
use laurus_script::{
    Asks, Dice, Faults, Joiner, OnScreenAsked, Plays, Refusal, Said, Scripts, Telling, Told,
    Unpressed, line_at,
};
use parking_lot::Mutex;

use super::{
    Stops,
    fell::Fell,
    reached::Tallies,
    tape::{Held, Tape, Winding},
};
use crate::{
    ahead::{Ahead, GoesAlong, HowReady},
    course::{FillsTheScreen, Kept, Makes, Wish, Wished},
    error::Result,
    game::{Bound, Game, STEP},
    interface::{LONGEST_SAID, Pointing, chord_of},
    net::{Net, joins_on_this_machine},
    project::Opened,
    roots::Roots,
    saves::{PlayedBefore, Saved, Saves, time_played},
    scenario::Scenario,
    speech::SpokenIn,
    stage::{Folders, NOT_LOADED, NOT_SAVED, SAVED},
};

pub const LONGEST_CASE: Duration = Duration::from_mins(10);
const AHEAD_OF_THE_FIRST_STEP: Duration = Duration::from_micros(100);
const MOST_JOINED_AT_ONCE: usize = 3;
const MOST_JOINS_IN_A_CASE: usize = 12;
const LONGEST_GETTING_IN: Duration = Duration::from_secs(30);
const LONGEST_WAIT_FOR_A_PLAYER: Duration = Duration::from_secs(1);

pub struct Staged {
    pub scene: PathBuf,
    pub beside_the_test: Roots,
    pub folders: Folders,
    pub makes: Makes,
    pub frame: Duration,
    pub screen: [u32; 2],
    pub stops: Stops,
    pub tallies: Option<Tallies>,
    pub longest: Duration,
    pub chance: Option<u64>,
}

type WentWrong = Arc<Mutex<Option<Fell>>>;

struct Seated {
    scenario: Scenario,
    held: Held,
    winds: Option<Winding>,
    events: Vec<Event>,
}

impl Seated {
    fn at(scenario: Scenario) -> Self {
        Self {
            scenario,
            held: Held::default(),
            winds: None,
            events: Vec::new(),
        }
    }

    fn advance(&mut self, lasts: Duration) {
        let events = mem::take(&mut self.events);

        self.scenario.advance(lasts, &events);
    }

    fn what_went_wrong(&mut self, seconds: f64) -> Option<Fell> {
        let world = &mut self.scenario.game.world;
        let faults = mem::take(&mut world.resource_mut::<Faults>().0);

        if let Some((_, error)) = faults.into_iter().next() {
            let text = world.resource::<Scripts>().text_of(error.file());
            let line = text.map_or_else(String::new, |text| line_at(&text, error.at()));

            return Some(Fell::OfAScript {
                error,
                line,
                seconds,
            });
        }

        self.scenario
            .what_went_wrong()
            .err()
            .map(|error| Fell::OfTheGame { error, seconds })
    }

    fn controls_do(&mut self, does: impl FnOnce(&mut laurus_input::Controls)) {
        does(&mut self.scenario.game.world.resource_mut::<Bound>().0);
    }

    fn lets_go(&mut self) {
        let mut bound = self.scenario.game.world.resource_mut::<Bound>();

        self.held.are_let_go(&mut bound.0);
    }

    fn wait_left(&self, elapsed: Duration) -> Option<Duration> {
        self.winds
            .as_ref()
            .and_then(|winds| winds.next_moment().checked_sub(elapsed))
    }

    fn goes_on_with_the_tape(&mut self, elapsed: Duration) {
        let Some(mut winds) = self.winds.take() else {
            return;
        };

        winds.asks_what_is_due_by(elapsed, &mut self.held, &mut self.scenario.game.world);

        if elapsed < winds.end() {
            self.winds = Some(winds);
        } else {
            self.lets_go();
        }
    }

    fn leaves_the_others(&mut self) {
        if let Some(mut net) = self.scenario.game.world.get_resource_mut::<Net>() {
            net.leaves();
        }
    }

    fn has_got_in(&self) -> (bool, bool) {
        self.scenario
            .game
            .world
            .get_resource::<Net>()
            .map_or((false, false), |net| {
                (net.is_told_the_world(), net.plays_as().is_some())
            })
    }
}

struct Joined {
    seated: Seated,
    is_gone: bool,
}

pub struct Playing {
    staged: Staged,
    host: Seated,
    joiners: Vec<Joined>,
    turned_to: Option<usize>,
    ahead: Option<MadeReady>,
    roots: Roots,
    saves: Saves,
    kept_before: Kept,
    played_before: PlayedBefore,
    elapsed: Duration,
    is_left: bool,
    went_wrong: WentWrong,
}

struct MadeReady {
    scene: PathBuf,
    scenario: Scenario,
}

#[derive(Default)]
struct Brings<'a> {
    saved: Option<Saved>,
    kept: Kept,
    played: PlayedBefore,
    after: Option<&'a Game>,
}

impl Staged {
    fn opens(&self, scene: &Path, saves: &Saves, brings: Brings<'_>) -> Result<Scenario> {
        let Brings {
            saved,
            kept,
            played,
            after,
        } = brings;

        let mut game = match after {
            Some(before) => self.makes.another_after(before)?,
            None => self.makes.another()?,
        };

        if let Some(before) = after {
            let fills = before.world.resource::<FillsTheScreen>().0;

            game.world.insert_resource(FillsTheScreen(fills));

            if saved.is_none() {
                game.has_the_music_of(before);
            }
        }

        reaches_nothing_of_the_person(&mut game, saves);
        self.is_seen_on_its_screen(&mut game);
        game.world.insert_resource(kept);
        game.world.insert_resource(played);
        self.begins_its_chance(&mut game.world);
        self.counts_in(scene, &mut game);

        let mut scenario = Scenario::open_undrawn(scene, &self.folders, saved, game)?;

        scenario.advance(AHEAD_OF_THE_FIRST_STEP, &[]);

        Ok(scenario)
    }

    fn begins_its_chance(&self, world: &mut World) {
        if let Some(number) = self.chance {
            world.insert_resource(Dice(number));
        }
    }

    fn counts_in(&self, scene: &Path, game: &mut Game) {
        if let Some(tallies) = &self.tallies {
            tallies.counts(scene, game);
        }
    }

    fn is_seen_on_its_screen(&self, game: &mut Game) {
        game.world.insert_resource(Pointing {
            screen: self.screen,
            ..Pointing::default()
        });
    }

    fn opens_ahead(&self, scene: &Path, saves: &Saves) -> Result<Scenario> {
        let mut game = self.makes.another()?;

        reaches_nothing_of_the_person(&mut game, saves);
        self.is_seen_on_its_screen(&mut game);
        self.begins_its_chance(&mut game.world);
        self.counts_in(scene, &mut game);

        Scenario::open_ahead(scene, &self.folders, game)
    }
}

fn reaches_nothing_of_the_person(game: &mut Game, saves: &Saves) {
    game.world.insert_resource(SpokenIn::WhatItIsMadeIn);
    game.world.insert_resource(saves.clone());
}

fn steps_in(seconds: f64) -> u32 {
    (seconds / STEP.as_secs_f64()).round().max(1.0) as u32
}

impl Playing {
    pub fn begun(staged: Staged) -> Result<Self> {
        let project = Opened::around(&staged.scene);
        let saves = Saves::of_the_game_of(&staged.scene, project.as_ref(), &staged.folders.saves);
        let roots = Roots::of(&staged.scene, project.as_ref(), &staged.folders.sources);
        let scenario = staged.opens(&staged.scene, &saves, Brings::default())?;

        let mut playing = Self {
            staged,
            host: Seated::at(scenario),
            joiners: Vec::new(),
            turned_to: None,
            ahead: None,
            roots,
            saves,
            kept_before: Kept::default(),
            played_before: PlayedBefore::default(),
            elapsed: Duration::ZERO,
            is_left: false,
            went_wrong: WentWrong::default(),
        };

        playing.hears_what_went_wrong().ok();

        Ok(playing)
    }

    pub fn went_wrong(&self) -> WentWrong {
        Arc::clone(&self.went_wrong)
    }

    fn falls(&self, fell: Fell) -> Refusal {
        self.went_wrong.lock().get_or_insert(fell);

        Refusal::TheGameWentWrong
    }

    fn hears_what_went_wrong(&mut self) -> std::result::Result<(), Refusal> {
        let seconds = self.seconds();

        match self.host.what_went_wrong(seconds) {
            Some(fell) => Err(self.falls(fell)),
            None => Ok(()),
        }
    }

    fn hears_what_went_wrong_for_the_others(&mut self) -> std::result::Result<(), Refusal> {
        let seconds = self.seconds();

        for index in 0..self.joiners.len() {
            let joined = &mut self.joiners[index];

            if joined.is_gone {
                continue;
            }

            if let Some(fell) = joined.seated.what_went_wrong(seconds) {
                return Err(self.falls(Fell::OfAJoiner {
                    number: index + 1,
                    fell: Box::new(fell),
                }));
            }
        }

        Ok(())
    }

    fn seated(&self) -> &Seated {
        self.turned_to
            .map_or(&self.host, |index| &self.joiners[index].seated)
    }

    fn seated_mut(&mut self) -> &mut Seated {
        match self.turned_to {
            Some(index) => &mut self.joiners[index].seated,
            None => &mut self.host,
        }
    }

    fn is_out(&self) -> bool {
        self.is_left
            || self
                .turned_to
                .is_some_and(|index| self.joiners[index].is_gone)
    }

    fn is_still_in(&self) -> std::result::Result<(), Refusal> {
        let is_gone = self
            .turned_to
            .is_some_and(|index| self.joiners[index].is_gone);

        if is_gone {
            return Err(Refusal::NoLongerIn);
        }

        Ok(())
    }

    fn joined_now(&self) -> impl Iterator<Item = &Seated> {
        self.joiners
            .iter()
            .filter(|joined| !joined.is_gone)
            .map(|joined| &joined.seated)
    }

    fn goes_to(&mut self, scene: PathBuf, brings: Brings<'_>) -> Result<()> {
        let saves = self.saves.clone();
        let kept = brings
            .saved
            .as_ref()
            .map_or_else(|| brings.kept.clone(), Saved::kept_before);
        let played = brings
            .saved
            .as_ref()
            .map_or(brings.played, Saved::played_before);

        let scenario = self.staged.opens(
            &scene,
            &saves,
            Brings {
                after: Some(&self.host.scenario.game),
                ..brings
            },
        )?;

        self.is_now_in(scene, scenario, (kept, played));

        Ok(())
    }

    fn is_now_in(
        &mut self,
        scene: PathBuf,
        scenario: Scenario,
        (kept, played): (Kept, PlayedBefore),
    ) {
        self.host.scenario = scenario;
        self.ahead = None;
        self.kept_before = kept;
        self.played_before = played;
        self.roots = Roots::of(
            &scene,
            Opened::around(&scene).as_ref(),
            &self.staged.folders.sources,
        );
        self.staged.scene = scene;
        self.host.held = Held::default();
        self.host.winds = None;
        self.host.events.clear();

        for joined in &mut self.joiners {
            joined.seated.leaves_the_others();
            joined.is_gone = true;
        }
    }

    fn makes_ready(&mut self, named: &str) {
        let made = self.roots.found(named).and_then(|scene| {
            let is_ready = self.ahead.as_ref().is_some_and(|made| made.scene == scene);

            if is_ready {
                return Ok(());
            }

            self.ahead = None;

            let scenario = self.staged.opens_ahead(&scene, &self.saves)?;

            self.ahead = Some(MadeReady { scene, scenario });

            Ok(())
        });

        let stands = made.map_or_else(
            |error| {
                self.ahead = None;

                HowReady::failed(named, &error)
            },
            |()| HowReady::Ready,
        );

        Ahead::stands(&mut self.host.scenario.game.world, stands);
    }

    fn goes_over(&mut self, made: MadeReady) -> Result<()> {
        let MadeReady {
            scene,
            mut scenario,
        } = made;
        let before = &self.host.scenario.game;

        let along = GoesAlong::out_of(before)?;
        let began_with = (along.kept().clone(), along.played_before());
        let fills = before.world.resource::<FillsTheScreen>().0;

        scenario.game.world.insert_resource(FillsTheScreen(fills));
        scenario.is_gone_over_to(along)?;
        scenario.advance(AHEAD_OF_THE_FIRST_STEP, &[]);

        self.is_now_in(scene, scenario, began_with);

        Ok(())
    }

    fn is_told_of_a_slot(&mut self, to: Entity, what: &str, slot: &Id) {
        self.host
            .scenario
            .game
            .world
            .resource_mut::<Told>()
            .0
            .push(Telling {
                to,
                what: what.to_owned(),
                with_it: Said::Text(slot.to_string()),
            });
    }

    fn saves_into(&mut self, slot: &Id, by: Entity, says: Option<&BTreeMap<String, Said>>) {
        let taken = self.roots.named(&self.staged.scene).map(|scene| {
            self.host
                .scenario
                .taken(&scene, &self.kept_before)
                .saying(says)
        });

        if let Some(taken) = taken {
            self.saves.writes(slot, (taken, None), Some(by));
            self.saves.wait_for_all();
        }

        let is_saved = self
            .saves
            .take_how_it_went()
            .into_iter()
            .any(|went| went.slot == *slot && went.how.is_ok());

        self.is_told_of_a_slot(by, if is_saved { SAVED } else { NOT_SAVED }, slot);
    }

    fn saved_in(&self, slot: &Id) -> Result<(PathBuf, Saved)> {
        let world = &self.host.scenario.game.world;
        let saved = Saved::read(
            &self.saves.path(slot),
            self.host.scenario.game.registry(),
            world.resource(),
        )?;

        Ok((self.roots.found(&saved.scene)?, saved))
    }

    fn comes_back_to(&mut self, slot: &Id, by: Entity) -> Result<()> {
        match self.saved_in(slot) {
            Ok((scene, saved)) => self.goes_to(
                scene,
                Brings {
                    saved: Some(saved),
                    ..Brings::default()
                },
            ),

            Err(error) => {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "the game goes on as it is"
                );
                self.is_told_of_a_slot(by, NOT_LOADED, slot);

                Ok(())
            }
        }
    }

    fn grants(&mut self, wish: Wish) -> Result<()> {
        match wish {
            Wish::MakeReady { scene } => {
                self.makes_ready(&scene);

                Ok(())
            }

            Wish::LetSceneGo => {
                self.ahead = None;

                Ok(())
            }

            Wish::GoTo { scene } => {
                let scene = self.roots.found(&scene)?;

                if let Some(made) = self.ahead.take_if(|made| made.scene == scene) {
                    return self.goes_over(made);
                }

                let kept = self.host.scenario.game.world.resource::<Kept>().clone();
                let played = PlayedBefore(time_played(&self.host.scenario.game.world));

                self.goes_to(
                    scene,
                    Brings {
                        kept,
                        played,
                        ..Brings::default()
                    },
                )
            }

            Wish::StartOver | Wish::BeginAnew => {
                let kept = self.kept_before.clone();
                let played = self.played_before;

                self.goes_to(
                    self.staged.scene.clone(),
                    Brings {
                        kept,
                        played,
                        ..Brings::default()
                    },
                )
            }

            Wish::Save { slot, by, says } => {
                self.saves_into(&slot, by, says.as_ref());

                Ok(())
            }

            Wish::Load { slot, by } | Wish::LoadAllTheSame { slot, by } => {
                self.comes_back_to(&slot, by)
            }

            Wish::Leave => {
                self.is_left = true;

                Ok(())
            }

            Wish::FillTheScreen { fills } => {
                self.host
                    .scenario
                    .game
                    .world
                    .insert_resource(FillsTheScreen(fills));

                Ok(())
            }

            Wish::OpenSettings | Wish::Host(_) | Wish::Join(_) | Wish::GoOnAlone => Ok(()),
        }
    }

    fn grants_what_is_wished(&mut self) -> std::result::Result<(), Refusal> {
        let wishes = mem::take(&mut self.host.scenario.game.world.resource_mut::<Wished>().0);

        for wish in wishes {
            if self.is_left {
                break;
            }

            let seconds = self.seconds();

            self.grants(wish)
                .map_err(|error| self.falls(Fell::OfTheGame { error, seconds }))?;
        }

        self.hears_what_went_wrong()
    }

    fn grants_what_the_others_wish(&mut self) {
        for joined in &mut self.joiners {
            if joined.is_gone {
                continue;
            }

            let world = &mut joined.seated.scenario.game.world;
            let wishes = mem::take(&mut world.resource_mut::<Wished>().0);

            for wish in wishes {
                match wish {
                    Wish::Leave => {
                        joined.seated.leaves_the_others();
                        joined.is_gone = true;
                    }

                    Wish::MakeReady { .. } => {
                        Ahead::stands(&mut joined.seated.scenario.game.world, HowReady::Ready);
                    }

                    _ => {}
                }
            }
        }
    }

    fn a_frame_passes(&mut self, most: Duration) -> std::result::Result<Duration, Refusal> {
        if self.is_left {
            return Err(Refusal::WasLeft);
        }

        if self.staged.stops.is_asked() {
            return Err(Refusal::WasStopped);
        }

        let lasts = [&self.host]
            .into_iter()
            .chain(self.joined_now())
            .filter_map(|seated| seated.wait_left(self.elapsed))
            .fold(most, Duration::min);

        self.host.advance(lasts);

        for joined in self.joiners.iter_mut().filter(|joined| !joined.is_gone) {
            joined.seated.advance(lasts);
        }

        self.elapsed += lasts;

        self.hears_what_went_wrong()?;
        self.hears_what_went_wrong_for_the_others()?;
        self.grants_what_is_wished()?;
        self.grants_what_the_others_wish();
        self.goes_on_with_the_tapes();

        Ok(lasts)
    }

    fn may_pass(&self, lasts: Duration) -> std::result::Result<(), Refusal> {
        if self.elapsed.saturating_add(lasts) > self.staged.longest {
            return Err(Refusal::PlaysTooLong {
                most: self.staged.longest,
            });
        }

        Ok(())
    }

    fn steps_pass(&mut self, steps: u32) -> std::result::Result<(), Refusal> {
        let mut left = STEP.saturating_mul(steps);

        self.may_pass(left)?;

        loop {
            left -= self.a_frame_passes(self.staged.frame.min(left))?;

            if left.is_zero() || self.is_left {
                return Ok(());
            }
        }
    }

    fn goes_on_with_the_tapes(&mut self) {
        let elapsed = self.elapsed;

        self.host.goes_on_with_the_tape(elapsed);

        for joined in self.joiners.iter_mut().filter(|joined| !joined.is_gone) {
            joined.seated.goes_on_with_the_tape(elapsed);
        }
    }

    fn opens_for_another(&self) -> Result<Scenario> {
        let mut game = self.staged.makes.another()?;

        reaches_nothing_of_the_person(&mut game, &self.saves);
        self.staged.is_seen_on_its_screen(&mut game);
        self.staged.begins_its_chance(&mut game.world);
        self.staged.counts_in(&self.staged.scene, &mut game);

        Scenario::open_undrawn(&self.staged.scene, &self.staged.folders, None, game)
    }

    fn lets_another_in(&mut self, over: Conditions) -> Result<usize> {
        let mut scenario = self.opens_for_another()?;

        joins_on_this_machine(
            &mut self.host.scenario.game.world,
            &mut scenario.game.world,
            over,
        )?;
        scenario.advance(AHEAD_OF_THE_FIRST_STEP, &[]);

        self.joiners.push(Joined {
            seated: Seated::at(scenario),
            is_gone: false,
        });

        Ok(self.joiners.len() - 1)
    }

    fn waits_until_in(&mut self, index: usize) -> std::result::Result<(), Refusal> {
        let began = self.elapsed;
        let mut told_at = None;

        loop {
            let joined = &self.joiners[index];
            let (is_told, plays) = joined.seated.has_got_in();

            if joined.is_gone || self.elapsed - began > LONGEST_GETTING_IN {
                return Err(Refusal::NeverGotIn {
                    seconds: LONGEST_GETTING_IN.as_secs(),
                });
            }

            if is_told {
                let told_at = *told_at.get_or_insert(self.elapsed);

                if plays || self.elapsed - told_at >= LONGEST_WAIT_FOR_A_PLAYER {
                    return Ok(());
                }
            }

            self.may_pass(self.staged.frame)?;
            self.a_frame_passes(self.staged.frame)?;
        }
    }
}

const UNITS_DOWN: f64 = UNITS_DOWN_THE_SCREEN as f64;

fn pointer_moved([across, down]: [f32; 2]) -> Event {
    Event::PointerMoved {
        to: Position {
            x: f64::from(across),
            y: f64::from(down),
        },
    }
}

const fn pointer_button(press: Press) -> Event {
    Event::PointerButton {
        button: PointerButton::Left,
        press,
    }
}

const fn unpressed(why: Unpressable) -> Unpressed {
    match why {
        Unpressable::Hidden => Unpressed::Hidden,
        Unpressable::Off => Unpressed::Off,
        Unpressable::Held => Unpressed::Held,
        Unpressable::Covered => Unpressed::Covered,
        Unpressable::OutOfItsPanel => Unpressed::OutOfItsPanel,
    }
}

impl Playing {
    fn a_frame_hears(&mut self, events: Vec<Event>) -> std::result::Result<(), Refusal> {
        let most = self.staged.frame;

        self.may_pass(most)?;
        self.seated_mut().events.extend(events);
        self.a_frame_passes(most)?;

        Ok(())
    }

    fn a_button(&self, of: Entity) -> std::result::Result<(), Refusal> {
        let world = &self.seated().scenario.game.world;

        world.get_entity(of).map_err(|_| Refusal::Gone)?;

        match world.get::<Button>(of) {
            Some(_) => Ok(()),
            None => Err(Refusal::Without { part: "button" }),
        }
    }

    fn place_of(&self, of: Entity, to_press: bool) -> std::result::Result<[f32; 2], Refusal> {
        let interface = self.seated().scenario.game.world.resource::<Interface>();
        let place = if to_press {
            interface.place_to_press(of)
        } else {
            interface.place_in_sight(of)
        };

        place.map_err(|why| Refusal::NotToBePressed {
            why: unpressed(why),
        })
    }

    fn clicks(&mut self, of: Entity) -> std::result::Result<(), Refusal> {
        self.is_still_in()?;
        self.a_button(of)?;
        self.a_frame_hears(Vec::new())?;

        let at = self.place_of(of, true)?;

        self.a_frame_hears(vec![pointer_moved(at), pointer_button(Press::Pressed)])?;

        if self.is_out() {
            return Ok(());
        }

        self.a_frame_hears(vec![pointer_button(Press::Released)])
    }

    fn drags(&mut self, from: Entity, to: Entity) -> std::result::Result<(), Refusal> {
        self.a_button(from)?;
        self.a_frame_hears(Vec::new())?;

        let begins = self.place_of(from, true)?;
        let ends = self.place_of(to, false)?;

        let halfway = [0, 1].map(|axis| f32::midpoint(begins[axis], ends[axis]));

        self.a_frame_hears(vec![pointer_moved(begins), pointer_button(Press::Pressed)])?;
        self.a_frame_hears(vec![pointer_moved(halfway)])?;
        self.a_frame_hears(vec![pointer_moved(ends)])?;
        self.a_frame_hears(vec![pointer_button(Press::Released)])
    }

    fn points(&mut self, at: [f64; 2]) -> std::result::Result<(), Refusal> {
        let [_, down] = self.staged.screen;
        let a_length = f64::from(down) / UNITS_DOWN;

        self.a_frame_hears(vec![pointer_moved(at.map(|part| (part * a_length) as f32))])
    }

    fn writes(&mut self, says: String) -> std::result::Result<(), Refusal> {
        if says.len() > LONGEST_SAID {
            return Err(Refusal::TooMany {
                what: "bytes typed at once",
                most: LONGEST_SAID,
            });
        }

        if self
            .seated()
            .scenario
            .game
            .world
            .resource::<Interface>()
            .typed_in()
            .is_none()
        {
            return Err(Refusal::NoFieldHasTheKeys);
        }

        self.a_frame_hears(vec![Event::Written { says }])
    }

    fn strikes(&mut self, name: &str) -> std::result::Result<(), Refusal> {
        let (key, held) = chord_of(name).ok_or_else(|| Refusal::NoSuchKey {
            name: name.to_owned(),
        })?;

        self.a_frame_hears(vec![
            Event::Modified(held),
            Event::Key {
                key,
                press: Press::Pressed,
            },
        ])?;

        if self.is_out() {
            return Ok(());
        }

        self.a_frame_hears(vec![
            Event::Key {
                key,
                press: Press::Released,
            },
            Event::Modified(Modifiers::default()),
        ])
    }
}

impl Plays for Playing {
    fn joins(&mut self, network: Option<&str>) -> std::result::Result<Joiner, Refusal> {
        if self.is_left {
            return Err(Refusal::WasLeft);
        }

        if self.joined_now().count() >= MOST_JOINED_AT_ONCE {
            return Err(Refusal::TooMany {
                what: "players joined at once",
                most: MOST_JOINED_AT_ONCE,
            });
        }

        if self.joiners.len() >= MOST_JOINS_IN_A_CASE {
            return Err(Refusal::TooMany {
                what: "players joining in one case",
                most: MOST_JOINS_IN_A_CASE,
            });
        }

        let over = match network {
            Some(word) => Conditions::said(word).map_err(|_| Refusal::NoSuchNetwork {
                word: word.to_owned(),
            })?,
            None => Conditions::NONE,
        };
        let seconds = self.seconds();

        let index = self
            .lets_another_in(over)
            .map_err(|error| self.falls(Fell::OfTheGame { error, seconds }))?;

        self.waits_until_in(index)?;

        Ok(Joiner(index))
    }

    fn leaves(&mut self, Joiner(index): Joiner) -> std::result::Result<(), Refusal> {
        let joined = self
            .joiners
            .get_mut(index)
            .filter(|joined| !joined.is_gone)
            .ok_or(Refusal::NoLongerIn)?;

        joined.seated.leaves_the_others();
        self.may_pass(self.staged.frame)?;
        self.a_frame_passes(self.staged.frame)?;
        self.joiners[index].is_gone = true;

        Ok(())
    }

    fn turns_to(&mut self, who: Option<Joiner>) -> std::result::Result<Option<Joiner>, Refusal> {
        if let Some(Joiner(index)) = who
            && self.joiners.get(index).is_none_or(|joined| joined.is_gone)
        {
            return Err(Refusal::NoLongerIn);
        }

        let before = self.turned_to.map(Joiner);

        self.turned_to = who.map(|Joiner(index)| index);

        Ok(before)
    }

    fn on_screen(&mut self, asked: OnScreenAsked) -> std::result::Result<(), Refusal> {
        self.is_still_in()?;

        match asked {
            OnScreenAsked::Clicks(of) => self.clicks(of),
            OnScreenAsked::Drags { from, to } => self.drags(from, to),
            OnScreenAsked::Points(at) => self.points(at),
            OnScreenAsked::Writes(says) => self.writes(says),
            OnScreenAsked::Strikes(name) => self.strikes(&name),

            OnScreenAsked::Turns(notches) => self.a_frame_hears(vec![Event::Scrolled(Scroll {
                notches_down: notches,
                ..Scroll::default()
            })]),
        }
    }

    fn world(&mut self) -> &mut World {
        &mut self.seated_mut().scenario.game.world
    }

    fn seconds(&self) -> f64 {
        self.elapsed.as_secs_f64()
    }

    fn passes(&mut self, seconds: f64) -> std::result::Result<(), Refusal> {
        self.steps_pass(steps_in(seconds))
    }

    fn passes_a_frame_of(&mut self, seconds: f64) -> std::result::Result<f64, Refusal> {
        let all = STEP.saturating_mul(steps_in(seconds));
        let most = self.staged.frame.min(all);

        self.may_pass(most)?;

        let passed = self.a_frame_passes(most)?.as_secs_f64();
        let is_as_good_as_all = seconds - passed < STEP.as_secs_f64() / 2.0;

        Ok(if is_as_good_as_all { seconds } else { passed })
    }

    fn holds(&mut self, action: &str, asks: Asks) -> std::result::Result<(), Refusal> {
        self.is_still_in()?;

        let seated = self.seated_mut();
        let by = seated.scenario.game.action_asked(action, asks)?;

        if matches!(asks, Asks::Pushed(_)) {
            seated.controls_do(|controls| controls.pushes_by_name(action, by));

            return Ok(());
        }

        seated.held.notes(action, by);
        seated.controls_do(|controls| controls.holds_by_name(action, by));

        Ok(())
    }

    fn begins_tape(&mut self, tape: &str) -> std::result::Result<f64, Refusal> {
        let read = self
            .staged
            .beside_the_test
            .found(tape)
            .and_then(|path| Tape::read(&path));

        let tape = read.map_err(|error| {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "a tape cannot be played"
            );

            Refusal::NoTape {
                file: tape.to_owned(),
            }
        })?;
        let elapsed = self.elapsed;

        let winds = Winding::of(tape, elapsed);
        let lasts = winds.end() - elapsed;

        self.may_pass(lasts)?;
        self.is_still_in()?;

        let seated = self.seated_mut();

        seated.lets_go();
        seated.winds = Some(winds);
        seated.goes_on_with_the_tape(elapsed);

        Ok(lasts.as_secs_f64())
    }

    fn has_left(&self) -> bool {
        self.is_left
    }

    fn may_last(&mut self, seconds: f64) -> std::result::Result<(), Refusal> {
        if !(seconds > 0.0 && seconds <= LONGEST_CASE.as_secs_f64()) {
            return Err(Refusal::NoSuchLongest {
                most: LONGEST_CASE.as_secs(),
            });
        }

        self.staged.longest = Duration::from_secs_f64(seconds);

        Ok(())
    }

    fn begins_chance(&mut self, number: u64) {
        self.staged.chance = Some(number);

        let staged = &self.staged;
        let ahead = self.ahead.iter_mut().map(|made| &mut made.scenario);
        let joined = self
            .joiners
            .iter_mut()
            .map(|joined| &mut joined.seated.scenario);

        for scenario in [&mut self.host.scenario]
            .into_iter()
            .chain(ahead)
            .chain(joined)
        {
            staged.begins_its_chance(&mut scenario.game.world);
        }
    }
}
