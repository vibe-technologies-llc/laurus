use std::{
    any::Any,
    mem,
    panic::{self, AssertUnwindSafe},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread::{self, Builder, JoinHandle},
};

use bevy_ecs::world::World;
use laurus_scene::Clock;
use laurus_script::{Attended, Halt, Onward, Scripts, Standstill};
use parking_lot::Mutex;

use crate::{
    error::{Error, Result},
    game::{Bound, Game, Goes},
    interface::Strokes,
};

const STEPS: &str = "laurus-attended";

pub const THAT_ONLY_ASK: &[&str] = &[
    "address_to_join_by",
    "along",
    "arrived",
    "asked_to_skip",
    "beat_of",
    "can_reach",
    "carries",
    "cell_at",
    "clips",
    "code_to_join_by",
    "colour_seen",
    "crosses_by",
    "cutscene_at",
    "cutscene_plays",
    "differs",
    "doing",
    "driver",
    "fills_the_screen",
    "frame_of",
    "gear",
    "given",
    "has_lost_a_pad",
    "heard",
    "held",
    "hosts",
    "how_ready",
    "is_limp",
    "is_paused",
    "joined",
    "joint_stands",
    "kept",
    "language",
    "lasts",
    "looks_through",
    "mind_state",
    "morph",
    "morphs",
    "moves_less",
    "network",
    "network_ended",
    "on_screen",
    "pace",
    "path",
    "player",
    "players",
    "pointer_at",
    "pressed",
    "ray",
    "ray_all",
    "recorded",
    "released",
    "rope_held_by",
    "rpm",
    "saves",
    "screen_size",
    "screws_under_water",
    "shared_value",
    "sound_at",
    "sound_lasts",
    "speed",
    "spin",
    "stands",
    "sweep",
    "sweep_box",
    "sweep_capsule",
    "table_of",
    "tile_at",
    "tile_laid",
    "touching",
    "toward",
    "under_screen",
    "value",
    "velocity",
    "video_at",
    "video_state",
    "voice_languages",
    "voices_in",
    "volume",
    "water_level",
    "water_over",
    "water_through",
    "wheels",
    "wheels_touching",
    "who_is_there",
    "within",
    "words_of",
    "would_meet",
];

enum Told {
    StandsStill(Box<(World, Standstill)>),
    HasStepped(Box<Game>),
    BrokeOff(Box<dyn Any + Send>),
}

struct Lent {
    tells: Sender<Told>,
    onward: Mutex<Receiver<(World, Onward)>>,
}

pub struct Attending {
    pub attended: Attended,
    steps: Option<Sender<(Game, Goes)>>,
    goes_on: Option<Sender<(World, Onward)>>,
    told: Receiver<Told>,
    is_let_be: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    stands: Option<Standstill>,
    has_stood: bool,
}

fn takes_steps(asked: &Receiver<(Game, Goes)>, tells: &Sender<Told>) {
    for (mut game, goes) in asked {
        let stepped = panic::catch_unwind(AssertUnwindSafe(move || {
            game.goes(goes);

            game
        }));

        let told = match stepped {
            Ok(game) => Told::HasStepped(Box::new(game)),
            Err(why) => Told::BrokeOff(why),
        };

        if tells.send(told).is_err() {
            return;
        }
    }
}

impl Lent {
    fn waits(&self, world: &mut World, standstill: Standstill) -> Onward {
        let lent = Box::new((mem::take(world), standstill));

        if self.tells.send(Told::StandsStill(lent)).is_err() {
            return Onward::GivenUp;
        }

        match self.onward.lock().recv() {
            Ok((given_back, onward)) => {
                *world = given_back;

                onward
            }

            Err(_) => Onward::GivenUp,
        }
    }
}

impl Attending {
    pub fn begin() -> Result<Self> {
        let (steps, asked) = channel();
        let (goes_on, onward) = channel();
        let (tells, told) = channel();
        let is_let_be = Arc::new(AtomicBool::new(false));

        let tells_of_a_step = tells.clone();
        let thread = Builder::new()
            .name(STEPS.to_owned())
            .spawn(move || takes_steps(&asked, &tells_of_a_step))
            .map_err(|source| Error::NoThreadToStepOn { source })?;

        let lent = Lent {
            tells,
            onward: Mutex::new(onward),
        };
        let lets_be = Arc::clone(&is_let_be);

        let by = Arc::new(move |world: &mut World, standstill| {
            let is_attended = thread::current().name() == Some(STEPS);

            if !is_attended || lets_be.load(Ordering::Acquire) {
                return Onward::RunsOn;
            }

            lent.waits(world, standstill)
        });

        Ok(Self {
            attended: Attended {
                by,
                only_ask: THAT_ONLY_ASK,
            },
            steps: Some(steps),
            goes_on: Some(goes_on),
            told,
            is_let_be,
            thread: Some(thread),
            stands: None,
            has_stood: false,
        })
    }

    pub const fn stands(&self) -> Option<&Standstill> {
        self.stands.as_ref()
    }

    pub fn halts_at(&self, world: &mut World, halts: &[Halt]) {
        world
            .resource_mut::<Scripts>()
            .halt_at(halts.to_vec(), &self.attended);
    }

    pub fn steps(&mut self, game: &mut Game, goes: Goes) {
        let Some(steps) = &self.steps else {
            return;
        };

        self.is_let_be.store(false, Ordering::Release);
        self.has_stood = false;
        steps.send((mem::replace(game, Game::empty()), goes)).ok();
        self.follows(game);
    }

    fn follows(&mut self, game: &mut Game) {
        match self.told.recv() {
            Ok(Told::HasStepped(stepped)) => {
                *game = *stepped;

                if self.has_stood {
                    game.world.resource_mut::<Bound>().0.let_go();
                    game.world.resource_mut::<Strokes>().lets_go();
                }
            }

            Ok(Told::StandsStill(lent)) => {
                let (world, standstill) = *lent;

                game.world = world;
                self.stands = Some(standstill);
                self.has_stood = true;
            }

            Ok(Told::BrokeOff(why)) => panic::resume_unwind(why),
            Err(_) => {}
        }
    }

    pub fn goes_on(&mut self, game: &mut Game, onward: Onward) {
        if self.stands.take().is_none() {
            return;
        }

        if let Some(goes_on) = &self.goes_on {
            goes_on.send((mem::take(&mut game.world), onward)).ok();
        }

        self.follows(game);
    }

    pub fn ends_its_stand(&mut self, game: &mut Game, onward: Onward) {
        self.is_let_be.store(true, Ordering::Release);
        self.goes_on(game, onward);
    }
}

impl Drop for Attending {
    fn drop(&mut self) {
        self.steps = None;
        self.goes_on = None;

        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
    }
}

pub fn with_the_clock_held<T>(world: &mut World, does: impl FnOnce(&mut World) -> T) -> T {
    let was_paused = mem::replace(&mut world.resource_mut::<Clock>().is_paused, true);
    let done = does(world);

    world.resource_mut::<Clock>().is_paused = was_paused;

    done
}
