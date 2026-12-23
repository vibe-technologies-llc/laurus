use std::{
    collections::{BTreeMap, BTreeSet},
    panic,
    path::{Path, PathBuf},
    sync::{Arc, mpsc::Receiver},
    thread::{Builder, JoinHandle},
    time::Duration,
};

use glam::{Vec2, Vec3};
use laurus_asset::{Cooked, Library, ReadAs, Role, Since, Tags, Wanted, files};
use laurus_core::{Coding, span};
use laurus_render::{
    ColoursIn, Cut, Finish, Inside, Lent, Loader, Material, MaterialId, Parcel, ParcelId,
    RoughnessIn, TextureId, Textured, Tiling, World,
};
use laurus_scene::{
    self as scene, ALPHA_BLENDED, ALPHA_CUT, MaterialFile, Resolved, Wears, resolved,
};
use parking_lot::Mutex;

use crate::{
    askers::{Ask, Askers},
    error::{Error, Result},
    finer::{self, Shelf, Tail},
    hands::SOON,
    roots::Roots,
    sprites::tinted,
    watch::{Eye, Watcher},
};

const BRINGS_A_MATERIAL: &str = "laurus-material";
const KEPT_WHILE_NOTHING_WEARS_IT: Duration = Duration::from_secs(30);
const MOST_BYTES_OF_A_MATERIAL: u64 = 1 << 20;
const STEPS_A_CUT_IS_COOKED_IN: f32 = 8.0;
const WAYS_A_PICTURE_IS_USED: usize = 5;

type Asked = [Option<(String, ReadAs)>; WAYS_A_PICTURE_IS_USED];
pub type MaterialDrafts = BTreeMap<String, MaterialFile>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Worn {
    pub lent: Lent,
    pub is_cut: bool,
    pub glows: bool,
}

#[derive(Clone, Copy)]
struct Hung {
    textures: [Option<TextureId>; WAYS_A_PICTURE_IS_USED],
    colours_in: ColoursIn,
    roughness_in: RoughnessIn,
}

#[derive(Default)]
struct Tails([Option<Tail>; WAYS_A_PICTURE_IS_USED]);

pub struct MaterialBringer {
    pub library: Library,
    pub roots: Roots,
    pub eye: Eye,
    since: Since,
    drafts: Mutex<MaterialDrafts>,
}

pub struct Loaded {
    pub material: MaterialId,
    hung: Hung,
    asked: Asked,
    lacks: BTreeSet<String>,
}

struct Brought {
    resolved: Resolved,
    loaded: Loaded,
    parcel: Parcel,
}

struct Unresolved(Box<Error>);

struct Held {
    resolved: Resolved,
    loaded: Loaded,
    parcel: ParcelId,
    unworn: Duration,
    is_outdated: bool,
    has_pictures_written_again: bool,
    makes_no_sense: bool,
}

struct Coming {
    file: String,
    is_outdated: bool,
    has_pictures_written_again: bool,
    thread: JoinHandle<Result<Brought>>,
}

pub struct Materials {
    bringer: Arc<MaterialBringer>,
    held: BTreeMap<String, Held>,
    coming: Vec<Coming>,
    left_out: BTreeSet<String>,
    written_again: Receiver<String>,
    wanted: Wanted,
    changes: u64,
}

fn as_the_alpha_is_heeded(material: &scene::Material) -> Role {
    if material.alpha != ALPHA_CUT {
        return Role::Colour;
    }

    let below = (material.cut_below / material.opacity.max(f32::MIN_POSITIVE)).clamp(0.0, 1.0);
    let step = (below * STEPS_A_CUT_IS_COOKED_IN).round() / STEPS_A_CUT_IS_COOKED_IN;

    Role::CutColour {
        below: (step * f32::from(u8::MAX)) as u8,
    }
}

pub fn pictures_of_a_material(
    material: &scene::Material,
) -> [(&str, Role); WAYS_A_PICTURE_IS_USED] {
    [
        (&material.colour_picture, as_the_alpha_is_heeded(material)),
        (&material.finish_picture, Role::RoughnessAndMetalness),
        (&material.relief_picture, Role::Normal),
        (&material.occlusion_picture, Role::Occlusion),
        (&material.glow_picture, Role::Colour),
    ]
}

fn asked_by(material: &scene::Material) -> Asked {
    pictures_of_a_material(material)
        .map(|(file, role)| (!file.is_empty()).then(|| (file.to_owned(), role.into())))
}

fn in_the_space(colour: [f32; 3], colours_in: ColoursIn) -> Vec3 {
    let [red, green, blue, _] = tinted(colour, colours_in);

    Vec3::new(red, green, blue)
}

fn dressed(material: &scene::Material, hung: &Hung) -> Material {
    let Hung {
        textures: [colour, finish, relief, occlusion, glow],
        colours_in,
        roughness_in,
    } = *hung;

    Material {
        colour: Textured {
            factor: in_the_space(material.colour, colours_in)
                .extend(material.opacity)
                .to_array(),
            texture: colour,
        },
        finish: Finish::MetalAndRoughness {
            metalness: material.metal,
            roughness: material.roughness,
            texture: finish.map(|finish| (finish, roughness_in)),
        },
        nits: Textured {
            factor: in_the_space(material.glow, colours_in) * material.nits,
            texture: glow,
        },
        relief: Textured {
            factor: material.stands_out,
            texture: relief,
        },
        occlusion: Textured {
            factor: material.occludes,
            texture: occlusion,
        },
        cut: match material.alpha.as_str() {
            ALPHA_CUT => Cut::Below(material.cut_below),
            ALPHA_BLENDED => Cut::ByChance,
            _ => Cut::Nothing,
        },
        transmission: material.transmission,
        index: material.index,
        inside: if material.filled {
            Inside::Filled {
                left: in_the_space(material.left, colours_in),
                after_metres: material.left_after,
            }
        } else {
            Inside::Nothing
        },
        lets_through: material.lets_through,
        laid: Tiling {
            times: Vec2::new(material.across, material.down),
            moved: Vec2::new(material.moved_across, material.moved_down),
        },
        colours_in,
        ..Material::default()
    }
}

impl From<scene::Error> for Unresolved {
    fn from(source: scene::Error) -> Self {
        Self(Box::new(Error::Material { source }))
    }
}

impl From<Error> for Unresolved {
    fn from(error: Error) -> Self {
        Self(Box::new(error))
    }
}

fn read_from(path: &Path) -> Result<MaterialFile> {
    let reading = |source| Error::ReadingAMaterial {
        path: path.to_owned(),
        source,
    };
    let bytes = files::bytes_of(path).map_err(reading)?;

    if bytes > MOST_BYTES_OF_A_MATERIAL {
        return Err(Error::MaterialTooLarge {
            path: path.to_owned(),
            bytes,
        });
    }

    MaterialFile::read(&files::read_to_string(path).map_err(reading)?)
        .map_err(|source| Error::Material { source })
}

pub fn material_among(
    file: &str,
    drafts: &MaterialDrafts,
    found: impl Fn(&str) -> Result<PathBuf>,
) -> Result<Resolved> {
    resolved(file, |file| {
        drafts.get(file).map_or_else(
            || {
                found(file)
                    .and_then(|path| read_from(&path))
                    .map_err(Unresolved::from)
            },
            |draft| Ok(draft.clone()),
        )
    })
    .map_err(|Unresolved(error)| *error)
}

impl Tails {
    fn of(bringer: &MaterialBringer, asked: &Asked, lacks: &mut BTreeSet<String>) -> Self {
        let mut read = |picture: &Option<(String, ReadAs)>| {
            let (file, read_as) = picture.as_ref()?;

            bringer.eye.on(file);
            bringer
                .roots
                .found(file)
                .and_then(|path| {
                    bringer
                        .library
                        .levels_of_a_picture(&path, *read_as, bringer.since)
                        .map_err(|source| Error::Asset { source })
                })
                .map(|Cooked { name, it, .. }| {
                    Tail::of(&bringer.library, Shelf::Pictures, name, it)
                })
                .inspect_err(|error| {
                    tracing::error!(
                        error = error as &dyn std::error::Error,
                        file,
                        "a picture of a material is left out"
                    );
                    lacks.insert(file.clone());
                })
                .ok()
        };

        Self(asked.each_ref().map(&mut read))
    }

    fn are_of_two_spaces(&self) -> bool {
        let [colour, .., glow] = &self.0;

        colour
            .as_ref()
            .zip(glow.as_ref())
            .is_some_and(|(colour, glow)| colour.colours() != glow.colours())
    }

    fn in_one_space(bringer: &MaterialBringer, asked: &Asked) -> (Self, BTreeSet<String>) {
        let mut lacks = BTreeSet::new();

        let tails = Self::of(bringer, asked, &mut lacks);

        if !tails.are_of_two_spaces() {
            return (tails, lacks);
        }

        let into_the_working_space = |picture: &mut Option<(String, ReadAs)>| {
            if let Some((_, read_as)) = picture {
                read_as.tags = Tags::IntoTheWorkingSpace;
            }
        };

        let mut brought = asked.clone();

        let [colour, .., glow] = &mut brought;

        into_the_working_space(colour);
        into_the_working_space(glow);

        (Self::of(bringer, &brought, &mut lacks), lacks)
    }

    fn put_up(&self, loader: &mut Loader) -> laurus_render::Result<Hung> {
        let Self(tails) = self;
        let [colour, finish, .., glow] = tails;

        let colours_in = colour
            .as_ref()
            .or(glow.as_ref())
            .map_or(ColoursIn::Bt709, Tail::colours);
        let roughness_in = finish.as_ref().map_or(RoughnessIn::Green, |tail| {
            roughness_as_held_in(tail.coding())
        });
        let mut textures = [None; WAYS_A_PICTURE_IS_USED];

        for (texture, tail) in textures.iter_mut().zip(tails) {
            *texture = finer::put_up(loader, tail)?.first().copied();
        }

        Ok(Hung {
            textures,
            colours_in,
            roughness_in,
        })
    }
}

pub const fn roughness_as_held_in(coding: Coding) -> RoughnessIn {
    match coding {
        Coding::TwoChannelBlocks => RoughnessIn::Red,
        _ => RoughnessIn::Green,
    }
}

impl MaterialBringer {
    pub fn over(library: Library, roots: Roots, eye: Eye) -> Self {
        Self {
            library,
            roots,
            eye,
            since: Tail::SINCE,
            drafts: Mutex::default(),
        }
    }

    #[must_use]
    pub fn that_shows(self, since: Since) -> Self {
        Self { since, ..self }
    }

    fn resolved(&self, file: &str) -> Result<Resolved> {
        let drafts = self.drafts.lock().clone();

        material_among(file, &drafts, |file| {
            self.eye.on(file);
            self.roots.found(file)
        })
    }

    pub fn dresses(&self, material: &scene::Material, loader: &mut Loader) -> Result<Material> {
        let (tails, _) = Tails::in_one_space(self, &asked_by(material));

        tails
            .put_up(loader)
            .map(|hung| dressed(material, &hung))
            .map_err(|source| Error::Render { source })
    }

    fn loads(&self, material: &scene::Material, loader: &mut Loader) -> Result<Loaded> {
        let render = |source| Error::Render { source };
        let asked = asked_by(material);

        let (tails, lacks) = Tails::in_one_space(self, &asked);
        let hung = tails.put_up(loader).map_err(render)?;

        Ok(Loaded {
            material: loader.material(&dressed(material, &hung)).map_err(render)?,
            hung,
            asked,
            lacks,
        })
    }

    fn brings(&self, file: &str, mut loader: Loader) -> Result<Brought> {
        let _brings = span("bring a material");

        let resolved = self.resolved(file)?;
        let loaded = self.loads(&resolved.material, &mut loader)?;

        Ok(Brought {
            resolved,
            loaded,
            parcel: loader.parcel().map_err(|source| Error::Render { source })?,
        })
    }
}

impl Held {
    fn is_made_of(&self, file: &str) -> bool {
        self.resolved.made_after.iter().any(|after| after == file)
    }

    fn shows(&self, file: &str) -> bool {
        self.loaded
            .asked
            .iter()
            .flatten()
            .any(|(picture, _)| picture == file)
    }

    fn worn(&self) -> Worn {
        let material = &self.resolved.material;
        let is_seen_through = [ALPHA_CUT, ALPHA_BLENDED].contains(&material.alpha.as_str());

        Worn {
            lent: Lent {
                by: self.parcel,
                material: self.loaded.material,
            },
            is_cut: is_seen_through || material.transmission > 0.0,
            glows: material.nits > 0.0,
        }
    }
}

impl Materials {
    pub fn kept_in(library: PathBuf, roots: Roots, watcher: &Watcher, wanted: Wanted) -> Self {
        let (eye, written_again) = watcher.eye();
        let library = Library::in_folder(library).while_it_is(wanted.clone());

        Self {
            bringer: Arc::new(MaterialBringer::over(library, roots, eye)),
            held: BTreeMap::new(),
            coming: Vec::new(),
            left_out: BTreeSet::new(),
            written_again,
            wanted,
            changes: 0,
        }
    }

    pub const fn changes(&self) -> u64 {
        self.changes
    }

    pub fn missing(&self) -> impl Iterator<Item = &String> {
        let make_no_sense = self
            .held
            .iter()
            .filter(|(_, held)| held.makes_no_sense)
            .map(|(file, _)| file);

        self.held
            .values()
            .flat_map(|held| &held.loaded.lacks)
            .chain(make_no_sense)
            .chain(&self.left_out)
    }

    pub fn is_bringing(&self) -> Option<&str> {
        self.coming.first().map(|coming| coming.file.as_str())
    }

    pub fn worn(&self, file: &str) -> Option<Worn> {
        self.held.get(file).map(Held::worn)
    }

    pub fn drafts(&mut self, file: &str, draft: Option<MaterialFile>) {
        let mut drafts = self.bringer.drafts.lock();

        let is_changed = match draft {
            Some(draft) if drafts.get(file) == Some(&draft) => false,

            Some(draft) => {
                drafts.insert(file.to_owned(), draft);

                true
            }

            None => drafts.remove(file).is_some(),
        };

        drop(drafts);

        if is_changed {
            self.is_written_again(file);
        }
    }

    fn is_written_again(&mut self, file: &str) {
        self.left_out.clear();

        for (own, held) in &mut self.held {
            held.is_outdated |= held.makes_no_sense || own == file || held.is_made_of(file);

            if held.shows(file) {
                held.is_outdated = true;
                held.has_pictures_written_again = true;
            }
        }

        for coming in &mut self.coming {
            coming.is_outdated = true;
        }
    }

    fn hears_what_was_written_again(&mut self) {
        while let Ok(file) = self.written_again.try_recv() {
            tracing::info!(file, "a material or a picture of one was written again");
            self.is_written_again(&file);

            for coming in &mut self.coming {
                coming.has_pictures_written_again = true;
            }
        }
    }

    pub fn follow(&mut self, askers: &Askers, world: &mut World, passed: Duration) {
        self.hears_what_was_written_again();

        let finished: Vec<Coming> = self
            .coming
            .extract_if(.., |coming| coming.thread.is_finished())
            .collect();

        for coming in finished {
            self.arrived(coming, world);
        }

        self.settles(world);

        let asked: BTreeSet<String> = askers
            .asks()
            .filter_map(|(ask, _)| match ask {
                Ask::Seen { wears, .. } if !wears.is_empty() => Some(Wears::read(wears)),
                _ => None,
            })
            .flat_map(|wears| wears.files().map(str::to_owned).collect::<Vec<_>>())
            .collect();

        for (file, held) in &mut self.held {
            held.unworn = if asked.contains(file) {
                Duration::ZERO
            } else {
                held.unworn + passed
            };
        }

        let unworn = self
            .held
            .extract_if(.., |_, held| held.unworn >= KEPT_WHILE_NOTHING_WEARS_IT);

        for (_, held) in unworn {
            world.let_go(held.parcel);
        }

        self.left_out.retain(|file| asked.contains(file));

        for file in asked {
            if !self.held.contains_key(&file)
                && !self.left_out.contains(&file)
                && !self.is_coming(&file)
            {
                self.sends_for(file, world);
            }
        }
    }

    pub fn waits_for_what_is_coming(&mut self, world: &mut World) -> bool {
        let was_coming = !self.coming.is_empty();

        while let Some(coming) = self.coming.pop() {
            self.arrived(coming, world);
        }

        was_coming
    }

    fn is_coming(&self, file: &str) -> bool {
        self.coming.iter().any(|coming| coming.file == file)
    }

    fn settles(&mut self, world: &mut World) {
        let outdated: Vec<String> = self
            .held
            .iter()
            .filter(|(_, held)| held.is_outdated)
            .map(|(file, _)| file.clone())
            .collect();

        for file in outdated {
            let found = self.bringer.resolved(&file);
            let Some(held) = self.held.get_mut(&file) else {
                continue;
            };

            held.is_outdated = false;

            let resolved = match found {
                Ok(resolved) => resolved,

                Err(error) => {
                    tracing::error!(
                        error = &error as &dyn std::error::Error,
                        file,
                        "a material written again makes no sense and stays as it was"
                    );

                    held.makes_no_sense = true;

                    continue;
                }
            };

            held.makes_no_sense = false;

            let asked = asked_by(&resolved.material);
            let wants_others =
                std::mem::take(&mut held.has_pictures_written_again) || asked != held.loaded.asked;

            for (texture, asked) in held.loaded.hung.textures.iter_mut().zip(&asked) {
                *texture = texture.filter(|_| asked.is_some());
            }

            held.resolved = resolved;
            self.changes += 1;

            let now = dressed(&held.resolved.material, &held.loaded.hung);

            if let Err(error) = world.redress(held.parcel, &[now]) {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    file,
                    "a material could not be made to look otherwise"
                );
            }

            if !wants_others {
                continue;
            }

            if let Some(coming) = self.coming.iter_mut().find(|coming| coming.file == file) {
                coming.is_outdated = true;
            } else {
                self.sends_for(file, world);
            }
        }
    }

    fn sends_for(&mut self, file: String, world: &World) {
        let bringer = Arc::clone(&self.bringer);
        let loader = world.loader();

        let sent = Builder::new()
            .name(BRINGS_A_MATERIAL.to_owned())
            .spawn({
                let file = file.clone();

                move || SOON.do_it(|| bringer.brings(&file, loader))
            })
            .map_err(|source| Error::NoThreadToReadOn { source });

        match sent {
            Ok(thread) => self.coming.push(Coming {
                file,
                is_outdated: false,
                has_pictures_written_again: false,
                thread,
            }),

            Err(error) => self.leaves_out(file, &error),
        }
    }

    fn leaves_out(&mut self, file: String, error: &Error) {
        tracing::error!(
            error = error as &dyn std::error::Error,
            file,
            "a material is left out, and what would wear it wears its own"
        );

        if !self.held.contains_key(&file) {
            self.left_out.insert(file);
        }
    }

    fn arrived(&mut self, coming: Coming, world: &mut World) {
        let Coming {
            file,
            is_outdated,
            has_pictures_written_again,
            thread,
        } = coming;

        let taken = thread
            .join()
            .unwrap_or_else(|why| panic::resume_unwind(why))
            .and_then(
                |Brought {
                     resolved,
                     loaded,
                     parcel,
                 }| {
                    let parcel = world
                        .take_in(parcel)
                        .map_err(|source| Error::Render { source })?;

                    Ok(Held {
                        resolved,
                        loaded,
                        parcel,
                        unworn: Duration::ZERO,
                        is_outdated,
                        has_pictures_written_again,
                        makes_no_sense: false,
                    })
                },
            );

        match taken {
            Ok(held) => {
                self.changes += 1;

                if let Some(before) = self.held.insert(file, held) {
                    world.let_go(before.parcel);
                }
            }

            Err(_) if is_outdated => {}
            Err(error) => self.leaves_out(file, &error),
        }
    }
}

impl Drop for Materials {
    fn drop(&mut self) {
        self.wanted.give_up();

        for coming in self.coming.drain(..) {
            coming.thread.join().ok();
        }
    }
}
