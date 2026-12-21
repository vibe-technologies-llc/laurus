use std::{
    env, fs,
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
};

use laurus_asset::write_whole;
use laurus_render::{
    Brand, Lost, MadeWhole, Mode, Model, Renderer, Runs, Vendor, name_of_the_upscalers_part,
    parts_of, parts_that_generate_frames,
};

use crate::{
    error::{Error, Result},
    preferences::Preferences,
    settings::GENERATED,
    speech::engine::EngineWords,
    stage::Folders,
};

const MOST_BYTES_OF_A_PART: u64 = 96 << 20;
const EXTENSION_OF_WINDOWS_LIBRARIES: &str = "dll";
const MARK_OF_LINUX_LIBRARIES: &str = ".so";
const WITHOUT_DLSS: EngineWords = EngineWords::by("engine.upscaling.needs-dlss");

pub const MAY_RUN_ANOTHER_MODEL: EngineWords =
    EngineWords::by("engine.upscaling.may-run-another-model");
pub const NOTHING_YET: EngineWords = EngineWords::by("engine.upscaling.nothing-yet");
pub const NOW_RUNNING: EngineWords = EngineWords::by("engine.upscaling.now-running");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpscaledBy {
    Dlss,
    Fsr,
    Xess,
    Laurus,
}

impl UpscaledBy {
    pub const ALL: [Self; 4] = [Self::Dlss, Self::Fsr, Self::Xess, Self::Laurus];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Dlss => "dlss",
            Self::Fsr => "fsr",
            Self::Xess => "xess",
            Self::Laurus => "laurus",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::Dlss => "NVIDIA DLSS",
            Self::Fsr => "AMD FSR 4",
            Self::Xess => "Intel XeSS",
            Self::Laurus => "Laurus",
        }
    }

    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|one| one.name() == word)
    }

    pub const fn brand(self) -> Option<Brand> {
        match self {
            Self::Dlss => Some(Brand::Dlss),
            Self::Fsr => Some(Brand::Fsr),
            Self::Xess => Some(Brand::Xess),
            Self::Laurus => None,
        }
    }

    pub const fn of(brand: Option<Brand>) -> Self {
        match brand {
            Some(Brand::Dlss) => Self::Dlss,
            Some(Brand::Fsr) => Self::Fsr,
            Some(Brand::Xess) => Self::Xess,
            None => Self::Laurus,
        }
    }

    pub const fn by_default_on(vendor: Vendor) -> &'static [Self] {
        match vendor {
            Vendor::Nvidia => &[Self::Dlss, Self::Fsr, Self::Xess, Self::Laurus],
            Vendor::Intel => &[Self::Xess, Self::Fsr, Self::Laurus],
            Vendor::Amd | Vendor::Another(_) => &[Self::Fsr, Self::Xess, Self::Laurus],
        }
    }
}

pub const fn folder_of(brand: Brand) -> &'static str {
    match brand {
        Brand::Dlss => "dlss",
        Brand::Fsr => "fsr",
        Brand::Xess => "xess",
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Upscalers {
    pub in_turn: Vec<(Brand, PathBuf)>,
    pub is_asked_for: bool,
    pub model: Option<Model>,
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
    let preferences = Preferences::of_this_person(&folders.settings);
    let model = preferences.dlss_model();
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
                model,
            })
        }

        None => {
            let in_turn = match preferences.upscaled_by() {
                Some(preferred) => taken_in(preferred).into_iter().collect(),
                None => UpscaledBy::by_default_on(vendor)
                    .iter()
                    .copied()
                    .filter_map(taken_in)
                    .collect(),
            };

            Ok(Upscalers {
                in_turn,
                is_asked_for: false,
                model,
            })
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unavailable {
    NothingTakenIn,
    Card,
    Missing(Brand),
    Refused(Brand),
    Size(Brand),
}

impl Unavailable {
    pub const fn reason(self) -> EngineWords {
        EngineWords::by(match self {
            Self::NothingTakenIn => "engine.upscaling.nothing-taken-in",
            Self::Card => "engine.upscaling.card",
            Self::Missing(Brand::Dlss) => "engine.upscaling.dlss-missing",
            Self::Missing(Brand::Fsr) => "engine.upscaling.fsr-missing",
            Self::Missing(Brand::Xess) => "engine.upscaling.xess-missing",
            Self::Refused(Brand::Dlss) => "engine.upscaling.dlss-refused",
            Self::Refused(Brand::Fsr) => "engine.upscaling.fsr-refused",
            Self::Refused(Brand::Xess) => "engine.upscaling.xess-refused",
            Self::Size(Brand::Dlss) => "engine.upscaling.dlss-size",
            Self::Size(Brand::Fsr) => "engine.upscaling.fsr-size",
            Self::Size(Brand::Xess) => "engine.upscaling.xess-size",
        })
    }

    pub const fn leaves_no_choice(self) -> bool {
        matches!(self, Self::NothingTakenIn)
    }

    const fn brand(self) -> Option<Brand> {
        match self {
            Self::NothingTakenIn => None,
            Self::Card => Some(Brand::Dlss),
            Self::Missing(brand) | Self::Refused(brand) | Self::Size(brand) => Some(brand),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ungenerated {
    WithoutFsr,
    Missing,
    Refused,
}

impl Ungenerated {
    pub const fn reason(self) -> EngineWords {
        EngineWords::by(match self {
            Self::WithoutFsr => "engine.upscaling.needs-fsr",
            Self::Missing => "engine.upscaling.generation-missing",
            Self::Refused => "engine.upscaling.generation-refused",
        })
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
    pub made_whole: MadeWhole,
    pub model: Option<Model>,
    runs_dlss_here: bool,
    given_up: Vec<Brand>,
    taken_in: Vec<(Brand, PathBuf)>,
}

impl Upscaling {
    pub fn within(folders: &Folders, preferences: &Preferences, runs_dlss_here: bool) -> Self {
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
            generates: preferences.value(GENERATED) != 0.0,
            generating: false,
            not_generating: (!generates_here).then_some(Ungenerated::Missing),
            made_whole: MadeWhole::NothingYet,
            model: preferences.dlss_model(),
            runs_dlss_here,
            given_up: Vec::new(),
            taken_in,
        }
    }

    fn is_taken_in(&self, brand: Brand) -> bool {
        self.taken_in.iter().any(|(one, _)| *one == brand)
    }

    pub fn offers(&self, by: UpscaledBy) -> bool {
        by != UpscaledBy::Dlss || self.runs_dlss_here
    }

    pub fn offered_after(&self, last: UpscaledBy) -> UpscaledBy {
        let tried = self
            .failure
            .and_then(Unavailable::brand)
            .map_or(last, |brand| UpscaledBy::of(Some(brand)));

        UpscaledBy::ALL
            .into_iter()
            .cycle()
            .skip_while(|by| *by != tried)
            .skip(1)
            .find(|by| self.offers(*by))
            .unwrap_or(last)
    }

    pub fn chooses_no_model(&self) -> Option<EngineWords> {
        const BRAND: Brand = Brand::Dlss;

        if self.running == Some(BRAND) {
            return None;
        }

        let why = match self.failure {
            _ if !self.runs_dlss_here => Unavailable::Card,
            _ if !self.is_taken_in(BRAND) => Unavailable::Missing(BRAND),
            Some(why) if why.brand() == Some(BRAND) => why,
            _ if self.given_up.contains(&BRAND) => Unavailable::Refused(BRAND),
            _ => return Some(WITHOUT_DLSS),
        };

        Some(why.reason())
    }

    pub const fn mode_of_dlss(&self) -> Option<Mode> {
        match &self.made_whole {
            MadeWhole::By(Runs::Dlss { mode, .. }) => Some(*mode),
            _ => None,
        }
    }

    pub fn may_run_another_model(&self) -> bool {
        matches!(&self.made_whole, MadeWhole::By(runs) if runs.may_run_another_model())
    }

    pub fn ungenerated(&self) -> Option<Ungenerated> {
        match self.running {
            Some(Brand::Fsr) => self.not_generating,
            Some(Brand::Dlss | Brand::Xess) | None => Some(Ungenerated::WithoutFsr),
        }
    }

    pub fn follow(&mut self, renderer: &mut Renderer, is_by_default: bool) -> bool {
        let before = (self.running, self.failure);

        renderer.ask_for_the_model(self.model);

        match self.requested.take() {
            Some(Requested::By(by)) => {
                let runs_already = by.brand() == renderer.upscaled_by();
                let needs_no_library = by == UpscaledBy::Laurus;

                if (runs_already || needs_no_library) && !self.taken_in.is_empty() {
                    self.failure = None;
                }

                self.start(renderer, by);
            }

            Some(Requested::ByDefault) => {
                self.given_up.clear();
                self.start_by_default(renderer);
            }

            None => {
                if let Some(brand) = self.running
                    && renderer.upscaled_by().is_none()
                {
                    let failure = match renderer.upscaler_lost() {
                        Some(Lost::ToAFailure) => Unavailable::Refused(brand),
                        Some(Lost::ToTheSize) | None => Unavailable::Size(brand),
                    };

                    self.given_up.push(brand);

                    if is_by_default {
                        self.start_by_default(renderer);
                    }

                    self.failure = Some(failure);
                }
            }
        }

        self.running = renderer.upscaled_by();

        let is_made_otherwise = self.made_whole != *renderer.made_whole();

        if is_made_otherwise {
            self.made_whole = renderer.made_whole().clone();
        }

        let generated = self.follow_generation(renderer);

        before != (self.running, self.failure) || is_made_otherwise || generated
    }

    fn in_turn_on(&self, vendor: Vendor) -> Vec<UpscaledBy> {
        UpscaledBy::by_default_on(vendor)
            .iter()
            .copied()
            .filter(|by| {
                by.brand()
                    .is_none_or(|brand| self.is_taken_in(brand) && !self.given_up.contains(&brand))
            })
            .collect()
    }

    fn start_by_default(&mut self, renderer: &mut Renderer) {
        for by in self.in_turn_on(renderer.vendor()) {
            if self.start(renderer, by) {
                break;
            }
        }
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
        let running = renderer.upscaled_by();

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

        if brand == Brand::Dlss && !self.runs_dlss_here {
            self.failure = Some(Unavailable::Card);

            return false;
        }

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

fn may_be_a_part_of(brand: Brand, path: &Path) -> bool {
    match brand {
        Brand::Fsr | Brand::Xess => path.extension().is_some_and(|extension| {
            extension.eq_ignore_ascii_case(EXTENSION_OF_WINDOWS_LIBRARIES)
        }),

        Brand::Dlss => path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().contains(MARK_OF_LINUX_LIBRARIES)),
    }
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
        Brand::Dlss | Brand::Xess => Vec::new(),
    };
    let mut parts = Vec::new();

    for entry in fs::read_dir(from).map_err(reading(from))? {
        let path = entry.map_err(reading(from))?.path();

        if !path.is_file() || !may_be_a_part_of(brand, &path) {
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
