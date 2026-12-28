pub mod coded;

use std::{
    collections::{BTreeMap, BTreeSet},
    mem, panic,
    path::{Path, PathBuf},
    sync::{Arc, mpsc::Receiver},
    thread::{Builder, JoinHandle},
    time::Duration,
};

use glam::{Vec2, Vec3};
use laurus_asset::{Cooked, Library, Role, Since, Tags, Wanted, files};
use laurus_core::{Coding, span};
use laurus_render::{
    Coat, ColoursIn, Cut, Finish, Grain, Inside, Lent, Loader, Material, MaterialId, Parcel,
    ParcelId, Reworded, RoughnessIn, Seeping, Sheen, TextureId, Textured, Tiling, World,
};
use laurus_scene::{
    self as scene, ALPHA_BLENDED, ALPHA_CUT, MaterialFile, Resolved, Wears, resolved,
};
use parking_lot::Mutex;

use crate::{
    askers::{Ask, Askers},
    blocks::grid,
    error::{Error, Result},
    finer::{self, Shelf, Tail},
    hands::SOON,
    materials::coded::{Coded, asked_by_code, unheeded},
    pictured::Pictured,
    roots::Roots,
    shared_values::{SharedNow, SharedValues},
    sprites::tinted,
    watch::{Eye, Watcher},
    workshop::{Looked, Texts, Workshop, drafts_by_nodes},
};

const BRINGS_A_MATERIAL: &str = "laurus-material";
const KEPT_WHILE_NOTHING_WEARS_IT: Duration = Duration::from_secs(30);
pub const MOST_BYTES_OF_A_MATERIAL: u64 = 1 << 20;
const STEPS_A_CUT_IS_COOKED_IN: f32 = 8.0;
const WAYS_A_PICTURE_IS_USED: usize = 11;
const SLOT_OF_THE_COLOUR: usize = 0;
const SLOT_OF_THE_FINISH: usize = 1;
const SLOT_OF_THE_GLOW: usize = 4;
const SLOT_OF_THE_SHEEN: usize = 5;
const METRES_A_MILLIMETRE: f32 = 1e-3;
const SLOTS_OF_COLOURS: [usize; 3] = [SLOT_OF_THE_COLOUR, SLOT_OF_THE_GLOW, SLOT_OF_THE_SHEEN];

const LOOK_WHERE_CODE_DOES_NOT_WORK: [f32; 3] = [0.75, 0.02, 0.35];

type Asked = Vec<Option<Pictured<String>>>;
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

pub struct Tails(Vec<Option<Tail>>);

enum Look {
    ByItsValues(Hung),
    ByCode(Coded),
    CodeDoesNotWork,
}

pub struct MaterialBringer {
    pub library: Library,
    pub roots: Roots,
    pub eye: Eye,
    workshop: Arc<Workshop>,
    since: Since,
    drafts: Mutex<MaterialDrafts>,
    shared: Mutex<SharedValues>,
}

pub struct Loaded {
    pub material: MaterialId,
    look: Look,
    asked: Asked,
    lacks: BTreeSet<String>,
    texts: BTreeSet<String>,
    shares_from: BTreeSet<PathBuf>,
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
    must_be_brought_again: bool,
    makes_no_sense: bool,
}

struct Coming {
    file: String,
    is_outdated: bool,
    must_be_brought_again: bool,
    thread: JoinHandle<Result<Brought>>,
}

struct Settling {
    file: String,
    brought: Brought,
    is_outdated: bool,
    must_be_brought_again: bool,
}

pub struct Materials {
    bringer: Arc<MaterialBringer>,
    held: BTreeMap<String, Held>,
    coming: Vec<Coming>,
    settling: Vec<Settling>,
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
) -> [Pictured<&str>; WAYS_A_PICTURE_IS_USED] {
    let relief = &material.relief_picture;

    [
        Pictured::alone(&material.colour_picture, as_the_alpha_is_heeded(material)),
        Pictured::alone(&material.finish_picture, Role::RoughnessAndMetalness).over(
            relief,
            material.stands_out,
            material.roughness,
        ),
        Pictured::alone(relief, Role::Normal),
        Pictured::alone(&material.occlusion_picture, Role::Occlusion),
        Pictured::alone(&material.glow_picture, Role::Colour),
        Pictured::alone(&material.sheen_picture, Role::Colour),
        Pictured::alone(&material.seeps_picture, Role::Colour),
        Pictured::alone(&material.seeps_forward_picture, Role::Occlusion),
        Pictured::alone(&material.coat_picture, Role::Data),
        Pictured::alone(&material.coat_relief_picture, Role::Normal),
        Pictured::alone(&material.grain_picture, Role::Data),
    ]
}

fn asked_by(material: &scene::Material) -> Asked {
    pictures_of_a_material(material)
        .map(|picture| (!picture.file.is_empty()).then(|| picture.owned()))
        .into()
}

fn where_code_does_not_work() -> Material {
    let [red, green, blue] = LOOK_WHERE_CODE_DOES_NOT_WORK;

    Material {
        colour: Textured {
            factor: [red, green, blue, 1.0],
            texture: None,
        },
        colours_in: ColoursIn::Bt709,
        ..Material::default()
    }
}

fn by_code_alone(file: &str, material: &scene::Material) -> Result<()> {
    material
        .said_though_worked_out_by_code()
        .map_or(Ok(()), |field| {
            Err(Error::NotByCode {
                file: file.to_owned(),
                field,
            })
        })
}

fn text_by_nodes(resolved: &Resolved) -> Option<Option<&str>> {
    let by = resolved.by_nodes.as_ref()?;

    Some(by.told.as_ref().ok().map(|told| told.text.as_str()))
}

fn is_of_the_same_code(one: &Resolved, other: &Resolved) -> bool {
    one.material.code == other.material.code && text_by_nodes(one) == text_by_nodes(other)
}

fn in_the_space(colour: [f32; 3], colours_in: ColoursIn) -> Vec3 {
    let [red, green, blue, _] = tinted(colour, colours_in);

    Vec3::new(red, green, blue)
}

fn dressed(material: &scene::Material, hung: &Hung) -> Material {
    let Hung {
        textures:
            [
                colour,
                finish,
                relief,
                occlusion,
                glow,
                sheen,
                seeping,
                ahead,
                coat,
                coat_relief,
                grain,
            ],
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
        sheen: (material.sheen != [0.0; 3]).then(|| Sheen {
            colour: Textured {
                factor: in_the_space(material.sheen, colours_in),
                texture: sheen,
            },
            roughness: Textured {
                factor: material.sheen_roughness,
                texture: sheen,
            },
            ..Sheen::default()
        }),
        seeps: (material.seeps > 0.0).then(|| Seeping {
            metres: Textured {
                factor: Vec3::from(material.seeps_millimetres) * METRES_A_MILLIMETRE,
                texture: seeping,
            },
            share: Textured {
                factor: material.seeps,
                texture: seeping,
            },
            forward: Textured {
                factor: material.seeps_forward,
                texture: ahead,
            },
            ..Seeping::default()
        }),
        coat: (material.coat > 0.0).then(|| Coat {
            strength: Textured {
                factor: material.coat,
                texture: coat,
            },
            roughness: Textured {
                factor: material.coat_roughness,
                texture: coat,
            },
            relief: Textured {
                factor: material.coat_stands_out,
                texture: coat_relief,
            },
            ..Coat::default()
        }),
        grain: (material.grain > 0.0).then(|| Grain {
            strength: Textured {
                factor: material.grain,
                texture: grain,
            },
            turned: material.grain_turned.to_radians(),
            ..Grain::default()
        }),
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
        let mut read = |picture: &Option<Pictured<String>>| {
            let picture = picture.as_ref()?;
            let file = &picture.file;

            bringer.eye.on(file);
            picture
                .found(|file| bringer.found(file))
                .and_then(|found| {
                    found
                        .cooked(&bringer.library, bringer.since)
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

        Self(asked.iter().map(&mut read).collect())
    }

    fn spaces(&self) -> impl Iterator<Item = ColoursIn> {
        SLOTS_OF_COLOURS
            .into_iter()
            .filter_map(|slot| self.0.get(slot)?.as_ref().map(Tail::colours))
    }

    fn are_of_two_spaces(&self) -> bool {
        self.spaces()
            .next()
            .is_some_and(|first| self.spaces().any(|other| other != first))
    }

    fn in_one_space(bringer: &MaterialBringer, asked: &Asked) -> (Self, BTreeSet<String>) {
        let mut lacks = BTreeSet::new();

        let tails = Self::of(bringer, asked, &mut lacks);

        if !tails.are_of_two_spaces() {
            return (tails, lacks);
        }

        let into_the_working_space = |picture: &mut Option<Pictured<String>>| {
            if let Some(Pictured { read_as, .. }) = picture {
                read_as.tags = Tags::IntoTheWorkingSpace;
            }
        };

        let mut brought = asked.clone();

        for slot in SLOTS_OF_COLOURS {
            if let Some(picture) = brought.get_mut(slot) {
                into_the_working_space(picture);
            }
        }

        (Self::of(bringer, &brought, &mut lacks), lacks)
    }

    fn put_up(&self, loader: &mut Loader) -> laurus_render::Result<Hung> {
        let Self(tails) = self;
        let at = |slot: usize| tails.get(slot).and_then(Option::as_ref);

        let colours_in = self.spaces().next().unwrap_or(ColoursIn::Bt709);
        let roughness_in = at(SLOT_OF_THE_FINISH).map_or(RoughnessIn::Green, |tail| {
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
            shared: Mutex::new(SharedValues::of(&roots)),
            roots,
            eye,
            workshop: Workshop::of_this_process(),
            since: Tail::SINCE,
            drafts: Mutex::default(),
        }
    }

    #[must_use]
    pub fn that_shows(self, since: Since) -> Self {
        Self { since, ..self }
    }

    pub fn sharing(self, values: &SharedValues) -> Self {
        *self.shared.lock() = values.clone();

        self
    }

    fn found(&self, picture: &str) -> Result<PathBuf> {
        grid::found(picture).map_or_else(|| self.roots.found(picture), Ok)
    }

    fn resolved(&self, file: &str) -> Result<Resolved> {
        if let Some(grid) = grid::material_of(file) {
            return resolved(file, |_| Ok(grid.clone())).map_err(|Unresolved(error)| *error);
        }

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
            look: Look::ByItsValues(hung),
            asked,
            lacks,
            texts: BTreeSet::new(),
            shares_from: BTreeSet::new(),
        })
    }

    fn looked_at_the_code(&self, resolved: &Resolved) -> Option<Looked> {
        let code = &resolved.material.code;

        if code.is_empty() {
            return None;
        }

        let mut looked = match drafts_by_nodes(resolved) {
            Ok(drafts) => {
                let texts = Texts {
                    roots: &self.roots,
                    drafts: &drafts,
                    shared: &self.shared.lock().clone(),
                };

                self.workshop.works_out(code, texts, &self.library)
            }

            Err(error) => Looked::that_does_not_work(code, error),
        };

        if resolved.by_nodes.is_some() {
            looked.at.remove(code);
        }

        for text in &looked.at {
            self.eye.on(text);
        }

        Some(looked)
    }

    fn loads_code(
        &self,
        (file, resolved): (&str, &Resolved),
        Looked { at, found, .. }: Looked,
        loader: &mut Loader,
    ) -> Result<Loaded> {
        let render = |source| Error::Render { source };
        let Resolved {
            material, values, ..
        } = resolved;

        let worked = match by_code_alone(file, material).and(found) {
            Ok(worked) => worked,

            Err(error) => {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    file,
                    code = material.code,
                    "a material shows that its code does not work"
                );

                return Ok(Loaded {
                    material: loader
                        .material(&where_code_does_not_work())
                        .map_err(render)?,
                    look: Look::CodeDoesNotWork,
                    asked: Asked::new(),
                    lacks: BTreeSet::from([material.code.clone()]),
                    texts: at,
                    shares_from: self.shared.lock().files().clone(),
                });
            }
        };

        for name in unheeded(&worked.properties, values) {
            tracing::warn!(
                file,
                code = material.code,
                name,
                "a value of a material is of no property its code declares, or of another kind"
            );
        }

        let asked = asked_by_code(&worked.properties, values);
        let mut lacks = BTreeSet::new();

        let tails = Tails::of(self, &asked, &mut lacks);
        let now = SharedNow::as_the_project_says(self.shared.lock().clone());

        let coded = Coded::put_up(&material.code, worked, &tails, &now, loader).map_err(render)?;
        let shares_from = if coded.shares_any() {
            now.values.files().clone()
        } else {
            BTreeSet::new()
        };

        Ok(Loaded {
            material: coded
                .works(values, |works| {
                    loader.coded(&where_code_does_not_work(), works)
                })
                .map_err(render)?,
            look: Look::ByCode(coded),
            asked,
            lacks,
            texts: at,
            shares_from,
        })
    }

    pub fn loads_all(
        &self,
        file: &str,
        resolved: &Resolved,
        loader: &mut Loader,
    ) -> Result<Loaded> {
        let looked = self.looked_at_the_code(resolved);

        SOON.do_it(|| match looked {
            Some(looked) => self.loads_code((file, resolved), looked, loader),
            None => self.loads(&resolved.material, loader),
        })
    }

    fn brings(&self, file: &str, mut loader: Loader) -> Result<Brought> {
        let _brings = span("bring a material");

        let resolved = self.resolved(file)?;
        let loaded = self.loads_all(file, &resolved, &mut loader)?;

        Ok(Brought {
            resolved,
            loaded,
            parcel: loader.parcel().map_err(|source| Error::Render { source })?,
        })
    }
}

impl Loaded {
    pub fn files(&self) -> impl Iterator<Item = &String> {
        self.asked
            .iter()
            .flatten()
            .map(|picture| &picture.file)
            .chain(&self.texts)
    }

    pub const fn shares_from(&self) -> &BTreeSet<PathBuf> {
        &self.shares_from
    }

    const fn code(&self) -> Option<&Coded> {
        match &self.look {
            Look::ByCode(coded) => Some(coded),
            Look::ByItsValues(_) | Look::CodeDoesNotWork => None,
        }
    }
}

impl Brought {
    fn is_held_back_by(&self, held: &Held) -> bool {
        matches!(self.loaded.look, Look::CodeDoesNotWork)
            && held
                .loaded
                .code()
                .is_some_and(|coded| coded.file == self.resolved.material.code)
    }
}

impl Held {
    fn is_written_in(&self, file: &str) -> bool {
        self.loaded.texts.contains(file)
    }

    fn is_told_otherwise(&mut self, resolved: Resolved, world: &mut World) -> bool {
        let is_of_the_same_code = is_of_the_same_code(&resolved, &self.resolved);
        let must_be_brought_again = std::mem::take(&mut self.must_be_brought_again)
            || self.loaded.lacks.contains(&resolved.material.code);

        let asked = match &self.loaded.look {
            Look::ByItsValues(_) if is_of_the_same_code => asked_by(&resolved.material),

            Look::ByCode(coded)
                if is_of_the_same_code
                    && resolved.material.said_though_worked_out_by_code().is_none() =>
            {
                asked_by_code(&coded.worked.properties, &resolved.values)
            }

            _ => return true,
        };

        let changed = match &mut self.loaded.look {
            Look::ByItsValues(hung) => {
                for (texture, asked) in hung.textures.iter_mut().zip(&asked) {
                    *texture = texture.filter(|_| asked.is_some());
                }

                world.redress(self.parcel, &[dressed(&resolved.material, hung)])
            }

            Look::ByCode(coded) => {
                coded.lets_go_of_what_is_not_asked(&asked);

                coded.works(&resolved.values, |works| {
                    world.recodes(self.parcel, self.loaded.material, works)
                })
            }

            Look::CodeDoesNotWork => Ok(()),
        };

        self.resolved = resolved;

        if let Err(error) = changed {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "a material could not be made to look otherwise"
            );
        }

        must_be_brought_again || asked != self.loaded.asked
    }

    fn is_made_of(&self, file: &str) -> bool {
        self.resolved.made_after.iter().any(|after| after == file)
    }

    fn shows(&self, file: &str) -> bool {
        self.loaded
            .asked
            .iter()
            .flatten()
            .any(|picture| picture.file == file)
    }

    fn worn(&self) -> Worn {
        let material = &self.resolved.material;
        let is_by_its_values = matches!(self.loaded.look, Look::ByItsValues(_));
        let is_cut_by_its_code = self
            .loaded
            .code()
            .is_some_and(|coded| coded.worked.code.code().cuts());
        let is_seen_through = material.transmission > 0.0
            || [ALPHA_CUT, ALPHA_BLENDED].contains(&material.alpha.as_str());

        Worn {
            lent: Lent {
                by: self.parcel,
                material: self.loaded.material,
            },
            is_cut: is_cut_by_its_code || (is_by_its_values && is_seen_through),
            glows: is_by_its_values && material.nits > 0.0,
        }
    }
}

impl Materials {
    pub fn kept_in(library: PathBuf, roots: Roots, watcher: &Watcher, wanted: Wanted) -> Self {
        let (eye, written_again) = watcher.eye();
        let library = Library::in_folder(library).while_it_is(wanted.clone());

        let workshop = if roots.are_packed() {
            Arc::new(Workshop::with(None))
        } else {
            Workshop::of_this_process()
        };

        Self {
            bringer: Arc::new(MaterialBringer {
                workshop,
                ..MaterialBringer::over(library, roots, eye)
            }),
            held: BTreeMap::new(),
            coming: Vec::new(),
            settling: Vec::new(),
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
        self.coming
            .first()
            .map(|coming| coming.file.as_str())
            .or_else(|| self.settling.first().map(|settling| settling.file.as_str()))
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

            if held.shows(file) || held.is_written_in(file) {
                held.is_outdated = true;
                held.must_be_brought_again = true;
            }
        }

        for coming in &mut self.coming {
            coming.is_outdated = true;
        }

        for settling in &mut self.settling {
            settling.is_outdated = true;
        }
    }

    fn hears_what_was_written_again(&mut self) {
        while let Ok(file) = self.written_again.try_recv() {
            tracing::info!(file, "a material or a picture of one was written again");
            self.is_written_again(&file);

            for coming in &mut self.coming {
                coming.must_be_brought_again = true;
            }

            for settling in &mut self.settling {
                settling.must_be_brought_again = true;
            }
        }
    }

    fn follows_what_is_shared(&mut self, values: &SharedValues) {
        let before = {
            let mut held = self.bringer.shared.lock();

            if held.is(values) {
                return;
            }

            mem::replace(&mut *held, values.clone())
        };

        if before.are_of_the_same_kinds(values) {
            return;
        }

        let reads_what_is_shared = |held: &Held| match &held.loaded.look {
            Look::ByCode(coded) => coded.shares_any(),
            Look::CodeDoesNotWork => true,
            Look::ByItsValues(_) => false,
        };

        for held in self
            .held
            .values_mut()
            .filter(|held| reads_what_is_shared(held))
        {
            held.is_outdated = true;
            held.must_be_brought_again = true;
        }

        for coming in &mut self.coming {
            coming.is_outdated = true;
            coming.must_be_brought_again = true;
        }

        for settling in &mut self.settling {
            settling.is_outdated = true;
            settling.must_be_brought_again = true;
        }
    }

    fn takes_up_what_is_shared(&mut self, now: &SharedNow, world: &mut World) {
        let mut are_lit_otherwise = false;

        let changed: Vec<_> = self
            .held
            .values_mut()
            .filter_map(|held| {
                let Look::ByCode(coded) = &mut held.loaded.look else {
                    return None;
                };
                let changed = coded.takes_up(now);

                are_lit_otherwise |= changed.lights;

                (!changed.words.is_empty()).then_some((
                    held.parcel,
                    held.loaded.material,
                    changed.words,
                ))
            })
            .collect();

        let reworded: Vec<Reworded<'_>> = changed
            .iter()
            .map(|(by, material, words)| Reworded {
                by: *by,
                material: *material,
                words,
            })
            .collect();

        if let Err(error) = world.rewords(&reworded, are_lit_otherwise) {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "a value the project shares could not be told to the materials that read it"
            );
        }
    }

    pub fn follow(
        &mut self,
        askers: &Askers,
        now: &SharedNow,
        world: &mut World,
        passed: Duration,
    ) {
        self.hears_what_was_written_again();
        self.follows_what_is_shared(&now.values);

        let finished: Vec<Coming> = self
            .coming
            .extract_if(.., |coming| coming.thread.is_finished())
            .collect();

        for coming in finished {
            self.arrived(coming, world);
        }

        self.takes_in_what_is_shown(world);
        self.settles(world);
        self.takes_up_what_is_shared(now, world);

        let asked: BTreeSet<String> = askers
            .asks()
            .filter_map(|(ask, _)| match ask {
                Ask::Seen { wears, .. } if !wears.is_empty() => Some(
                    Wears::read(wears)
                        .files()
                        .map(str::to_owned)
                        .collect::<Vec<_>>(),
                ),

                Ask::Wears { file } => Some(vec![file.clone()]),
                _ => None,
            })
            .flatten()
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
        self.settling
            .retain(|settling| asked.contains(&settling.file));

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
        let was_coming = !(self.coming.is_empty() && self.settling.is_empty());

        while let Some(coming) = self.coming.pop() {
            self.arrived(coming, world);
        }

        for settling in std::mem::take(&mut self.settling) {
            self.takes_in(settling, world);
        }

        if let Err(error) = world.finishes_its_codes() {
            Self::says_no_code_is_joined(&error);
        }

        was_coming
    }

    fn says_no_code_is_joined(error: &laurus_render::Error) {
        tracing::error!(
            error = error as &dyn std::error::Error,
            "the programs that meet surfaces could not take the code of materials in"
        );
    }

    fn takes_in_what_is_shown(&mut self, world: &mut World) {
        if let Err(error) = world.follows_its_codes() {
            Self::says_no_code_is_joined(&error);
            self.settling.clear();
        }

        let shown: Vec<Settling> = self
            .settling
            .extract_if(.., |settling| {
                settling
                    .brought
                    .loaded
                    .code()
                    .is_none_or(|coded| world.shows_the_code(&coded.worked.code))
            })
            .collect();

        for settling in shown {
            self.takes_in(settling, world);
        }
    }

    fn is_coming(&self, file: &str) -> bool {
        self.coming.iter().any(|coming| coming.file == file)
            || self.settling.iter().any(|settling| settling.file == file)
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

            let wants_others = held.is_told_otherwise(resolved, world);

            self.changes += 1;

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

                move || bringer.brings(&file, loader)
            })
            .map_err(|source| Error::NoThreadToReadOn { source });

        match sent {
            Ok(thread) => self.coming.push(Coming {
                file,
                is_outdated: false,
                must_be_brought_again: false,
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
            must_be_brought_again,
            thread,
        } = coming;

        let brought = match thread
            .join()
            .unwrap_or_else(|why| panic::resume_unwind(why))
        {
            Ok(brought) => brought,

            Err(error) => {
                if !is_outdated {
                    self.leaves_out(file, &error);
                }

                return;
            }
        };

        if let Some(held) = self.held.get_mut(&file)
            && brought.is_held_back_by(held)
        {
            held.is_outdated |= is_outdated;
            held.must_be_brought_again |= must_be_brought_again;
            held.loaded.texts = brought.loaded.texts;
            held.loaded.lacks = brought.loaded.lacks;

            return;
        }

        if let Some(coded) = brought.loaded.code() {
            world.awaits_the_code(&coded.worked.code);
        }

        self.settling.retain(|settling| settling.file != file);
        self.settling.push(Settling {
            file,
            brought,
            is_outdated,
            must_be_brought_again,
        });
    }

    fn takes_in(&mut self, settling: Settling, world: &mut World) {
        let Settling {
            file,
            brought:
                Brought {
                    resolved,
                    loaded,
                    parcel,
                },
            is_outdated,
            must_be_brought_again,
        } = settling;

        let parcel = match world.take_in(parcel) {
            Ok(parcel) => parcel,

            Err(source) => {
                self.leaves_out(file, &Error::Render { source });

                return;
            }
        };

        self.changes += 1;

        let held = Held {
            resolved,
            loaded,
            parcel,
            unworn: Duration::ZERO,
            is_outdated,
            must_be_brought_again,
            makes_no_sense: false,
        };

        if let Some(before) = self.held.insert(file, held) {
            world.let_go(before.parcel);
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
