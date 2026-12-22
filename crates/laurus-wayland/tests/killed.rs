use std::{
    env, fs,
    io::{self, BufRead, BufReader, Read},
    path::PathBuf,
    process::{Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};

const HOSTS: &str = "HOSTS_UNTIL_KILLED";
const MARKED: &str = "hosting marked: ";
const LEFT: &str = "hosting leaves: ";
const HOSTED: &str = "hosting now";
const PASSED_OVER: &str = "hosting passed over";
const GONE_WITHIN: Duration = Duration::from_secs(30);
const LOOKED_AGAIN_AFTER: Duration = Duration::from_millis(20);

pub struct Hosting<Server> {
    pub server: Server,
    pub marked: String,
    pub left: Vec<PathBuf>,
}

pub fn takes_what_it_hosted_with_it<Server>(
    test: &str,
    host: impl FnOnce() -> Option<Hosting<Server>>,
) {
    if env::var_os(HOSTS).is_some() {
        hosts_until_killed(host());

        return;
    }

    let mut hosting = Command::new(env::current_exe().expect("this program"))
        .args([test, "--exact", "--nocapture"])
        .env(HOSTS, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("a test that hosts");

    let says = BufReader::new(hosting.stdout.take().expect("what it says"));

    let mut marked = None;
    let mut left = Vec::new();
    let mut is_hosted = false;

    for line in says.lines().map_while(Result::ok) {
        if line.ends_with(PASSED_OVER) {
            hosting.wait().expect("the test ends");

            return;
        }

        if let Some(said) = line.strip_prefix(MARKED) {
            marked = Some(said.to_owned());
        }

        if let Some(said) = line.strip_prefix(LEFT) {
            left.push(PathBuf::from(said));
        }

        if line == HOSTED {
            is_hosted = true;

            break;
        }
    }

    assert!(is_hosted, "nothing was hosted");

    let marked = marked.expect("what marks what is hosted");

    assert!(!running_with(&marked).is_empty());
    assert!(!left.is_empty());
    assert!(left.iter().all(|path| path.exists()), "{left:?}");

    hosting.kill().expect("the test is killed");
    hosting.wait().expect("the test ends");

    nothing_remains(&marked, &left);
}

pub fn nothing_remains(marked: &str, left: &[PathBuf]) {
    let began = Instant::now();
    let remains = || {
        let running = running_with(marked);
        let lying: Vec<&PathBuf> = left.iter().filter(|path| path.exists()).collect();

        (!running.is_empty() || !lying.is_empty()).then(|| format!("{running:?} and {lying:?}"))
    };

    while let Some(remaining) = remains() {
        assert!(began.elapsed() < GONE_WITHIN, "left behind: {remaining}");

        sleep(LOOKED_AGAIN_AFTER);
    }
}

fn hosts_until_killed<Server>(hosting: Option<Hosting<Server>>) {
    println!();

    let Some(hosting) = hosting else {
        println!("{PASSED_OVER}");

        return;
    };

    println!("{MARKED}{}", hosting.marked);

    for path in &hosting.left {
        println!("{LEFT}{}", path.display());
    }

    println!("{HOSTED}");

    io::stdin().read_to_end(&mut Vec::new()).ok();
    drop(hosting.server);
}

fn running_with(marked: &str) -> Vec<u32> {
    let holds = |said: Vec<u8>| {
        said.windows(marked.len())
            .any(|part| part == marked.as_bytes())
    };

    fs::read_dir("/proc")
        .expect("the processes")
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok())
        .filter(|id| {
            ["cmdline", "environ"]
                .into_iter()
                .any(|told| fs::read(format!("/proc/{id}/{told}")).is_ok_and(holds))
        })
        .collect()
}
