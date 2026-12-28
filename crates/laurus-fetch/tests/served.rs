use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

const ANSWERS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../laurus-fetch/tests/answers");
const HELD_FOR: Duration = Duration::from_secs(10);

const RECORDED: [(&str, &str); 11] = [
    (
        "api.polyhaven.com/assets?type=models",
        "poly-haven/models.json",
    ),
    (
        "api.polyhaven.com/assets?type=textures",
        "poly-haven/textures.json",
    ),
    (
        "api.polyhaven.com/assets?type=hdris",
        "poly-haven/hdris.json",
    ),
    (
        "api.polyhaven.com/files/ArmChair_01",
        "poly-haven/files-ArmChair_01.json",
    ),
    (
        "api.polyhaven.com/files/brick_floor",
        "poly-haven/files-brick_floor.json",
    ),
    (
        "api.polyhaven.com/files/kloofendal_48d_partly_cloudy_puresky",
        "poly-haven/files-kloofendal_48d_partly_cloudy_puresky.json",
    ),
    ("cdn.polyhaven.com/asset_img/", "poly-haven/small.webp"),
    (
        "ambientcg.com/api/v3/assets?type=3d-model&",
        "ambientcg/models.json",
    ),
    (
        "ambientcg.com/api/v3/assets?type=hdri&",
        "ambientcg/hdris.json",
    ),
    ("ambientcg.com/api/v3/assets?", "ambientcg/materials.json"),
    (
        "acg-media.struffelproductions.com/file/",
        "ambientcg/small.webp",
    ),
];
const FILES_BY_NAME: [(&str, &str); 2] = [
    ("dl.polyhaven.org/file/ph-assets/", "poly-haven"),
    (
        "acg-download.struffelproductions.com/file/ambientCG-Web/download/",
        "ambientcg",
    ),
];
const SENT_ON: (&str, &str) = (
    "ambientcg.com/get?file=",
    "https://acg-download.struffelproductions.com/file/ambientCG-Web/download/2Cvx59s7/",
);

#[derive(Clone, Debug)]
pub enum Answer {
    Whole(Vec<u8>),
    Refused(u16),
    SentOn(String),
    HeldAfter(Vec<u8>),
    WithoutItsLength(Vec<u8>),
}

type Instead = Vec<(&'static str, Answer)>;

pub struct Served {
    address: SocketAddr,
    stops: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    heard: Receiver<Vec<String>>,
}

pub fn recorded(name: &str) -> Vec<u8> {
    fs::read(Path::new(ANSWERS).join(name)).expect("a recorded answer")
}

fn answer_to(target: &str, instead: &Instead) -> Answer {
    let given = instead
        .iter()
        .find(|(starts, _)| target.starts_with(starts))
        .map(|(_, answer)| answer.clone());

    if let Some(given) = given {
        return given;
    }

    if let Some((_, name)) = RECORDED
        .iter()
        .find(|(starts, _)| target.starts_with(starts))
    {
        return Answer::Whole(recorded(name));
    }

    if let Some(file) = target.strip_prefix(SENT_ON.0) {
        return Answer::SentOn(format!("{}{file}", SENT_ON.1));
    }

    FILES_BY_NAME
        .iter()
        .find(|(starts, _)| target.starts_with(starts))
        .and_then(|(_, folder)| {
            let name = target.rsplit('/').next()?;

            fs::read(PathBuf::from(ANSWERS).join(folder).join(name)).ok()
        })
        .map_or(Answer::Refused(404), Answer::Whole)
}

fn answers(mut stream: TcpStream, instead: &Instead, tells: &Sender<Vec<String>>) {
    let mut reader = BufReader::new(stream.try_clone().expect("the stream again"));
    let mut lines = Vec::new();

    loop {
        let mut line = String::new();

        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }

        if line.trim().is_empty() {
            break;
        }

        lines.push(line.trim().to_owned());
    }

    let target = lines
        .first()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("/")
        .trim_start_matches('/')
        .to_owned();

    tells.send(lines).ok();

    let (status, header, body, holds) = match answer_to(&target, instead) {
        Answer::Whole(body) => (200, format!("Content-Length: {}", body.len()), body, false),
        Answer::Refused(status) => (status, "Content-Length: 0".to_owned(), Vec::new(), false),
        Answer::SentOn(to) => (302, format!("Location: {to}"), Vec::new(), false),

        Answer::HeldAfter(body) => (
            200,
            format!("Content-Length: {}", body.len() + 1),
            body,
            true,
        ),
        Answer::WithoutItsLength(body) => (200, "Vary: *".to_owned(), body, false),
    };

    write!(
        stream,
        "HTTP/1.1 {status} So\r\n{header}\r\nConnection: close\r\n\r\n"
    )
    .and_then(|()| stream.write_all(&body))
    .and_then(|()| stream.flush())
    .ok();

    if holds {
        thread::sleep(HELD_FOR);
    }
}

impl Served {
    pub fn as_recorded() -> Self {
        Self::with(Vec::new())
    }

    pub fn with(instead: Instead) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let address = listener.local_addr().expect("its address");
        let stops = Arc::new(AtomicBool::new(false));
        let instead = Arc::new(instead);
        let (tells, heard) = channel();

        let thread = thread::spawn({
            let stops = Arc::clone(&stops);

            move || {
                for stream in listener.incoming().flatten() {
                    if stops.load(Ordering::Relaxed) {
                        return;
                    }

                    let instead = Arc::clone(&instead);
                    let tells = tells.clone();

                    thread::spawn(move || answers(stream, &instead, &tells));
                }
            }
        });

        Self {
            address,
            stops,
            thread: Some(thread),
            heard,
        }
    }

    pub const fn port(&self) -> u16 {
        self.address.port()
    }

    pub fn heard(&self) -> Vec<Vec<String>> {
        self.heard.try_iter().collect()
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

pub fn a_port_nobody_listens_on() -> u16 {
    static PORT: OnceLock<u16> = OnceLock::new();

    *PORT.get_or_init(|| {
        TcpListener::bind("127.0.0.1:0")
            .and_then(|listener| listener.local_addr())
            .expect("a port")
            .port()
    })
}
