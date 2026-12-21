use std::{
    env, fs,
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
};

use laurus_asset::write_whole;
use laurus_render::{
    Brand, Renderer, Vendor, name_of_the_upscalers_part, parts_of, parts_that_generate_frames,
};

use crate::{
    error::{Error, Result},
    preferences::Preferences,
    stage::Folders,
};

const MOST_BYTES_OF_A_PART: u64 = 96 << 20;
const EXTENSION_OF_A_PART: &str = "dll";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpscaledBy {
    Fsr,
    Xess,
    Laurus,
}

impl UpscaledBy {
    pub const ALL: [Self; 3] = [Self::Fsr, Self::Xess, Self::Laurus];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Fsr => "fsr",
            Self::Xess => "xess",
            Self::Laurus => "laurus",
        }
    }

    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|one| one.name() == word)
    }

    pub const fn brand(self) -> Option<Brand> {
        match self {
            Self::Fsr => Some(Brand::Fsr),
            Self::Xess => Some(Brand::Xess),
            Self::Laurus => None,
        }
    }

    pub const fn of(brand: Option<Brand>) -> Self {
        match brand {
            Some(Brand::Fsr) => Self::Fsr,
            Some(Brand::Xess) => Self::Xess,
            None => Self::Laurus,
        }
    }

    pub fn by_default_on(vendor: Vendor) -> [Self; 3] {
        match vendor {
            Vendor::Intel => [Self::Xess, Self::Fsr, Self::Laurus],

            Vendor::Amd | Vendor::Nvidia | Vendor::Another(_) => {
                [Self::Fsr, Self::Xess, Self::Laurus]
            }
        }
    }
}

pub const fn folder_of(brand: Brand) -> &'static str {
    match brand {
        Brand::Fsr => "fsr",
        Brand::Xess => "xess",
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Upscalers {
    pub in_turn: Vec<(Brand, PathBuf)>,
    pub is_asked_for: bool,
}

impl Upscalers {
    pub fn started<E>(
        &self,
        mut upscale_with: impl FnMut(Brand, &Path) -> std::result::Result<(), E>,
    ) -> std::result::Result<Option<Unavailable>, E>
    where
        E: std::error::Error + 'static,
    {
        let mut refused = None;

        for (brand, folder) in &self.in_turn {
            match upscale_with(*brand, folder) {
                Ok(()) => return Ok(None),

                Err(wrong) if self.is_asked_for => return Err(wrong),

                Err(error) => {
                    tracing::warn!(
                        error = &error as &dyn std::error::Error,
                        %brand,
                        "an upscaler was taken in and is not used"
                    );

                    refused = Some(Unavailable::Refused(*brand));
                }
            }
        }

        Ok(refused)
    }
}

pub fn upscalers_for(
    asked: Option<UpscaledBy>,
    vendor: Vendor,
    folders: &Folders,
) -> Result<Upscalers> {
    let preferred = || Preferences::of_this_person(&folders.settings).upscaled_by();
    let taken_in = |by: UpscaledBy| {
        let brand = by.brand()?;

        found(brand, folders).map(|folder| (brand, folder))
    };

    match asked {
        Some(asked) => {
            let in_turn = match asked.brand() {
                None => Vec::new(),

                Some(brand) => vec![(
                    brand,
                    found(brand, folders).ok_or_else(|| Error::NoUpscalerTakenIn {
                        brand,
                        folder: folders.upscalers.join(folder_of(brand)),
                    })?,
                )],
            };

            Ok(Upscalers {
                in_turn,
                is_asked_for: true,
            })
        }

        None => {
            let in_turn = match preferred() {
                Some(preferred) => taken_in(preferred).into_iter().collect(),
                None => UpscaledBy::by_default_on(vendor)
                    .into_iter()
                    .filter_map(taken_in)
                    .collect(),
            };

            Ok(Upscalers {
                in_turn,
                is_asked_for: false,
            })
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unavailable {
    NothingTakenIn,
    Missing(Brand),
    Refused(Brand),
    Size(Brand),
}

impl Unavailable {
    pub const fn reason(self) -> &'static str {
        match self {
            Self::NothingTakenIn => "FSR and XeSS unavailable · Libraries missing",
            Self::Missing(Brand::Fsr) => "FSR unavailable · Libraries missing",
            Self::Missing(Brand::Xess) => "XeSS unavailable · Libraries missing",
            Self::Refused(Brand::Fsr) => "FSR unavailable · Device or library error",
            Self::Refused(Brand::Xess) => "XeSS unavailable · Device or library error",
            Self::Size(Brand::Fsr) => "FSR unavailable · Unsupported frame size",
            Self::Size(Brand::Xess) => "XeSS unavailable · Unsupported frame size",
        }
    }

    pub const fn leaves_no_choice(self) -> bool {
        matches!(self, Self::NothingTakenIn)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ungenerated {
    WithoutFsr,
    Missing,
    Refused,
}

impl Ungenerated {
    pub const fn reason(self) -> &'static str {
        match self {
            Self::WithoutFsr => "Needs AMD FSR 4 as the upscaler",
            Self::Missing => "Frame generation unavailable · Library missing",
            Self::Refused => "Frame generation unavailable · Device or library error",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Requested {
    By(UpscaledBy),
    ByDefault,
}

pub(crate) struct Upscaling {
    pub requested: Option<Requested>,
    pub running: Option<Brand>,
    pub failure: Option<Unavailable>,
    pub generates: bool,
    pub generating: bool,
    pub not_generating: Option<Ungenerated>,
    taken_in: Vec<(Brand, PathBuf)>,
}

impl Upscaling {
    pub fn within(folders: &Folders, generates: bool) -> Self {
        let taken_in: Vec<_> = Brand::ALL
            .into_iter()
            .filter_map(|brand| Some((brand, found(brand, folders)?)))
            .collect();
        let generates_here = taken_in
            .iter()
            .any(|(brand, folder)| *brand == Brand::Fsr && generates_frames_from(folder));

        Self {
            requested: None,
            running: None,
            failure: taken_in.is_empty().then_some(Unavailable::NothingTakenIn),
            generates,
            generating: false,
            not_generating: (!generates_here).then_some(Ungenerated::Missing),
            taken_in,
        }
    }

    pub fn ungenerated(&self) -> Option<Ungenerated> {
        match self.running {
            Some(Brand::Fsr) => self.not_generating,
            Some(Brand::Xess) | None => Some(Ungenerated::WithoutFsr),
        }
    }

    pub fn follow(&mut self, renderer: &mut Renderer) -> bool {
        let before = (self.running, self.failure);

        match self.requested.take() {
            Some(Requested::By(by)) => {
                self.start(renderer, by);
            }

            Some(Requested::ByDefault) => {
                for by in UpscaledBy::by_default_on(renderer.vendor()) {
                    let is_taken_in = by
                        .brand()
                        .is_none_or(|brand| self.taken_in.iter().any(|(one, _)| *one == brand));

                    if is_taken_in && self.start(renderer, by) {
                        break;
                    }
                }
            }

            None => {
                if let Some(brand) = self.running
                    && renderer.upscaled_by().is_none()
                {
                    self.failure = Some(Unavailable::Size(brand));
                }
            }
        }

        self.running = renderer.upscaled_by().map(|(brand, _)| brand);

        let generated = self.follow_generation(renderer);

        before != (self.running, self.failure) || generated
    }

    fn follow_generation(&mut self, renderer: &mut Renderer) -> bool {
        let before = (self.generating, self.not_generating);
        let wanted = self.generates && self.running == Some(Brand::Fsr);
        let runs = renderer.generated_by().is_some();

        if self.generating && !runs && wanted {
            self.not_generating = Some(Ungenerated::Refused);
        }

        match (wanted, runs) {
            (true, false) if self.not_generating.is_none() => {
                let folder = self
                    .taken_in
                    .iter()
                    .find(|(brand, _)| *brand == Brand::Fsr)
                    .map(|(_, folder)| folder);

                if let Some(folder) = folder
                    && let Err(error) = renderer.generate_with(folder)
                {
                    tracing::warn!(
                        error = &error as &dyn std::error::Error,
                        "FSR frame generation could not be started"
                    );
                    self.not_generating = Some(Ungenerated::Refused);
                }
            }

            (false, true) => renderer.generate_no_frames(),
            _ => {}
        }

        self.generating = renderer.generated_by().is_some();

        before != (self.generating, self.not_generating)
    }

    fn start(&mut self, renderer: &mut Renderer, by: UpscaledBy) -> bool {
        let running = renderer.upscaled_by().map(|(brand, _)| brand);

        let Some(brand) = by.brand() else {
            renderer.upscale_by_laurus();

            return true;
        };

        if running == Some(brand) {
            return true;
        }

        if self.failure == Some(Unavailable::Refused(brand)) {
            return false;
        }

        let Some((_, folder)) = self.taken_in.iter().find(|(one, _)| *one == brand) else {
            if self.failure != Some(Unavailable::NothingTakenIn) {
                self.failure = Some(Unavailable::Missing(brand));
            }

            return false;
        };

        match renderer.upscale_with(brand, folder) {
            Ok(()) => {
                self.failure = None;

                true
            }

            Err(error) => {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    %brand,
                    "an upscaler could not be started"
                );

                self.failure = Some(Unavailable::Refused(brand));

                false
            }
        }
    }
}

fn found(brand: Brand, folders: &Folders) -> Option<PathBuf> {
    let beside = env::current_exe()
        .ok()
        .and_then(|program| Some(program.parent()?.join(folder_of(brand))));

    beside
        .into_iter()
        .chain([folders.upscalers.join(folder_of(brand))])
        .find(|folder| parts_of(brand).all(|part| folder.join(part).is_file()))
}

fn generates_frames_from(folder: &Path) -> bool {
    parts_that_generate_frames().all(|part| folder.join(part).is_file())
}

fn read_up_to_a_part(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();

    File::open(path)?
        .take(MOST_BYTES_OF_A_PART + 1)
        .read_to_end(&mut bytes)?;

    Ok((bytes.len() as u64 <= MOST_BYTES_OF_A_PART).then_some(bytes))
}

pub fn upscaler_taken_in(brand: Brand, from: &Path, folders: &Folders) -> Result<PathBuf> {
    let reading = |path: &Path| {
        let path = path.to_owned();

        move |source| Error::ReadingTheUpscaler { path, source }
    };
    let into = folders.upscalers.join(folder_of(brand));
    let mut missing: Vec<&'static str> = parts_of(brand).collect();
    let mut wanted: Vec<&'static str> = match brand {
        Brand::Fsr => parts_that_generate_frames().collect(),
        Brand::Xess => Vec::new(),
    };
    let mut parts = Vec::new();

    for entry in fs::read_dir(from).map_err(reading(from))? {
        let path = entry.map_err(reading(from))?.path();
        let may_be_a_part = path.is_file()
            && path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case(EXTENSION_OF_A_PART));

        if !may_be_a_part {
            continue;
        }

        let Some(bytes) = read_up_to_a_part(&path).map_err(reading(&path))? else {
            continue;
        };
        let Some((of, name)) = name_of_the_upscalers_part(&bytes) else {
            continue;
        };

        if of == brand && (missing.contains(&name) || wanted.contains(&name)) {
            missing.retain(|one| *one != name);
            wanted.retain(|one| *one != name);
            parts.push((name, bytes));
        }
    }

    if !missing.is_empty() {
        return Err(Error::PartsOfTheUpscalerMissing {
            brand,
            from: from.to_owned(),
            missing,
        });
    }

    for (name, bytes) in parts {
        write_whole(&into.join(name), &[&bytes]).map_err(|source| Error::Asset { source })?;
    }

    Ok(into)
}

#[cfg(test)]
mod tests;
