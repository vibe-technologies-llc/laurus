use std::{
    io::{BufRead, BufReader, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
};

use laurus_git::{Merged, Progress, Pushed, Repository};

use crate::{SCENE, Scratch, appended, committed, made_in, opened, read, written};

const BACKEND: [&str; 1] = ["http-backend"];
const ENDS_THE_HEADERS: &[u8] = b"\r\n\r\n";
const ENDS_THE_HEADERS_BARE: &[u8] = b"\n\n";
const SOMEONE: &str = "tester";

struct Served {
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
    protocol: Option<String>,
    is_chunked: bool,
    length: usize,
}

impl Served {
    fn from(root: &Path) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let address = listener.local_addr().expect("its address");
        let stops = Arc::new(AtomicBool::new(false));
        let root = root.to_owned();

        let thread = thread::spawn({
            let stops = Arc::clone(&stops);

            move || {
                for stream in listener.incoming() {
                    if stops.load(Ordering::Relaxed) {
                        return;
                    }

                    if let Ok(stream) = stream {
                        answers(stream, &root);
                    }
                }
            }
        });

        Self {
            address,
            stops,
            thread: Some(thread),
        }
    }

    fn url_of(&self, repository: &str) -> String {
        format!("http://{}/{repository}", self.address)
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

fn asked_of(reader: &mut impl BufRead) -> Option<Asked> {
    let mut line = String::new();

    reader.read_line(&mut line).ok()?;

    let mut words = line.split_whitespace();

    let method = words.next()?.to_owned();
    let target = words.next()?;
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
            "content-type" => asked.content_type = Some(value),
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

fn answers(stream: TcpStream, root: &Path) {
    let mut reader = BufReader::new(stream.try_clone().expect("the stream again"));

    let Some(asked) = asked_of(&mut reader) else {
        return;
    };
    let Some(body) = body_of(&mut reader, &asked) else {
        return;
    };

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

    let mut stream = stream;

    write!(
        stream,
        "HTTP/1.1 {status}\r\n{passed}Content-Length: {}\r\nConnection: close\r\n\r\n",
        said.len()
    )
    .ok();
    stream.write_all(said).ok();
    stream.flush().ok();
}

fn reaching(folder: &Path, url: &str) -> Repository {
    made_in(folder);
    appended(
        &folder.join(".git/config"),
        &format!(
            "[remote \"origin\"]\n\turl = {url}\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n"
        ),
    );

    opened(folder)
}

fn bare_in(scratch: &Scratch) -> PathBuf {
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
        two.pull(&progress).expect("pulled"),
        Merged::FastForwarded { commits: 1 }
    );
    assert_eq!(read(&two_folder, "scene.toml"), SCENE);

    written(&one_folder, "scene.toml", &SCENE.replace("500.0", "800.0"));
    committed(&one, &["scene.toml"], "Brighten");
    one.push(&progress).expect("pushed");

    written(&two_folder, "lamp.rhai", "fn ready() {}\n");
    committed(&two, &["lamp.rhai"], "Script");

    assert!(matches!(
        two.pull(&progress).expect("pulled"),
        Merged::Committed { .. }
    ));
    assert!(read(&two_folder, "scene.toml").contains("800.0"));
    assert_eq!(
        two.push(&progress).expect("pushed"),
        Pushed::Sent { commits: 2 }
    );
    assert_eq!(two.push(&progress).expect("pushed"), Pushed::UpToDate);
    assert_eq!(
        one.pull(&progress).expect("pulled"),
        Merged::FastForwarded { commits: 2 }
    );
    assert_eq!(read(&one_folder, "lamp.rhai"), "fn ready() {}\n");
}
