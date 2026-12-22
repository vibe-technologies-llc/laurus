use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use laurus_git::{Error, Merged, Progress, Pushed, Repository};
use parking_lot::Mutex;
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::{SCENE, Scratch, appended, committed, made_in, opened, read, written};

const BACKEND: [&str; 1] = ["http-backend"];
const ENDS_THE_HEADERS: &[u8] = b"\r\n\r\n";
const ENDS_THE_HEADERS_BARE: &[u8] = b"\n\n";
const SOMEONE: &str = "tester";

const LARGE_FILES: &str = "/info/lfs/";
const BATCH: &str = "/info/lfs/objects/batch";
const OBJECTS: &str = "/info/lfs/objects/";
const LOCKS: &str = "/info/lfs/locks";
const LOCKS_OF_A_PAGE: usize = 2;
const VERIFIES: &str = "/info/lfs/verify";
const SPOKEN: &str = "application/vnd.git-lfs+json";
const BETWEEN_LOOKS: Duration = Duration::from_millis(5);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Conduct {
    #[default]
    Honest,
    SaysAnotherSize,
    GivesOtherBytes,
    GivesMore,
    CutsShort,
    BreaksOffAfter(usize),
    GivesNoPieces,
    SendsOnTo(String),
    Carries(String),
    SaysNothing,
    SaysNothingOfCommits,
    LacksAll,
    RefusesAll,
    CarriesByAnotherWay,
    ForgetsWhoAsksAfter(usize),
    LetsNobodyVerify,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    pub method: String,
    pub path: String,
    pub authorization: Option<String>,
    pub range: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub id: usize,
    pub file: String,
    pub owner: String,
}

impl Held {
    fn told(&self) -> Value {
        json!({
            "id": self.id.to_string(),
            "path": self.file,
            "locked_at": "2026-12-22T10:00:00Z",
            "owner": { "name": self.owner },
        })
    }
}

#[derive(Default)]
pub struct Shelf {
    pub folder: PathBuf,
    pub knows: Option<String>,
    pub origin: Option<String>,
    pub is_behind_tls: bool,
    pub locks: Option<Mutex<Vec<Held>>>,
    pub conduct: Mutex<Conduct>,
    pub heard: Mutex<Vec<Heard>>,
}

pub struct Served {
    pub shelf: Arc<Shelf>,
    scheme: &'static str,
    address: SocketAddr,
    stops: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

#[derive(Default)]
struct Asked {
    method: String,
    path: String,
    query: String,
    content_type: Option<String>,
    authorization: Option<String>,
    protocol: Option<String>,
    range: Option<String>,
    is_chunked: bool,
    length: usize,
}

pub fn named(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

impl Shelf {
    pub fn in_folder(folder: PathBuf) -> Self {
        fs::create_dir_all(&folder).expect("a folder of objects");

        Self {
            folder,
            ..Self::default()
        }
    }

    fn said_to_be_at(&self, address: SocketAddr) -> String {
        self.origin.clone().unwrap_or_else(|| {
            let scheme = if self.is_behind_tls { "https" } else { "http" };

            format!("{scheme}://{address}")
        })
    }

    pub fn holds(&self, bytes: &[u8]) -> bool {
        fs::read(self.folder.join(named(bytes))).is_ok_and(|kept| kept == bytes)
    }

    pub fn conducts(&self, conduct: Conduct) {
        *self.conduct.lock() = conduct;
    }

    fn action(&self, address: SocketAddr, repository: &str, oid: &str) -> Value {
        let conduct = self.conduct.lock().clone();
        let href = match conduct {
            Conduct::Carries(href) => href,
            _ => format!("{}{repository}{OBJECTS}{oid}", self.said_to_be_at(address)),
        };

        json!({ "href": href, "header": { "X-Carried": "yes" }, "expires_in": 3600 })
    }

    fn told_of(
        &self,
        address: SocketAddr,
        repository: &str,
        operation: &str,
        object: &Value,
    ) -> Value {
        let conduct = self.conduct.lock().clone();
        let oid = object["oid"].as_str().expect("an oid");
        let size = object["size"].as_u64().expect("a size");
        let is_here = self.folder.join(oid).is_file();

        let size = if conduct == Conduct::SaysAnotherSize {
            size + 1
        } else {
            size
        };
        let fault = |code: u16| json!({ "oid": oid, "size": size, "error": { "code": code, "message": "no" } });

        match (operation, conduct) {
            (_, Conduct::RefusesAll) => fault(422),
            ("download", Conduct::LacksAll) => fault(404),
            ("download", _) if !is_here => fault(404),

            ("download", _) => json!({
                "oid": oid,
                "size": size,
                "actions": { "download": self.action(address, repository, oid) },
            }),

            _ if is_here => json!({ "oid": oid, "size": size }),

            _ => json!({
                "oid": oid,
                "size": size,
                "actions": {
                    "upload": self.action(address, repository, oid),
                    "verify": { "href": format!("{}{repository}{VERIFIES}", self.said_to_be_at(address)) },
                },
            }),
        }
    }

    fn is_forgetful(&self) -> bool {
        let mut conduct = self.conduct.lock();

        match &mut *conduct {
            Conduct::ForgetsWhoAsksAfter(0) => {
                *conduct = Conduct::Honest;

                true
            }

            Conduct::ForgetsWhoAsksAfter(left) => {
                *left -= 1;

                false
            }

            _ => false,
        }
    }

    fn answers(
        &self,
        stream: &mut dyn Write,
        asked: &Asked,
        body: &[u8],
        address: SocketAddr,
        stops: &AtomicBool,
    ) {
        self.heard.lock().push(Heard {
            method: asked.method.clone(),
            path: asked.path.clone(),
            authorization: asked.authorization.clone(),
            range: asked.range.clone(),
        });

        let is_unknown = self
            .knows
            .as_ref()
            .is_some_and(|known| asked.authorization.as_ref() != Some(known));

        if is_unknown || self.is_forgetful() {
            says(stream, "401 Unauthorized", "", b"");

            return;
        }

        let repository = asked
            .path
            .split_once(LARGE_FILES)
            .map_or("", |(repository, _)| repository);

        if let Some((_, does)) = asked.path.split_once(LOCKS) {
            self.answers_of_locks(stream, asked, does, body);
        } else if asked.path.ends_with(BATCH) {
            let asked: Value = serde_json::from_slice(body).expect("a batch");
            let operation = asked["operation"].as_str().expect("an operation");

            let objects: Vec<Value> = asked["objects"]
                .as_array()
                .expect("objects")
                .iter()
                .map(|object| self.told_of(address, repository, operation, object))
                .collect();
            let transfer = if *self.conduct.lock() == Conduct::CarriesByAnotherWay {
                "tus"
            } else {
                "basic"
            };

            let told = json!({ "transfer": transfer, "objects": objects }).to_string();

            says(
                stream,
                "200 OK",
                &format!("Content-Type: {SPOKEN}\r\n"),
                told.as_bytes(),
            );
        } else if asked.path.ends_with(VERIFIES) {
            let named: Value = serde_json::from_slice(body).expect("what to verify");
            let kept = self.folder.join(named["oid"].as_str().expect("an oid"));
            let is_whole =
                fs::metadata(kept).is_ok_and(|kept| Some(kept.len()) == named["size"].as_u64());

            says(
                stream,
                if is_whole { "200 OK" } else { "404 Not Found" },
                "",
                b"",
            );
        } else if let Some((_, oid)) = asked.path.rsplit_once('/') {
            self.carries(stream, asked, oid, body, stops);
        }
    }

    fn answers_of_locks(&self, stream: &mut dyn Write, asked: &Asked, does: &str, body: &[u8]) {
        let Some(locks) = &self.locks else {
            says(stream, "404 Not Found", "", b"");

            return;
        };
        let mut locks = locks.lock();
        let who = asked
            .authorization
            .as_deref()
            .map_or_else(String::new, |authorization| {
                let said = STANDARD
                    .decode(authorization.trim_start_matches("Basic "))
                    .expect("who asks");
                let said = String::from_utf8(said).expect("text");

                said.split_once(':').expect("a password").0.to_owned()
            });

        let asked_for: Value = serde_json::from_slice(body).unwrap_or_default();
        let mut tells = |status: &str, told: &Value| {
            says(
                stream,
                status,
                &format!("Content-Type: {SPOKEN}\r\n"),
                told.to_string().as_bytes(),
            );
        };

        let page = |cursor: Option<usize>| {
            let from = cursor.unwrap_or(0);
            let held = &locks[from.min(locks.len())..];

            let next = (held.len() > LOCKS_OF_A_PAGE).then(|| (from + LOCKS_OF_A_PAGE).to_string());

            (held[..held.len().min(LOCKS_OF_A_PAGE)].to_vec(), next)
        };
        let all = |held: &[Held], ours: bool| -> Vec<Value> {
            held.iter()
                .filter(|held| (held.owner == who) == ours)
                .map(Held::told)
                .collect()
        };

        match (asked.method.as_str(), does) {
            ("POST", "/verify") if *self.conduct.lock() == Conduct::LetsNobodyVerify => {
                tells("403 Forbidden", &json!({ "message": "no" }));
            }

            ("POST", "/verify") => {
                let (held, next) = page(
                    asked_for["cursor"]
                        .as_str()
                        .map(|cursor| cursor.parse().expect("a cursor")),
                );

                tells(
                    "200 OK",
                    &json!({
                        "ours": all(&held, true),
                        "theirs": all(&held, false),
                        "next_cursor": next,
                    }),
                );
            }

            ("GET", "") => {
                let cursor = asked
                    .query
                    .split('&')
                    .find_map(|said| said.strip_prefix("cursor="))
                    .map(|cursor| cursor.parse().expect("a cursor"));
                let (held, next) = page(cursor);
                let held: Vec<Value> = held.iter().map(Held::told).collect();

                tells("200 OK", &json!({ "locks": held, "next_cursor": next }));
            }

            ("POST", "") => {
                let file = asked_for["path"].as_str().expect("a path");

                if let Some(held) = locks.iter().find(|held| held.file == file) {
                    tells(
                        "409 Conflict",
                        &json!({ "lock": held.told(), "message": "already locked" }),
                    );

                    return;
                }

                let held = Held {
                    id: locks.iter().map(|held| held.id).max().unwrap_or(0) + 1,
                    file: file.to_owned(),
                    owner: who,
                };

                tells("201 Created", &json!({ "lock": held.told() }));
                locks.push(held);
            }

            ("POST", unlocks) => {
                let id: usize = unlocks
                    .trim_start_matches('/')
                    .trim_end_matches("/unlock")
                    .parse()
                    .expect("a lock");
                let at = locks
                    .iter()
                    .position(|held| held.id == id)
                    .expect("a lock that is held");

                if locks[at].owner != who && asked_for["force"] != true {
                    tells("403 Forbidden", &json!({ "message": "not yours" }));

                    return;
                }

                let held = locks.remove(at);

                tells("200 OK", &json!({ "lock": held.told() }));
            }

            _ => tells("404 Not Found", &json!({})),
        }
    }

    fn carries(
        &self,
        stream: &mut dyn Write,
        asked: &Asked,
        oid: &str,
        body: &[u8],
        stops: &AtomicBool,
    ) {
        let conduct = self.conduct.lock().clone();

        if let Conduct::SendsOnTo(to) = conduct {
            says(
                stream,
                "307 Temporary Redirect",
                &format!("Location: {to}/{oid}\r\n"),
                b"",
            );

            return;
        }

        if conduct == Conduct::SaysNothing {
            while !stops.load(Ordering::Relaxed) {
                thread::sleep(BETWEEN_LOOKS);
            }

            return;
        }

        if asked.method == "PUT" {
            let is_what_it_says = named(body) == oid;

            if is_what_it_says {
                fs::write(self.folder.join(oid), body).expect("an object kept");
            }

            says(
                stream,
                if is_what_it_says {
                    "200 OK"
                } else {
                    "400 Bad Request"
                },
                "",
                b"",
            );

            return;
        }

        let Ok(mut bytes) = fs::read(self.folder.join(oid)) else {
            says(stream, "404 Not Found", "", b"");

            return;
        };

        match conduct {
            Conduct::GivesOtherBytes => bytes[0] ^= 1,
            Conduct::GivesMore => bytes.push(0),

            Conduct::CutsShort => {
                bytes.pop();
            }

            _ => {}
        }

        let from = asked
            .range
            .as_deref()
            .filter(|_| conduct != Conduct::GivesNoPieces)
            .and_then(|range| {
                range
                    .strip_prefix("bytes=")?
                    .strip_suffix('-')?
                    .parse()
                    .ok()
            });

        match (from, conduct) {
            (Some(from), _) if from >= bytes.len() => {
                says(stream, "416 Range Not Satisfiable", "", b"");
            }

            (Some(from), _) => says(
                stream,
                "206 Partial Content",
                &format!(
                    "Content-Range: bytes {from}-{}/{}\r\n",
                    bytes.len() - 1,
                    bytes.len()
                ),
                &bytes[from..],
            ),

            (None, Conduct::BreaksOffAfter(most)) => {
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
                    bytes.len()
                )
                .ok();
                stream.write_all(&bytes[..most]).ok();
                stream.flush().ok();
            }

            _ => says(stream, "200 OK", "", &bytes),
        }
    }
}

fn says(stream: &mut dyn Write, status: &str, headers: &str, body: &[u8]) {
    write!(
        stream,
        "HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .ok();
    stream.write_all(body).ok();
    stream.flush().ok();
}

impl Served {
    pub fn from(root: &Path) -> Self {
        Self::with(root, Shelf::default())
    }

    pub fn with(root: &Path, shelf: Shelf) -> Self {
        Self::behind(root, shelf, None)
    }

    pub fn behind(root: &Path, shelf: Shelf, tls: Option<Arc<ServerConfig>>) -> Self {
        let scheme = if tls.is_some() { "https" } else { "http" };
        let shelf = Arc::new(shelf);
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let address = listener.local_addr().expect("its address");
        let stops = Arc::new(AtomicBool::new(false));
        let root = root.to_owned();

        let thread = thread::spawn({
            let stops = Arc::clone(&stops);
            let shelf = Arc::clone(&shelf);

            move || {
                for stream in listener.incoming() {
                    if stops.load(Ordering::Relaxed) {
                        return;
                    }

                    let Ok(stream) = stream else {
                        continue;
                    };

                    if let Some(tls) = &tls {
                        let connection =
                            ServerConnection::new(Arc::clone(tls)).expect("a connection");
                        let mut stream = StreamOwned::new(connection, stream);

                        answers(&mut stream, &root, &shelf, address, &stops);
                        stream.conn.send_close_notify();
                        stream.flush().ok();
                    } else {
                        answers(stream, &root, &shelf, address, &stops);
                    }
                }
            }
        });

        Self {
            shelf,
            scheme,
            address,
            stops,
            thread: Some(thread),
        }
    }

    pub fn origin(&self) -> String {
        format!("{}://{}", self.scheme, self.address)
    }

    pub fn url_of(&self, repository: &str) -> String {
        format!("{}/{repository}", self.origin())
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        self.stops.store(true, Ordering::Relaxed);
        TcpStream::connect(self.address).ok();

        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
    }
}

fn asked_through_a_proxy(target: &str) -> &str {
    target
        .strip_prefix("http://")
        .and_then(|target| target.find('/').map(|at| &target[at..]))
        .unwrap_or(target)
}

fn asked_of(reader: &mut impl BufRead) -> Option<Asked> {
    let mut line = String::new();

    reader.read_line(&mut line).ok()?;

    let mut words = line.split_whitespace();

    let method = words.next()?.to_owned();
    let target = asked_through_a_proxy(words.next()?);
    let (path, query) = target.split_once('?').unwrap_or((target, ""));

    let mut asked = Asked {
        method,
        path: path.to_owned(),
        query: query.to_owned(),
        ..Asked::default()
    };

    loop {
        line.clear();
        reader.read_line(&mut line).ok()?;

        let header = line.trim_end();

        if header.is_empty() {
            return Some(asked);
        }

        let (name, value) = header.split_once(':')?;
        let value = value.trim().to_owned();

        match name.to_ascii_lowercase().as_str() {
            "authorization" => asked.authorization = Some(value),
            "content-type" => asked.content_type = Some(value),
            "range" => asked.range = Some(value),
            "git-protocol" => asked.protocol = Some(value),
            "content-length" => asked.length = value.parse().ok()?,
            "transfer-encoding" => asked.is_chunked = value.eq_ignore_ascii_case("chunked"),
            _ => {}
        }
    }
}

fn body_of(reader: &mut impl BufRead, asked: &Asked) -> Option<Vec<u8>> {
    let mut body = Vec::new();

    if !asked.is_chunked {
        body.resize(asked.length, 0);
        reader.read_exact(&mut body).ok()?;

        return Some(body);
    }

    let mut line = String::new();

    loop {
        line.clear();
        reader.read_line(&mut line).ok()?;

        let size = usize::from_str_radix(line.trim().split(';').next()?, 16).ok()?;
        let mut chunk = vec![0; size + 2];

        if size == 0 {
            line.clear();
            reader.read_line(&mut line).ok()?;

            return Some(body);
        }

        reader.read_exact(&mut chunk).ok()?;
        body.extend_from_slice(&chunk[..size]);
    }
}

fn split_at_the_headers(output: &[u8]) -> (&[u8], &[u8]) {
    [ENDS_THE_HEADERS, ENDS_THE_HEADERS_BARE]
        .into_iter()
        .filter_map(|end| {
            output
                .windows(end.len())
                .position(|window| window == end)
                .map(|at| (&output[..at], &output[at + end.len()..]))
        })
        .min_by_key(|(headers, _)| headers.len())
        .unwrap_or((&[], output))
}

fn answers(
    mut stream: impl Read + Write,
    root: &Path,
    shelf: &Shelf,
    address: SocketAddr,
    stops: &AtomicBool,
) {
    let mut reader = BufReader::new(&mut stream);

    let Some(asked) = asked_of(&mut reader) else {
        return;
    };
    let Some(body) = body_of(&mut reader, &asked) else {
        return;
    };

    drop(reader);

    if asked.path.contains(LARGE_FILES) {
        shelf.answers(&mut stream, &asked, &body, address, stops);

        return;
    }

    if *shelf.conduct.lock() == Conduct::SaysNothingOfCommits {
        while !stops.load(Ordering::Relaxed)
            && *shelf.conduct.lock() == Conduct::SaysNothingOfCommits
        {
            thread::sleep(BETWEEN_LOOKS);
        }

        return;
    }

    let mut backend = Command::new("git");

    backend
        .args(BACKEND)
        .env("GIT_PROJECT_ROOT", root)
        .env("GIT_HTTP_EXPORT_ALL", "1")
        .env("REMOTE_USER", SOMEONE)
        .env("REMOTE_ADDR", "127.0.0.1")
        .env("REQUEST_METHOD", &asked.method)
        .env("PATH_INFO", &asked.path)
        .env("QUERY_STRING", &asked.query)
        .env("CONTENT_LENGTH", body.len().to_string())
        .env("CONTENT_TYPE", asked.content_type.as_deref().unwrap_or(""))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    if let Some(protocol) = &asked.protocol {
        backend.env("GIT_PROTOCOL", protocol);
    }

    let mut child = backend.spawn().expect("git http-backend starts");

    let mut stdin = child.stdin.take().expect("its input");

    let feeding = thread::spawn(move || {
        stdin.write_all(&body).ok();
    });

    let output = child.wait_with_output().expect("its output").stdout;

    feeding.join().ok();

    let (headers, said) = split_at_the_headers(&output);
    let headers = String::from_utf8_lossy(headers);

    let mut status = "200 OK".to_owned();
    let mut passed = String::new();

    for header in headers.lines() {
        match header.split_once(':') {
            Some((name, value)) if name.eq_ignore_ascii_case("status") => {
                status = value.trim().to_owned();
            }

            Some(_) => {
                passed.push_str(header);
                passed.push_str("\r\n");
            }

            None => {}
        }
    }

    says(&mut stream, &status, &passed, said);
}

pub fn reaching(folder: &Path, url: &str) -> Repository {
    made_in(folder);
    appended(
        &folder.join(".git/config"),
        &format!(
            "[remote \"origin\"]\n\turl = {url}\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n"
        ),
    );

    opened(folder)
}

pub fn bare_in(scratch: &Scratch) -> PathBuf {
    let served = scratch.path("served");
    let remote = served.join("game.git");

    gix::init_bare(&remote).expect("a bare repository");

    served
}

#[test]
fn what_is_pushed_over_http_is_pulled_over_it_and_merged_where_both_moved() {
    let scratch = Scratch::made();
    let served = Served::from(&bare_in(&scratch));
    let url = served.url_of("game.git");
    let (one_folder, two_folder) = (scratch.path("one"), scratch.path("two"));

    let (one, two) = (reaching(&one_folder, &url), reaching(&two_folder, &url));
    let progress = Progress::default();

    written(&one_folder, "scene.toml", SCENE);
    committed(&one, &["scene.toml"], "Begin");

    assert_eq!(
        one.push(&progress).expect("pushed"),
        Pushed::Sent { commits: 1 }
    );
    assert_eq!(
        two.pull(&progress).expect("pulled").merged,
        Merged::FastForwarded { commits: 1 }
    );
    assert_eq!(read(&two_folder, "scene.toml"), SCENE);

    written(&one_folder, "scene.toml", &SCENE.replace("500.0", "800.0"));
    committed(&one, &["scene.toml"], "Brighten");
    one.push(&progress).expect("pushed");

    written(&two_folder, "lamp.rhai", "fn ready() {}\n");
    committed(&two, &["lamp.rhai"], "Script");

    assert!(matches!(
        two.pull(&progress).expect("pulled").merged,
        Merged::Committed { .. }
    ));
    assert!(read(&two_folder, "scene.toml").contains("800.0"));
    assert_eq!(
        two.push(&progress).expect("pushed"),
        Pushed::Sent { commits: 2 }
    );
    assert_eq!(two.push(&progress).expect("pushed"), Pushed::UpToDate);
    assert_eq!(
        one.pull(&progress).expect("pulled").merged,
        Merged::FastForwarded { commits: 2 }
    );
    assert_eq!(read(&one_folder, "lamp.rhai"), "fn ready() {}\n");
}

#[test]
fn a_host_that_hangs_is_let_go_of_as_soon_as_one_stops_and_can_be_reached_again() {
    const AT_ONCE: Duration = Duration::from_secs(1);

    let scratch = Scratch::made();
    let served = Served::from(&bare_in(&scratch));
    let url = served.url_of("game.git");
    let (one_folder, two_folder) = (scratch.path("one"), scratch.path("two"));

    let (one, two) = (reaching(&one_folder, &url), reaching(&two_folder, &url));
    let progress = Progress::default();

    written(&one_folder, "scene.toml", SCENE);
    committed(&one, &["scene.toml"], "Begin");
    one.push(&progress).expect("pushed");
    written(&one_folder, "lamp.rhai", "fn ready() {}\n");
    committed(&one, &["lamp.rhai"], "Script");

    let stopped = |does: &dyn Fn() -> Option<Error>| {
        progress.starts_over();
        served.shelf.conducts(Conduct::SaysNothingOfCommits);

        let since = thread::scope(|scope| {
            let stopping = scope.spawn(|| {
                thread::sleep(BETWEEN_LOOKS * 60);
                progress.stops();

                Instant::now()
            });

            let failed = does();
            let since = stopping.join().expect("stopped");

            assert!(matches!(failed, Some(Error::Stopped)), "{failed:?}");

            since
        });

        assert!(since.elapsed() < AT_ONCE, "{:?}", since.elapsed());
        assert_eq!(progress.steps(), []);

        progress.starts_over();
        served.shelf.conducts(Conduct::Honest);
    };

    stopped(&|| two.pull(&progress).err());
    stopped(&|| one.push(&progress).err());

    assert_eq!(
        one.push(&progress).expect("pushed"),
        Pushed::Sent { commits: 1 }
    );
    assert_eq!(
        two.pull(&progress).expect("pulled").merged,
        Merged::FastForwarded { commits: 2 }
    );
}
