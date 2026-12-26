pub mod shelf;
pub mod sounds;
pub mod sweep;

use std::{
    fmt::Write as _,
    path::{self, Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use laurus_core::{Further, Through, span};

pub use crate::library::sweep::{Stale, Swept, Why};
use crate::{
    along::{Draws, Part},
    aseprite::{Film, is_aseprite},
    breaking::{Cutting, chipped},
    cells::{ReadAs, Tags},
    error::{Error, Result},
    files,
    library::shelf::{
        CUT_AS, MODELS, MODELS_COOKED_AS, NOTES, PANORAMAS, PANORAMAS_COOKED_AS, PICTURES,
        PORTRAITS, PORTRAITS_DRAWN_AS, SURFACES, SURFACES_WORKED_AS, Shelf, TEXTURES,
        TEXTURES_COOKED_AS,
    },
    loose_sheet::LooseSheet,
    model::{
        BYTES_OF_A_NAME, Model,
        pages::{Begun, HowFar},
    },
    panorama::{Panorama, SkyLevels, sky_shown_in_srgb},
    picture::{Picture, as_png, decoded, misread_of},
    stored::Kind,
    tailored::Tailored,
    texture::{Asked, Bumps, Levels, Over, Role, Since, Texture},
    tidied::Tidied,
    worked::SurfaceWorked,
};

pub const COOKED: &str = "cooked";

const WHOLE: Since = Since::Level(0);
const MOST_BYTES_OF_A_PICTURE: u64 = 1 << 29;
const MOST_BYTES_OF_A_SKY: u64 = 2 << 30;
const MOST_BYTES_OF_A_PORTRAIT: u64 = 1 << 22;
const MOST_BYTES_OF_A_WORKED_SURFACE: u64 = 1 << 25;
pub(crate) const MOST_BYTES_OF_A_NOTE: u64 = 1024;
const MOST_ACROSS_A_PORTRAIT: u32 = 1024;
const NOTE_SETTLED_AFTER: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, Default)]
pub struct Wanted {
    given_up: Arc<AtomicBool>,
}

impl Wanted {
    pub fn give_up(&self) {
        self.given_up.store(true, Ordering::Relaxed);
    }

    #[must_use]
    pub fn is_given_up(&self) -> bool {
        self.given_up.load(Ordering::Relaxed)
    }

    fn still(&self) -> Result<()> {
        if self.is_given_up() {
            return Err(Error::GivenUp);
        }

        Ok(())
    }
}

#[derive(Clone)]
pub struct Library {
    folder: PathBuf,
    wanted: Wanted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    JustNow,
    Before,
}

#[derive(Debug)]
pub struct Cooked<T> {
    pub name: [u8; BYTES_OF_A_NAME],
    pub unheld: Option<[u8; BYTES_OF_A_NAME]>,
    pub made: Made,
    pub tidied: Option<Tidied>,
    pub it: T,
}

impl<T> Cooked<T> {
    const fn before(name: [u8; BYTES_OF_A_NAME], it: T) -> Self {
        Self {
            name,
            unheld: None,
            made: Made::Before,
            tidied: None,
            it,
        }
    }
}

fn named(kind: &[u8], cooked_as: u32, parts: &[&[u8]]) -> [u8; BYTES_OF_A_NAME] {
    let mut hasher = blake3::Hasher::new();

    hasher.update(kind);
    hasher.update(&cooked_as.to_le_bytes());

    for part in parts {
        hasher.update(&(part.len() as u64).to_le_bytes());
        hasher.update(part);
    }

    *hasher.finalize().as_bytes()
}

fn name_of_a_model([model, textures]: [u32; 2], source: &[&[u8]]) -> [u8; BYTES_OF_A_NAME] {
    let textures = textures.to_le_bytes();

    named(b"model", model, &[&[&textures[..]], source].concat())
}

fn name_of_a_finish(source: &[u8], role: Role, over: Over<'_>) -> [u8; BYTES_OF_A_NAME] {
    named(
        b"finish over a relief",
        TEXTURES_COOKED_AS,
        &[&role.tag(), &over.bumps.tag(), over.relief, source],
    )
}

fn name_of_a_texture(
    source: &[u8],
    read_as: ReadAs,
    over: Option<Over<'_>>,
) -> [u8; BYTES_OF_A_NAME] {
    if let Some(over) = over {
        return name_of_a_finish(source, read_as.role, over);
    }

    let role = read_as.role.tag();
    let cells = read_as.cells.tag(source);
    let colours = read_as.tag_of_its_colours(source);

    let kind: &[u8] = match (cells, colours) {
        (None, None) => b"texture",
        (Some(_), None) => b"texture in cells",
        (None, Some(_)) => b"tagged texture",
        (Some(_), Some(_)) => b"tagged texture in cells",
    };

    let parts: Vec<&[u8]> = [&role[..]]
        .into_iter()
        .chain(cells.as_ref().map(|cells| &cells[..]))
        .chain(colours)
        .chain([source])
        .collect();

    named(kind, TEXTURES_COOKED_AS, &parts)
}

fn name_of_a_loose_texture(source: &[u8], read_as: ReadAs, colour: &[u8]) -> [u8; BYTES_OF_A_NAME] {
    let role = read_as.role.tag();
    let cells = read_as.cells.laid_by_a_colour();
    let colours = read_as.tag_of_its_colours(source);

    let parts: Vec<&[u8]> = [&role[..], &cells[..], colour]
        .into_iter()
        .chain(colours)
        .chain([source])
        .collect();

    named(b"texture of a loose sheet", TEXTURES_COOKED_AS, &parts)
}

fn name_of_a_panorama(source: &[u8]) -> [u8; BYTES_OF_A_NAME] {
    named(b"panorama", PANORAMAS_COOKED_AS, &[source])
}

fn name_of_a_sky_note(path: &Path, bytes: u64, nanos: u128) -> [u8; BYTES_OF_A_NAME] {
    named(
        b"sky note",
        PANORAMAS_COOKED_AS,
        &[
            path.as_os_str().as_encoded_bytes(),
            &bytes.to_le_bytes(),
            &nanos.to_le_bytes(),
        ],
    )
}

fn name_of_a_packed_sky_note(name: &str, bytes: u64) -> [u8; BYTES_OF_A_NAME] {
    named(
        b"packed sky note",
        PANORAMAS_COOKED_AS,
        &[name.as_bytes(), &bytes.to_le_bytes()],
    )
}

fn name_of_a_packed_sky_note_kept(
    name: &str,
    bytes: u64,
    digests: &[[u8; BYTES_OF_A_NAME]],
) -> [u8; BYTES_OF_A_NAME] {
    let length = bytes.to_le_bytes();
    let mut parts: Vec<&[u8]> = Vec::with_capacity(2 + digests.len());

    parts.push(name.as_bytes());
    parts.push(&length);
    parts.extend(digests.iter().map(<[u8; BYTES_OF_A_NAME]>::as_slice));

    named(b"packed sky note by digests", PANORAMAS_COOKED_AS, &parts)
}

fn hex_of(name: &[u8; BYTES_OF_A_NAME]) -> String {
    let mut file = String::with_capacity(BYTES_OF_A_NAME * 2);

    for byte in name {
        write!(file, "{byte:02x}").ok();
    }

    file
}

pub(crate) fn sky_in_a_note(packed: &[u8]) -> Result<[u8; BYTES_OF_A_NAME]> {
    packed
        .try_into()
        .map_err(|_| Error::Unreadable { kind: Kind::Note })
}

pub fn packed_sky_note(
    name_within_pack: &str,
    bytes: u64,
    sky: &[u8; BYTES_OF_A_NAME],
) -> (String, Vec<u8>) {
    let note = name_of_a_packed_sky_note(name_within_pack, bytes);
    let entry = format!("{COOKED}/{}/{}", NOTES.folder, hex_of(&note));

    (entry, NOTES.packed_bytes(sky))
}

fn loose_sky_note_name(path: &Path, bytes: u64) -> Option<[u8; BYTES_OF_A_NAME]> {
    let written = files::when_written(path)?;
    let age = SystemTime::now().duration_since(written).ok()?;

    if age < NOTE_SETTLED_AFTER {
        return None;
    }

    let nanos = written.duration_since(UNIX_EPOCH).ok()?.as_nanos();
    let absolute = path::absolute(path).ok()?;

    Some(name_of_a_sky_note(&absolute, bytes, nanos))
}

struct SkyNote {
    sky: Option<[u8; BYTES_OF_A_NAME]>,
    to_keep: Option<[u8; BYTES_OF_A_NAME]>,
}

fn name_of_chips(model: &[u8], cutting: Cutting) -> [u8; BYTES_OF_A_NAME] {
    let [pieces, seed] = [cutting.pieces(), cutting.seed()].map(u32::to_le_bytes);
    let through = cutting.through().map(Through::bytes);

    let further = cutting.further().map(Further::bytes);
    let kind: &[u8] = if further.is_some() {
        b"chips that break further"
    } else {
        b"chips"
    };

    let parts: Vec<&[u8]> = [model, &pieces, &seed]
        .into_iter()
        .chain(further.as_ref().map(|further| &further[..]))
        .chain(through.as_ref().map(|through| &through[..]))
        .collect();

    named(kind, CUT_AS, &parts)
}

fn name_of_a_part_along(part: &Part) -> [u8; BYTES_OF_A_NAME] {
    named(b"drawn along a curve", MODELS_COOKED_AS, &[&part.name])
}

pub(crate) fn name_of_a_portrait(model: &[u8; BYTES_OF_A_NAME]) -> [u8; BYTES_OF_A_NAME] {
    named(b"portrait", PORTRAITS_DRAWN_AS, &[model])
}

fn name_of_a_worked_surface(sources: &[u8]) -> [u8; BYTES_OF_A_NAME] {
    named(b"surface", SURFACES_WORKED_AS, &[sources])
}

pub(crate) fn portrait_in(png: &[u8]) -> Result<Picture> {
    let picture = decoded(png)?;

    if picture.width > MOST_ACROSS_A_PORTRAIT || picture.height > MOST_ACROSS_A_PORTRAIT {
        return Err(Error::PictureSize {
            width: picture.width,
            height: picture.height,
        });
    }

    Ok(picture)
}

pub fn film_at(path: &Path) -> Result<Film> {
    Film::read(&source_of_a_picture(path)?)
}

pub fn loose_at(path: &Path) -> Result<LooseSheet> {
    LooseSheet::of_a_source(&source_of_a_picture(path)?)
}

pub fn sky_shown(path: &Path) -> Result<Picture> {
    sky_shown_in_srgb(&source_of_a_picture(path)?)
}

fn source_of_a_picture(path: &Path) -> Result<Vec<u8>> {
    source_no_larger_than(MOST_BYTES_OF_A_PICTURE, path)
}

fn source_of_a_sky(path: &Path) -> Result<Vec<u8>> {
    source_no_larger_than(MOST_BYTES_OF_A_SKY, path)
}

fn source_no_larger_than(most: u64, path: &Path) -> Result<Vec<u8>> {
    let reading = |source| Error::Reading {
        path: path.to_owned(),
        source,
    };
    let bytes = files::bytes_of(path).map_err(reading)?;

    if bytes > most {
        return Err(Error::TooLarge {
            path: path.to_owned(),
            bytes,
            most,
        });
    }

    files::read(path).map_err(reading)
}

fn name_of_a_packed_picture(
    as_it_is: &[u8; BYTES_OF_A_NAME],
    bytes: u64,
    digests: &[[u8; BYTES_OF_A_NAME]],
) -> [u8; BYTES_OF_A_NAME] {
    let length = bytes.to_le_bytes();
    let mut parts: Vec<&[u8]> = Vec::with_capacity(2 + digests.len());

    parts.push(as_it_is);
    parts.push(&length);
    parts.extend(digests.iter().map(<[u8; BYTES_OF_A_NAME]>::as_slice));

    named(b"texture of a pack by digests", TEXTURES_COOKED_AS, &parts)
}

fn name_held_to(as_it_is: &[u8; BYTES_OF_A_NAME], most: u32) -> [u8; BYTES_OF_A_NAME] {
    named(
        b"texture held to a side",
        TEXTURES_COOKED_AS,
        &[&most.to_le_bytes(), as_it_is],
    )
}

fn name_tailored(
    as_it_is: &[u8; BYTES_OF_A_NAME],
    asked: Asked,
    tags: Tags,
) -> [u8; BYTES_OF_A_NAME] {
    if let Some(most) = asked.is_only_held_to() {
        return name_held_to(as_it_is, most);
    }

    if asked.does_nothing() {
        return *as_it_is;
    }

    let most = asked.most_across.unwrap_or(0).to_le_bytes();
    let as_numbers = match asked.as_numbers {
        None => 0,
        Some(true) => 1,
        Some(false) => 2,
    };
    let tags = match tags {
        Tags::PassedOver => 0,
        Tags::Heeded => 1,
        Tags::IntoTheWorkingSpace => 2,
    };

    let flags = [
        u8::from(asked.turns_green),
        as_numbers,
        u8::from(asked.unpacked),
        tags,
    ];

    named(
        b"texture as asked",
        TEXTURES_COOKED_AS,
        &[&most, &flags, as_it_is],
    )
}

fn cooked_texture(
    source: &[u8],
    read_as: ReadAs,
    over: Option<Over<'_>>,
    asked: Asked,
) -> Result<Texture> {
    let _cooks = span("cook a texture");

    let texture = Texture::from_source_as(source, read_as, over, asked)?;

    Ok(match asked.most_across {
        Some(most) => texture.held_to_as(most, read_as.role, asked),
        None => texture,
    })
}

fn begun_on_a_shelf(path: &Path, how_far: Option<HowFar<'_>>) -> Result<Begun> {
    let paged = MODELS.in_pages(path)?;

    Ok(match how_far {
        Some(how_far) => Begun {
            model: paged.begun(how_far)?,
            pages: paged.pages,
        },
        None => Begun::of_a_whole(paged.whole()?),
    })
}

impl Library {
    pub fn in_folder(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
            wanted: Wanted::default(),
        }
    }

    pub fn while_it_is(self, wanted: Wanted) -> Self {
        Self { wanted, ..self }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn of_the_pack_around(&self, file: &Path) -> Option<Self> {
        let pack = files::pack_around(file)?;

        Some(Self {
            folder: pack.join(COOKED),
            wanted: self.wanted.clone(),
        })
    }

    fn is_packed(&self) -> bool {
        files::pack_around(&self.folder).is_some()
    }

    fn path_on(&self, shelf: &Shelf, name: &[u8; BYTES_OF_A_NAME]) -> PathBuf {
        self.folder.join(shelf.folder).join(hex_of(name))
    }

    pub fn path_of_texture(&self, name: &[u8; BYTES_OF_A_NAME]) -> PathBuf {
        self.path_on(&TEXTURES, name)
    }

    pub fn path_of_picture(&self, name: &[u8; BYTES_OF_A_NAME]) -> PathBuf {
        self.path_on(&PICTURES, name)
    }

    pub fn path_of_panorama(&self, name: &[u8; BYTES_OF_A_NAME]) -> PathBuf {
        self.path_on(&PANORAMAS, name)
    }

    pub fn path_of_note(&self, name: &[u8; BYTES_OF_A_NAME]) -> PathBuf {
        self.path_on(&NOTES, name)
    }

    pub fn path_of_model(&self, name: &[u8; BYTES_OF_A_NAME]) -> PathBuf {
        self.path_on(&MODELS, name)
    }

    pub fn path_of_portrait(&self, model: &[u8; BYTES_OF_A_NAME]) -> PathBuf {
        self.path_on(&PORTRAITS, &name_of_a_portrait(model))
    }

    pub fn path_of_a_worked_surface(&self, sources: &[u8; BYTES_OF_A_NAME]) -> PathBuf {
        self.path_on(&SURFACES, &name_of_a_worked_surface(sources))
    }

    pub fn worked_surface(&self, sources: &[u8; BYTES_OF_A_NAME]) -> Result<SurfaceWorked> {
        self.wanted.still()?;

        let path = self.path_of_a_worked_surface(sources);
        let bytes = files::bytes_of(&path).map_err(|source| Error::Reading {
            path: path.clone(),
            source,
        })?;

        if bytes > MOST_BYTES_OF_A_WORKED_SURFACE {
            return Err(Error::TooLarge {
                path,
                bytes,
                most: MOST_BYTES_OF_A_WORKED_SURFACE,
            });
        }

        SURFACES.used(&path, SurfaceWorked::unpacked)
    }

    pub fn keeps_a_worked_surface(
        &self,
        sources: &[u8; BYTES_OF_A_NAME],
        worked: &SurfaceWorked,
    ) -> Result<()> {
        if self.is_packed() {
            return Ok(());
        }

        SURFACES.keeps(&self.path_of_a_worked_surface(sources), &worked.packed())
    }

    pub(crate) fn name_of_a_model_from(source: &[&[u8]]) -> [u8; BYTES_OF_A_NAME] {
        name_of_a_model([MODELS_COOKED_AS, TEXTURES_COOKED_AS], source)
    }

    pub(crate) fn name_of_a_packed_model(path: &Path) -> [u8; BYTES_OF_A_NAME] {
        named(
            b"packed",
            MODELS_COOKED_AS,
            &[path.as_os_str().as_encoded_bytes()],
        )
    }

    pub fn portrait(&self, model: &[u8; BYTES_OF_A_NAME]) -> Result<Picture> {
        self.wanted.still()?;

        let path = self.path_of_portrait(model);
        let bytes = files::bytes_of(&path).map_err(|source| Error::Reading {
            path: path.clone(),
            source,
        })?;

        if bytes > MOST_BYTES_OF_A_PORTRAIT {
            return Err(Error::TooLarge {
                path,
                bytes,
                most: MOST_BYTES_OF_A_PORTRAIT,
            });
        }

        PORTRAITS.used(&path, portrait_in)
    }

    pub fn keeps_a_portrait(&self, model: &[u8; BYTES_OF_A_NAME], png: &[u8]) -> Result<()> {
        if self.is_packed() {
            return Ok(());
        }

        PORTRAITS.keeps(&self.path_of_portrait(model), png)
    }

    fn sky_note(&self, name: &[u8; BYTES_OF_A_NAME]) -> Result<[u8; BYTES_OF_A_NAME]> {
        self.wanted.still()?;

        let path = self.path_of_note(name);
        let bytes = files::bytes_of(&path).map_err(|source| Error::Reading {
            path: path.clone(),
            source,
        })?;

        if bytes > MOST_BYTES_OF_A_NOTE {
            return Err(Error::TooLarge {
                path,
                bytes,
                most: MOST_BYTES_OF_A_NOTE,
            });
        }

        NOTES.used(&path, sky_in_a_note)
    }

    fn keeps_a_sky_note(
        &self,
        note: Option<[u8; BYTES_OF_A_NAME]>,
        sky: &[u8; BYTES_OF_A_NAME],
        path: &Path,
    ) {
        let Some(note) = note else {
            return;
        };

        if self.is_packed() {
            return;
        }

        if let Err(error) = NOTES.keeps(&self.path_of_note(&note), sky) {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                sky = %path.display(),
                "the note of a sky was not kept"
            );
        }
    }

    fn sky_note_for(&self, path: &Path) -> Result<SkyNote> {
        let reading = |source| Error::Reading {
            path: path.to_owned(),
            source,
        };

        if let Some(packed) = files::packed_source(path).map_err(reading)? {
            if packed.bytes > MOST_BYTES_OF_A_SKY {
                return Err(Error::TooLarge {
                    path: path.to_owned(),
                    bytes: packed.bytes,
                    most: MOST_BYTES_OF_A_SKY,
                });
            }

            let in_pack = name_of_a_packed_sky_note(&packed.name, packed.bytes);
            let entry = format!("{COOKED}/{}/{}", NOTES.folder, hex_of(&in_pack));
            let from_pack = packed
                .read_beside(&entry, MOST_BYTES_OF_A_NOTE)
                .ok()
                .and_then(|bytes| {
                    NOTES
                        .looked_into_bytes(Path::new(&entry), bytes, sky_in_a_note)
                        .ok()
                });

            if self.is_packed() || from_pack.is_some() {
                return Ok(SkyNote {
                    sky: from_pack,
                    to_keep: None,
                });
            }

            let to_keep = packed
                .digests
                .as_deref()
                .map(|digests| name_of_a_packed_sky_note_kept(&packed.name, packed.bytes, digests));
            let sky = to_keep.and_then(|note| self.sky_note(&note).ok());

            return Ok(SkyNote { sky, to_keep });
        }

        let bytes = files::bytes_of(path).map_err(reading)?;

        if bytes > MOST_BYTES_OF_A_SKY {
            return Err(Error::TooLarge {
                path: path.to_owned(),
                bytes,
                most: MOST_BYTES_OF_A_SKY,
            });
        }

        let to_keep = loose_sky_note_name(path, bytes);
        let sky = to_keep.and_then(|note| self.sky_note(&note).ok());

        Ok(SkyNote { sky, to_keep })
    }

    pub fn portrait_of_a_sky(&self, path: &Path) -> Result<Cooked<Picture>> {
        self.wanted.still()?;

        let note = self.sky_note_for(path)?;

        if let Some(name) = note.sky
            && let Ok(it) = self.portrait(&name)
        {
            return Ok(Cooked::before(name, it));
        }

        let source = source_of_a_sky(path)?;
        let name = name_of_a_panorama(&source);

        if let Ok(it) = self.portrait(&name) {
            self.keeps_a_sky_note(note.to_keep, &name, path);

            return Ok(Cooked::before(name, it));
        }

        let it = {
            let _draws = span("draw a sky small");

            sky_shown_in_srgb(&source)?
        };

        if let Err(error) = as_png(&it).and_then(|png| self.keeps_a_portrait(&name, &png)) {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                sky = %path.display(),
                "the portrait of a sky was not kept"
            );
        } else {
            self.keeps_a_sky_note(note.to_keep, &name, path);
        }

        Ok(Cooked {
            name,
            unheld: None,
            made: Made::JustNow,
            tidied: None,
            it,
        })
    }

    fn texture_on(
        &self,
        shelf: &Shelf,
        name: &[u8; BYTES_OF_A_NAME],
        since: Since,
    ) -> Result<Levels> {
        self.wanted.still()?;

        shelf.texture_since(&self.path_on(shelf, name), since)
    }

    pub fn texture(&self, name: &[u8; BYTES_OF_A_NAME]) -> Result<Texture> {
        self.texture_since(name, WHOLE).map(Texture::from)
    }

    pub fn texture_since(&self, name: &[u8; BYTES_OF_A_NAME], since: Since) -> Result<Levels> {
        self.texture_on(&TEXTURES, name, since)
    }

    pub fn picture_since(&self, name: &[u8; BYTES_OF_A_NAME], since: Since) -> Result<Levels> {
        self.texture_on(&PICTURES, name, since)
    }

    pub fn bytes_of_a_texture(&self, name: &[u8; BYTES_OF_A_NAME]) -> u64 {
        files::bytes_of(&self.path_of_texture(name)).unwrap_or(0)
    }

    pub(crate) fn model_packed_at(
        &self,
        path: &Path,
        how_far: Option<HowFar<'_>>,
    ) -> Result<Cooked<Begun>> {
        self.wanted.still()?;

        Ok(Cooked::before(
            Self::name_of_a_packed_model(path),
            begun_on_a_shelf(path, how_far)?,
        ))
    }

    pub fn chips_of(&self, model: &Model, cutting: Cutting) -> Result<Cooked<Model>> {
        self.wanted.still()?;

        let name = name_of_chips(&model.packed(), cutting);
        let path = self.path_of_model(&name);

        if let Ok(it) = MODELS.used(&path, Model::unpressed) {
            return Ok(Cooked::before(name, it));
        }

        let it = {
            let _cuts = span("cut a model into pieces");

            chipped(model, cutting)?
        };

        if !self.is_packed() {
            MODELS.keeps(&path, &it.pressed())?;
        }

        Ok(Cooked {
            name,
            unheld: None,
            made: Made::JustNow,
            tidied: None,
            it,
        })
    }

    pub fn path_of_a_part_along(&self, part: &Part) -> PathBuf {
        self.path_of_model(&name_of_a_part_along(part))
    }

    pub fn part_along(
        &self,
        drawn: &dyn Draws,
        part: &Part,
        how_far: Option<HowFar<'_>>,
    ) -> Result<Cooked<Begun>> {
        self.wanted.still()?;

        let name = name_of_a_part_along(part);
        let path = self.path_of_a_part_along(part);

        if let Ok(it) = begun_on_a_shelf(&path, how_far) {
            return Ok(Cooked::before(name, it));
        }

        let it = {
            let _cooks = span("cook a part drawn along a curve");

            drawn.cooked(part).unwrap_or_default()
        };

        if !self.is_packed() {
            MODELS.keeps(&path, &it.pressed())?;
        }

        let it = how_far
            .and_then(|_| begun_on_a_shelf(&path, how_far).ok())
            .unwrap_or_else(|| Begun::of_a_whole(it));

        Ok(Cooked {
            name,
            unheld: None,
            made: Made::JustNow,
            tidied: None,
            it,
        })
    }

    pub fn picture_of_a_loose_sheet(
        &self,
        path: &Path,
        colour: &Path,
        read_as: impl Into<ReadAs>,
    ) -> Result<Cooked<Texture>> {
        let Cooked {
            name,
            unheld,
            made,
            tidied,
            it,
        } = self.levels_of_a_loose_sheet(path, colour, read_as, WHOLE)?;

        Ok(Cooked {
            name,
            unheld,
            made,
            tidied,
            it: it.into(),
        })
    }

    pub fn picture(&self, path: &Path, read_as: impl Into<ReadAs>) -> Result<Cooked<Texture>> {
        let Cooked {
            name,
            unheld,
            made,
            tidied,
            it,
        } = self.levels_of_a_picture(path, read_as, WHOLE)?;

        Ok(Cooked {
            name,
            unheld,
            made,
            tidied,
            it: it.into(),
        })
    }

    pub fn sky_since(&self, name: &[u8; BYTES_OF_A_NAME], since: Since) -> Result<SkyLevels> {
        self.wanted.still()?;

        PANORAMAS.sky_since(&self.path_of_panorama(name), since)
    }

    pub fn levels_of_a_sky(&self, path: &Path, since: Since) -> Result<Cooked<SkyLevels>> {
        self.wanted.still()?;

        let note = self.sky_note_for(path)?;

        if let Some(name) = note.sky
            && let Ok(it) = self.sky_since(&name, since)
        {
            return Ok(Cooked::before(name, it));
        }

        let source = source_of_a_sky(path)?;
        let name = name_of_a_panorama(&source);

        if let Ok(it) = self.sky_since(&name, since) {
            self.keeps_a_sky_note(note.to_keep, &name, path);

            return Ok(Cooked::before(name, it));
        }

        let it = {
            let _cooks = span("cook a panorama");

            Panorama::from_source(&source)?
        };

        drop(source);

        if !self.is_packed() {
            PANORAMAS.keeps(&self.path_of_panorama(&name), &it.packed())?;
            self.keeps_a_sky_note(note.to_keep, &name, path);
        }

        Ok(Cooked {
            name,
            unheld: None,
            made: Made::JustNow,
            tidied: None,
            it: it.since(since),
        })
    }

    pub fn levels_of_a_picture(
        &self,
        path: &Path,
        read_as: impl Into<ReadAs>,
        since: Since,
    ) -> Result<Cooked<Levels>> {
        self.levels_cooked_of(path, (read_as.into(), None, None), since)
    }

    pub fn levels_of_a_loose_sheet(
        &self,
        path: &Path,
        colour: &Path,
        read_as: impl Into<ReadAs>,
        since: Since,
    ) -> Result<Cooked<Levels>> {
        let colour = source_of_a_picture(colour)?;

        let colour = (!is_aseprite(&colour)).then_some(&colour[..]);

        self.levels_cooked_of(path, (read_as.into(), None, colour), since)
    }

    pub fn levels_of_a_finish(
        &self,
        path: &Path,
        (relief, bumps): (&Path, Bumps),
        since: Since,
    ) -> Result<Cooked<Levels>> {
        let relief = source_of_a_picture(relief)?;
        let over = Over {
            relief: &relief,
            bumps,
        };

        self.levels_cooked_of(
            path,
            (Role::RoughnessAndMetalness.into(), Some(over), None),
            since,
        )
    }

    fn picture_of_a_pack(
        &self,
        path: &Path,
        as_it_is: &[u8; BYTES_OF_A_NAME],
        since: Since,
    ) -> Option<Result<Cooked<Levels>>> {
        let packed = self.of_the_pack_around(path)?;

        if packed.folder == self.folder {
            return None;
        }

        let by_index = files::packed_source(&packed.path_of_picture(as_it_is))
            .ok()
            .flatten()
            .and_then(|source| {
                source
                    .digests
                    .as_deref()
                    .map(|digests| name_of_a_packed_picture(as_it_is, source.bytes, digests))
            });

        if let Some(name) = by_index
            && let Ok(it) = self.picture_since(&name, since)
        {
            return Some(Ok(Cooked {
                name,
                unheld: Some(*as_it_is),
                made: Made::Before,
                tidied: None,
                it,
            }));
        }

        let levels = packed.picture_since(as_it_is, WHOLE).ok()?;
        let texture = Texture::from(levels);
        let bytes = texture.packed();
        let name = by_index.unwrap_or_else(|| {
            let digest = *blake3::hash(&bytes).as_bytes();

            named(
                b"texture of a pack",
                TEXTURES_COOKED_AS,
                &[as_it_is, &digest],
            )
        });

        if by_index.is_none()
            && let Ok(it) = self.picture_since(&name, since)
        {
            return Some(Ok(Cooked {
                name,
                unheld: Some(*as_it_is),
                made: Made::Before,
                tidied: None,
                it,
            }));
        }

        if !self.is_packed()
            && let Err(error) = PICTURES.keeps(&self.path_of_picture(&name), &bytes)
        {
            return Some(Err(error));
        }

        Some(Ok(Cooked {
            name,
            unheld: Some(*as_it_is),
            made: Made::Before,
            tidied: None,
            it: texture.since(since),
        }))
    }

    fn levels_cooked_of(
        &self,
        path: &Path,
        (read_as, over, colour): (ReadAs, Option<Over<'_>>, Option<&[u8]>),
        since: Since,
    ) -> Result<Cooked<Levels>> {
        let source = source_of_a_picture(path)?;
        let as_it_is = colour.map_or_else(
            || name_of_a_texture(&source, read_as, over),
            |colour| name_of_a_loose_texture(&source, read_as, colour),
        );

        if let Some(packed) = self.picture_of_a_pack(path, &as_it_is, since) {
            return packed;
        }

        let asked = Asked::of(Tailored::of(path), read_as, &source, colour.is_some());
        let name = name_tailored(&as_it_is, asked, asked.tags(read_as));

        let told = |cooked| Cooked {
            unheld: (!asked.does_nothing()).then_some(as_it_is),
            ..cooked
        };

        if let Ok(it) = self.picture_since(&name, since) {
            return Ok(told(Cooked::before(name, it)));
        }

        let cooked = match self.texture(&name) {
            Ok(it) => Cooked::before(name, it),

            Err(_) => Cooked {
                name,
                unheld: None,
                made: Made::JustNow,
                tidied: None,
                it: {
                    if asked.tags(read_as) != Tags::PassedOver
                        && let Some(why) = misread_of(&source)
                    {
                        tracing::warn!(
                            why = &why as &dyn std::error::Error,
                            picture = %path.display(),
                            "what a picture says of its colours is not understood, and it is read as sRGB"
                        );
                    }

                    match colour {
                        Some(colour) => {
                            let _cooks = span("cook a texture");

                            Texture::from_a_loose_sheet_as(&source, colour, read_as, asked)?
                        }

                        None => cooked_texture(&source, read_as, over, asked)?,
                    }
                },
            },
        };

        if !self.is_packed() {
            PICTURES.keeps(&self.path_of_picture(&name), &cooked.it.packed())?;
        }

        Ok(told(Cooked {
            name,
            unheld: None,
            made: cooked.made,
            tidied: None,
            it: cooked.it.since(since),
        }))
    }

    pub(crate) fn texture_from(
        &self,
        source: &[u8],
        role: Role,
        (over, says): (Option<Over<'_>>, Tailored),
    ) -> Result<Cooked<Texture>> {
        self.wanted.still()?;

        let read_as = ReadAs {
            tags: Tags::PassedOver,
            ..role.into()
        };
        let asked = Asked::of(says, read_as, source, false);
        let as_it_is = name_of_a_texture(source, read_as, over);

        let name = name_tailored(&as_it_is, asked, asked.tags(read_as));

        if let Ok(it) = self.texture(&name) {
            return Ok(Cooked::before(name, it));
        }

        let it = cooked_texture(source, read_as, over, asked)?;

        TEXTURES.keeps(&self.path_of_texture(&name), &it.packed())?;

        Ok(Cooked {
            name,
            unheld: None,
            made: Made::JustNow,
            tidied: None,
            it,
        })
    }

    pub(crate) fn model_named(
        &self,
        name: [u8; BYTES_OF_A_NAME],
        how_far: Option<HowFar<'_>>,
        make: impl FnOnce() -> Result<(Model, Tidied)>,
    ) -> Result<Cooked<Begun>> {
        self.wanted.still()?;

        let path = self.path_of_model(&name);

        if let Ok(it) = begun_on_a_shelf(&path, how_far) {
            let all_there = it
                .model
                .textures
                .iter()
                .all(|name| files::is_file(&self.path_of_texture(name)));

            if all_there {
                return Ok(Cooked::before(name, it));
            }
        }

        let (it, tidied) = {
            let _cooks = span("cook a model");

            make()?
        };

        MODELS.keeps(&path, &it.pressed())?;

        let it = how_far
            .and_then(|_| begun_on_a_shelf(&path, how_far).ok())
            .unwrap_or_else(|| Begun::of_a_whole(it));

        Ok(Cooked {
            name,
            unheld: None,
            made: Made::JustNow,
            tidied: Some(tidied),
            it,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        TEXTURES_COOKED_AS, name_of_a_loose_texture, name_of_a_model, name_of_a_texture, named,
    };
    use crate::{
        cells::{Cells, ReadAs},
        texture::Role,
    };

    #[test]
    fn a_picture_in_cells_is_kept_beside_the_whole_one_and_the_whole_one_keeps_its_name() {
        let read_as = |cells| ReadAs {
            role: Role::Colour,
            cells,
            ..Role::Colour.into()
        };
        let name = |cells| name_of_a_texture(b"a picture", read_as(cells), None);

        let before_cells = named(
            b"texture",
            TEXTURES_COOKED_AS,
            &[&Role::Colour.tag(), b"a picture"],
        );
        let names = [
            name(Cells::Whole),
            name(Cells::Tiles([16; 2])),
            name(Cells::Tiles([8; 2])),
            name(Cells::Frames([16, 16])),
        ];

        assert_eq!(names[0], before_cells);

        for (at, one) in names.iter().enumerate() {
            assert!(!names[at + 1..].contains(one), "{at}");
        }
    }

    #[test]
    fn a_loose_sheet_is_kept_apart_from_the_same_file_read_as_it_is() {
        let read_as = |cells| ReadAs {
            role: Role::Colour,
            cells,
            ..Role::Colour.into()
        };
        let whole = name_of_a_texture(b"a picture", read_as(Cells::Whole), None);
        let loose = |cells, colour| name_of_a_loose_texture(b"a picture", read_as(cells), colour);

        let names = [
            whole,
            loose(Cells::Whole, b"a picture"),
            loose(Cells::Whole, b"another colour"),
            loose(Cells::Frames([2, 1]), b"a picture"),
            loose(Cells::Adjoining([2, 1]), b"a picture"),
        ];

        for (at, one) in names.iter().enumerate() {
            assert!(!names[at + 1..].contains(one), "{at}");
        }
    }

    #[test]
    fn a_picture_in_blocks_keeps_its_name_read_whole_and_has_others_where_its_levels_are_ours() {
        const HEADER_OF_A_DDS: &[u8] = b"DDS ";

        let read_as = |cells| ReadAs {
            role: Role::Colour,
            cells,
            ..Role::Colour.into()
        };
        let as_before = |cells: &[&[u8]], source| match cells {
            [] => named(
                b"texture",
                TEXTURES_COOKED_AS,
                &[&Role::Colour.tag(), source],
            ),

            [cells, ..] => named(
                b"texture in cells",
                TEXTURES_COOKED_AS,
                &[&Role::Colour.tag(), cells, source],
            ),
        };
        let name = |source, cells| name_of_a_texture(source, read_as(cells), None);
        let squares = [1, 16, 0, 0, 0, 16, 0, 0, 0];

        assert_eq!(
            name(HEADER_OF_A_DDS, Cells::Whole),
            as_before(&[], HEADER_OF_A_DDS)
        );
        assert_ne!(
            name(HEADER_OF_A_DDS, Cells::Adjoining([1, 1])),
            as_before(&[], HEADER_OF_A_DDS)
        );
        assert_ne!(
            name(HEADER_OF_A_DDS, Cells::Tiles([16; 2])),
            as_before(&[&squares], HEADER_OF_A_DDS)
        );

        assert_eq!(
            name(b"a picture", Cells::Adjoining([1, 1])),
            as_before(&[], b"a picture")
        );
        assert_eq!(
            name(b"a picture", Cells::Tiles([16; 2])),
            as_before(&[&squares], b"a picture")
        );
    }

    #[test]
    fn a_model_is_cooked_again_when_either_it_or_its_textures_would_be_cooked_otherwise() {
        let source: &[&[u8]] = &[b"a document", b"a buffer"];
        let name = name_of_a_model([5, 5], source);

        assert_eq!(name, name_of_a_model([5, 5], source));
        assert_ne!(name, name_of_a_model([6, 5], source));
        assert_ne!(name, name_of_a_model([5, 6], source));
    }
}
