use std::{
    env, fs,
    io::{BufRead, BufReader},
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::{ChildStdout, Command, Stdio},
    sync::mpsc::{Receiver, channel},
    thread::{self, sleep},
    time::{Duration, Instant},
};

use laurus_fuzz::Scratch;
use serde_json::Value;
use watched::Watched;

#[path = "../../laurus-wayland/tests/watched.rs"]
mod watched;

const HOSTING: &str = "LAURUS_HOSTED_READER";
const SKIPPED: &str = "skip";
const PLAYS: &str = "PLAYS_TO_A_READER";
const WITHIN: Duration = Duration::from_secs(20);
const LOOKED_AGAIN_AFTER: Duration = Duration::from_millis(50);
const WHERE_HELPERS_LIE: [&str; 3] = ["/usr/lib", "/usr/libexec", "/usr/lib/at-spi2-core"];

const BUS: [&str; 2] = ["org.a11y.Bus", "/org/a11y/bus"];
const REGISTRY: [&str; 2] = ["org.a11y.atspi.Registry", "/org/a11y/atspi/accessible/root"];
const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";

const POLICY: &str = "<policy context=\"default\">
<allow send_destination=\"*\" eavesdrop=\"true\"/>
<allow receive_type=\"method_call\"/>
<allow receive_type=\"method_return\"/>
<allow receive_type=\"error\"/>
<allow receive_type=\"signal\"/>
<allow own=\"*\"/>
</policy>";

pub struct Person {
    running: Vec<Watched>,
    pub scratch: Scratch,
    of_readers: Option<String>,
}

pub struct Game {
    _running: Watched,
    says: Receiver<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    whose: String,
    at: String,
    pub name: String,
    pub role: u64,
}

pub fn is_the_game_itself() -> bool {
    env::var(PLAYS).is_ok()
}

fn comes_to<T>(mut found: impl FnMut() -> Option<T>) -> Option<T> {
    let began = Instant::now();

    while began.elapsed() < WITHIN {
        if let Some(found) = found() {
            return Some(found);
        }

        sleep(LOOKED_AGAIN_AFTER);
    }

    None
}

fn helper(name: &str) -> PathBuf {
    WHERE_HELPERS_LIE
        .iter()
        .map(|folder| Path::new(folder).join(name))
        .find(|path| path.exists())
        .unwrap_or_else(|| panic!("no {name}; {HOSTING}={SKIPPED} passes over what needs it"))
}

fn lines_of(child: &mut Watched) -> Receiver<String> {
    let (says, said) = channel();
    let output: ChildStdout = child.watcher.stdout.take().expect("what it says");

    thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            if says.send(line).is_err() {
                return;
            }
        }
    });

    said
}

impl Person {
    pub fn at_a_machine_of_their_own() -> Option<Self> {
        if env::var(HOSTING).as_deref() == Ok(SKIPPED) {
            return None;
        }

        let scratch = Scratch::named("laurus-reader");
        let folder = |name: &str| {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(scratch.path(name))
                .expect("a scratch folder");
        };

        folder("run");
        folder("config");

        let configuration = scratch.path("bus.conf");

        fs::write(
            &configuration,
            format!(
                "<busconfig><type>session</type><listen>unix:path={}</listen>\
                 <auth>EXTERNAL</auth>{POLICY}</busconfig>",
                scratch.path("run/bus").display()
            ),
        )
        .expect("a configuration");

        let mut person = Self {
            running: Vec::new(),
            scratch,
            of_readers: None,
        };

        person.runs(
            Path::new("dbus-daemon"),
            &[
                "--nofork",
                &format!("--config-file={}", configuration.display()),
            ],
        );

        assert!(
            comes_to(|| person.scratch.path("run/bus").exists().then_some(())).is_some(),
            "no bus could be hosted; {HOSTING}={SKIPPED} passes over the tests that need one"
        );

        person.runs(&helper("at-spi-bus-launcher"), &[]);
        person.of_readers = comes_to(|| person.asks_where_readers_meet());
        person.runs(&helper("at-spi2-registryd"), &[]);

        assert!(comes_to(|| person.children_of(&REGISTRY.map(str::to_owned))).is_some());

        Some(person)
    }

    fn command(&self, program: &Path) -> Command {
        self.at_their_machine(Command::new(program))
    }

    fn at_their_machine(&self, mut command: Command) -> Command {
        command
            .env("DBUS_SESSION_BUS_ADDRESS", self.of_the_session())
            .env("XDG_RUNTIME_DIR", self.scratch.path("run"))
            .env("XDG_CONFIG_HOME", self.scratch.path("config"))
            .env("GSETTINGS_BACKEND", "memory")
            .env_remove("AT_SPI_BUS_ADDRESS")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .stdin(Stdio::null())
            .stderr(Stdio::null());
        command
    }

    fn runs(&mut self, program: &Path, args: &[&str]) {
        let swept = [self.scratch.folder().to_path_buf()];
        let mut command = self.at_their_machine(watched::command(program, &swept));

        command.args(args).stdout(Stdio::null());

        let (child, _) = watched::spawned(&mut command)
            .unwrap_or_else(|error| panic!("{}: {error}", program.display()));

        self.running.push(child);
    }

    fn of_the_session(&self) -> String {
        format!("unix:path={}", self.scratch.path("run/bus").display())
    }

    fn busctl(&self, bus: &str, args: &[&str]) -> Option<Value> {
        let output = self
            .command(Path::new("busctl"))
            .args(["--json=short", &format!("--address={bus}"), "--"])
            .args(args)
            .output()
            .expect("busctl runs");

        if !output.status.success() {
            return None;
        }

        let mut said: Value = serde_json::from_slice(&output.stdout).unwrap_or_default();

        Some(said["data"].take())
    }

    fn among_readers(&self, args: &[&str]) -> Option<Value> {
        self.busctl(self.of_readers.as_ref()?, args)
    }

    fn asks_where_readers_meet(&self) -> Option<String> {
        let [name, path] = BUS;

        let said = self.busctl(
            &self.of_the_session(),
            &["call", name, path, "org.a11y.Bus", "GetAddress"],
        )?;

        said[0].as_str().map(str::to_owned)
    }

    pub fn turns_a_reader(&self, on: bool) {
        let [name, path] = BUS;

        self.busctl(
            &self.of_the_session(),
            &[
                "set-property",
                name,
                path,
                "org.a11y.Status",
                "IsEnabled",
                "b",
                if on { "true" } else { "false" },
            ],
        )
        .expect("a reader is turned on or off");
    }

    fn children_of(&self, [whose, at]: &[String; 2]) -> Option<Vec<[String; 2]>> {
        let said = self.among_readers(&["call", whose, at, ACCESSIBLE, "GetChildren"])?;

        said[0]
            .as_array()?
            .iter()
            .map(|child| Some([child[0].as_str()?.to_owned(), child[1].as_str()?.to_owned()]))
            .collect()
    }

    fn told_at(&self, [whose, at]: &[String; 2]) -> Option<Told> {
        let name = self.among_readers(&["get-property", whose, at, ACCESSIBLE, "Name"])?;
        let role = self.among_readers(&["call", whose, at, ACCESSIBLE, "GetRole"])?;

        Some(Told {
            whose: whose.clone(),
            at: at.clone(),
            name: name.as_str()?.to_owned(),
            role: role[0].as_u64()?,
        })
    }

    pub fn is_told(&self) -> Vec<Told> {
        let mut told = Vec::new();
        let mut ahead = vec![REGISTRY.map(str::to_owned)];

        while let Some(place) = ahead.pop() {
            let mut below = self.children_of(&place).unwrap_or_default();

            below.reverse();
            ahead.extend(below);
            told.extend(self.told_at(&place));
        }

        told
    }

    pub fn hears_of(&self, name: &str) -> Told {
        comes_to(|| self.is_told().into_iter().find(|told| told.name == name))
            .unwrap_or_else(|| panic!("{name} is not told, but {:?}", self.is_told()))
    }

    pub fn chooses(&self, told: &Told) {
        self.among_readers(&[
            "call",
            &told.whose,
            &told.at,
            "org.a11y.atspi.Action",
            "DoAction",
            "i",
            "0",
        ])
        .expect("it is done");
    }

    pub fn stands_on(&self, told: &Told) {
        self.among_readers(&[
            "call",
            &told.whose,
            &told.at,
            "org.a11y.atspi.Component",
            "GrabFocus",
        ])
        .expect("it is stood on");
    }

    pub fn sets(&self, told: &Told, to: f64) {
        self.among_readers(&[
            "set-property",
            &told.whose,
            &told.at,
            "org.a11y.atspi.Value",
            "CurrentValue",
            "d",
            &to.to_string(),
        ])
        .expect("it is set");
    }

    pub fn is_set_to(&self, told: &Told) -> Option<f64> {
        self.among_readers(&[
            "get-property",
            &told.whose,
            &told.at,
            "org.a11y.atspi.Value",
            "CurrentValue",
        ])?
        .as_f64()
    }

    pub fn reads_the_text_of(&self, told: &Told) -> Option<String> {
        self.asks_of_the_text(told, "GetText", ["ii", "0", "-1"])
    }

    pub fn asks_of_the_text(&self, told: &Told, what: &str, with: [&str; 3]) -> Option<String> {
        let call = ["call", &told.whose, &told.at, "org.a11y.atspi.Text", what];
        let said = self.among_readers(&[&call[..], &with[..]].concat())?;

        said[0].as_str().map(str::to_owned)
    }

    pub fn listens(&mut self) -> Receiver<String> {
        let bus = self.of_readers.clone().expect("a bus of readers");
        let mut command = self.at_their_machine(watched::command("busctl", &[]));

        command
            .args(["--json=short", &format!("--address={bus}"), "monitor"])
            .stdout(Stdio::piped());

        let (mut child, _) = watched::spawned(&mut command).expect("busctl listens");

        let heard = lines_of(&mut child);

        self.running.push(child);

        comes_to(|| {
            self.is_told();

            heard.try_recv().ok()
        })
        .expect("busctl listens to what is asked");

        heard
    }

    pub fn starts(&self, test: &str) -> Game {
        let program = env::current_exe().expect("this program");
        let mut command = self.at_their_machine(watched::command(program, &[]));

        command
            .args([test, "--exact", "--nocapture"])
            .env(PLAYS, "1")
            .stdout(Stdio::piped());

        let (mut running, _) = watched::spawned(&mut command).expect("a game starts");

        let says = lines_of(&mut running);

        Game {
            _running: running,
            says,
        }
    }
}

pub fn comes_through(said: &Receiver<String>, what: &[&str]) -> bool {
    comes_to(|| {
        said.try_iter()
            .any(|line| what.iter().all(|word| line.contains(word)))
            .then_some(())
    })
    .is_some()
}

impl Game {
    pub fn says(&self, what: &str) {
        assert!(comes_through(&self.says, &[what]), "{what} is never said");
    }
}

impl Drop for Person {
    fn drop(&mut self) {
        while self.running.pop().is_some() {}
    }
}
