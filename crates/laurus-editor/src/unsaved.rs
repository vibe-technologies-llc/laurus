use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io, mem,
    path::{self, Component, Path, PathBuf},
    sync::Arc,
    thread::{Builder, JoinHandle},
    time::{Duration, SystemTime},
};

use laurus_asset::{Figure, Heights, Rules, write_whole};
use laurus_scene::{
    CastFile, EffectFile, Id, MadeClip, MaterialFile, SharedFile, Step, StoryFile, headed,
    name_of_a_made_clip, undated,
};
use toml::{Table, Value};

use crate::{
    document::{Document, Drafted, Drawn, Kept, Reclipped, Stands, TimesChanged},
    error::{Error, Result},
};

const KIND: &str = "unsaved";
const SCENE: &str = "scene";
const TEXT: &str = "text";
const PICTURES: &str = "pictures";
const FILE: &str = "file";
const PATH: &str = "path";
const DRAWN: &str = "drawn";
const MATERIALS: &str = "materials";
const EFFECTS: &str = "effects";
const SHARED: &str = "shared";
const STORIES: &str = "stories";
const CASTS: &str = "casts";
const RULES: &str = "rules";
const FIGURES: &str = "figures";
const PREFABS: &str = "prefabs";
const SAYS: &str = "says";
const CALLED: &str = "called";
const CLIPS: &str = "clips";
const CLIP: &str = "clip";
const FOLDER: &str = "unsaved";
const MOST_PICTURES: usize = 256;
const MOST_MATERIALS: usize = 1024;
const MOST_EFFECTS: usize = 1024;
const MOST_SHARED_FILES: usize = 64;
const MOST_STORIES: usize = 1024;
const MOST_CASTS: usize = 256;
const MOST_FILES_OF_RULES: usize = 1024;
const MOST_FIGURES: usize = 1024;
const MOST_PREFABS: usize = 1024;
const MOST_CALLED: usize = 1 << 16;
const MOST_CLIPS: usize = 4096;
const MOST_BYTES: u64 = 64 << 20;
const LONGEST_NAME: usize = 200;
const WRITTEN_EVERY: Duration = Duration::from_secs(10);
const WRITER: &str = "laurus-unsaved";

const STEPS: &[Step] = &[];

#[derive(Debug, Default)]
pub struct Unsaved {
    folder: Option<PathBuf>,
    written_at: Option<PathBuf>,
    writes: Option<JoinHandle<Result<()>>>,
    times_changed: TimesChanged,
    waited: Duration,
    drawn: BTreeMap<PathBuf, Arc<Heights>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Left {
    pub kept: Kept,
    pub ago: Duration,
}

#[derive(Default)]
struct Changed<'a> {
    pictures: &'a [Beside],
    clips: &'a [Reclipped],
    materials: &'a [Drafted],
    effects: &'a [Drafted<EffectFile>],
    shared: &'a [Drafted<SharedFile>],
    stories: &'a [Drafted<StoryFile>],
    casts: &'a [Drafted<CastFile>],
    rules: &'a [Drafted<Rules>],
    figures: &'a [Drafted<Figure>],
    prefabs: &'a [Drafted<String>],
}

struct Beside {
    place: PathBuf,
    drawn: Drawn,
    is_written: bool,
}

pub fn named_after(scene: &Path, ending: &str) -> String {
    let word: String = scene
        .to_string_lossy()
        .chars()
        .map(|letter| if letter == '/' { '%' } else { letter })
        .collect();
    let from = word
        .char_indices()
        .map(|(at, _)| at)
        .find(|at| word.len() - at <= LONGEST_NAME)
        .unwrap_or_default();

    format!("{}.{ending}", &word[from..])
}

fn called_in(table: &Table) -> Vec<[Id; 2]> {
    let id = |said: &Value| Id::new(said.as_str()?);

    table
        .get(CALLED)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(MOST_CALLED)
        .filter_map(|pair| match pair.as_array()?.as_slice() {
            [from, to] => Some([id(from)?, id(to)?]),
            _ => None,
        })
        .collect()
}

fn said(path: &Path) -> Value {
    Value::String(path.to_string_lossy().into_owned())
}

fn stands_at(file: &str, path: &Path) -> bool {
    path.is_absolute() && stays_within(Path::new(file)) && path.ends_with(file)
}

fn a_clip_as_text(Reclipped { file, path, clip }: &Reclipped) -> Value {
    let named = [
        (FILE.to_owned(), Value::String(file.clone())),
        (PATH.to_owned(), said(path)),
    ];
    let text = clip
        .as_ref()
        .map(|clip| (CLIP.to_owned(), Value::String(clip.written())));

    Value::Table(named.into_iter().chain(text).collect())
}

fn a_clip_left(written: &Value) -> Option<Reclipped> {
    let said = |key: &str| written.get(key).and_then(Value::as_str);
    let (file, path) = (said(FILE)?, PathBuf::from(said(PATH)?));

    if !stands_at(file, &path) || name_of_a_made_clip(&path).is_none() {
        return None;
    }

    let clip = said(CLIP)
        .map(MadeClip::read)
        .transpose()
        .inspect_err(|error| {
            tracing::warn!(
                file,
                error = error as &dyn std::error::Error,
                "a clip that was changed and not saved cannot be read"
            );
        })
        .ok()?;

    Some(Reclipped {
        file: file.to_owned(),
        path,
        clip: clip.map(Arc::new),
    })
}

fn a_figure_as_text(figure: &Figure) -> String {
    figure
        .written()
        .inspect_err(|error| {
            tracing::warn!(
                error = error as &dyn std::error::Error,
                "what was changed in a figure is not kept"
            );
        })
        .unwrap_or_default()
}

fn drafts_as_text<File>(drafts: &[Drafted<File>], written: impl Fn(&File) -> String) -> Vec<Value> {
    drafts
        .iter()
        .map(|Drafted { stands, says }| {
            Value::Table(Table::from_iter([
                (FILE.to_owned(), Value::String(stands.file.clone())),
                (PATH.to_owned(), said(&stands.path)),
                (SAYS.to_owned(), Value::String(written(says))),
            ]))
        })
        .collect()
}

fn written(
    scene: &Path,
    text: String,
    Changed {
        pictures,
        clips,
        materials,
        effects,
        shared,
        stories,
        casts,
        rules,
        figures,
        prefabs,
    }: &Changed<'_>,
    called: &[[Id; 2]],
) -> String {
    let pictures = pictures
        .iter()
        .map(|Beside { place, drawn, .. }| {
            let named = Path::new(place.file_name().unwrap_or_default());

            Value::Table(Table::from_iter([
                (FILE.to_owned(), Value::String(drawn.file.clone())),
                (PATH.to_owned(), said(&drawn.path)),
                (DRAWN.to_owned(), said(named)),
            ]))
        })
        .collect::<Vec<_>>();

    let mut table = Table::from_iter([
        (SCENE.to_owned(), said(scene)),
        (TEXT.to_owned(), Value::String(text)),
    ]);

    if !pictures.is_empty() {
        table.insert(PICTURES.to_owned(), Value::Array(pictures));
    }

    if !clips.is_empty() {
        let clips = clips.iter().map(a_clip_as_text).collect();

        table.insert(CLIPS.to_owned(), Value::Array(clips));
    }

    let drafted = [
        (MATERIALS, drafts_as_text(materials, MaterialFile::written)),
        (EFFECTS, drafts_as_text(effects, EffectFile::written)),
        (SHARED, drafts_as_text(shared, SharedFile::written)),
        (STORIES, drafts_as_text(stories, StoryFile::written)),
        (CASTS, drafts_as_text(casts, CastFile::written)),
        (RULES, drafts_as_text(rules, Rules::written)),
        (FIGURES, drafts_as_text(figures, a_figure_as_text)),
        (PREFABS, drafts_as_text(prefabs, String::clone)),
    ];

    for (kind, drafts) in drafted {
        if !drafts.is_empty() {
            table.insert(kind.to_owned(), Value::Array(drafts));
        }
    }

    if !called.is_empty() {
        let called = called
            .iter()
            .map(|pair| Value::Array(pair.iter().map(|id| id.as_str().into()).collect()))
            .collect();

        table.insert(CALLED.to_owned(), Value::Array(called));
    }

    format!("{}\n{table}", headed(KIND, STEPS))
}

fn picture_beside(place: &Path, file: &str) -> PathBuf {
    let mut hasher = DefaultHasher::new();

    file.hash(&mut hasher);

    let mut named = place.file_name().unwrap_or_default().to_owned();

    named.push(format!(".{:016x}.png", hasher.finish()));
    place.with_file_name(named)
}

fn pictures_beside(place: &Path) -> Vec<PathBuf> {
    let around = place.parent().and_then(|folder| fs::read_dir(folder).ok());
    let begins = format!(
        "{}.",
        place.file_name().unwrap_or_default().to_string_lossy()
    );

    around
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            let named = entry.file_name();
            let named = named.to_string_lossy();

            named.starts_with(&begins) && named.ends_with(".png")
        })
        .map(|entry| entry.path())
        .collect()
}

pub fn stays_within(file: &Path) -> bool {
    file.components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
}

fn drafted_by<File, Fault: std::error::Error + 'static>(
    written: &Value,
    reads: impl FnOnce(&str) -> std::result::Result<File, Fault>,
) -> Option<Drafted<File>> {
    let said = |key: &str| written.get(key).and_then(Value::as_str);
    let (file, path) = (said(FILE)?, PathBuf::from(said(PATH)?));

    let says = reads(said(SAYS)?)
        .inspect_err(|error| {
            tracing::warn!(
                file,
                error = error as &dyn std::error::Error,
                "what was changed in a file and not saved cannot be read"
            );
        })
        .ok()?;

    stands_at(file, &path).then(|| Drafted {
        stands: Stands {
            file: file.to_owned(),
            path,
        },
        says,
    })
}

fn drafts_in<File, Fault: std::error::Error + 'static>(
    table: &Table,
    (kind, most): (&str, usize),
    reads: impl Fn(&str) -> std::result::Result<File, Fault>,
) -> Vec<Drafted<File>> {
    table
        .get(kind)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(most)
        .filter_map(|written| drafted_by(written, &reads))
        .collect()
}

fn drawn_by(place: &Path, written: &Value) -> Option<Drawn> {
    let said = |key: &str| written.get(key).and_then(Value::as_str);
    let (file, path, named) = (
        said(FILE)?,
        PathBuf::from(said(PATH)?),
        Path::new(said(DRAWN)?),
    );

    let is_sound = stands_at(file, &path) && named.components().count() == 1 && stays_within(named);

    if !is_sound {
        return None;
    }

    let heights = Heights::read(&place.with_file_name(named))
        .inspect_err(|error| {
            tracing::warn!(
                file,
                error = error as &dyn std::error::Error,
                "what was drawn in a picture and not saved cannot be read"
            );
        })
        .ok()?;

    Some(Drawn {
        file: file.to_owned(),
        path,
        heights: Arc::new(heights),
    })
}

impl Beside {
    fn write(&self) -> Result<()> {
        if self.is_written {
            return Ok(());
        }

        write_whole(&self.place, &[&self.drawn.heights.as_png()]).map_err(|source| Error::Keeping {
            path: self.place.clone(),
            source,
        })
    }
}

impl Unsaved {
    pub fn within(settings: &Path) -> Self {
        let mut unsaved = Self::default();

        unsaved.folder = Some(settings.join(FOLDER));
        unsaved
    }

    fn place_of(&self, scene: &Path) -> Option<(PathBuf, PathBuf)> {
        let scene = path::absolute(scene).ok()?;
        let place = self.folder.as_ref()?.join(named_after(&scene, KIND));

        Some((scene, place))
    }

    pub fn left_of(&self, scene: &Path) -> Result<Option<Left>> {
        let Some((scene, place)) = self.place_of(scene) else {
            return Ok(None);
        };
        let remembering = |source| Error::Remembering {
            path: place.clone(),
            source,
        };

        let about = match fs::metadata(&place) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            about => about.map_err(remembering)?,
        };

        if about.len() > MOST_BYTES {
            return Err(remembering(io::ErrorKind::FileTooLarge.into()));
        }

        let text = fs::read_to_string(&place).map_err(remembering)?;
        let mut table = undated(&text, KIND, STEPS).map_err(|source| Error::Remembered {
            path: place.clone(),
            source,
        })?;

        let is_of_this_scene = table.get(SCENE).and_then(Value::as_str) == scene.to_str();
        let ago = about
            .modified()
            .ok()
            .and_then(|written| SystemTime::now().duration_since(written).ok())
            .unwrap_or_default();

        let text = match table.remove(TEXT) {
            Some(Value::String(text)) if is_of_this_scene => text,
            _ => return Ok(None),
        };

        let called = called_in(&table);
        let pictures = table
            .get(PICTURES)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .take(MOST_PICTURES)
            .filter_map(|written| drawn_by(&place, written))
            .collect();
        let clips = table
            .get(CLIPS)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .take(MOST_CLIPS)
            .filter_map(a_clip_left)
            .collect();
        let materials = drafts_in(&table, (MATERIALS, MOST_MATERIALS), MaterialFile::read);
        let effects = drafts_in(&table, (EFFECTS, MOST_EFFECTS), EffectFile::read);
        let shared = drafts_in(&table, (SHARED, MOST_SHARED_FILES), SharedFile::read);
        let stories = drafts_in(&table, (STORIES, MOST_STORIES), StoryFile::read);
        let casts = drafts_in(&table, (CASTS, MOST_CASTS), CastFile::read);
        let rules = drafts_in(&table, (RULES, MOST_FILES_OF_RULES), Rules::read);
        let figures = drafts_in(&table, (FIGURES, MOST_FIGURES), Figure::read);
        let prefabs = drafts_in(&table, (PREFABS, MOST_PREFABS), |text| {
            Ok::<_, laurus_scene::Error>(text.to_owned())
        });

        Ok(Some(Left {
            kept: Kept {
                text,
                pictures,
                clips,
                materials,
                effects,
                shared,
                stories,
                casts,
                rules,
                figures,
                prefabs,
                called,
            },
            ago,
        }))
    }

    pub fn is_of(&mut self, scene: &Path) {
        self.written_at = self.place_of(scene).map(|(_, place)| place);
    }

    pub fn follows(&mut self, document: &Document, passed: Duration) -> Result<()> {
        if self.folder.is_none() {
            return Ok(());
        }

        if !document.is_unsaved() {
            return self.forgets();
        }

        self.waited += passed;

        if self.waited < WRITTEN_EVERY || self.times_changed == document.times_changed() {
            return Ok(());
        }

        self.ends_writing()?;

        let Some((scene, place)) = self.place_of(document.path()) else {
            return Ok(());
        };

        if self
            .written_at
            .as_ref()
            .is_some_and(|before| *before != place)
        {
            self.forgets()?;
        }

        self.waited = Duration::ZERO;
        self.times_changed = document.times_changed();
        self.written_at = Some(place.clone());

        let pictures = self.put_beside(&place, document.changed_pictures());
        let clips = document.changed_clips();
        let materials = document.changed_materials();
        let effects = document.changed_effects();
        let shared = document.changed_shared_values();
        let stories = document.changed_stories();
        let casts = document.changed_casts();
        let rules = document.changed_rules();
        let figures = document.changed_figures();
        let prefabs = document.changed_prefabs();
        let text = document.put_into_text();
        let called = document.called_since_it_was_saved().to_vec();

        let writes = move || {
            pictures.iter().try_for_each(Beside::write)?;

            let changed = Changed {
                pictures: &pictures,
                clips: &clips,
                materials: &materials,
                effects: &effects,
                shared: &shared,
                stories: &stories,
                casts: &casts,
                rules: &rules,
                figures: &figures,
                prefabs: &prefabs,
            };
            let text = written(&scene, text()?, &changed, &called);
            let wanted: BTreeSet<&PathBuf> = pictures.iter().map(|beside| &beside.place).collect();

            write_whole(&place, &[text.as_bytes()]).map_err(|source| Error::Keeping {
                path: place.clone(),
                source,
            })?;

            for left in pictures_beside(&place) {
                if !wanted.contains(&left) {
                    fs::remove_file(left).ok();
                }
            }

            Ok(())
        };

        self.writes = Builder::new().name(WRITER.to_owned()).spawn(writes).ok();

        Ok(())
    }

    fn put_beside(&mut self, place: &Path, pictures: Vec<Drawn>) -> Vec<Beside> {
        let before = mem::take(&mut self.drawn);

        pictures
            .into_iter()
            .map(|drawn| {
                let place = picture_beside(place, &drawn.file);
                let is_written = before
                    .get(&place)
                    .is_some_and(|before| Arc::ptr_eq(before, &drawn.heights));

                self.drawn.insert(place.clone(), Arc::clone(&drawn.heights));

                Beside {
                    place,
                    drawn,
                    is_written,
                }
            })
            .collect()
    }

    fn ends_writing(&mut self) -> Result<()> {
        let went = self
            .writes
            .take()
            .and_then(|writes| writes.join().ok())
            .unwrap_or(Ok(()));

        if went.is_err() {
            self.drawn.clear();
        }

        went
    }

    pub fn forgets(&mut self) -> Result<()> {
        let Some(place) = self.written_at.take() else {
            return Ok(());
        };
        let written = self.ends_writing();

        self.waited = Duration::ZERO;
        self.times_changed = TimesChanged::default();
        self.drawn.clear();

        let gone = fs::remove_file(&place);

        for picture in pictures_beside(&place) {
            fs::remove_file(picture).ok();
        }

        match gone {
            Err(source) if source.kind() != io::ErrorKind::NotFound => Err(Error::Remembering {
                path: place,
                source,
            }),
            _ => written,
        }
    }
}

impl Drop for Unsaved {
    fn drop(&mut self) {
        self.ends_writing().ok();
    }
}

#[cfg(test)]
mod fuzzed;

#[cfg(test)]
mod tests {
    use std::{env, fs, path::Path, process, sync::Arc};

    use laurus_scene::{Id, MadeClip};

    use super::{KIND, LONGEST_NAME, Reclipped, Unsaved, a_clip_as_text, a_clip_left, named_after};

    #[test]
    fn a_name_is_one_file_however_deep_or_long_the_path_is() {
        let long = format!("/somewhere/{}/scene.toml", "ü".repeat(300));

        let named = named_after(Path::new(&long), KIND);

        assert_eq!(
            named_after(Path::new("/a/b.toml"), KIND),
            "%a%b.toml.unsaved".to_owned()
        );
        assert!(named.len() <= LONGEST_NAME + ".unsaved".len());
        assert!(named.ends_with("%scene.toml.unsaved"));
    }

    #[test]
    fn what_was_left_before_pictures_and_changed_ids_were_kept_is_read_and_one_that_leads_elsewhere_is_not()
     {
        const BEFORE: &str = "laurus = \"unsaved\"
version = 1
scene = \"/somewhere/scene.toml\"
text = \"a scene\"
";
        const LEADS_ELSEWHERE: &str = "
[[pictures]]
file = \"../hills.png\"
path = \"/somewhere/../hills.png\"
drawn = \"hills.png\"

[[pictures]]
file = \"hills.png\"
path = \"/somewhere/hills.png\"
drawn = \"../../hills.png\"
";

        let settings = env::temp_dir().join(format!("laurus-editor-unsaved-{}", process::id()));
        let scene = Path::new("/somewhere/scene.toml");
        let unsaved = Unsaved::within(&settings);

        let (_, place) = unsaved.place_of(scene).expect("a place");

        fs::create_dir_all(settings.join("unsaved")).expect("a folder");

        let read = |text: String| {
            fs::write(&place, text).expect("a file");

            let left = unsaved.left_of(scene).expect("it is read");

            left.expect("something is left").kept
        };
        let before = read(BEFORE.to_owned());
        let called = read(format!(
            "{BEFORE}called = [[\"lamp\", \"lantern\"], [\"one\"], [\"no id\", \"two\"]]\n"
        ));
        let elsewhere = read(format!("{BEFORE}{LEADS_ELSEWHERE}"));

        fs::remove_dir_all(&settings).ok();

        assert_eq!(before.text, "a scene");
        assert!(before.pictures.is_empty());
        assert!(before.called.is_empty());
        assert_eq!(
            called.called,
            [["lamp", "lantern"].map(|text| Id::new(text).expect("an id"))]
        );
        assert_eq!(elsewhere, before);
    }

    #[test]
    fn a_clip_left_unsaved_is_read_as_it_was_and_one_that_leads_elsewhere_is_not() {
        let clip = Some(Arc::new(MadeClip::from_a_clip("walk")));
        let left = |file: &str, clip: &Option<Arc<MadeClip>>| Reclipped {
            file: file.to_owned(),
            path: Path::new("/somewhere").join(file),
            clip: clip.clone(),
        };

        let [made, removed, elsewhere] = [
            left("fox.clips/leap.toml", &clip),
            left("fox.clips/leap.toml", &None),
            left("../fox.clips/leap.toml", &clip),
        ];

        assert_eq!(a_clip_left(&a_clip_as_text(&made)), Some(made));
        assert_eq!(a_clip_left(&a_clip_as_text(&removed)), Some(removed));
        assert_eq!(a_clip_left(&a_clip_as_text(&elsewhere)), None);
    }
}
