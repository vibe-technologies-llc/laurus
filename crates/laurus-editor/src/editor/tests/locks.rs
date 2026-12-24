use std::{
    fs::{self, File},
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    os::unix::fs::PermissionsExt,
    path::Path,
    sync::Arc,
    thread,
    time::{Duration, SystemTime},
};

use laurus_git::{Kind, Tracks};
use laurus_platform::Key;
use parking_lot::Mutex;
use serde_json::{Value, json};

use super::{Driven, SCENE, git::a_repository_in};
use crate::{
    dialog::{Dialog, FREES, TAKES_THE_LOCK},
    dock::Pane,
    panels::{
        git::{FREES_LARGE_FILES, LARGE_FILES},
        locks::{ASKS_FOR_THEM, LOCKED, LOCKS, TAKES_IT, UNLOCKED},
    },
    versions::Locks,
};

const US: &str = "ada";
const GRACE: &str = "grace";
const ROCK: &str = "rock.glb";
const TREE: &str = "tree.glb";
const DAYS_NOTHING_IS_FREED: u64 = 20;

#[derive(Clone)]
struct Held {
    id: usize,
    file: String,
    owner: &'static str,
}

struct Host {
    held: Option<Vec<Held>>,
    heard: Vec<String>,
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

impl Host {
    fn serving(held: Option<&[&str]>) -> (Arc<Mutex<Self>>, String) {
        let door = TcpListener::bind("127.0.0.1:0").expect("a port");
        let url = format!("http://{}/game.git", door.local_addr().expect("an address"));
        let host = Arc::new(Mutex::new(Self {
            held: held.map(|files| {
                files
                    .iter()
                    .enumerate()
                    .map(|(at, file)| Held {
                        id: at + 1,
                        file: (*file).to_owned(),
                        owner: GRACE,
                    })
                    .collect()
            }),
            heard: Vec::new(),
        }));
        let answers = Arc::clone(&host);

        thread::spawn(move || {
            for stream in door.incoming().flatten() {
                answers.lock().hears(stream);
            }
        });

        (host, url)
    }

    fn hears(&mut self, mut stream: TcpStream) {
        let mut reads = BufReader::new(stream.try_clone().expect("the stream"));
        let mut asked = String::new();
        let mut length = 0;

        if reads.read_line(&mut asked).is_err() || asked.is_empty() {
            return;
        }

        loop {
            let mut line = String::new();

            reads.read_line(&mut line).expect("a line");

            if let Some((name, value)) = line.split_once(':')
                && name.eq_ignore_ascii_case("content-length")
            {
                length = value.trim().parse().expect("a length");
            }

            if line.trim().is_empty() {
                break;
            }
        }

        let mut body = vec![0; length];

        reads.read_exact(&mut body).expect("a body");

        let path = asked.split(' ').nth(1).expect("a path").to_owned();
        let body = serde_json::from_slice(&body).unwrap_or(Value::Null);

        let (status, said) = self.answers(&path, &body);

        self.heard.push(path);
        write!(
            stream,
            "HTTP/1.1 {status}\r\ncontent-type: application/vnd.git-lfs+json\r\n\
             content-length: {}\r\nconnection: close\r\n\r\n{said}",
            said.to_string().len()
        )
        .ok();
    }

    fn answers(&mut self, path: &str, body: &Value) -> (&'static str, Value) {
        let of_locks = path
            .strip_prefix("/game.git/info/lfs/locks")
            .zip(self.held.as_mut());

        let Some((does, held)) = of_locks else {
            return ("404 Not Found", json!({ "message": "nothing here" }));
        };

        match does {
            "/verify" => {
                let told = |are_ours: bool| -> Vec<Value> {
                    held.iter()
                        .filter(|held| (held.owner == US) == are_ours)
                        .map(Held::told)
                        .collect()
                };

                (
                    "200 OK",
                    json!({ "ours": told(true), "theirs": told(false) }),
                )
            }

            "" => {
                let lock = Held {
                    id: held.len() + 1,
                    file: body["path"].as_str().expect("a file").to_owned(),
                    owner: US,
                };
                let told = json!({ "lock": lock.told() });

                held.push(lock);

                ("201 Created", told)
            }

            unlocks => {
                let id: usize = unlocks
                    .trim_start_matches('/')
                    .trim_end_matches("/unlock")
                    .parse()
                    .expect("a lock");
                let at = held
                    .iter()
                    .position(|held| held.id == id)
                    .expect("one held");

                if held[at].owner != US && body["force"] != true {
                    return ("403 Forbidden", json!({ "message": "not yours" }));
                }

                let lock = held.remove(at);

                ("200 OK", json!({ "lock": lock.told() }))
            }
        }
    }

    fn who_holds(&self, file: &str) -> Option<&'static str> {
        self.held
            .iter()
            .flatten()
            .find(|held| held.file == file)
            .map(|held| held.owner)
    }
}

fn rocks_and_trees(named: &str, url: &str) -> Option<Driven> {
    Driven::with(named, |folder| {
        fs::write(folder.join("scene.toml"), SCENE).expect("a scene");
        fs::write(folder.join(".gitignore"), "settings/\nlibrary/\nsaves/\n")
            .expect("what is left out");
        fs::write(folder.join(ROCK), [1; 500]).expect("a rock");
        fs::write(folder.join(TREE), [2; 500]).expect("a tree");

        let repository = a_repository_in(folder);

        repository
            .track(&[Tracks::Extension("glb".to_owned())])
            .expect("tracked");
        repository
            .commit_files(
                &["scene.toml", ".gitignore", ".gitattributes", ROCK, TREE].map(str::to_owned),
                "Begin",
            )
            .expect("a commit");

        let config = folder.join(".git/config");
        let mut said = fs::read_to_string(&config).expect("its config");

        said.push_str(&format!(
            "[remote \"origin\"]\n\turl = {url}\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n"
        ));
        fs::write(config, said).expect("a config");
        fs::write(folder.join(ROCK), [3; 500]).expect("a rock");
        fs::write(folder.join(TREE), [4; 500]).expect("a tree");
    })
}

fn keeps_an_old_object(folder: &Path) {
    let kept = folder.join(".git/lfs/objects/ab/cd");
    let object = kept.join(format!("abcd{}", "0".repeat(60)));

    fs::create_dir_all(&kept).expect("a folder");
    fs::write(&object, vec![7; 2 << 20]).expect("an object");
    File::options()
        .write(true)
        .open(&object)
        .expect("the object")
        .set_modified(SystemTime::now() - Duration::from_hours(24 * DAYS_NOTHING_IS_FREED))
        .expect("aged");
}

impl Driven {
    fn last_said(&self) -> String {
        self.editor
            .bench
            .messages
            .last()
            .map(|message| message.said.clone())
            .unwrap_or_default()
    }

    pub fn opens_the_menu_of(&mut self, file: &str) {
        self.right_click(self.finds(file).expect("a row"));
        self.frame(&[]);
    }

    fn asks_who_holds_what(&mut self) {
        self.click_on(LOCKS);
        self.click_on(ASKS_FOR_THEM);
        self.waits_for_git();
        self.press(Key::Escape);
    }
}

#[test]
fn a_file_another_holds_is_marked_and_told_and_taken_only_after_asking_twice() {
    let (host, url) = Host::serving(Some(&[ROCK]));

    let Some(mut driven) = rocks_and_trees("locks-taken", &url) else {
        return;
    };

    driven.shows_git();

    assert_eq!(driven.editor.bench.versions.locks, Locks::Unasked);
    assert_eq!(host.lock().heard, Vec::<String>::new());

    driven.asks_who_holds_what();

    let is_told = format!("{ROCK} is locked by {GRACE}");

    assert_eq!(driven.last_said(), "1 file is locked");
    assert!(driven.finds(&is_told).is_some(), "{:?}", driven.said());

    let takes_it = format!("{TAKES_IT} {GRACE}…");

    driven.opens_the_menu_of(ROCK);
    driven.click_on(&takes_it);

    assert!(matches!(
        &driven.editor.dialog,
        Some(Dialog::TakeALock(lock)) if lock.file == ROCK && !lock.is_ours
    ));

    driven.click_on("Cancel");
    driven.waits_for_git();

    assert_eq!(host.lock().who_holds(ROCK), Some(GRACE));

    driven.opens_the_menu_of(ROCK);
    driven.click_on(&takes_it);
    driven.click_on(TAKES_THE_LOCK);
    driven.waits_for_git();

    assert_eq!(host.lock().who_holds(ROCK), None);
    assert!(driven.finds(&is_told).is_none(), "{:?}", driven.said());
}

#[test]
fn a_file_is_locked_while_one_works_on_it_and_unlocked_by_a_press_in_git_and_in_files() {
    let (host, url) = Host::serving(Some(&[]));

    let Some(mut driven) = rocks_and_trees("locks-ours", &url) else {
        return;
    };

    driven.shows_git();
    driven.opens_the_menu_of(TREE);
    driven.click_on(LOCKED);
    driven.waits_for_git();

    let held = |driven: &Driven| {
        driven
            .editor
            .bench
            .versions
            .lock_of(&driven.folder.join(TREE))
            .map(|lock| lock.is_ours)
    };

    assert_eq!(driven.last_said(), format!("Locked {TREE}"));
    assert_eq!(host.lock().who_holds(TREE), Some(US));
    assert_eq!(held(&driven), Some(true));

    driven.brings_up(Pane::Files);
    driven.opens_the_menu_of(TREE);
    driven.click_on(UNLOCKED);
    driven.waits_for_git();

    assert_eq!(driven.last_said(), format!("Unlocked {TREE}"));
    assert_eq!(host.lock().who_holds(TREE), None);
    assert_eq!(held(&driven), None);
}

#[test]
fn a_host_that_keeps_no_locks_offers_none_and_all_else_goes_on() {
    let (_, url) = Host::serving(None);

    let Some(mut driven) = rocks_and_trees("locks-none", &url) else {
        return;
    };

    driven.shows_git();
    driven.asks_who_holds_what();

    assert_eq!(driven.editor.bench.versions.locks, Locks::NotKept);
    assert_eq!(
        driven.last_said(),
        "The host of this repository keeps no locks"
    );

    driven.opens_the_menu_of(TREE);

    assert!(driven.finds(LOCKED).is_none(), "{:?}", driven.said());
    assert_eq!(
        driven
            .editor
            .bench
            .versions
            .kind_of(&driven.folder.join(TREE)),
        Some(Kind::Modified)
    );
}

#[test]
fn large_files_no_longer_needed_are_told_and_freed_once_a_person_says_so() {
    let (_, url) = Host::serving(None);

    let Some(mut driven) = rocks_and_trees("frees", &url) else {
        return;
    };
    let old = driven.folder.join(".git/lfs/objects/ab/cd");

    keeps_an_old_object(&driven.folder);
    driven.shows_git();
    driven.click_on(LARGE_FILES);
    driven.click_on(FREES_LARGE_FILES);
    driven.waits_for_git();

    assert!(
        matches!(&driven.editor.dialog, Some(Dialog::Spare(spare)) if spare.files == 1),
        "{:?}",
        driven.editor.dialog
    );
    assert_eq!(fs::read_dir(&old).expect("a folder").count(), 1);

    driven.click_on(FREES);
    driven.waits_for_git();

    assert_eq!(driven.last_said(), "Freed 1 large file, 2.0 MB");
    assert!(fs::read_dir(&old).map_or(0, Iterator::count) == 0);

    driven.click_on(LARGE_FILES);
    driven.click_on(FREES_LARGE_FILES);
    driven.waits_for_git();

    assert_eq!(driven.editor.dialog, None);
    assert_eq!(driven.last_said(), "No large file can be freed");
}

#[test]
fn opening_a_project_makes_what_wants_a_lock_read_only_and_says_nothing_of_it() {
    let Some(mut driven) = Driven::with("locks-minded", |folder| {
        let repository = a_repository_in(folder);
        let commits = |files: &[&str]| {
            let files: Vec<String> = files.iter().map(|file| (*file).to_owned()).collect();

            repository.commit_files(&files, "Begin").expect("a commit");
        };

        fs::write(folder.join("scene.toml"), SCENE).expect("a scene");
        fs::write(folder.join("rock.glb"), b"a rock").expect("a model");
        fs::write(folder.join(".gitignore"), "library\nsettings\nsaves\n").expect("left out");
        commits(&["scene.toml", "rock.glb", ".gitignore"]);
        fs::write(folder.join(".gitattributes"), "*.glb lockable\n").expect("attributes");
        commits(&[".gitattributes"]);
    }) else {
        return;
    };

    driven.waits_for_git();

    let is_read_only = |file: &str| {
        fs::metadata(driven.folder.join(file))
            .expect("a file")
            .permissions()
            .readonly()
    };
    let changes = driven
        .editor
        .bench
        .versions
        .look
        .as_ref()
        .map(|look| look.changes.len());

    assert!(is_read_only("rock.glb"));
    assert!(!is_read_only("scene.toml"));
    assert_eq!(changes, Some(0));
    assert!(driven.editor.bench.messages.last().is_none());
}

#[test]
fn a_save_of_a_file_that_wants_a_lock_is_refused_and_says_so() {
    let Some(mut driven) = Driven::with("locks-wanted", |folder| {
        fs::write(folder.join("scene.toml"), SCENE).expect("a scene");
        a_repository_in(folder);
        fs::write(folder.join(".gitattributes"), "*.toml lockable\n").expect("attributes");
        fs::write(folder.join(".gitignore"), "library\nsettings\nsaves\n").expect("left out");
    }) else {
        return;
    };

    let path = driven.folder.join("scene.toml");
    let was = fs::read_to_string(&path).expect("the scene");
    let mut permissions = fs::metadata(&path).expect("the scene").permissions();

    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions).expect("read-only");

    driven.editor.choose("lamp").expect("a lamp");
    driven.press(Key::Delete);
    driven.press_with_control(Key::KeyS);

    let last = driven.editor.bench.messages.last().expect("a message");

    assert!(
        last.said.contains("is read-only until it is locked"),
        "{}",
        last.said
    );
    assert_eq!(fs::read_to_string(&path).expect("the scene"), was);
    assert!(driven.document().is_unsaved());

    fs::set_permissions(&path, PermissionsExt::from_mode(0o644)).expect("writable");
    driven.press_with_control(Key::KeyS);

    assert!(!driven.document().is_unsaved());
    assert_ne!(fs::read_to_string(&path).expect("the scene"), was);
}
