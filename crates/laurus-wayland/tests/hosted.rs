use std::{
    env, fs,
    os::unix::net::UnixStream,
    path::PathBuf,
    process::{self, Child, Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::{Duration, Instant},
};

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
    running: Child,
    socket: PathBuf,
    scratch: PathBuf,
}

impl Compositor {
    pub fn hosted(scale: &str) -> Option<Self> {
        Self::hosted_under(scale, "")
    }

    pub fn hosted_under(scale: &str, window_rules: &str) -> Option<Self> {
        if env::var(HOSTING).as_deref() == Ok(SKIPPED) {
            return None;
        }

        let hosted = Self::started(scale, window_rules);

        assert!(
            hosted.is_some(),
            "no {COMPOSITOR} could be hosted; {HOSTING}={SKIPPED} passes over the tests that need one"
        );

        hosted
    }

    pub fn connection(&self) -> UnixStream {
        UnixStream::connect(&self.socket).expect("the hosted compositor's socket")
    }

    fn started(scale: &str, window_rules: &str) -> Option<Self> {
        let runtime = PathBuf::from(env::var_os(RUNTIME_DIR)?);
        let name = format!(
            "laurus-test-{}-{}",
            process::id(),
            HOSTED.fetch_add(1, Ordering::Relaxed)
        );
        let scratch = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(&name);

        let socket = runtime.join(&name);

        let mut compositor = Command::new(COMPOSITOR);

        compositor
            .arg("--virtual")
            .arg(format!("--socket={name}"))
            .args(["--width", "1600", "--height", "1200", "--no-lockscreen"])
            .current_dir(&runtime)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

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

        fs::write(scratch.join(OUTPUT_LAYOUT), output_layout(scale)).ok()?;
        fs::write(scratch.join(WINDOW_RULES), window_rules).ok()?;

        let mut hosted = Self {
            running: compositor.spawn().ok()?,
            socket,
            scratch,
        };
        let began = Instant::now();

        while UnixStream::connect(&hosted.socket).is_err() {
            let ended = hosted.running.try_wait().ok()?.is_some();

            if ended || began.elapsed() > STARTS_WITHIN {
                return None;
            }

            thread::sleep(LOOKED_AGAIN_AFTER);
        }

        Some(hosted)
    }
}

fn output_layout(scale: &str) -> String {
    format!(
        r#"[
    {{ "name": "outputs", "data": [ {{ "connectorName": "Virtual-0", "scale": {scale} }} ] }},
    {{ "name": "setups", "data": [ {{ "lidClosed": false, "outputs": [ {{ "enabled": true, "outputIndex": 0, "position": {{ "x": 0, "y": 0 }}, "priority": 0, "replicationSource": "" }} ] }} ] }}
]"#
    )
}

impl Compositor {
    pub fn left_in_the_runtime_folder(&self) -> [PathBuf; 4] {
        let input_socket = self
            .socket
            .with_file_name(format!("{INPUT_SOCKET}.{}", self.running.id()));

        [
            self.socket.clone(),
            self.socket.with_extension("lock"),
            input_socket.with_added_extension("lock"),
            input_socket,
        ]
    }
}

impl Drop for Compositor {
    fn drop(&mut self) {
        self.running.kill().ok();
        self.running.wait().ok();

        fs::remove_dir_all(&self.scratch).ok();

        for left in self.left_in_the_runtime_folder() {
            fs::remove_file(left).ok();
        }
    }
}
