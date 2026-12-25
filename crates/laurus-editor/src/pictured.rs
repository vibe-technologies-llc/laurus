use std::{
    collections::BTreeMap,
    fmt,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, Sender, TryRecvError, channel},
    thread::{Builder, JoinHandle},
    time::SystemTime,
};

use egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions, Vec2, vec2};
use laurus_asset::{Library, Made, Wanted, files, links_of, shown_in_srgb};
use laurus_core::span;
use laurus_runtime::{Error as Unrun, Gpu, MaterialDrafts, Portraits, Roots, SharedValues};

use crate::{files::Kind, panels::packs::shrunk};

const MOST_BYTES_OF_A_PICTURE: u64 = 1 << 26;
const MOST_BYTES_SHOWN: usize = 64 << 20;
const MOST_TEXELS_ACROSS: u32 = 256;
const MOST_TEXELS_ACROSS_A_SKY: u32 = 2 * MOST_TEXELS_ACROSS;
const BYTES_OF_A_TEXEL: usize = 4;
const SECONDS_BEFORE_IT_IS_LOOKED_AT_AGAIN: f64 = 1.0;
const SHRINKS_PICTURES: &str = "laurus-pictures";
const DRAWS_PORTRAITS: &str = "laurus-portraits";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unpictured {
    TooLarge { bytes: u64 },
    Unread,
    NoPicture,
    NoSky,
    TooWideASky { across: u32, most: u32 },
    NoModel,
    NoVideo,
    NoMaterial,
    NothingSeen,
    NotDrawn,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    Icon,
    Picture { texture: TextureId, size: Vec2 },
    Unpictured(Unpictured),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    pub file: String,
    pub drafts: MaterialDrafts,
    pub shared: Option<SharedValues>,
    pub on: Option<PathBuf>,
}

struct Fitted {
    fit: Fit,
    links: Vec<PathBuf>,
    written: Option<SystemTime>,
    is: Is,
}

#[derive(Default)]
struct FittingRoom {
    fitted: Option<Fitted>,
    is_asked: bool,
    looked_at: f64,
    shown_in: u64,
}

#[derive(Clone)]
struct AsAMaterial {
    fit: Fit,
    roots: Roots,
}

struct Answer {
    made: Option<Made>,
    links: Vec<PathBuf>,
    image: Result<ColorImage, Unpictured>,
}

enum Whose {
    Tile(PathBuf),
    Fit(Fit),
}

struct Asked {
    path: PathBuf,
    written: Option<SystemTime>,
    worn: Option<AsAMaterial>,
    is_a_fit: bool,
}

struct Came {
    whose: Whose,
    written: Option<SystemTime>,
    answer: Answer,
}

struct Worker {
    asks: Sender<Asked>,
    came: Receiver<Came>,
    thread: JoinHandle<()>,
    wanted: Wanted,
}

enum Is {
    Coming,
    Shown {
        texture: TextureHandle,
        bytes: usize,
    },
    Unpictured(Unpictured),
}

struct Held {
    links: Vec<PathBuf>,
    written: Option<SystemTime>,
    answered: Option<Option<SystemTime>>,
    is_asked: bool,
    looked_at: f64,
    shown_in: u64,
    is: Is,
}

pub struct Pictured {
    held: BTreeMap<PathBuf, Held>,
    most_bytes: usize,
    frame: u64,
    lent: Option<(Gpu, PathBuf)>,
    pictures: Option<Worker>,
    portraits: Option<Worker>,
    fitting: BTreeMap<String, FittingRoom>,
    #[cfg(test)]
    pub made: Vec<Made>,
}

impl Default for Pictured {
    fn default() -> Self {
        Self {
            held: BTreeMap::new(),
            most_bytes: MOST_BYTES_SHOWN,
            frame: 0,
            lent: None,
            pictures: None,
            portraits: None,
            fitting: BTreeMap::new(),
            #[cfg(test)]
            made: Vec::new(),
        }
    }
}

impl fmt::Display for Unpictured {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { bytes } => write!(
                formatter,
                "at {} MiB it is too large to be shown",
                bytes >> 20
            ),
            Self::Unread => formatter.write_str("it cannot be read"),
            Self::NoPicture => formatter.write_str("it is no picture that can be read"),
            Self::NoSky => formatter.write_str("it is no whole sky that can be read"),
            Self::TooWideASky { across, most } => write!(
                formatter,
                "at {across} texels across it is wider than a sky may be, {most}"
            ),
            Self::NoModel => formatter.write_str("it is no model that can be read"),
            Self::NoVideo => formatter.write_str("it is no video that can be read"),
            Self::NoMaterial => formatter.write_str("it is no material that makes sense"),
            Self::NothingSeen => formatter.write_str("it holds nothing that can be seen"),
            Self::NotDrawn => formatter.write_str("it could not be drawn"),
        }
    }
}

fn sky_of(path: &Path, library: &Library) -> Answer {
    let (made, image) = match library.portrait_of_a_sky(path) {
        Ok(cooked) => (
            Some(cooked.made),
            Ok(shrunk(&cooked.it, MOST_TEXELS_ACROSS_A_SKY)),
        ),

        Err(error) => {
            tracing::debug!(
                error = &error as &dyn std::error::Error,
                sky = %path.display(),
                "a sky among the files cannot be shown"
            );

            (None, Err(unseen_in_a_sky(&error)))
        }
    };

    Answer {
        made,
        links: Vec::new(),
        image,
    }
}

const fn unseen_in_a_sky(error: &laurus_asset::Error) -> Unpictured {
    match error {
        laurus_asset::Error::Reading { .. } => Unpictured::Unread,
        laurus_asset::Error::TooLarge { bytes, .. } => Unpictured::TooLarge { bytes: *bytes },

        laurus_asset::Error::SkyTooWide { width, most } => Unpictured::TooWideASky {
            across: *width,
            most: *most,
        },

        _ => Unpictured::NoSky,
    }
}

fn picture_of(path: &Path) -> Answer {
    let shrunk_down = || {
        let bytes = files::bytes_of(path).map_err(|_| Unpictured::Unread)?;

        if bytes > MOST_BYTES_OF_A_PICTURE {
            return Err(Unpictured::TooLarge { bytes });
        }

        let read = files::read(path).map_err(|_| Unpictured::Unread)?;
        let picture = shown_in_srgb(&read).map_err(|error| {
            tracing::debug!(
                error = &error as &dyn std::error::Error,
                picture = %path.display(),
                "a picture among the files cannot be shown"
            );

            Unpictured::NoPicture
        })?;

        Ok(shrunk(&picture, MOST_TEXELS_ACROSS))
    };

    Answer {
        made: None,
        links: Vec::new(),
        image: shrunk_down(),
    }
}

fn written_of(path: &Path, links: &[PathBuf]) -> Option<SystemTime> {
    links
        .iter()
        .filter_map(|link| files::when_written(link))
        .chain(files::when_written(path))
        .max()
}

fn unpictured_by(error: &Unrun) -> Unpictured {
    match error {
        Unrun::Asset { .. } => Unpictured::NoModel,
        Unrun::Material { .. }
        | Unrun::ReadingAMaterial { .. }
        | Unrun::MaterialTooLarge { .. }
        | Unrun::NoSuchFile { .. } => Unpictured::NoMaterial,
        Unrun::Film { .. } => Unpictured::NoVideo,
        Unrun::NothingToPortray { .. } => Unpictured::NothingSeen,
        _ => Unpictured::NotDrawn,
    }
}

fn portrayed(portraits: &mut Portraits, path: &Path) -> Answer {
    let links = links_of(path).unwrap_or_default();

    match portraits.of(path) {
        Ok(portrait) => Answer {
            made: Some(portrait.made),
            links,
            image: Ok(shrunk(&portrait.picture, MOST_TEXELS_ACROSS)),
        },

        Err(error) => {
            tracing::debug!(
                error = &error as &dyn std::error::Error,
                model = %path.display(),
                "a model among the files cannot be shown"
            );

            Answer {
                made: None,
                links,
                image: Err(unpictured_by(&error)),
            }
        }
    }
}

fn worn_by_a_ball(portraits: &mut Portraits, AsAMaterial { fit, roots }: &AsAMaterial) -> Answer {
    let shared = fit
        .shared
        .clone()
        .unwrap_or_else(|| SharedValues::of(roots));
    let from = (&fit.drafts, roots, &shared);

    match portraits.of_a_material(&fit.file, from, fit.on.as_deref()) {
        Ok(fitting) => Answer {
            made: None,
            links: fitting.made_of,
            image: Ok(shrunk(&fitting.picture, MOST_TEXELS_ACROSS)),
        },

        Err(error) => {
            tracing::debug!(
                error = &error as &dyn std::error::Error,
                material = fit.file,
                "a material cannot be shown"
            );

            Answer {
                made: None,
                links: Vec::new(),
                image: Err(unpictured_by(&error)),
            }
        }
    }
}

fn filmed(portraits: &mut Portraits, path: &Path) -> Answer {
    let image = portraits
        .of_a_film(path)
        .map(|still| shrunk(&still, MOST_TEXELS_ACROSS))
        .map_err(|error| {
            tracing::debug!(
                error = &error as &dyn std::error::Error,
                video = %path.display(),
                "a video among the files cannot be shown"
            );

            unpictured_by(&error)
        });

    Answer {
        made: None,
        links: Vec::new(),
        image,
    }
}

fn started<Work>(
    name: &str,
    wanted: Wanted,
    makes: impl FnOnce() -> Work + Send + 'static,
) -> Option<Worker>
where
    Work: FnMut(&Asked) -> Answer,
{
    let (asks, asked) = channel::<Asked>();
    let (gives, came) = channel();

    let started = Builder::new().name(name.to_owned()).spawn(move || {
        let mut work = makes();
        let mut waiting = Vec::new();

        loop {
            match asked.try_recv() {
                Ok(next) => {
                    waiting.push(next);

                    continue;
                }

                Err(TryRecvError::Disconnected) => return,
                Err(TryRecvError::Empty) => {}
            }

            let next = match waiting.pop() {
                Some(next) => next,

                None => match asked.recv() {
                    Ok(next) => next,
                    Err(_) => return,
                },
            };

            let answer = {
                let _picturing = span("picture a file");

                work(&next)
            };
            let whose = match next.worn {
                Some(worn) if next.is_a_fit => Whose::Fit(worn.fit),
                _ => Whose::Tile(next.path),
            };

            let came = Came {
                whose,
                written: next.written,
                answer,
            };

            if gives.send(came).is_err() {
                return;
            }
        }
    });

    match started {
        Ok(thread) => Some(Worker {
            asks,
            came,
            thread,
            wanted,
        }),

        Err(error) => {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "the pictures of the files are not shown"
            );

            None
        }
    }
}

impl Pictured {
    pub fn lent(&mut self, gpu: &Gpu, library: &Path) {
        if self.lent.is_none() {
            self.lent = Some((gpu.clone(), library.to_owned()));
        }
    }

    #[cfg(test)]
    pub const fn holds_at_most(&mut self, bytes: usize) {
        self.most_bytes = bytes;
    }

    #[cfg(test)]
    pub fn holds(&self, path: &Path) -> bool {
        self.held
            .get(path)
            .is_some_and(|held| matches!(held.is, Is::Shown { .. }))
    }

    pub fn is_waiting(&self) -> bool {
        self.fitting.values().any(|room| room.is_asked)
            || self.held.values().any(|held| held.is_asked)
    }

    fn worker(&mut self, kind: Kind) -> Option<&Worker> {
        match kind {
            Kind::Picture | Kind::Sky => {
                if self.pictures.is_none()
                    && let Some((_, library)) = &self.lent
                {
                    let library = Library::in_folder(library);

                    self.pictures = started(SHRINKS_PICTURES, Wanted::default(), move || {
                        move |asked: &Asked| match Kind::of(&asked.path) {
                            Some(Kind::Sky) => sky_of(&asked.path, &library),
                            _ => picture_of(&asked.path),
                        }
                    });
                }

                self.pictures.as_ref()
            }

            Kind::Model | Kind::Video | Kind::Material => {
                if self.portraits.is_none()
                    && let Some((gpu, library)) = self.lent.clone()
                {
                    let wanted = Wanted::default();
                    let given = wanted.clone();

                    self.portraits = started(DRAWS_PORTRAITS, wanted, move || {
                        let mut portraits = Portraits::new(&gpu, &library, given);

                        move |asked: &Asked| match (&asked.worn, Kind::of(&asked.path)) {
                            (Some(worn), _) => worn_by_a_ball(&mut portraits, worn),
                            (None, Some(Kind::Video)) => filmed(&mut portraits, &asked.path),
                            (None, _) => portrayed(&mut portraits, &asked.path),
                        }
                    });
                }

                self.portraits.as_ref()
            }

            Kind::Scene
            | Kind::Clip
            | Kind::Sound
            | Kind::Script
            | Kind::Font
            | Kind::Table
            | Kind::Profile
            | Kind::Effect
            | Kind::Shader
            | Kind::Values
            | Kind::Story
            | Kind::Data
            | Kind::Words => None,
        }
    }

    pub fn hears(&mut self, context: &Context) {
        self.frame += 1;

        let came: Vec<Came> = [&self.pictures, &self.portraits]
            .into_iter()
            .flatten()
            .flat_map(|worker| worker.came.try_iter())
            .collect();

        for came in came {
            self.takes(context, came);
        }

        self.fitting
            .retain(|_, room| room.is_asked || room.shown_in + 1 >= self.frame);
        self.keeps_within_its_bytes();
    }

    fn takes(&mut self, context: &Context, came: Came) {
        let Came {
            whose,
            written,
            answer,
        } = came;

        let path = match whose {
            Whose::Tile(path) => path,

            Whose::Fit(fit) => {
                if let Some(room) = self.fitting.get_mut(&fit.file) {
                    room.takes(context, fit, answer);
                }

                return;
            }
        };

        let Some(held) = self.held.get_mut(&path) else {
            return;
        };

        if answer.made == Some(Made::JustNow) {
            tracing::debug!(
                model = %path.display(),
                "a portrait was drawn and kept beside the library"
            );
        }

        #[cfg(test)]
        self.made.extend(answer.made);

        let is_of_what_was_asked = written == held.written;

        held.links = answer.links;

        let written_now = written_of(&path, &held.links);

        held.is_asked = false;
        held.answered = Some(if is_of_what_was_asked {
            written_now
        } else {
            written
        });
        held.written = written_now;

        match answer.image {
            Ok(image) => {
                held.is = shown(context, format!("file {}", path.display()), image);
            }

            Err(unpictured) => {
                if !matches!(held.is, Is::Shown { .. }) || is_of_what_was_asked {
                    held.is = Is::Unpictured(unpictured);
                }
            }
        }
    }

    fn keeps_within_its_bytes(&mut self) {
        let mut bytes: usize = self.held.values().map(Held::bytes).sum();

        if bytes <= self.most_bytes {
            return;
        }

        let mut by_when_shown: Vec<(u64, PathBuf)> = self
            .held
            .iter()
            .filter(|(_, held)| held.bytes() > 0 && held.shown_in + 1 < self.frame)
            .map(|(path, held)| (held.shown_in, path.clone()))
            .collect();

        by_when_shown.sort();

        for (_, path) in by_when_shown {
            if bytes <= self.most_bytes {
                break;
            }

            if let Some(held) = self.held.remove(&path) {
                bytes -= held.bytes();
            }
        }
    }

    pub fn look(&mut self, now: f64, path: &Path, kind: Kind) -> Look {
        if !matches!(kind, Kind::Picture | Kind::Model | Kind::Video | Kind::Sky) {
            return Look::Icon;
        }

        self.seen(now, path, kind, || None)
    }

    pub fn look_of_a_material(
        &mut self,
        now: f64,
        path: &Path,
        (file, roots): (&str, impl FnOnce() -> Option<Roots>),
    ) -> Look {
        self.seen(now, path, Kind::Material, || {
            Some(AsAMaterial {
                fit: Fit {
                    file: file.to_owned(),
                    drafts: MaterialDrafts::new(),
                    shared: None,
                    on: None,
                },
                roots: roots()?,
            })
        })
    }

    fn seen(
        &mut self,
        now: f64,
        path: &Path,
        kind: Kind,
        worn: impl FnOnce() -> Option<AsAMaterial>,
    ) -> Look {
        let frame = self.frame;
        let held = self.held.entry(path.to_owned()).or_insert_with(|| Held {
            links: Vec::new(),
            written: written_of(path, &[]),
            answered: None,
            is_asked: false,
            looked_at: now,
            shown_in: frame,
            is: Is::Coming,
        });

        held.shown_in = frame;

        if now - held.looked_at >= SECONDS_BEFORE_IT_IS_LOOKED_AT_AGAIN {
            held.looked_at = now;
            held.written = written_of(path, &held.links);
        }

        let look = held.is.look();
        let is_to_be_asked = !held.is_asked && held.answered != Some(held.written);
        let written = held.written;

        if is_to_be_asked
            && let Some(worker) = self.worker(kind)
            && worker
                .asks
                .send(Asked {
                    path: path.to_owned(),
                    written,
                    worn: worn(),
                    is_a_fit: false,
                })
                .is_ok()
            && let Some(held) = self.held.get_mut(path)
        {
            held.is_asked = true;
        }

        look
    }

    pub fn fits(&mut self, now: f64, fit: Fit, roots: &Roots) -> Look {
        let frame = self.frame;
        let file = fit.file.clone();
        let room = self.fitting.entry(file.clone()).or_default();

        room.shown_in = frame;

        let is_to_be_asked = room.lacks(now, &fit);
        let look = room.look(&fit);

        if is_to_be_asked && let Some(worker) = self.worker(Kind::Material) {
            let asked = Asked {
                path: PathBuf::new(),
                written: None,
                worn: Some(AsAMaterial {
                    fit,
                    roots: roots.clone(),
                }),
                is_a_fit: true,
            };

            let is_asked = worker.asks.send(asked).is_ok();

            if let Some(room) = self.fitting.get_mut(&file) {
                room.is_asked = is_asked;
            }
        }

        look
    }
}

impl FittingRoom {
    fn lacks(&mut self, now: f64, fit: &Fit) -> bool {
        if self.is_asked {
            return false;
        }

        let Some(fitted) = &self.fitted else {
            return true;
        };

        if fitted.fit != *fit {
            return true;
        }

        if now - self.looked_at < SECONDS_BEFORE_IT_IS_LOOKED_AT_AGAIN {
            return false;
        }

        self.looked_at = now;

        written_of(Path::new(""), &fitted.links) != fitted.written
    }

    fn look(&self, fit: &Fit) -> Look {
        self.fitted
            .as_ref()
            .filter(|fitted| fitted.fit.file == fit.file)
            .map_or(Look::Icon, |fitted| fitted.is.look())
    }

    fn takes(&mut self, context: &Context, fit: Fit, answer: Answer) {
        self.is_asked = false;

        let is = match answer.image {
            Ok(image) => shown(context, format!("the material {}", fit.file), image),
            Err(unpictured) => Is::Unpictured(unpictured),
        };

        self.fitted = Some(Fitted {
            written: written_of(Path::new(""), &answer.links),
            links: answer.links,
            fit,
            is,
        });
    }
}

fn shown(context: &Context, named: impl Into<String>, image: ColorImage) -> Is {
    let bytes = image.width() * image.height() * BYTES_OF_A_TEXEL;

    Is::Shown {
        texture: context.load_texture(named, image, TextureOptions::LINEAR),
        bytes,
    }
}

impl Drop for Pictured {
    fn drop(&mut self) {
        if let Some(Worker {
            asks,
            thread,
            wanted,
            ..
        }) = self.portraits.take()
        {
            wanted.give_up();
            drop(asks);
            thread.join().ok();
        }
    }
}

impl Held {
    const fn bytes(&self) -> usize {
        match self.is {
            Is::Shown { bytes, .. } => bytes,
            Is::Coming | Is::Unpictured(_) => 0,
        }
    }
}

impl Is {
    fn look(&self) -> Look {
        match self {
            Self::Coming => Look::Icon,

            Self::Shown { texture, .. } => {
                let [width, height] = texture.resolution();

                Look::Picture {
                    texture: texture.id(),
                    size: vec2(width as f32, height as f32),
                }
            }

            Self::Unpictured(unpictured) => Look::Unpictured(*unpictured),
        }
    }
}
