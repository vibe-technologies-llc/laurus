use std::{
    fs,
    net::UdpSocket,
    path::{Path, PathBuf},
    thread::sleep,
    time::Duration,
};

use laurus_scene::{Id, Known, Name};
use laurus_script::{Faults, Said, Scripts, Telling, Told};

use super::{A_FRAME, Scratch, meeting_in, place_of};
use crate::{
    ahead::{GoesAlong, Meant, could_not_open},
    course::{Kept, Makes, Wish, Wished},
    error::Error,
    game::Game,
    net::{
        Meets, Net, Opens, Reaches,
        files::{FilesPlayed, Holds},
        meets::{Met, Where},
        talk::talk_goes_on_while_the_game_stands,
        with_others::WithOthers,
    },
    record::Record,
    rehearsal::tape::Deck,
    scenario::Scenario,
    serving::MeetingPlace,
    stage::Folders,
};

const MOST_FRAMES: usize = 2000;
const FRAMES_OF_A_WHILE: usize = 60;
pub(super) const MENU: &str = r#"
laurus = "scene"
version = 1

[entities.menu]
script.file = "talks.rhai"
"#;
pub(super) const TOWN: &str = r#"
laurus = "scene"
version = 1

[entities.door]
place.at = [1.0, 0.0, 0.0]

[entities.menu]
script.file = "talks.rhai"
"#;
const TALKS: &str = r#"
let words = "";

fn begins() {
    asks_for_players(4);
    keep("begun", if kept("begun") == () { 1 } else { kept("begun") + 1 });
}

fn told(what, with_it) {
    switch what {
        "host" => host(with_it),
        "code" => host_by_code(),
        "join" => join(with_it),
        "alone" => go_on_alone(),
        "go" => go_to(with_it),
        "over" => start_over(),
        "hush" => mute_voice(with_it, true),
        "record" => record("best", with_it),
        "opens" => { let door = find("door"); door.place.at = vec(with_it, 0.0, 0.0); }
        "all" => send(with_it),
        "one" => { let is_there = send("psst", with_it); words += if is_there { "+" } else { "-" }; }
        _ => print(what),
    }
}

fn joins(player) {
    keep("seated", (if kept("seated") == () { "" } else { kept("seated") }) + player);
}

fn each_frame(seconds) {
    for word in heard() { words += `${word.player}:${word.says} `; }

    me.name = `${network()}|${network_ended()}|${words}`;
}
"#;

pub(super) struct Machine {
    pub scratch: Scratch,
    pub scenario: Scenario,
    pub scene: PathBuf,
    makes: Makes,
    meets: Meets,
    pub opening_takes: usize,
    pub fails_to_open: bool,
    pub on_the_way: Option<(usize, Met)>,
}

pub(super) fn free_port() -> u16 {
    let socket = UdpSocket::bind(("127.0.0.1", 0)).expect("a socket");

    socket.local_addr().expect("an address").port()
}

fn opened(scene: &Path, folders: &Folders, mut game: Game) -> Scenario {
    WithOthers::may_be_played(&mut game.world);
    game.keeps_the_record_of_this_person(scene, folders);
    game.world
        .resource_mut::<Scripts>()
        .read("talks.rhai", TALKS)
        .expect("a script");

    Scenario::open(scene, folders, game).expect("a scene")
}

impl Machine {
    pub(super) fn at(named: &str) -> Self {
        Self::reaching(named, Reaches::default())
    }

    pub(super) fn reaching(named: &str, reaches: Reaches) -> Self {
        let scratch = Scratch::new(named);
        let game = scratch.0.join("game");

        fs::create_dir_all(&game).expect("a folder");

        for (file, text) in [
            ("menu.toml", MENU),
            ("town.toml", TOWN),
            ("talks.rhai", TALKS),
        ] {
            fs::write(game.join(file), text).expect("a file");
        }

        let scene = game.join("menu.toml");
        let scenario = opened(&scene, &scratch.folders(), Game::default());
        let mut meets = Meets::default();

        meets.reaching(reaches);

        Self {
            scratch,
            scenario,
            scene,
            makes: Makes::from(|| Ok(Game::default())),
            meets,
            opening_takes: 0,
            fails_to_open: false,
            on_the_way: None,
        }
    }

    fn goes_to(&mut self, scene: PathBuf, net: Option<Net>) {
        let before = &self.scenario.game;
        let mut game = self.makes.another_after(before).expect("a game");

        game.has_what_was_kept_in(before);

        if let Some(net) = net {
            game.world.insert_resource(net);
        }

        self.scenario = opened(&scene, &self.scratch.folders(), game);
        self.scene = scene;
    }

    fn goes_along(&mut self, scene: PathBuf, along: GoesAlong) {
        let mut game = self.makes.another().expect("a game");

        along.goes_into(&mut game);

        self.scenario = opened(&scene, &self.scratch.folders(), game);
        self.scene = scene;
    }

    fn goes_elsewhere(&mut self, scene: PathBuf, wish: Wish) {
        let along = GoesAlong::out_of(&self.scenario.game).expect("what goes along");

        if std::mem::take(&mut self.fails_to_open) {
            drop(along);
            could_not_open(
                &mut self.scenario.game.world,
                &Meant::Wished(wish),
                &Error::NoRoomToMakeReady,
            );
        } else {
            self.goes_along(scene, along);
        }
    }

    pub(super) fn goes_after_the_host(&mut self, met: Met) {
        if met.net.is_overtaken_in(&self.scenario.game.world) {
            return;
        }

        if std::mem::take(&mut self.fails_to_open) {
            could_not_open(
                &mut self.scenario.game.world,
                &Meant::Following,
                &Error::NoRoomToMakeReady,
            );

            return;
        }

        let along = GoesAlong::after_the_host(&self.scenario.game, *met.net);

        self.goes_along(met.scene, along);
    }

    pub(super) fn finishes_opening(&mut self) {
        self.opening_takes = 0;
        self.on_the_way = self.on_the_way.take().map(|(_, met)| (0, met));
    }

    pub(super) fn is_told_to_go(&self) -> bool {
        let net = self.scenario.game.world.get_resource::<Net>();

        net.is_some_and(|net| net.told_to_go().is_some())
    }

    pub(super) fn frame(&mut self) {
        if self.is_told_to_go() {
            talk_goes_on_while_the_game_stands(&mut self.scenario.game.world, A_FRAME);
        } else {
            self.scenario.advance(A_FRAME, &[]);
        }

        let faults = &self.scenario.game.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{faults:?}");

        let folders = self.scratch.folders();
        let scene = self.scene.clone();

        let at = Where {
            scene: &scene,
            folders: &folders,
        };
        let wishes = std::mem::take(&mut self.scenario.game.world.resource_mut::<Wished>().0);

        for wish in wishes {
            let game = &mut self.scenario.game;

            match wish {
                Wish::Host(opens) => self.meets.hosts(game, opens, at),
                Wish::Join(whom) => self.meets.joins(game, whom, at),
                Wish::GoOnAlone => self.meets.goes_on_alone(game),

                Wish::GoTo { scene: ref to } => {
                    self.goes_elsewhere(scene.with_file_name(to), wish.clone());
                }

                Wish::StartOver => self.goes_elsewhere(scene.clone(), wish),

                wish => panic!("{wish:?} is not asked for"),
            }
        }

        let met = self
            .meets
            .follows(&mut self.scenario.game, at, &self.makes, A_FRAME);

        match met {
            Some(met) if met.follows => self.on_the_way = Some((self.opening_takes, met)),
            Some(Met { scene, net, .. }) => self.goes_to(scene, Some(*net)),
            None => {}
        }

        match self.on_the_way.take() {
            Some((0, met)) => self.goes_after_the_host(met),
            Some((left, met)) => self.on_the_way = Some((left - 1, met)),
            None => {}
        }
    }

    pub(super) fn is_told(&mut self, what: &str, with_it: Said) {
        let world = &mut self.scenario.game.world;
        let to = world
            .resource::<Known>()
            .entity(&Id::new("menu").expect("an id"))
            .expect("the menu");

        world.resource_mut::<Told>().0.push(Telling {
            to,
            what: what.to_owned(),
            with_it,
        });
    }

    pub(super) fn says(&self) -> String {
        let world = &self.scenario.game.world;
        let menu = world
            .resource::<Known>()
            .entity(&Id::new("menu").expect("an id"));

        menu.and_then(|menu| world.get::<Name>(menu))
            .map(|name| name.0.clone())
            .unwrap_or_default()
    }

    pub(super) fn stands(&self, how: &str) -> bool {
        self.says().starts_with(how)
    }

    pub(super) fn plays(&self, file: &str) -> bool {
        self.scene.ends_with(file)
    }

    pub(super) fn sees_the_door_at(&mut self, across: f64) -> bool {
        place_of(&mut self.scenario.game, "door") == Some([across, 0.0, 0.0])
    }

    pub(super) fn hosts_the_town_at(&mut self, port: u16) {
        self.is_told("go", Said::Text("town.toml".to_owned()));
        self.frame();
        self.is_told("host", Said::Count(port.into()));
    }

    pub(super) fn joins(&mut self, whom: &str) {
        self.is_told("join", Said::Text(whom.to_owned()));
    }
}

pub(super) fn until(
    all: &mut [&mut Machine],
    mut holds: impl FnMut(&mut [&mut Machine]) -> bool,
) -> bool {
    for _ in 0..MOST_FRAMES {
        for machine in all.iter_mut() {
            machine.frame();
        }

        sleep(Duration::from_millis(1));

        if holds(all) {
            return true;
        }
    }

    false
}

pub(super) fn a_while(all: &mut [&mut Machine]) {
    let mut frames = 0;

    until(all, |_| {
        frames += 1;
        frames == FRAMES_OF_A_WHILE
    });
}

pub(super) fn play_together(host: &mut Machine, guest: &mut Machine, port: u16) {
    host.hosts_the_town_at(port);

    assert!(until(&mut [host], |all| all[0]
        .scenario
        .game
        .world
        .contains_resource::<Net>()));

    guest.joins(&format!("127.0.0.1:{port}"));

    let joined = until(&mut [host, guest], |all| {
        all[1].stands("joined|") && all[1].sees_the_door_at(1.0)
    });

    assert!(joined, "{} and {}", host.says(), guest.says());
}

#[test]
fn a_script_hosts_the_game_it_is_in_and_one_in_a_menu_joins_it_in_the_scene_the_host_plays() {
    let [mut host, mut guest] = ["meets-host", "meets-guest"].map(Machine::at);

    play_together(&mut host, &mut guest, free_port());

    assert!(host.stands("hosting|"));
    assert!(guest.plays("town.toml"));
    assert_eq!(
        guest.scenario.game.world.resource::<Kept>().0["begun"],
        Said::Count(2)
    );

    host.is_told("opens", Said::Number(4.0));

    assert!(until(&mut [&mut host, &mut guest], |all| all[1]
        .sees_the_door_at(4.0)));
}

#[test]
fn while_the_scene_of_the_host_opens_the_line_is_kept_up_and_nothing_told_is_missed() {
    let [mut host, mut guest] = ["meets-slow-host", "meets-slow-guest"].map(Machine::at);
    let port = free_port();

    host.hosts_the_town_at(port);
    a_while(&mut [&mut host]);
    guest.joins(&format!("127.0.0.1:{port}"));

    let folders = guest.scratch.folders();
    let scene = guest.scene.clone();
    let mut met = None;

    guest.scenario.advance(A_FRAME, &[]);

    let wish = guest.scenario.game.world.resource_mut::<Wished>().0.pop();
    let Some(Wish::Join(whom)) = wish else {
        panic!("{wish:?} is no wish to join");
    };
    let at = Where {
        scene: &scene,
        folders: &folders,
    };

    guest.meets.joins(&mut guest.scenario.game, whom, at);

    for _ in 0..MOST_FRAMES {
        host.frame();
        sleep(Duration::from_millis(1));
        met = guest
            .meets
            .follows(&mut guest.scenario.game, at, &guest.makes, A_FRAME);

        if met.is_some() {
            break;
        }
    }

    let Met { scene, net, .. } = met.expect("the host answers");

    guest.meets.keeps_up(&net);
    host.is_told("opens", Said::Number(7.0));

    for _ in 0..900 {
        host.frame();
        guest.meets.while_a_scene_opens(A_FRAME);
    }

    assert_eq!(host.scenario.game.world.resource::<Net>().peers().len(), 1);

    guest.goes_to(scene, Some(*net));
    guest.meets.has_opened();

    assert!(until(&mut [&mut host, &mut guest], |all| all[1]
        .stands("joined|")
        && all[1].sees_the_door_at(7.0)));
}

#[test]
fn a_script_hosts_by_a_code_the_rendezvous_gives_and_another_joins_by_it() {
    let scratch = Scratch::new("meets-place");
    let (mut place, rendezvous) = meeting_in(&scratch);
    let reaches = Reaches {
        rendezvous: Some(rendezvous),
        conditions: None,
    };
    let [mut host, mut guest] =
        ["meets-coded", "meets-by-code"].map(|named| Machine::reaching(named, reaches));

    host.is_told("go", Said::Text("town.toml".to_owned()));
    host.frame();
    host.is_told("code", Said::Nothing);

    let is_coded = until(&mut [&mut host], |all| {
        place.turns().expect("a turn");
        code_of(all[0]).is_some()
    });

    assert!(is_coded, "{}", host.says());

    let code = code_of(&host).expect("a code");

    guest.joins(&code.to_lowercase());

    let joined = until(&mut [&mut host, &mut guest], |all| {
        place.turns().expect("a turn");
        all[1].stands("joined|") && all[1].sees_the_door_at(1.0)
    });

    assert!(joined, "{}", guest.says());

    is_not_known_by_another_code(&mut place, &mut guest);
}

fn code_of(machine: &Machine) -> Option<String> {
    let net = machine.scenario.game.world.get_resource::<Net>()?;

    net.code().map(|code| code.to_string())
}

fn is_not_known_by_another_code(place: &mut MeetingPlace, guest: &mut Machine) {
    guest.joins("222222");

    let is_refused = until(&mut [guest], |all| {
        place.turns().expect("a turn");
        all[0].stands("alone|no-such-code|")
    });

    assert!(is_refused, "{}", guest.says());
}

#[test]
fn without_a_rendezvous_a_code_neither_hosts_nor_joins_and_a_silent_one_is_told_apart() {
    let mut nobody = Machine::at("meets-no-rendezvous");
    let nowhere = UdpSocket::bind(("127.0.0.1", 0)).expect("a socket");
    let mut unheard = Machine::reaching(
        "meets-silent",
        Reaches {
            rendezvous: Some(nowhere.local_addr().expect("an address")),
            conditions: None,
        },
    );

    nobody.is_told("code", Said::Nothing);

    assert!(until(&mut [&mut nobody], |all| all[0]
        .stands("alone|no-rendezvous|")));

    nobody.joins("K7QM2X");
    nobody.frame();

    assert!(!nobody.stands("alone|no-rendezvous|"));
    assert!(until(&mut [&mut nobody], |all| all[0]
        .stands("alone|no-rendezvous|")));

    unheard.is_told("code", Said::Nothing);

    assert!(until(&mut [&mut unheard], |all| all[0]
        .stands("alone|rendezvous-silent|")));
}

#[test]
fn joining_nobody_ends_in_time_and_the_menu_goes_on_meanwhile_and_after() {
    let nobody = UdpSocket::bind(("127.0.0.1", 0)).expect("a socket");
    let at = nobody.local_addr().expect("an address");
    let mut guest = Machine::at("meets-nobody");

    guest.joins(&at.to_string());
    guest.frame();

    assert!(guest.stands("joining||"), "{}", guest.says());
    assert!(!guest.scenario.game.world.contains_resource::<Net>());
    assert!(until(&mut [&mut guest], |all| all[0].stands("alone|no-answer|")));

    assert!(guest.plays("menu.toml"));
    assert_eq!(
        guest.scenario.game.world.resource::<Kept>().0["begun"],
        Said::Count(1)
    );

    guest.joins("nowhere at all");
    guest.frame();

    assert!(guest.stands("alone|not-an-address|"));

    guest.is_told("host", Said::Count(0));
    guest.frame();

    assert!(guest.stands("alone|not-a-port|"));
}

#[test]
fn a_try_that_is_given_up_ends_and_leaves_the_menu() {
    let nobody = UdpSocket::bind(("127.0.0.1", 0)).expect("a socket");
    let at = nobody.local_addr().expect("an address");
    let mut guest = Machine::at("meets-given-up");

    guest.joins(&at.to_string());
    a_while(&mut [&mut guest]);

    assert!(guest.stands("joining||"));

    guest.is_told("alone", Said::Nothing);
    a_while(&mut [&mut guest]);

    assert!(guest.stands("alone|left|"));
}

#[test]
fn the_host_leaves_and_who_joined_hears_why_and_goes_on_alone_with_their_own_record() {
    let [mut host, mut guest] = ["meets-leaves", "meets-stays"].map(Machine::at);

    guest.is_told("record", Said::Count(5));
    host.is_told("record", Said::Count(9));
    play_together(&mut host, &mut guest, free_port());

    let best = |machine: &Machine| {
        let record = machine.scenario.game.world.resource::<Record>();

        record.of("best").cloned()
    };

    assert_eq!(best(&guest), Some(Said::Count(9)));

    host.is_told("alone", Said::Nothing);

    assert!(until(&mut [&mut host, &mut guest], |all| all[1]
        .stands("alone|host-left|")));

    a_while(&mut [&mut host, &mut guest]);

    assert!(host.stands("alone|left|"));
    assert!(guest.plays("town.toml") && guest.sees_the_door_at(1.0));
    assert_eq!(best(&guest), Some(Said::Count(5)));
    assert!(!guest.scenario.game.world.contains_resource::<Net>());

    guest.is_told("go", Said::Text("menu.toml".to_owned()));
    a_while(&mut [&mut guest]);

    assert!(guest.plays("menu.toml") && guest.stands("alone|host-left|"));
}

#[test]
fn who_joined_leaves_for_the_menu_and_the_host_plays_on() {
    let [mut host, mut guest] = ["meets-is-left", "meets-goes"].map(Machine::at);

    play_together(&mut host, &mut guest, free_port());

    guest.is_told("alone", Said::Nothing);
    guest.is_told("go", Said::Text("menu.toml".to_owned()));

    let is_left = until(&mut [&mut host, &mut guest], |all| {
        let there = all[0].scenario.game.world.resource::<Net>().peers();

        there.is_empty() && all[1].plays("menu.toml") && all[1].stands("alone|left|")
    });

    assert!(is_left, "{}", guest.says());
    assert!(host.stands("hosting|"));
}

#[test]
fn a_game_is_hosted_left_and_hosted_again_at_the_same_port_and_one_that_is_taken_is_said() {
    let [mut host, mut guest, mut other] =
        ["meets-again", "meets-again-guest", "meets-taken"].map(Machine::at);
    let port = free_port();

    play_together(&mut host, &mut guest, port);

    other.is_told("host", Said::Count(port.into()));

    assert!(until(&mut [&mut other], |all| all[0].stands("alone|port-taken|")));

    host.is_told("alone", Said::Nothing);

    assert!(until(&mut [&mut host, &mut guest], |all| all[1]
        .stands("alone|host-left|")));

    host.is_told("host", Said::Count(port.into()));
    host.frame();
    a_while(&mut [&mut host]);
    guest.joins(&format!("127.0.0.1:{port}"));

    assert!(until(&mut [&mut host, &mut guest], |all| all[1]
        .stands("joined|")
        && all[1].sees_the_door_at(1.0)));
}

#[test]
fn words_for_one_player_reach_that_one_alone_and_words_for_all_reach_everyone() {
    let [mut host, mut first, mut second] =
        ["meets-says", "meets-second", "meets-third"].map(Machine::at);
    let port = free_port();

    play_together(&mut host, &mut first, port);
    second.joins(&format!("127.0.0.1:{port}"));

    assert!(until(&mut [&mut host, &mut first, &mut second], |all| {
        all[2].stands("joined|")
    }));

    host.is_told("one", Said::Count(3));
    host.is_told("one", Said::Count(4));
    a_while(&mut [&mut host, &mut first, &mut second]);

    assert!(host.says().ends_with("|+-"), "{}", host.says());
    assert!(first.says().ends_with('|'), "{}", first.says());
    assert!(second.says().ends_with("|1:psst "), "{}", second.says());

    host.is_told("all", Said::Text("all".to_owned()));
    second.is_told("one", Said::Count(1));
    a_while(&mut [&mut host, &mut first, &mut second]);

    assert!(host.says().ends_with("|+-3:psst "), "{}", host.says());
    assert!(first.says().ends_with("|1:all "), "{}", first.says());
    assert!(
        second.says().ends_with("|1:psst +1:all "),
        "{}",
        second.says()
    );
}

#[test]
fn a_scene_a_lying_host_names_is_neither_looked_for_outside_the_project_nor_taken_unread() {
    let mut guest = Machine::at("meets-lied-to");

    let outside = guest.scratch.0.join("secret.toml");

    fs::write(&outside, TOWN).expect("a file");
    fs::create_dir_all(guest.scratch.folders().sources).expect("a folder");
    fs::write(guest.scratch.folders().sources.join("shared.toml"), TOWN).expect("a file");

    for (index, named) in [
        "../secret.toml",
        outside.to_str().expect("a path"),
        "shared.toml",
        "talks.rhai",
        "gone.toml",
        "",
    ]
    .into_iter()
    .enumerate()
    {
        let mut host = Machine::at(&format!("meets-lies-{index}"));
        let port = free_port();

        host.hosts_the_town_at(port);
        a_while(&mut [&mut host]);
        host.scenario
            .game
            .world
            .resource::<FilesPlayed>()
            .holds(named, Holds::TheScene, TOWN);
        guest.joins(&format!("127.0.0.1:{port}"));

        let is_refused = until(&mut [&mut host, &mut guest], |all| {
            all[1].stands("alone|no-such-scene|")
        });

        assert!(is_refused, "{named}: {}", guest.says());
        assert!(guest.plays("menu.toml"));

        guest.is_told("alone", Said::Nothing);
        guest.frame();
    }
}

#[test]
fn a_game_nobody_plays_in_a_window_has_no_network_and_says_so() {
    let mut machine = Machine::at("meets-nowhere");

    let folders = machine.scratch.folders();

    machine.scenario =
        Scenario::open(&machine.scene, &folders, Game::default()).expect("a scenario");

    for (what, with_it) in [
        ("host", Said::Count(free_port().into())),
        ("code", Said::Nothing),
        ("join", Said::Text("127.0.0.1:7337".to_owned())),
        ("join", Said::Text("nowhere".to_owned())),
    ] {
        machine.is_told(what, with_it);
        machine.scenario.advance(A_FRAME, &[]);

        assert!(
            machine.stands("alone|not-to-be-had|"),
            "{what}: {}",
            machine.says()
        );
    }

    assert!(!machine.scenario.game.world.contains_resource::<Net>());
}

#[test]
fn a_game_that_is_taped_is_known_to_be() {
    let mut game = Game::default();

    assert!(!game.is_being_taped());

    game.is_taped_on(&Deck::default());

    assert!(game.is_being_taped());
}

#[test]
fn a_wish_to_host_names_its_port() {
    let mut machine = Machine::at("meets-wishes");

    machine.is_told("host", Said::Count(7400));
    machine.scenario.advance(A_FRAME, &[]);

    assert_eq!(
        machine.scenario.game.world.resource::<Wished>().0,
        [Wish::Host(Opens::AtAPort(7400))]
    );
}
