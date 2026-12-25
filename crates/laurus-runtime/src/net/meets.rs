use std::{
    io,
    net::SocketAddr,
    path::{Path, PathBuf},
    thread::{Builder, JoinHandle},
    time::Duration,
};

use bevy_ecs::world::World;
use laurus_net::{Channel, Conditions, Error as Unlinked, Event};

use crate::{
    course::Makes,
    error::Error,
    game::Game,
    net::{
        FILES, GREETING, Net, Role, Side,
        files::{files_read, the_scene_of},
        goes_on_alone,
        greeting::Greeting,
        leaves_the_game,
        line::Line,
        said,
        with_others::{Ended, Opens, Whom, WithOthers},
    },
    prefabs::PrefabFiles,
    project::Opened,
    roots::Roots,
    serving::{key_of_this_person, network_played_over, rendezvous_of_this_person},
    stage::Folders,
};

const READS: &str = "laurus-meets";
const A_TRY_LASTS: Duration = Duration::from_secs(30);
const ANY_PORT: u16 = 0;

type Reads<T> = JoinHandle<Result<T, Ended>>;

#[derive(Clone, Copy, Debug, Default)]
pub struct Reaches {
    pub rendezvous: Option<SocketAddr>,
    pub conditions: Option<Conditions>,
}

enum Trying {
    Binds {
        net: Reads<Net>,
        waits: bool,
    },
    Knocks(Box<Net>),
    Finds {
        net: Box<Net>,
        scene: Reads<PathBuf>,
    },
    Follows {
        stay: u32,
        scene: Reads<PathBuf>,
    },
}

#[derive(Default)]
pub struct Meets {
    reaches: Reaches,
    trying: Option<Trying>,
    given_up: Option<Reads<Net>>,
    kept_up: Option<Line>,
    waits_for_a_code: bool,
    has_followed_to: Option<u32>,
}

pub struct Met {
    pub scene: PathBuf,
    pub net: Box<Net>,
    pub follows: bool,
}

#[derive(Clone, Copy)]
pub struct Where<'a> {
    pub scene: &'a Path,
    pub folders: &'a Folders,
}

fn why_it_was_not_bound(error: &Error) -> Ended {
    match error {
        Error::Network {
            source: Unlinked::Bind { source, .. },
        } if source.kind() == io::ErrorKind::AddrInUse => Ended::PortTaken,
        _ => Ended::NotOpened,
    }
}

fn read_apart<T: Send + 'static>(
    reads: impl FnOnce() -> Result<T, Ended> + Send + 'static,
) -> Result<Reads<T>, Ended> {
    Builder::new()
        .name(READS.to_owned())
        .spawn(reads)
        .map_err(|error| {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "no thread could be started to meet others on"
            );

            Ended::NotOpened
        })
}

fn looked_for(named: String, at: Where<'_>, makes: &Makes) -> Result<Reads<PathBuf>, Ended> {
    let (from, folders) = (at.scene.to_owned(), at.folders.clone());
    let makes = makes.clone();

    read_apart(move || {
        scene_found(&named, &from, &folders, &makes).map_err(|error| {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                named,
                "the scene the host plays cannot be opened here"
            );

            Ended::NoSuchScene
        })
    })
}

fn has_read<T>(reads: Reads<T>) -> Result<T, Ended> {
    reads.join().unwrap_or(Err(Ended::NotOpened))
}

fn role_of_a_host(opens: Opens, rendezvous: Option<SocketAddr>) -> Result<Role, Ended> {
    match opens {
        Opens::AtAPort(port) => Ok(Role::Hosts { port }),

        Opens::ByCode => rendezvous
            .map(|rendezvous| Role::HostsByCode {
                port: ANY_PORT,
                rendezvous,
            })
            .ok_or(Ended::NoRendezvous),
    }
}

fn role_of_who_joins(whom: Whom, rendezvous: Option<SocketAddr>) -> Result<Role, Ended> {
    match whom {
        Whom::At(at) => Ok(Role::Joins { at, expects: None }),

        Whom::ByCode(code) => rendezvous
            .map(|rendezvous| Role::JoinsByCode { code, rendezvous })
            .ok_or(Ended::NoRendezvous),
    }
}

fn bound_as(
    role: Role,
    reaches: Reaches,
    Where { scene, folders }: Where<'_>,
) -> crate::error::Result<Net> {
    let conditions = network_played_over(role, scene, reaches.conditions, folders)?;

    Ok(Net::of(role, key_of_this_person(folders)?)?.over(conditions))
}

fn scene_found(
    named: &str,
    from: &Path,
    folders: &Folders,
    makes: &Makes,
) -> crate::error::Result<PathBuf> {
    let roots = Roots::of(from, Opened::around(from).as_ref(), &folders.sources);
    let scene = roots.found_in_the_game(named)?;
    let game = makes.another()?;

    PrefabFiles::beside(&scene, folders)
        .leaving_regions_folded()
        .opened_with_regions(&scene, game.registry())?;

    Ok(scene)
}

impl Meets {
    pub const fn reaching(&mut self, reaches: Reaches) {
        self.reaches = reaches;
    }

    fn gives_up(&mut self) -> bool {
        self.waits_for_a_code = false;

        match self.trying.take() {
            Some(Trying::Binds { net, .. }) => {
                self.given_up = Some(net);

                true
            }

            Some(Trying::Knocks(_) | Trying::Finds { .. } | Trying::Follows { .. }) => true,
            None => false,
        }
    }

    pub fn goes_on_alone(&mut self, game: &mut Game) {
        let gave_up = self.gives_up();
        let was_with_others = goes_on_alone(&mut game.world);

        if gave_up || was_with_others {
            WithOthers::has_ended(&mut game.world, Ended::Left);
        }
    }

    pub fn hosts(&mut self, game: &mut Game, opens: Opens, at: Where<'_>) {
        self.binds(game, at, opens == Opens::ByCode, move |rendezvous| {
            role_of_a_host(opens, rendezvous)
        });
    }

    pub fn joins(&mut self, game: &mut Game, whom: Whom, at: Where<'_>) {
        self.has_followed_to = None;

        self.binds(game, at, false, move |rendezvous| {
            role_of_who_joins(whom, rendezvous)
        });
    }

    fn binds(
        &mut self,
        game: &mut Game,
        Where { scene, folders }: Where<'_>,
        waits: bool,
        role: impl FnOnce(Option<SocketAddr>) -> Result<Role, Ended> + Send + 'static,
    ) {
        self.gives_up();
        goes_on_alone(&mut game.world);

        let reaches = self.reaches;
        let before = self.given_up.take();
        let (scene, folders) = (scene.to_owned(), folders.clone());

        let bound = read_apart(move || {
            drop(before.map(JoinHandle::join));

            let rendezvous = reaches
                .rendezvous
                .or_else(|| rendezvous_of_this_person(&folders));
            let at = Where {
                scene: &scene,
                folders: &folders,
            };

            bound_as(role(rendezvous)?, reaches, at).map_err(|error| {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "the game is not played with others"
                );

                why_it_was_not_bound(&error)
            })
        });

        match bound {
            Ok(net) => self.trying = Some(Trying::Binds { net, waits }),
            Err(ended) => WithOthers::has_ended(&mut game.world, ended),
        }
    }

    pub fn follows(
        &mut self,
        game: &mut Game,
        at: Where<'_>,
        makes: &Makes,
        passed: Duration,
    ) -> Option<Met> {
        self.gives_up_on_a_code(game);

        if game.world.get_resource::<Net>().is_some_and(Net::is_alone) {
            game.world.remove_resource::<Net>();
        }

        let met = self
            .sets_out_after_the_host(game, at, makes)
            .and_then(|()| self.goes_on_trying(game, at, makes, passed));

        match met {
            Ok(met) => met,

            Err(ended) => {
                self.gives_up();

                if game
                    .world
                    .get_resource::<Net>()
                    .is_some_and(|net| net.told_to_go().is_some())
                {
                    leaves_the_game(&mut game.world, ended);
                } else {
                    WithOthers::has_ended(&mut game.world, ended);
                }

                None
            }
        }
    }

    fn sets_out_after_the_host(
        &mut self,
        game: &mut Game,
        at: Where<'_>,
        makes: &Makes,
    ) -> Result<(), Ended> {
        let Some(mut net) = game.world.get_resource_mut::<Net>() else {
            self.has_followed_to = None;

            return Ok(());
        };

        net.hears_where_the_host_went_since();

        let Some(goes) = net.told_to_go() else {
            self.has_followed_to = None;

            return Ok(());
        };
        let is_on_the_way = self.has_followed_to == Some(goes.stay);

        if !is_on_the_way {
            let stay = goes.stay;
            let scene = looked_for(goes.scene.clone(), at, makes)?;

            self.has_followed_to = Some(stay);
            self.trying = Some(Trying::Follows { stay, scene });
        }

        Ok(())
    }

    fn gives_up_on_a_code(&mut self, game: &mut Game) {
        if !self.waits_for_a_code {
            return;
        }

        let net = game.world.get_resource::<Net>();

        if net.is_some_and(Net::waits_for_its_code) {
            return;
        }

        let has_none = net.is_some_and(|net| net.hosts() && net.code().is_none());

        self.waits_for_a_code = false;

        if has_none {
            goes_on_alone(&mut game.world);
            WithOthers::has_ended(&mut game.world, Ended::RendezvousSilent);
        }
    }

    fn goes_on_trying(
        &mut self,
        game: &mut Game,
        at: Where<'_>,
        makes: &Makes,
        passed: Duration,
    ) -> Result<Option<Met>, Ended> {
        let left = match self.trying.take() {
            None => None,

            Some(Trying::Binds { net, waits }) if net.is_finished() => {
                let net = has_read(net)?;

                if net.joins() {
                    Some(Trying::Knocks(Box::new(net)))
                } else {
                    self.waits_for_a_code = waits;
                    game.world.insert_resource(net);
                    WithOthers::tries_no_more(&mut game.world);

                    None
                }
            }

            Some(Trying::Knocks(mut net)) => match net.knocks(&mut game.world, passed)? {
                Some(named) => {
                    let scene = looked_for(named, at, makes)?;

                    Some(Trying::Finds { net, scene })
                }

                None => Some(Trying::Knocks(net)),
            },

            Some(Trying::Finds { mut net, scene }) => {
                net.knocks(&mut game.world, passed)?;

                if scene.is_finished() {
                    let scene = has_read(scene)?;

                    WithOthers::tries_no_more(&mut game.world);

                    return Ok(Some(Met {
                        scene,
                        net,
                        follows: false,
                    }));
                }

                Some(Trying::Finds { net, scene })
            }

            Some(Trying::Follows { stay, scene }) if scene.is_finished() => {
                let scene = has_read(scene)?;
                let follows = game
                    .world
                    .get_resource::<Net>()
                    .filter(|net| net.told_to_go().is_some_and(|goes| goes.stay == stay))
                    .and_then(Net::follows_the_host);

                return Ok(follows.map(|net| Met {
                    scene,
                    net: Box::new(net),
                    follows: true,
                }));
            }

            waits => waits,
        };

        self.trying = left;

        Ok(None)
    }

    pub fn keeps_up(&mut self, net: &Net) {
        self.kept_up = net.is_to_be_kept_up().then(|| net.line());
    }

    pub fn while_a_scene_opens(&self, passed: Duration) {
        if let Some(line) = &self.kept_up {
            line.is_kept_up(passed);
        }
    }

    pub fn has_opened(&mut self) {
        self.kept_up = None;
    }
}

impl Net {
    fn is_to_be_kept_up(&self) -> bool {
        match &self.side {
            Side::Hosts { .. } => true,
            Side::Joins(joined) => joined.is_answered,
            Side::Seeking | Side::Alone => false,
        }
    }

    fn knocks(&mut self, world: &mut World, passed: Duration) -> Result<Option<String>, Ended> {
        let greeting = Greeting::of_the_game_in(world);
        let mut named = None;

        if self.line.has_room() {
            self.line.passes(passed);

            for event in self.line.turns() {
                named = self.is_answered_by(event, &greeting, world)?.or(named);
            }
        }

        let is_told_the_scene =
            matches!(&self.side, Side::Joins(joined) if joined.is_told_the_scene);

        if !is_told_the_scene && (!self.line.has_room() || self.line.passed() > A_TRY_LASTS) {
            return Err(Ended::NoAnswer);
        }

        Ok(named)
    }

    fn is_answered_by(
        &mut self,
        event: Event,
        greeting: &Greeting,
        world: &mut World,
    ) -> Result<Option<String>, Ended> {
        let from = match &event {
            Event::Met { peer, .. } | Event::Heard { peer, .. } | Event::Left { peer, .. } => *peer,
        };

        if self.lobby.is_some_and(|lobby| lobby.peer == from) {
            return self.rendezvous_heard_of(event).map_or(Ok(None), Err);
        }

        let Side::Joins(joined) = &mut self.side else {
            return Ok(None);
        };

        if joined.server != from {
            return Ok(None);
        }

        match &event {
            Event::Met { .. } => {
                joined.is_met = true;
                self.sends(from, Channel::Reliable, GREETING, &greeting.written());

                return Ok(None);
            }

            Event::Left { why, .. } => return Err(Ended::by(*why, joined.is_answered)),

            Event::Heard {
                channel: Channel::Reliable,
                bytes,
                ..
            } => match said(bytes) {
                Some((GREETING, theirs)) if !joined.is_answered => {
                    if let Some(unlike) = greeting.unlike(theirs) {
                        tracing::warn!(%unlike, "who was called plays another game and is not joined");
                        WithOthers::differ_in(world, &unlike);

                        return Err(unlike.into());
                    }

                    joined.is_answered = true;
                }

                Some((FILES, theirs)) if joined.is_answered && !joined.is_told_the_scene => {
                    let scene = files_read(theirs)
                        .ok()
                        .and_then(|files| the_scene_of(&files).cloned());

                    joined.is_told_the_scene = scene.is_some();
                    self.line.awaits(event);

                    return Ok(scene);
                }

                _ if !joined.is_answered => return Ok(None),
                _ => {}
            },

            Event::Heard { .. } => return Ok(None),
        }

        self.line.awaits(event);

        Ok(None)
    }
}
