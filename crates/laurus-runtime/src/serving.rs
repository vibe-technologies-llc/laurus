use std::{
    net::SocketAddr,
    path::Path,
    thread::sleep,
    time::{Duration, Instant},
};

use laurus_net::{Conditions, Key, PublicKey, Rendezvous};

use crate::{
    crashes::{self, Crashes, Lookout},
    cutscenes::AtTheScreen,
    error::{Error, Result},
    game::Game,
    mods::lays_the_mods_of,
    music::Unheard,
    net::{Net, Role},
    preferences::Preferences,
    project::{Opened, is_being_made},
    regions::{Regions, with_the_regions},
    roots::Roots,
    scenario::Scenario,
    stage::Folders,
};

const KEY_FILE: &str = "identity.key";
const A_STEP: Duration = Duration::from_micros(16_667);
const A_RENDEZVOUS_TURNS_EVERY: Duration = Duration::from_millis(2);

pub fn key_of_this_person(folders: &Folders) -> Result<Key> {
    Key::kept_at(&folders.settings.join(KEY_FILE)).map_err(|source| Error::Network { source })
}

pub fn rendezvous_of_this_person(folders: &Folders) -> Option<SocketAddr> {
    Preferences::of_this_person(&folders.settings).rendezvous()
}

pub fn network_played_over(
    role: Role,
    scene: &Path,
    said: Option<Conditions>,
    folders: &Folders,
) -> Result<Conditions> {
    let is_made = is_being_made(scene, Opened::around(scene).as_ref());

    match said {
        Some(_) if !is_made => Err(Error::NotBeingMade {
            scene: scene.to_owned(),
        }),
        Some(said) => Ok(said),

        None if is_made && role.joins() => {
            Ok(Preferences::of_this_person(&folders.settings).network())
        }

        None => Ok(Conditions::NONE),
    }
}

pub struct Server {
    scenario: Scenario,
    music: Unheard,
    address: SocketAddr,
    key: PublicKey,
    next: Instant,
    _looked_out_for: Option<Lookout>,
}

impl Server {
    pub fn open(scene: &Path, port: u16, folders: &Folders) -> Result<Self> {
        let looked_out_for = crashes::looked_out_for(Crashes::of_the_game_of(scene, folders));
        let key = key_of_this_person(folders)?;
        let public = key.public();
        let net = Net::of(Role::Hosts { port }, key)?;
        let address = net.address()?;
        let mut game = Game::default();

        let mut tries_its_mods = lays_the_mods_of(scene, folders, || Ok(game.registry().clone()))?;

        game.world.insert_resource(net);
        game.world.insert_resource(AtTheScreen { is_nobody: true });
        game.keeps_the_record_of_this_person(scene, folders);

        let roots = Roots::of(scene, Opened::around(scene).as_ref(), &folders.sources);

        let scenario = Scenario::open(scene, folders, game)?;

        tries_its_mods.went_well();

        Ok(Self {
            music: Unheard::within(folders.library.clone(), roots),
            scenario,
            address,
            key: public,
            next: Instant::now(),
            _looked_out_for: looked_out_for,
        })
    }

    pub fn over(mut self, network: Conditions) -> Self {
        if let Some(mut net) = self.scenario.game.world.get_resource_mut::<Net>() {
            net.goes_over(network);
        }

        self
    }

    pub const fn address(&self) -> SocketAddr {
        self.address
    }

    pub const fn key(&self) -> PublicKey {
        self.key
    }

    pub fn players(&self) -> usize {
        self.scenario
            .game
            .world
            .get_resource::<Net>()
            .map_or(0, |net| net.peers().len())
    }

    pub fn steps(&mut self) {
        sleep(self.next.saturating_duration_since(Instant::now()));
        self.next = self.next.max(Instant::now() - A_STEP) + A_STEP;
        self.scenario.advance(A_STEP, &[]);
        self.scenario.makes_nothing_ready();
        self.music.counts(&mut self.scenario.game.world, A_STEP);
        with_the_regions(
            &mut self.scenario.game.world,
            Regions::follow_with_no_picture,
        );
        crashes::a_frame_passed();
    }
}

pub struct MeetingPlace {
    rendezvous: Rendezvous,
}

impl MeetingPlace {
    pub fn open(port: u16, folders: &Folders) -> Result<Self> {
        let key = key_of_this_person(folders)?;

        Ok(Self {
            rendezvous: Rendezvous::bind(SocketAddr::from(([0, 0, 0, 0], port)), key)
                .map_err(|source| Error::Network { source })?,
        })
    }

    pub fn address(&self) -> Result<SocketAddr> {
        self.rendezvous
            .address()
            .map_err(|source| Error::Network { source })
    }

    pub fn key(&self) -> PublicKey {
        self.rendezvous.key().public()
    }

    pub fn turns(&mut self) -> Result<()> {
        sleep(A_RENDEZVOUS_TURNS_EVERY);
        self.rendezvous
            .turn(Instant::now())
            .map_err(|source| Error::Network { source })
    }
}
