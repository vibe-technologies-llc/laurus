use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Read as _},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel},
    },
    thread::Builder,
    time::{Duration, SystemTime},
};

use laurus_asset::{
    BROUGHT, clips_of,
    files::{self, Lies},
};
use laurus_core::{is_named_as_a_model, span};
use laurus_runtime::{
    Language, MANIFEST, beside_each, is_a_table_of_words, is_cooked, is_made_over_a_game,
};
use laurus_scene::{
    CastFile, EffectFile, MaterialFile, Scene, SharedFile, StoryFile, folder_of_the_clips_of,
    name_of_a_made_clip,
};

use crate::glyph::Icon;

static LISTINGS: AtomicU64 = AtomicU64::new(1);

const LOOKS_EVERY: Duration = Duration::from_millis(500);
const MOST_LOOKED_AT: usize = 50_000;
const IS_NO_SCENE: [&str; 3] = ["project.toml", MANIFEST, BROUGHT];
const DEEPEST: usize = 12;
const BYTES_THAT_TELL: u64 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Scene,
    Model,
    Sound,
    Script,
    Picture,
    Video,
    Font,
    Sky,
    Table,
    Profile,
    Material,
    Effect,
    Shader,
    Values,
    Story,
    Clip,
    Data,
    Words,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Found {
    pub kind: Kind,
    pub file: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OfAVoice {
    IsThereIn {
        there: Vec<Language>,
        lacking: Vec<Language>,
    },

    IsHeardFor {
        file: String,
        language: Language,
    },
}

#[derive(Default)]
struct Listed {
    found: Vec<Found>,
    voices: BTreeMap<String, OfAVoice>,
    stand_ins: BTreeSet<String>,
    of_the_game: BTreeMap<String, OfTheGame>,
    folders_of_its_own: BTreeSet<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfTheGame {
    AsItIs,
    Changed,
}

#[derive(Default)]
pub struct Files {
    is: Listed,
    following: Option<Following>,
    roots: Vec<PathBuf>,
    revision: u64,
}

struct Following {
    refresh: SyncSender<()>,
    listed: Receiver<Listed>,
}

type Folders = BTreeMap<PathBuf, Option<SystemTime>>;

fn a_listing() -> u64 {
    LISTINGS.fetch_add(1, Ordering::Relaxed)
}

fn changed_at(folder: &Path) -> Option<SystemTime> {
    fs::metadata(folder).ok()?.modified().ok()
}

impl Kind {
    pub const ALL: [Self; 18] = [
        Self::Scene,
        Self::Model,
        Self::Sound,
        Self::Script,
        Self::Picture,
        Self::Video,
        Self::Font,
        Self::Sky,
        Self::Table,
        Self::Profile,
        Self::Material,
        Self::Effect,
        Self::Shader,
        Self::Values,
        Self::Story,
        Self::Clip,
        Self::Data,
        Self::Words,
    ];

    pub fn of(path: &Path) -> Option<Self> {
        if is_a_table_of_words(path) {
            return Some(Self::Words);
        }

        if name_of_a_made_clip(path).is_some() {
            return Some(Self::Clip);
        }

        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "toml" if IS_NO_SCENE.contains(&path.file_name()?.to_str()?) => None,
            "toml" => told_by_how_it_begins(path),
            _ if is_named_as_a_model(path) => Some(Self::Model),
            "ogg" | "opus" | "wav" | "flac" | "mp3" => Some(Self::Sound),
            "rhai" => Some(Self::Script),
            "slang" => Some(Self::Shader),

            "png" | "jpg" | "jpeg" | "webp" | "ktx2" | "dds" | "aseprite" | "ase" => {
                Some(Self::Picture)
            }

            "exr" | "hdr" => Some(Self::Sky),
            "cube" => Some(Self::Table),
            "ies" => Some(Self::Profile),
            "webm" | "mkv" => Some(Self::Video),
            "ttf" | "otf" => Some(Self::Font),
            _ => None,
        }
    }

    pub const fn named(self) -> &'static str {
        match self {
            Self::Scene => "Scenes",
            Self::Model => "Models",
            Self::Sound => "Sounds",
            Self::Script => "Scripts",
            Self::Picture => "Pictures",
            Self::Video => "Videos",
            Self::Font => "Fonts",
            Self::Sky => "Skies",
            Self::Table => "Colour tables",
            Self::Profile => "Lamp profiles",
            Self::Material => "Materials",
            Self::Effect => "Effects",
            Self::Shader => "Shaders",
            Self::Values => "Shared values",
            Self::Story => "Stories",
            Self::Clip => "Clips",
            Self::Data => "Tables of data",
            Self::Words => "Tables of words",
        }
    }

    pub const fn of_one(self) -> &'static str {
        match self {
            Self::Scene => "scene",
            Self::Model => "model",
            Self::Sound => "sound",
            Self::Script => "script",
            Self::Picture => "picture",
            Self::Video => "video",
            Self::Font => "font",
            Self::Sky => "sky",
            Self::Table => "table",
            Self::Profile => "lamp profile",
            Self::Material => "material",
            Self::Effect => "effect",
            Self::Shader => "shader",
            Self::Values => "file of shared values",
            Self::Story => "story",
            Self::Clip => "clip",
            Self::Data => "table of data",
            Self::Words => "table of words",
        }
    }

    pub const fn glyph(self) -> Icon {
        match self {
            Self::Scene => Icon::Scene,
            Self::Model => Icon::Model,
            Self::Sound => Icon::Sound,
            Self::Script | Self::Shader => Icon::Script,
            Self::Picture => Icon::Picture,
            Self::Video => Icon::Film,
            Self::Font => Icon::Font,
            Self::Sky | Self::Table => Icon::Picture,
            Self::Profile => Icon::Lamp,
            Self::Material => Icon::Ball,
            Self::Effect => Icon::Fire,
            Self::Values | Self::Data => Icon::Adjust,
            Self::Words => Icon::Font,
            Self::Story => Icon::Script,
            Self::Clip => Icon::Pose,
        }
    }

    pub const fn stands_in_a_scene(self) -> bool {
        !matches!(
            self,
            Self::Font
                | Self::Sky
                | Self::Table
                | Self::Profile
                | Self::Material
                | Self::Shader
                | Self::Values
                | Self::Clip
                | Self::Data
                | Self::Words
        )
    }

    pub const fn is_written_here(self) -> bool {
        matches!(self, Self::Script | Self::Shader)
    }

    pub const fn goes_into_a_scene(self) -> bool {
        self.stands_in_a_scene() || matches!(self, Self::Sky)
    }

    pub const fn goes_there_when_pressed(self) -> bool {
        self.goes_into_a_scene() && !matches!(self, Self::Effect)
    }
}

fn beginning_of(path: &Path) -> io::Result<String> {
    let mut beginning = Vec::new();

    files::opened(path)?
        .take(BYTES_THAT_TELL)
        .read_to_end(&mut beginning)?;

    Ok(String::from_utf8_lossy(&beginning).into_owned())
}

fn says_something(beginning: &str) -> bool {
    beginning
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'))
        .is_some_and(|line| line.starts_with('[') || line.contains('='))
}

fn told_by_how_it_begins(path: &Path) -> Option<Kind> {
    let Ok(beginning) = beginning_of(path) else {
        return Some(Kind::Scene);
    };

    if MaterialFile::is_one(&beginning) {
        Some(Kind::Material)
    } else if SharedFile::is_one(&beginning) {
        Some(Kind::Values)
    } else if StoryFile::is_one(&beginning) || CastFile::is_one(&beginning) {
        Some(Kind::Story)
    } else if EffectFile::is_one(&beginning) {
        Some(Kind::Effect)
    } else if !Scene::is_one(&beginning) && says_something(&beginning) {
        Some(Kind::Data)
    } else {
        Some(Kind::Scene)
    }
}

pub fn is_a_story(path: &Path) -> bool {
    beginning_of(path).is_ok_and(|beginning| StoryFile::is_one(&beginning))
}

pub fn relative(root: &Path, path: &Path) -> Option<String> {
    let parts = path
        .strip_prefix(root)
        .ok()?
        .components()
        .map(|part| part.as_os_str().to_str())
        .collect::<Option<Vec<_>>>()?;

    Some(parts.join("/"))
}

fn laid_over(root: &Path) -> Vec<Found> {
    files::laid_over(root)
        .into_iter()
        .flat_map(|laid| {
            let under = root.join(&laid.under);

            laid.names.into_iter().filter_map(move |name| {
                let path = under.join(&name);

                Some(Found {
                    kind: Kind::of(&path)?,
                    file: relative(root, &path)?,
                })
            })
        })
        .collect()
}

fn beneath(root: &Path) -> Vec<(Found, OfTheGame)> {
    if !is_made_over_a_game(root) {
        return Vec::new();
    }

    files::names_under(root)
        .into_iter()
        .filter(|name| !is_cooked(name))
        .take(MOST_LOOKED_AT)
        .filter_map(|file| {
            let path = root.join(&file);

            let is = match files::lies(&path)? {
                Lies::InTheFolder => return None,
                Lies::Made => OfTheGame::Changed,
                Lies::Beneath => OfTheGame::AsItIs,
            };

            Some((
                Found {
                    kind: Kind::of(&path)?,
                    file,
                },
                is,
            ))
        })
        .collect()
}

fn voices_among(found: &[Found]) -> BTreeMap<String, OfAVoice> {
    let heard = found
        .iter()
        .filter(|found| matches!(found.kind, Kind::Sound | Kind::Video))
        .map(|found| found.file.clone())
        .collect();
    let voiced = beside_each(&heard);
    let of_the_game: BTreeSet<Language> =
        voiced.values().flat_map(BTreeMap::keys).copied().collect();

    let named = voiced.iter().map(|(file, voices)| {
        let (there, lacking) = of_the_game
            .iter()
            .partition(|language| voices.contains_key(*language));

        (file.clone(), OfAVoice::IsThereIn { there, lacking })
    });
    let heard_for_them = voiced.iter().flat_map(|(file, voices)| {
        voices.iter().map(move |(language, voice)| {
            (
                voice.clone(),
                OfAVoice::IsHeardFor {
                    file: file.clone(),
                    language,
                },
            )
        })
    });

    named.chain(heard_for_them).collect()
}

fn stand_ins_among(roots: &[&Path], found: &[Found]) -> BTreeSet<String> {
    let models: BTreeMap<String, &str> = found
        .iter()
        .filter(|found| found.kind == Kind::Model)
        .map(|found| (folder_of_the_clips_of(&found.file), found.file.as_str()))
        .collect();
    let mut came_with = BTreeMap::<&str, Vec<String>>::new();

    found
        .iter()
        .filter(|found| found.kind == Kind::Clip)
        .filter(|found| {
            let Some((folder, _)) = found.file.rsplit_once('/') else {
                return false;
            };
            let Some(model) = models.get(folder) else {
                return false;
            };
            let name = name_of_a_made_clip(Path::new(&found.file));
            let clips = came_with.entry(model).or_insert_with(|| {
                roots
                    .iter()
                    .map(|root| root.join(model))
                    .find(|path| files::is_file(path))
                    .and_then(|path| clips_of(&path).ok().flatten())
                    .unwrap_or_default()
            });

            name.is_some_and(|name| clips.iter().any(|clip| clip == name))
        })
        .map(|found| found.file.clone())
        .collect()
}

fn listed(roots: &[&Path]) -> (Listed, Folders) {
    let mut left = MOST_LOOKED_AT;
    let mut found = Vec::new();
    let mut seen = Folders::new();
    let mut of_the_game = BTreeMap::new();

    'roots: for &root in roots {
        found.extend(laid_over(root));

        for (one, is) in beneath(root) {
            of_the_game.insert(one.file.clone(), is);
            found.push(one);
        }

        let mut folders = vec![(root.to_owned(), 0)];

        while let Some((folder, depth)) = folders.pop() {
            seen.insert(folder.clone(), changed_at(&folder));

            let Ok(entries) = fs::read_dir(&folder) else {
                continue;
            };

            for entry in entries.flatten() {
                if left == 0 {
                    tracing::warn!(folder = %root.display(), "there are more files than are listed");
                    break 'roots;
                }

                left -= 1;

                if entry.file_name().as_encoded_bytes().starts_with(b".") {
                    continue;
                }

                let path = entry.path();
                let Ok(kind) = entry.file_type() else {
                    continue;
                };

                if kind.is_dir() {
                    if depth < DEEPEST {
                        folders.push((path, depth + 1));
                    }
                } else if kind.is_file()
                    && let (Some(kind), Some(file)) = (Kind::of(&path), relative(root, &path))
                {
                    found.push(Found { kind, file });
                }
            }
        }
    }

    found.sort();
    found.dedup();

    let folders_of_its_own = found
        .iter()
        .filter(|found| of_the_game.get(&found.file) != Some(&OfTheGame::AsItIs))
        .flat_map(|found| {
            found
                .file
                .match_indices('/')
                .map(|(at, _)| &found.file[..at])
        })
        .map(str::to_owned)
        .collect();

    let voices = voices_among(&found);

    let stand_ins = stand_ins_among(roots, &found);

    (
        Listed {
            found,
            voices,
            stand_ins,
            of_the_game,
            folders_of_its_own,
        },
        seen,
    )
}

pub fn scripts_under(root: &Path) -> Vec<(String, PathBuf)> {
    listed(&[root])
        .0
        .found
        .into_iter()
        .filter(|found| found.kind.is_written_here())
        .map(|found| {
            let path = root.join(&found.file);

            (found.file, path)
        })
        .collect()
}

impl Following {
    fn start(roots: &[&Path], mut seen: Folders) -> Option<Self> {
        let roots: Vec<PathBuf> = roots.iter().map(|root| root.to_path_buf()).collect();
        let (refresh, asked) = sync_channel(1);
        let (send, received) = sync_channel(1);

        let started = Builder::new()
            .name("laurus-files".to_owned())
            .spawn(move || {
                let roots: Vec<&Path> = roots.iter().map(PathBuf::as_path).collect();

                loop {
                    match asked.recv_timeout(LOOKS_EVERY) {
                        Err(RecvTimeoutError::Disconnected) => return,

                        Err(RecvTimeoutError::Timeout)
                            if seen.iter().all(|(path, when)| changed_at(path) == *when) =>
                        {
                            continue;
                        }

                        Ok(()) | Err(RecvTimeoutError::Timeout) => {}
                    }

                    let (is, folders) = {
                        let _listing = span("list the files");

                        listed(&roots)
                    };

                    seen = folders;

                    if send.send(is).is_err() {
                        return;
                    }
                }
            });

        if let Err(error) = started {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "the file list could not be followed"
            );

            return None;
        }

        Some(Self {
            refresh,
            listed: received,
        })
    }
}

impl Files {
    pub fn within(folders: &[&Path]) -> Self {
        Self {
            is: listed(folders).0,
            following: None,
            roots: folders.iter().map(|root| root.to_path_buf()).collect(),
            revision: a_listing(),
        }
    }

    pub fn following(folders: &[&Path]) -> Self {
        let mut roots = Vec::new();

        for &root in folders {
            if !roots.contains(&root) {
                roots.push(root);
            }
        }

        let (is, seen) = listed(&roots);

        Self {
            is,
            following: Following::start(&roots, seen),
            roots: roots.into_iter().map(Path::to_owned).collect(),
            revision: a_listing(),
        }
    }

    pub fn is_of_the_game(&self, file: &str) -> Option<OfTheGame> {
        self.is.of_the_game.get(file).copied()
    }

    pub fn is_a_folder_of_the_game_alone(&self, folder: &str) -> bool {
        !self.is.of_the_game.is_empty() && !self.is.folders_of_its_own.contains(folder)
    }

    pub fn look_again(&mut self) {
        if let Some(following) = &self.following {
            following.refresh.try_send(()).ok();
        } else {
            let roots = self.roots.iter().map(PathBuf::as_path).collect::<Vec<_>>();

            self.is = listed(&roots).0;
            self.revision = a_listing();
        }
    }

    pub fn follow(&mut self) {
        if let Some(following) = &self.following
            && let Ok(is) = following.listed.try_recv()
        {
            self.is = is;
            self.revision = a_listing();
        }
    }

    pub const fn revision(&self) -> u64 {
        self.revision
    }

    pub fn all(&self) -> impl Iterator<Item = &Found> {
        self.is.found.iter()
    }

    pub fn of(&self, kind: Kind) -> impl Iterator<Item = &Found> {
        self.is.found.iter().filter(move |found| found.kind == kind)
    }

    pub fn stands_in_for_a_clip_of_its_model(&self, file: &str) -> bool {
        self.is.stand_ins.contains(file)
    }

    pub fn voices_of(&self, file: &str) -> Option<&OfAVoice> {
        self.is.voices.get(file)
    }

    pub fn path_of(&self, found: &Found) -> Option<PathBuf> {
        self.roots
            .iter()
            .map(|root| root.join(&found.file))
            .find(|path| files::is_file(path))
    }
}

#[cfg(test)]
mod tests {
    use std::{
        env, fs, process, thread,
        time::{Duration, Instant},
    };

    use laurus_asset::{
        Pack, Packing,
        files::{self, Laying},
    };

    use super::{Files, Found, Kind, OfAVoice};

    #[test]
    fn files_are_found_by_what_a_scene_would_call_them() {
        let folder = env::temp_dir().join(format!("laurus-editor-files-{}", process::id()));

        fs::create_dir_all(folder.join("a/b")).expect("a folder");
        fs::create_dir_all(folder.join("fonts")).expect("a folder");

        for file in [
            "a/b/Chair.GLB",
            "a/b/chair.bin",
            "a/b/rock.mtl",
            "a/b/rock.obj",
            "a/b/walk.FBX",
            "hum.ogg",
            "hymn.opus",
            "a/intro.WebM",
            "a/outro.mkv",
            "fonts/Serif.TTF",
            "fonts/sans.otf",
            ".hidden.ogg",
        ] {
            fs::write(folder.join(file), []).expect("a file");
        }

        let files = Files::within(&[&folder, &folder, &folder.join("nowhere")]);

        assert_eq!(
            files.of(Kind::Model).collect::<Vec<_>>(),
            [
                &Found {
                    kind: Kind::Model,
                    file: "a/b/Chair.GLB".to_owned(),
                },
                &Found {
                    kind: Kind::Model,
                    file: "a/b/rock.obj".to_owned(),
                },
                &Found {
                    kind: Kind::Model,
                    file: "a/b/walk.FBX".to_owned(),
                }
            ]
        );
        assert_eq!(files.of(Kind::Sound).count(), 2);
        assert_eq!(files.of(Kind::Script).count(), 0);
        assert_eq!(files.of(Kind::Video).count(), 2);
        assert_eq!(files.of(Kind::Font).count(), 2);

        fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_sound_says_which_languages_lie_beside_it_and_which_of_the_games_do_not() {
        let folder = env::temp_dir().join(format!("laurus-editor-voices-{}", process::id()));

        fs::create_dir_all(folder.join("said")).expect("a folder");

        for file in [
            "said/hello.ogg",
            "said/hello.de.ogg",
            "said/hello.fr.opus",
            "said/bye.ogg",
            "said/bye.de.ogg",
            "hum.ogg",
            "hum.low.ogg",
        ] {
            fs::write(folder.join(file), []).expect("a file");
        }

        let files = Files::within(&[&folder]);

        assert_eq!(
            files.voices_of("said/hello.ogg"),
            Some(&OfAVoice::IsThereIn {
                there: vec!["de", "fr"],
                lacking: Vec::new(),
            })
        );
        assert_eq!(
            files.voices_of("said/bye.ogg"),
            Some(&OfAVoice::IsThereIn {
                there: vec!["de"],
                lacking: vec!["fr"],
            })
        );
        assert_eq!(
            files.voices_of("said/hello.fr.opus"),
            Some(&OfAVoice::IsHeardFor {
                file: "said/hello.ogg".to_owned(),
                language: "fr",
            })
        );
        assert_eq!(files.voices_of("hum.ogg"), None);
        assert_eq!(files.voices_of("hum.low.ogg"), None);

        fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn every_kind_of_file_a_picture_is_read_from_is_offered_as_one() {
        for file in [
            "a.png",
            "a.JPG",
            "a.jpeg",
            "a.webp",
            "a.ktx2",
            "a.dds",
            "a.aseprite",
            "a.ase",
        ] {
            assert_eq!(Kind::of(file.as_ref()), Some(Kind::Picture), "{file}");
        }
    }

    #[test]
    fn a_picture_of_a_sky_is_told_from_a_picture_and_goes_into_a_scene_standing_nowhere() {
        for file in ["noon.hdr", "noon.EXR"] {
            assert_eq!(Kind::of(file.as_ref()), Some(Kind::Sky), "{file}");
        }

        assert!(!Kind::Sky.stands_in_a_scene());
        assert!(Kind::Sky.goes_into_a_scene());
        assert!(!Kind::Font.goes_into_a_scene());
    }

    #[test]
    fn a_table_of_colours_is_a_kind_of_its_own_and_stands_nowhere() {
        for file in ["dusk.cube", "looks/Film.CUBE"] {
            assert_eq!(Kind::of(file.as_ref()), Some(Kind::Table), "{file}");
        }

        assert!(!Kind::Table.stands_in_a_scene());
    }

    #[test]
    fn a_profile_of_a_lamp_is_a_kind_of_its_own_and_stands_nowhere() {
        for file in ["downlight.ies", "lamps/Street.IES"] {
            assert_eq!(Kind::of(file.as_ref()), Some(Kind::Profile), "{file}");
        }

        assert!(!Kind::Profile.stands_in_a_scene());
    }

    #[test]
    fn a_toml_file_that_says_it_is_no_scene_is_a_table_of_data() {
        let folder = env::temp_dir().join(format!("laurus-files-data-{}", process::id()));

        fs::create_dir_all(&folder).expect("a folder");
        fs::write(folder.join("prices.toml"), "apple = 2\n").expect("a table");
        fs::write(
            folder.join("hall.toml"),
            "laurus = \"scene\"\nversion = 1\n",
        )
        .expect("a scene");

        let kinds = ["prices.toml", "hall.toml"].map(|file| Kind::of(&folder.join(file)));

        fs::remove_dir_all(&folder).ok();

        assert_eq!(kinds, [Some(Kind::Data), Some(Kind::Scene)]);
        assert!(!Kind::Data.goes_into_a_scene());
    }

    #[test]
    fn a_table_of_words_is_no_scene_and_a_scene_called_as_one_is() {
        let kind = |file: &str| Kind::of(file.as_ref());

        assert_eq!(kind("market/words/ar.toml"), Some(Kind::Words));
        assert_eq!(kind("market/words/hall.toml"), Some(Kind::Scene));
        assert_eq!(kind("market/ar.toml"), Some(Kind::Scene));
        assert_eq!(kind("market/fox.clips/leap.toml"), Some(Kind::Clip));
    }

    #[test]
    fn the_files_of_a_pack_laid_in_a_folder_are_listed_where_they_are_read() {
        let folder = env::temp_dir().join(format!("laurus-editor-laid-{}", process::id()));
        let pack = folder.join("packs/forest.laurus");

        fs::create_dir_all(folder.join("packs")).expect("a folder");
        fs::write(folder.join("hum.ogg"), "a hum").expect("a sound");
        Pack::written_with(
            &pack,
            &[Packing {
                name: "sounds/wind.ogg".to_owned(),
                from: folder.join("hum.ogg"),
            }],
            &[("pack.toml", b"laurus = \"pack\"\nversion = 1\n")],
        )
        .expect("a pack");

        let unlaid = Files::within(&[&folder]);

        files::lay(
            &folder,
            &[Laying {
                under: "packs/forest".into(),
                pack,
            }],
        );

        let laid = Files::within(&[&folder]);
        let sounds = |files: &Files| {
            files
                .of(Kind::Sound)
                .map(|found| found.file.clone())
                .collect::<Vec<_>>()
        };

        assert_eq!(sounds(&unlaid), ["hum.ogg"]);
        assert_eq!(sounds(&laid), ["hum.ogg", "packs/forest/sounds/wind.ogg"]);
        assert_eq!(laid.of(Kind::Scene).count(), 0);

        fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn new_folders_renames_and_deletions_reach_the_list_while_the_editor_is_open() {
        let root = env::temp_dir().join(format!("laurus-files-{}-0", process::id()));
        let mut files = Files::following(&[&root, &root]);
        let until = |files: &mut Files, names: &[&str]| {
            let began = Instant::now();

            loop {
                files.follow();

                let found: Vec<_> = files
                    .of(Kind::Script)
                    .map(|file| file.file.as_str())
                    .collect();

                if found == names {
                    return;
                }

                assert!(
                    began.elapsed() < Duration::from_secs(8),
                    "found {found:?}, expected {names:?}"
                );

                thread::sleep(Duration::from_millis(20));
            }
        };

        fs::create_dir_all(root.join("scripts")).expect("a new folder");
        fs::write(root.join("scripts/first.rhai"), []).expect("a script");
        until(&mut files, &["scripts/first.rhai"]);

        fs::rename(
            root.join("scripts/first.rhai"),
            root.join("scripts/second.rhai"),
        )
        .expect("renamed");
        until(&mut files, &["scripts/second.rhai"]);

        fs::remove_dir_all(&root).expect("removed");
        until(&mut files, &[]);
    }
}
