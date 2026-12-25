use std::{
    cell::{Cell, RefCell},
    env, fs,
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
    thread::sleep,
    time::{Duration, Instant},
};

use laurus_audio::{Clip, RATE};
use serde_json::Value;
use watched::Watched;

#[path = "../../laurus-wayland/tests/watched.rs"]
mod watched;

const HOSTING: &str = "LAURUS_HOSTED_SOUND";
const SKIPPED: &str = "skip";
const REMOTE: &str = "PIPEWIRE_REMOTE";
const NO_BUS: &str = "unix:path=/nonexistent";
const STARTS_WITHIN: Duration = Duration::from_secs(20);
const LOOKED_AGAIN_AFTER: Duration = Duration::from_millis(50);
const RECORDED_WITHIN: Duration = Duration::from_secs(20);
const LISTENED_AGAIN_AFTER: Duration = Duration::from_millis(5);
const BYTES_OF_A_SAMPLE: u64 = 2;

const NO_DEVICES: &str = "wireplumber.profiles = {
    main = {
        hardware.audio = disabled
        hardware.bluetooth = disabled
        hardware.video-capture = disabled
    }
}";

const SINKS: [(&str, &str, &str); 5] = [
    ("two", "FL FR", ""),
    ("six", "FL FR FC LFE RL RR", ""),
    ("worn", "FL FR", "device.form-factor = headphone"),
    (
        "headset",
        "FL FR",
        "device.icon-name = audio-headset-bluetooth",
    ),
    (
        "spreads",
        "FL FR FC LFE RL RR",
        "device.form-factor = headset",
    ),
];

const MICROPHONE: &str = "{ factory = adapter args = { factory.name = support.null-audio-sink \
     node.name = \"microphone\" node.description = \"A microphone\" \
     media.class = \"Audio/Source/Virtual\" audio.position = [ MONO ] object.linger = true } }";

static HOSTED: AtomicUsize = AtomicUsize::new(0);

pub struct Server {
    running: Vec<Watched>,
    scratch: PathBuf,
    recordings: Cell<usize>,
    pub name: String,
}

fn sink((name, seats, says): (&str, &str, &str)) -> String {
    format!(
        "{{ factory = adapter args = {{ factory.name = support.null-audio-sink \
         node.name = \"{name}\" media.class = \"Audio/Sink\" audio.position = [ {seats} ] {says} \
         object.linger = true }} }}"
    )
}

fn configuration(name: &str) -> String {
    let modules = [
        "protocol-native args = { sockets = [ { name = \"NAME\" } ] }",
        "metadata",
        "spa-node-factory",
        "client-node",
        "access",
        "adapter",
        "link-factory",
        "session-manager",
    ]
    .map(|module| format!("{{ name = libpipewire-module-{module} }}"))
    .join("\n")
    .replace("NAME", name);

    format!(
        "context.properties = {{ core.daemon = true core.name = \"{name}\" support.dbus = false }}
         context.spa-libs = {{
             audio.convert.* = audioconvert/libspa-audioconvert
             support.* = support/libspa-support
         }}
         context.modules = [ {modules} ]
         context.objects = [ {} {MICROPHONE} ]",
        SINKS.map(sink).join(" "),
    )
}

impl Server {
    pub fn hosted() -> Option<Self> {
        if env::var(HOSTING).as_deref() == Ok(SKIPPED) {
            return None;
        }

        let name = format!(
            "laurus-test-{}-{}",
            process::id(),
            HOSTED.fetch_add(1, Ordering::Relaxed)
        );
        let scratch = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(&name);
        let manners = scratch.join("config/wireplumber/wireplumber.conf.d");

        fs::create_dir_all(&manners).expect("a scratch folder");
        fs::write(scratch.join("server.conf"), configuration(&name)).expect("a configuration");
        fs::write(manners.join("no-devices.conf"), NO_DEVICES).expect("a configuration");

        let mut server = Self {
            running: Vec::new(),
            scratch,
            recordings: Cell::new(0),
            name,
        };

        let configuration = server.scratch.join("server.conf");

        server.runs("pipewire", &["-c", &configuration.to_string_lossy()]);

        assert!(
            server.comes_to(|server| server.says("pw-cli", &["info", "0"]).is_some()),
            "no sound server could be hosted; {HOSTING}={SKIPPED} passes over the tests that need one"
        );

        server.runs("wireplumber", &[]);

        assert!(
            server.comes_to(|server| server.default_sink().is_some()),
            "the hosted sound server names no default"
        );

        Some(server)
    }

    fn command(&self, program: &str) -> Command {
        self.at_home(Command::new(program))
    }

    fn at_home(&self, mut command: Command) -> Command {
        command
            .env(REMOTE, &self.name)
            .env("XDG_CONFIG_HOME", self.scratch.join("config"))
            .env("XDG_STATE_HOME", self.scratch.join("state"))
            .env("DBUS_SESSION_BUS_ADDRESS", NO_BUS)
            .env("DBUS_SYSTEM_BUS_ADDRESS", NO_BUS)
            .stdin(Stdio::null())
            .stderr(Stdio::null());
        command
    }

    fn runs(&mut self, program: &str, args: &[&str]) {
        let mut swept = runtime_paths_of(&self.name);

        swept.push(self.scratch.clone());

        let mut command = self.at_home(watched::command(program, &swept));

        command.args(args).stdout(Stdio::null());

        let (child, _) =
            watched::spawned(&mut command).unwrap_or_else(|error| panic!("{program}: {error}"));

        self.running.push(child);
    }

    fn says(&self, program: &str, args: &[&str]) -> Option<String> {
        let output = self.command(program).args(args).output().ok()?;

        (output.status.success() && !output.stdout.is_empty())
            .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    }

    pub fn default_sink(&self) -> Option<String> {
        let said = self.says("pw-metadata", &["-n", "default", "0", "default.audio.sink"])?;

        SINKS
            .into_iter()
            .map(|(name, ..)| name)
            .find(|name| said.contains(&format!("\"{name}\"")))
            .map(str::to_owned)
    }

    pub fn default_sink_once_it_answers(&self) -> Option<String> {
        let answer = RefCell::new(None);

        self.comes_to(|server| {
            *answer.borrow_mut() = server.default_sink();

            answer.borrow().is_some()
        });

        answer.into_inner()
    }

    pub fn plays_on(&self, sink: &str) {
        self.says(
            "pw-metadata",
            &[
                "-n",
                "default",
                "0",
                "default.configured.audio.sink",
                &format!("{{\"name\":\"{sink}\"}}"),
                "Spa:String:JSON",
            ],
        );

        assert!(
            self.comes_to(|server| server.default_sink().as_deref() == Some(sink)),
            "{sink} is not made the default"
        );
    }

    pub fn moves(&self, stream: &str, sink: &str) {
        let node = self.said_of(stream, "object.id");
        let sink = self.said_of(sink, "object.serial");

        self.says(
            "pw-metadata",
            &["-n", "default", &node, "target.object", &sink, "Spa:Id"],
        );
    }

    pub fn goes_on(&self, from: &str, to: &str) {
        for seat in ["FL", "FR"] {
            let linked = self
                .command("pw-link")
                .args([
                    format!("{from}:monitor_{seat}"),
                    format!("{to}:playback_{seat}"),
                ])
                .status()
                .is_ok_and(|status| status.success());

            assert!(linked, "{from} does not go on to {to}");
        }
    }

    pub fn speaks_into_the_microphone(&self, sink: &str) {
        let linked = self
            .command("pw-link")
            .args([
                format!("{sink}:monitor_FL"),
                "microphone:input_MONO".to_owned(),
            ])
            .status()
            .is_ok_and(|status| status.success());

        assert!(linked, "{sink} does not go on to the microphone");
    }

    pub fn unplugs_the_microphone(&self) {
        let node = self.said_of("microphone", "object.id");

        self.command("pw-cli")
            .args(["destroy", &node])
            .stdout(Stdio::null())
            .status()
            .expect("the microphone is unplugged");
    }

    pub fn streams_named(&self, name: &str) -> usize {
        self.says("pw-dump", &[])
            .and_then(|said| serde_json::from_str::<Vec<Value>>(&said).ok())
            .expect("a dump that makes sense")
            .iter()
            .filter(|object| object["info"]["props"]["node.name"] == name)
            .count()
    }

    fn said_of(&self, node: &str, key: &str) -> String {
        let said = self.says("pw-dump", &[]).expect("a dump");
        let objects: Vec<Value> = serde_json::from_str(&said).expect("a dump that makes sense");

        objects
            .iter()
            .map(|object| &object["info"]["props"])
            .find(|props| props["node.name"] == node)
            .map(|props| props[key].to_string())
            .unwrap_or_else(|| panic!("nothing is said of {node}"))
    }

    pub fn comes_to(&self, holds: impl Fn(&Self) -> bool) -> bool {
        let began = Instant::now();

        while began.elapsed() < STARTS_WITHIN {
            if holds(self) {
                return true;
            }

            sleep(LOOKED_AGAIN_AFTER);
        }

        false
    }

    pub fn heard_on(&self, sink: &str, channels: &str, seconds: f32) -> Clip {
        let recorded = self.recordings.get();
        let into = self.scratch.join(format!("heard-{recorded}.wav"));
        let rate = RATE.to_string();
        let bytes_wanted = (f64::from(seconds) * f64::from(RATE)) as u64 * BYTES_OF_A_SAMPLE;

        self.recordings.set(recorded + 1);

        let mut command = self.at_home(watched::command("pw-record", &[]));

        command
            .args(["--target", sink, "--rate", &rate, "--format", "s16"])
            .args(["--channels", "1", "--channel-map", channels])
            .args([
                "-P",
                "{ stream.capture.sink = true stream.dont-remix = true }",
            ])
            .arg(&into)
            .stdout(Stdio::null());

        let (mut recording, recorder) = watched::spawned(&mut command).expect("a recorder");

        let began = Instant::now();
        let has_heard_enough = || fs::metadata(&into).is_ok_and(|file| file.len() >= bytes_wanted);

        while !has_heard_enough() && began.elapsed() < RECORDED_WITHIN {
            sleep(LISTENED_AGAIN_AFTER);
        }

        self.interrupts(recorder);

        let _kept_while_it_finishes = recording.watcher.stdin.take();

        recording.watcher.wait().expect("the recorder ends");

        assert!(
            has_heard_enough(),
            "{sink} gave less than {seconds} s of sound within {RECORDED_WITHIN:?}"
        );

        let heard = read(&into);

        fs::remove_file(&into).ok();
        heard
    }

    fn interrupts(&self, process: u32) {
        Command::new("kill")
            .args(["-INT", &process.to_string()])
            .status()
            .expect("a signal");
    }
}

fn runtime_folder() -> PathBuf {
    PathBuf::from(env::var_os("XDG_RUNTIME_DIR").expect("a runtime folder"))
}

fn runtime_paths_of(server: &str) -> Vec<PathBuf> {
    ["", ".lock", "-manager", "-manager.lock"]
        .map(|ending| runtime_folder().join(format!("{server}{ending}")))
        .to_vec()
}

pub fn what_is_left_of(server: &str) -> Vec<PathBuf> {
    fs::read_dir(runtime_folder())
        .expect("a runtime folder")
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(server))
        .map(|entry| entry.path())
        .collect()
}

fn read(path: &Path) -> Clip {
    Clip::read(fs::read(path).expect("a recording"), Some("wav")).expect("a sound")
}

impl Drop for Server {
    fn drop(&mut self) {
        while self.running.pop().is_some() {}
    }
}
