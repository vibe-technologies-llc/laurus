use std::{
    collections::{BTreeMap, BTreeSet},
    fs, iter,
    path::{Path, PathBuf},
};

use laurus_asset::{ReadAs, Role, Tags, colours_kept_in, files, links_of};
use laurus_core::is_named_as_a_model;
use laurus_interface::{Picture, Words};
use laurus_physics::{Breaks, Cuts};
use laurus_scene::{
    Decal, Dress, Effect, Flat, Ground, Lamp, MadeClip, Material, MaterialFile, Model, Particles,
    Profile, Registry, Resolved, Row, Scene, Sky, Spot, Sprite, Strewn, Terrain, Tilemap, Value,
    View, Wears, effect::EffectFile, file_of_a_made_clip, name_of_a_made_clip,
};
use laurus_script::{Script, files_used_by, quoted_in};

use crate::{
    decals::pictures_of_a_decal,
    error::{Error, Result},
    export::GAME,
    films::Video,
    game::Game,
    lamps::{picture_of_a_spot, profile_of_a_lamp},
    materials::{material_among, pictures_of_a_material},
    models::{broken::looked_through_as_written, made::FilesOfClips},
    motion::Motion,
    music::{Layer, Music},
    packs::{PACKS, is_a_pack, is_cooked},
    particles::picture_of_particles,
    pictured::Pictured,
    prefabs::PrefabFiles,
    project::Opened,
    roots::Roots,
    shared_values::SharedValues,
    skies::picture_of_the_sky,
    sound::{Sound, VOICES},
    sprites::{pictures_of_a_sprite, pictures_of_a_tilemap},
    subtitles::{may_be_subtitled, names_beside},
    tables::table_of_a_view,
    terrains::pictures_of,
    voices::Voices,
    watch::Eye,
    workshop::{CodeDrafts, Texts, drafts_by_nodes},
};

const DEEPEST: usize = 32;
const A_LINE_ENDS_IN_A_TEXT: &str = "\\n";
const EXTENSIONS_OF_FILES_A_SCRIPT_NAMES: [&str; 21] = [
    "toml", "rhai", "ogg", "opus", "wav", "flac", "mp3", "png", "jpg", "jpeg", "webp", "ktx2",
    "dds", "ttf", "otf", "webm", "mkv", "exr", "hdr", "cube", "ies",
];

#[derive(Debug, Default)]
pub struct Gathered {
    pub plain: BTreeMap<String, PathBuf>,
    pub models: BTreeMap<String, PathBuf>,
    pub pictures: BTreeMap<Pictured<PathBuf>, String>,
    pub skies: BTreeMap<PathBuf, String>,
    pub codes: BTreeMap<PathBuf, Code>,
    pub named: BTreeSet<String>,
    pub spoken: BTreeSet<String>,
    pub broken: BTreeMap<PathBuf, BTreeSet<(String, Cuts)>>,
    pub missing: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Code {
    pub named: String,
    pub roots: Roots,
    pub drafts: CodeDrafts,
    pub pictures: BTreeSet<(String, PathBuf)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Is {
    Authored,
    Model,
    Script,
    MadeClip,
    Plain,
}

struct Gathering<'a> {
    opened: &'a Opened,
    sources: &'a Path,
    registry: Registry,
    in_the_sources: Voices,
    gathered: Gathered,
}

fn kind_of(path: &Path) -> Is {
    match path.extension().and_then(|extension| extension.to_str()) {
        _ if is_named_as_a_model(path) => Is::Model,
        Some("toml") if name_of_a_made_clip(path).is_some() => Is::MadeClip,
        Some("toml") => Is::Authored,
        Some("rhai") => Is::Script,
        _ => Is::Plain,
    }
}

pub fn named_within(folder: &Path, path: &Path) -> Option<String> {
    let parts: Option<Vec<&str>> = path
        .strip_prefix(folder)
        .ok()?
        .iter()
        .map(|part| part.to_str())
        .collect();

    Some(parts?.join("/"))
}

fn files_in(
    folder: &Path,
    but_not: Option<&Path>,
    deep: usize,
    all: &mut Vec<PathBuf>,
) -> Result<()> {
    let reading = |source| Error::ReadingAFolder {
        path: folder.to_owned(),
        source,
    };

    for entry in fs::read_dir(folder).map_err(reading)? {
        let entry = entry.map_err(reading)?;
        let path = entry.path();
        let is = entry.file_type().map_err(reading)?;
        let is_hidden = entry.file_name().as_encoded_bytes().starts_with(b".");

        if is_hidden || but_not == Some(&path) {
            continue;
        }

        if is.is_file() && !is_a_pack(&path) {
            all.push(path);
        } else if is.is_dir() && deep < DEEPEST && !path.join(GAME).is_file() {
            files_in(&path, but_not, deep + 1, all)?;
        }
    }

    Ok(())
}

fn looks_like_a_file(text: &str) -> bool {
    let is_plain = text
        .chars()
        .all(|letter| !letter.is_whitespace() && !letter.is_control() && letter != '\\');

    let Some((stem, extension)) = text.rsplit_once('.') else {
        return false;
    };

    is_plain
        && !stem.is_empty()
        && !stem.ends_with('/')
        && (is_named_as_a_model(Path::new(text))
            || EXTENSIONS_OF_FILES_A_SCRIPT_NAMES
                .contains(&extension.to_ascii_lowercase().as_str()))
}

fn files_named_by(script: &str) -> BTreeSet<String> {
    files_used_by(script)
        .into_iter()
        .chain(
            quoted_in(script)
                .into_iter()
                .flat_map(|quoted| {
                    quoted
                        .text
                        .replace(A_LINE_ENDS_IN_A_TEXT, "\n")
                        .lines()
                        .map(|line| line.trim().to_owned())
                        .collect::<Vec<_>>()
                })
                .filter(|text| looks_like_a_file(text)),
        )
        .collect()
}

fn sky_pictured_in(scene: &Scene) -> Option<String> {
    scene
        .part::<Sky>()
        .and_then(|sky| picture_of_the_sky(&sky).map(str::to_owned))
}

fn files_asked_for(scene: &Scene) -> BTreeSet<String> {
    scene
        .entities
        .values()
        .flat_map(|entity| {
            let terrain = entity.part::<Terrain>().unwrap_or_default();
            let ground = entity.part::<Ground>().unwrap_or_default();
            let strewn = entity.part::<Strewn>().unwrap_or_default();
            let sprite = entity.part::<Sprite>().unwrap_or_default();
            let tilemap = entity.part::<Tilemap>().unwrap_or_default();
            let decal = entity.part::<Decal>().unwrap_or_default();
            let row = entity.part::<Row>().unwrap_or_default();
            let profile = entity.part::<Profile>().unwrap_or_default();
            let worn_in_a_row = Wears::read(&row.wears);
            let worn = entity
                .part::<Model>()
                .map(|model| Wears::read(&model.wears))
                .unwrap_or_default();
            let heard = entity
                .part::<Sound>()
                .map(|sound| sound.files())
                .unwrap_or_default();

            [
                Some(terrain.heights),
                Some(terrain.holes),
                Some(ground.colour),
                Some(ground.relief),
                Some(ground.rough),
                Some(ground.painted),
                Some(strewn.model),
                Some(strewn.painted),
                Some(profile.material),
                entity.from.clone(),
                entity.part::<Model>().map(|model| model.file),
                entity.part::<Motion>().map(|motion| motion.clips_of),
                entity.part::<Music>().map(|music| music.stinger),
                entity.part::<Layer>().map(|layer| layer.file),
                entity.part::<Video>().map(|video| video.file),
                entity.part::<Script>().map(|script| script.file),
                entity.part::<Words>().map(|words| words.font),
                entity.part::<Picture>().map(|picture| picture.file),
                Some(sprite.picture),
                Some(sprite.normals),
                Some(sprite.glow),
                Some(tilemap.tileset),
                Some(tilemap.normals),
                Some(tilemap.glow),
                Some(decal.picture),
                Some(decal.relief),
                Some(decal.finish),
                entity
                    .part::<Particles>()
                    .map(|particles| particles.picture),
                entity.part::<Effect>().map(|effect| effect.file),
                entity
                    .part::<View>()
                    .and_then(|view| table_of_a_view(&view).map(str::to_owned)),
                entity
                    .part::<Lamp>()
                    .and_then(|lamp| profile_of_a_lamp(&lamp).map(str::to_owned)),
                entity
                    .part::<Spot>()
                    .and_then(|spot| Some(picture_of_a_spot(&spot)?.file.to_owned())),
            ]
            .into_iter()
            .flatten()
            .chain(
                worn.files()
                    .chain(worn_in_a_row.files())
                    .chain(row.files())
                    .chain(heard.files())
                    .map(str::to_owned),
            )
            .collect::<Vec<_>>()
        })
        .filter(|file| !file.is_empty())
        .chain(sky_pictured_in(scene))
        .collect()
}

fn voices_asked_for(scene: &Scene) -> BTreeSet<String> {
    scene
        .entities
        .values()
        .filter_map(|entity| entity.part::<Sound>())
        .filter(|sound| sound.group == VOICES)
        .flat_map(|sound| sound.files().files().map(str::to_owned).collect::<Vec<_>>())
        .collect()
}

fn pictures_cooked_for(scene: &Scene) -> BTreeSet<Pictured<String>> {
    scene
        .entities
        .values()
        .flat_map(|entity| {
            let ground = entity
                .part::<Ground>()
                .map(|ground| pictures_of(&ground).map(Pictured::owned));
            let sprite = entity
                .part::<Sprite>()
                .map(|sprite| pictures_of_a_sprite(&sprite).map(alone));
            let tilemap = entity
                .part::<Tilemap>()
                .map(|tilemap| pictures_of_a_tilemap(&tilemap).map(alone));

            let particles = entity
                .part::<Particles>()
                .map(|particles| alone(picture_of_particles(&particles)));

            let decal = entity
                .part::<Decal>()
                .map(|decal| pictures_of_a_decal(&decal).map(Pictured::owned));

            let thrown = entity
                .part::<Spot>()
                .and_then(|spot| picture_of_a_spot(&spot).map(Pictured::owned));

            [ground, sprite, tilemap, decal]
                .into_iter()
                .flatten()
                .flatten()
                .chain(particles)
                .chain(thrown)
        })
        .filter(|picture| !picture.file.is_empty())
        .collect()
}

fn shown_and_lit_by(scene: &Scene) -> BTreeSet<[(String, ReadAs); 2]> {
    let pair = |[shown, _, glow]: [(&str, ReadAs); 3]| [shown, glow].map(owned);

    scene
        .entities
        .values()
        .flat_map(|entity| {
            let sprite = entity
                .part::<Sprite>()
                .map(|sprite| pair(pictures_of_a_sprite(&sprite)));
            let tilemap = entity
                .part::<Tilemap>()
                .map(|tilemap| pair(pictures_of_a_tilemap(&tilemap)));

            [sprite, tilemap].into_iter().flatten()
        })
        .filter(|pair| pair.iter().all(|(file, _)| !file.is_empty()))
        .collect()
}

fn are_of_two_spaces([one, other]: [&Path; 2]) -> bool {
    let colours = |path| files::read(path).map(|bytes| colours_kept_in(&bytes));

    one != other
        && colours(one)
            .ok()
            .zip(colours(other).ok())
            .is_some_and(|(one, other)| one != other)
}

fn cut_for(scene: &Scene) -> BTreeSet<(Dress, Cuts)> {
    scene
        .entities
        .iter()
        .filter_map(|(id, entity)| {
            let dress = entity.part::<Model>()?.dress();
            let breaks = entity.part::<Breaks>()?;

            Some((dress, breaks.cuts(looked_through_as_written(scene, id))))
        })
        .collect()
}

fn owned((file, read_as): (&str, impl Into<ReadAs>)) -> (String, ReadAs) {
    (file.to_owned(), read_as.into())
}

fn alone((file, read_as): (&str, impl Into<ReadAs>)) -> Pictured<String> {
    Pictured::alone(file, read_as).owned()
}

impl Gathering<'_> {
    fn takes_what_its_packs_hold(&mut self) {
        let laid = files::laid_over(&self.opened.folder);

        for name in &self.opened.project.packs {
            let under = Opened::under_a_pack(name);
            let Some(holds) = laid.iter().find(|laid| laid.under == under) else {
                continue;
            };

            for file in &holds.names {
                let path = self.opened.folder.join(&under).join(file);

                if is_cooked(file) {
                    self.gathered.plain.entry(file.clone()).or_insert(path);
                } else {
                    self.takes(format!("{PACKS}/{name}/{file}"), path);
                }
            }
        }
    }

    fn takes_the_files_it_lists(&mut self) {
        let project = &self.opened.project;
        let listed = project
            .fonts
            .values()
            .chain(&project.subtitle_font)
            .chain(&project.values)
            .cloned()
            .collect();

        self.takes_what_is_asked_for(&self.roots_around(&self.opened.folder), listed);
    }

    fn has(&self, name: &str) -> bool {
        self.gathered.plain.contains_key(name) || self.gathered.models.contains_key(name)
    }

    fn roots_around(&self, by: &Path) -> Vec<Roots> {
        let within_the_project = by
            .ancestors()
            .take_while(|above| *above != self.opened.folder);

        iter::once(by)
            .chain(within_the_project.skip(1))
            .map(|by| Roots::of(by, Some(self.opened), self.sources))
            .collect()
    }

    fn read(&self, path: &Path, text: &str) -> Option<Scene> {
        Scene::read(text, &self.registry)
            .inspect_err(|error| {
                if !matches!(error, laurus_scene::Error::NotOfItsKind { .. }) {
                    tracing::warn!(
                        error = error as &dyn std::error::Error,
                        scene = %path.display(),
                        "a scene makes no sense, and what it asks for is not known"
                    );
                }
            })
            .ok()
    }

    fn with_all_it_calls_for(&self, path: &Path) -> Option<Scene> {
        PrefabFiles::within(Roots::of(path, Some(self.opened), self.sources))
            .opened(path, &self.registry)
            .inspect_err(|error| {
                tracing::warn!(
                    error = error as &dyn std::error::Error,
                    scene = %path.display(),
                    "what a flat scene calls for could not be laid out, and what breaks of it is cut as it is played"
                );
            })
            .ok()
    }

    fn authored(&mut self, path: &Path) {
        let Ok(text) = files::read_to_string(path) else {
            return;
        };

        if MaterialFile::is_one(&text) {
            self.material(path, &text);
        } else if EffectFile::is_one(&text) {
            self.effect(path, &text);
        } else {
            self.scene(path, &text);
        }
    }

    fn effect(&mut self, path: &Path, text: &str) {
        let effect = match EffectFile::read(text) {
            Ok(effect) => effect,

            Err(error) => {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    effect = %path.display(),
                    "an effect makes no sense, and what it asks for is not known"
                );

                return;
            }
        };

        let roots = self.roots_around(path);
        let within: BTreeSet<String> = effect.nodes().effects().into_iter().collect();
        let asked_for: BTreeSet<String> = effect.files().collect();

        for file in asked_for.difference(&within) {
            if let Some(found) = found_among(&roots, file) {
                self.gathered
                    .pictures
                    .entry(Pictured {
                        file: found,
                        read_as: Role::Colour.into(),
                        over: None,
                    })
                    .or_insert_with(|| file.clone());
            }
        }

        self.takes_what_is_asked_for(&roots, asked_for);
    }

    fn material(&mut self, path: &Path, text: &str) {
        let roots = self.roots_around(path);
        let itself = path.display().to_string();

        let resolved = material_among(&itself, &BTreeMap::new(), |file| {
            if file == itself {
                return Ok(path.to_owned());
            }

            found_among(&roots, file).ok_or_else(|| Error::NoSuchFile { path: file.into() })
        });

        match resolved {
            Ok(mut resolved) => {
                if resolved.material.code == itself {
                    self.names_it_within_the_project(&mut resolved, path);
                }

                self.cooks_the_pictures_of(&resolved.material, &roots);
                self.takes_the_code_of(&resolved, &roots);
            }

            Err(error) => tracing::warn!(
                error = &error as &dyn std::error::Error,
                material = %path.display(),
                "a material makes no sense, and what it asks for is not all known"
            ),
        }

        let Ok(file) = MaterialFile::read(text) else {
            return;
        };
        let asked_for = pictures_of_a_material(file.says())
            .map(|picture| picture.file)
            .into_iter()
            .chain([file.says().after.as_str()])
            .filter(|file| !file.is_empty())
            .map(str::to_owned)
            .chain(file.files())
            .collect();

        self.takes_what_is_asked_for(&roots, asked_for);
    }

    fn names_it_within_the_project(&self, resolved: &mut Resolved, path: &Path) {
        if let Some(by) = &mut resolved.by_nodes
            && let Some(named) = named_within(&self.opened.folder, path)
        {
            by.file.clone_from(&named);
            resolved.material.code = named;
        }
    }

    fn takes_the_code_of(&mut self, resolved: &Resolved, all: &[Roots]) {
        let code = &resolved.material.code;

        let Some((roots, path)) = all
            .iter()
            .filter(|_| !code.is_empty())
            .find_map(|roots| Some((roots, roots.found(code).ok()?)))
        else {
            return;
        };

        let drafts = match drafts_by_nodes(resolved) {
            Ok(drafts) => drafts,

            Err(error) => {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "a material made of nodes shows that it does not work"
                );

                return;
            }
        };
        let texts = Texts {
            roots,
            drafts: &drafts,
            shared: &SharedValues::default(),
        };
        let (_, sources) = texts.gathered(code);

        let brought_in = sources
            .iter()
            .flat_map(|sources| sources.files.keys())
            .filter_map(|file| file.to_str().map(str::to_owned))
            .collect();

        let pictures = resolved
            .values
            .iter()
            .filter_map(|(property, value)| match value {
                Value::Text(file) if !file.is_empty() => {
                    Some((property.clone(), found_among(all, file)?))
                }

                _ => None,
            });

        self.gathered
            .codes
            .entry(path)
            .or_insert_with(|| Code {
                named: code.clone(),
                roots: roots.clone(),
                drafts,
                pictures: BTreeSet::new(),
            })
            .pictures
            .extend(pictures);
        self.takes_what_is_asked_for(all, brought_in);
    }

    fn cooks_the_pictures_of(&mut self, material: &Material, roots: &[Roots]) {
        let found = pictures_of_a_material(material).map(|picture| {
            found_among_all(roots, &picture)
                .filter(|_| !picture.file.is_empty())
                .map(|found| (picture.file, found))
        });
        let are_of_two_spaces = match &found {
            [Some((_, colour)), .., Some((_, glow))] => {
                are_of_two_spaces([&colour.file, &glow.file])
            }

            _ => false,
        };

        for (file, found) in found.into_iter().flatten() {
            let into_the_working_space = (are_of_two_spaces
                && matches!(found.read_as.role, Role::Colour | Role::CutColour { .. }))
            .then(|| Pictured {
                read_as: ReadAs {
                    tags: Tags::IntoTheWorkingSpace,
                    ..found.read_as
                },
                ..found.clone()
            });

            for picture in [found].into_iter().chain(into_the_working_space) {
                self.gathered
                    .pictures
                    .entry(picture)
                    .or_insert_with(|| file.to_owned());
            }
        }
    }

    fn scene(&mut self, path: &Path, text: &str) {
        let Some(scene) = self.read(path, text) else {
            return;
        };

        let roots = self.roots_around(path);

        for picture in pictures_cooked_for(&scene) {
            if let Some(found) = found_among_all(&roots, &picture) {
                self.gathered.pictures.entry(found).or_insert(picture.file);
            }
        }

        if let Some(file) = sky_pictured_in(&scene)
            && let Some(found) = found_among(&roots, &file)
        {
            self.gathered.skies.entry(found).or_insert(file);
        }

        for [(shown, shown_as), (glow, glow_as)] in shown_and_lit_by(&scene) {
            let Some((shown_at, glow_at)) =
                found_among(&roots, &shown).zip(found_among(&roots, &glow))
            else {
                continue;
            };

            if !are_of_two_spaces([&shown_at, &glow_at]) {
                continue;
            }

            for (file, found, read_as) in [(shown, shown_at, shown_as), (glow, glow_at, glow_as)] {
                let picture = Pictured {
                    file: found,
                    read_as: ReadAs {
                        tags: Tags::IntoTheWorkingSpace,
                        ..read_as
                    },
                    over: None,
                };

                self.gathered.pictures.entry(picture).or_insert(file);
            }
        }

        let as_it_is_played = scene
            .part::<Flat>()
            .and_then(|_| self.with_all_it_calls_for(path));

        for (Dress { file, variant }, cuts) in cut_for(as_it_is_played.as_ref().unwrap_or(&scene)) {
            if let Some(found) = found_among(&roots, &file) {
                self.gathered
                    .broken
                    .entry(found)
                    .or_default()
                    .insert((variant, cuts));
            }
        }

        for file in voices_asked_for(&scene) {
            if let Some(path) = found_among(&roots, &file) {
                self.gathered.spoken.insert(self.packed_as(file, &path));
            }
        }

        self.takes_what_is_asked_for(&roots, files_asked_for(&scene));
    }

    fn packed_as(&self, file: String, path: &Path) -> String {
        named_within(&self.opened.folder, path).unwrap_or(file)
    }

    fn takes(&mut self, name: String, path: PathBuf) {
        if self.has(&name) {
            return;
        }

        let is = kind_of(&path);

        if is == Is::Model {
            let kept = if files::pack_around(&path).is_none() {
                &mut self.gathered.models
            } else {
                &mut self.gathered.plain
            };

            kept.insert(name.clone(), path);
            self.takes_the_clips_made_of(&name);

            return;
        }

        self.gathered.plain.insert(name, path.clone());

        match is {
            Is::Authored => self.authored(&path),

            Is::Script => {
                let named = files::read_to_string(&path)
                    .map(|text| files_named_by(&text))
                    .unwrap_or_default();

                self.takes_what_is_asked_for(&self.roots_around(&path), named);
            }

            Is::MadeClip => {
                let from = files::read_to_string(&path)
                    .ok()
                    .and_then(|text| MadeClip::read(&text).ok()?.taken().cloned())
                    .map(|taken| taken.file)
                    .filter(|file| !file.is_empty());

                self.takes_what_is_asked_for(
                    &self.roots_around(&self.opened.folder),
                    from.into_iter().collect(),
                );
            }

            Is::Model | Is::Plain => {}
        }
    }

    fn takes_the_clips_made_of(&mut self, model: &str) {
        for roots in self.roots_around(&self.opened.folder) {
            for (clip, path) in FilesOfClips::beside(model, &roots).files {
                if !path.starts_with(&self.opened.folder) {
                    self.takes(file_of_a_made_clip(model, &clip), path);
                }
            }
        }
    }

    fn takes_what_is_asked_for(&mut self, roots: &[Roots], asked_for: BTreeSet<String>) {
        let voices: BTreeSet<String> = asked_for
            .iter()
            .flat_map(|file| self.in_the_sources.beside(file).into_values())
            .collect();
        let subtitles: BTreeSet<String> = asked_for
            .iter()
            .chain(&voices)
            .filter(|file| may_be_subtitled(file))
            .flat_map(|file| names_beside(file))
            .map(|(_, name)| name)
            .collect();

        for file in voices.into_iter().chain(subtitles) {
            if let Some(path) = found_among(roots, &file)
                && !path.starts_with(&self.opened.folder)
            {
                self.takes(file, path);
            }
        }

        for file in asked_for {
            let found = found_among(roots, &file);

            if let Some(path) = &found {
                self.gathered
                    .named
                    .insert(self.packed_as(file.clone(), path));
            }

            match found {
                Some(path) if path.starts_with(&self.opened.folder) => {}
                Some(path) => self.takes(file, path),

                None => {
                    self.gathered.missing.insert(file);
                }
            }
        }
    }
}

fn found_among(roots: &[Roots], file: &str) -> Option<PathBuf> {
    roots.iter().find_map(|roots| roots.found(file).ok())
}

fn found_among_all(
    roots: &[Roots],
    picture: &Pictured<impl AsRef<str>>,
) -> Option<Pictured<PathBuf>> {
    picture
        .found(|file| found_among(roots, file).ok_or(()))
        .ok()
}

impl Gathered {
    pub fn of(opened: &Opened, sources: &Path, but_not: Option<&Path>) -> Result<Self> {
        let mut found = Vec::new();

        files_in(&opened.folder, but_not, 0, &mut found)?;
        found.retain(|path| !path.starts_with(opened.definitions()));
        found.sort();

        let mut linked = BTreeSet::new();

        for model in found.iter().filter(|path| kind_of(path) == Is::Model) {
            linked.extend(links_of(model).unwrap_or_default());
        }

        found.retain(|path| !linked.contains(path));

        let named = found
            .into_iter()
            .filter_map(|path| Some((named_within(&opened.folder, &path)?, path)));

        Ok(Self::begun_with(named, opened, sources))
    }

    pub fn begun_with(
        named: impl IntoIterator<Item = (String, PathBuf)>,
        opened: &Opened,
        sources: &Path,
    ) -> Self {
        let mut gathering = Gathering {
            opened,
            sources,
            registry: Game::default().registry().clone(),
            in_the_sources: Voices::within(
                Roots::of(&sources.join(GAME), None, sources),
                Eye::default(),
            ),
            gathered: Self::default(),
        };

        for (name, path) in named {
            gathering.takes(name, path);
        }

        gathering.takes_the_files_it_lists();
        gathering.takes_what_its_packs_hold();

        gathering.gathered
    }
}
