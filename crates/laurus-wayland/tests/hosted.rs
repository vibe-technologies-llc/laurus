use std::{
    env, fs,
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    process::{self, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::{Duration, Instant},
};

use watched::{SERVER_ID, Watched};

#[path = "watched.rs"]
mod watched;

pub const HOSTING: &str = "LAURUS_HOSTED_COMPOSITOR";

const SKIPPED: &str = "skip";
const COMPOSITOR: &str = "kwin_wayland";
const RUNTIME_DIR: &str = "XDG_RUNTIME_DIR";
const SCRATCH_HOMES: [(&str, &str); 4] = [
    ("XDG_CONFIG_HOME", "config"),
    ("XDG_DATA_HOME", "data"),
    ("XDG_CACHE_HOME", "cache"),
    ("XDG_STATE_HOME", "state"),
];
const SESSION_BUS: &str = "DBUS_SESSION_BUS_ADDRESS";
const ANYONE_MAY_MOVE_THE_POINTER: (&str, &str) = ("KWIN_WAYLAND_NO_PERMISSION_CHECKS", "1");
const OUTPUT_LAYOUT: &str = "config/kwinoutputconfig.json";
const WINDOW_RULES: &str = "config/kwinrc";
const INPUT_SOCKET: &str = "kwin-xwayland-eis-socket";
const STARTS_WITHIN: Duration = Duration::from_secs(20);
const LOOKED_AGAIN_AFTER: Duration = Duration::from_millis(20);

static HOSTED: AtomicUsize = AtomicUsize::new(0);

pub struct Compositor {
    _running: Watched,
    server: u32,
    socket: PathBuf,
}

impl Compositor {
    pub fn hosted(scale: &str) -> Option<Self> {
        Self::hosted_under(scale, "")
    }

    pub fn hosted_under(scale: &str, window_rules: &str) -> Option<Self> {
        Self::with_screens_under(&[scale], window_rules)
    }

    pub fn with_screens(scales: &[&str]) -> Option<Self> {
        Self::with_screens_under(scales, "")
    }

    fn with_screens_under(scales: &[&str], window_rules: &str) -> Option<Self> {
        if env::var(HOSTING).as_deref() == Ok(SKIPPED) {
            return None;
        }

        let hosted = Self::started(scales, window_rules);

        assert!(
            hosted.is_some(),
            "no {COMPOSITOR} could be hosted; {HOSTING}={SKIPPED} passes over the tests that need one"
        );

        hosted
    }

    pub fn connection(&self) -> UnixStream {
        UnixStream::connect(&self.socket).expect("the hosted compositor's socket")
    }

    fn started(scales: &[&str], window_rules: &str) -> Option<Self> {
        let runtime = PathBuf::from(env::var_os(RUNTIME_DIR)?);
        let name = format!(
            "laurus-test-{}-{}",
            process::id(),
            HOSTED.fetch_add(1, Ordering::Relaxed)
        );
        let scratch = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(&name);

        let socket = runtime.join(&name);

        let mut swept = left_by(&socket, SERVER_ID).to_vec();

        swept.push(scratch.clone());

        let mut compositor = watched::command(COMPOSITOR, &swept);

        compositor
            .arg("--virtual")
            .arg(format!("--socket={name}"))
            .args(["--width", "1600", "--height", "1200", "--no-lockscreen"])
            .arg(format!("--output-count={}", scales.len()))
            .current_dir(&runtime)
            .stdout(Stdio::null());

        for (variable, folder) in SCRATCH_HOMES {
            let home = scratch.join(folder);

            fs::create_dir_all(&home).ok()?;
            compositor.env(variable, home);
        }

        let (variable, said) = ANYONE_MAY_MOVE_THE_POINTER;

        compositor.env(variable, said);
        compositor.env(
            SESSION_BUS,
            format!("unix:path={}", scratch.join("no-bus").display()),
        );

        fs::write(scratch.join(OUTPUT_LAYOUT), output_layout(scales)).ok()?;
        fs::write(scratch.join(WINDOW_RULES), window_rules).ok()?;

        let (mut running, server) = watched::spawned(&mut compositor).ok()?;
        let began = Instant::now();

        while UnixStream::connect(&socket).is_err() {
            let ended = running.watcher.try_wait().ok()?.is_some();

            if ended || began.elapsed() > STARTS_WITHIN {
                return None;
            }

            thread::sleep(LOOKED_AGAIN_AFTER);
        }

        Some(Self {
            _running: running,
            server,
            socket,
        })
    }
}

fn output_layout(scales: &[&str]) -> String {
    let outputs: Vec<String> = scales
        .iter()
        .enumerate()
        .map(|(at, scale)| format!(r#"{{ "connectorName": "Virtual-{at}", "scale": {scale} }}"#))
        .collect();
    let placed: Vec<String> = (0..scales.len())
        .map(|at| {
            let across = at * 1600;

            format!(
                r#"{{ "enabled": true, "outputIndex": {at}, "position": {{ "x": {across}, "y": 0 }}, "priority": {at}, "replicationSource": "" }}"#
            )
        })
        .collect();

    format!(
        r#"[
    {{ "name": "outputs", "data": [ {} ] }},
    {{ "name": "setups", "data": [ {{ "lidClosed": false, "outputs": [ {} ] }} ] }}
]"#,
        outputs.join(", "),
        placed.join(", ")
    )
}

impl Compositor {
    pub fn left_in_the_runtime_folder(&self) -> [PathBuf; 4] {
        left_by(&self.socket, &self.server.to_string())
    }
}

fn left_by(socket: &Path, server: &str) -> [PathBuf; 4] {
    let input_socket = socket.with_file_name(format!("{INPUT_SOCKET}.{server}"));

    [
        socket.to_path_buf(),
        socket.with_extension("lock"),
        input_socket.with_added_extension("lock"),
        input_socket,
    ]
}
