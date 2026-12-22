use std::{
    net::SocketAddr,
    path::Path,
    thread::sleep,
    time::{Duration, Instant},
};

use laurus_net::{Key, PublicKey, Rendezvous};

use crate::{
    crashes::{self, Crashes, Lookout},
    cutscenes::AtTheScreen,
    error::{Error, Result},
    game::Game,
    net::{Net, Role},
    preferences::Preferences,
    regions::{Regions, with_the_regions},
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

pub struct Server {
    scenario: Scenario,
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

        game.world.insert_resource(net);
        game.world.insert_resource(AtTheScreen { is_nobody: true });
        game.keeps_the_record_of_this_person(scene, folders);

        Ok(Self {
            scenario: Scenario::open(scene, folders, game)?,
            address,
            key: public,
            next: Instant::now(),
            _looked_out_for: looked_out_for,
        })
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
