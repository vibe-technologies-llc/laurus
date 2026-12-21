use std::{
    env, fmt, fs,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU32, Ordering},
};

use laurus_render::{Brand, Vendor, parts_of, parts_that_generate_frames};

use super::{
    Unavailable, Ungenerated, UpscaledBy, Upscalers, Upscaling, folder_of, upscaler_taken_in,
    upscalers_for,
};
use crate::{error::Error, stage::Folders};

static SCRATCHES: AtomicU32 = AtomicU32::new(0);

struct Scratch(PathBuf);

impl Scratch {
    fn new(named: &str) -> Self {
        let number = SCRATCHES.fetch_add(1, Ordering::Relaxed);
        let folder = env::temp_dir().join(format!("laurus-{named}-{}-{number}", process::id()));

        fs::create_dir_all(&folder).expect("a folder");

        Self(folder)
    }

    fn folders(&self) -> Folders {
        Folders {
            sources: self.0.join("sources"),
            library: self.0.join("library"),
            settings: self.0.join("settings"),
            saves: self.0.join("saves"),
            upscalers: self.0.join("data"),
            packs: self.0.join("packs"),
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn stands_in_for_the_parts(brand: Brand, folder: &Path) {
    fs::create_dir_all(folder).expect("a folder");

    for part in parts_of(brand) {
        fs::write(folder.join(part), "MZ").expect("a file");
    }
}

fn takes_in(brands: &[Brand], folders: &Folders) {
    for brand in brands {
        stands_in_for_the_parts(*brand, &folders.upscalers.join(folder_of(*brand)));
    }
}

fn prefers(word: &str, folders: &Folders) {
    fs::create_dir_all(&folders.settings).expect("a folder");
    fs::write(
        folders.settings.join("preferences.toml"),
        format!("laurus = \"preferences\"\nversion = 1\nupscaler = \"{word}\"\n"),
    )
    .expect("a file");
}

fn brands_of(upscalers: &Upscalers) -> Vec<Brand> {
    upscalers.in_turn.iter().map(|(brand, _)| *brand).collect()
}

#[derive(Debug)]
struct Refused;

impl fmt::Display for Refused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("refused")
    }
}

impl std::error::Error for Refused {}

fn started_where(upscalers: &Upscalers, runs: &[Brand]) -> (Option<Brand>, Option<Unavailable>) {
    let mut started = None;

    let unavailable = upscalers
        .started(|brand, _| {
            if runs.contains(&brand) {
                started = Some(brand);

                Ok(())
            } else {
                Err(Refused)
            }
        })
        .expect("nothing asked for by name");

    (started, unavailable)
}

#[test]
fn fsr_is_used_where_it_was_taken_in_unless_one_is_asked_not_to() {
    let scratch = Scratch::new("upscaler-used");
    let folders = scratch.folders();

    let chosen = |asked| upscalers_for(asked, Vendor::Amd, &folders);

    assert_eq!(brands_of(&chosen(None).expect("a choice")), []);
    assert!(matches!(
        chosen(Some(UpscaledBy::Fsr)),
        Err(Error::NoUpscalerTakenIn {
            brand: Brand::Fsr,
            ..
        })
    ));

    takes_in(&[Brand::Fsr], &folders);

    assert_eq!(brands_of(&chosen(None).expect("a choice")), [Brand::Fsr]);
    assert_eq!(
        brands_of(&chosen(Some(UpscaledBy::Laurus)).expect("a choice")),
        []
    );

    prefers("laurus", &folders);

    assert_eq!(brands_of(&chosen(None).expect("a choice")), []);
    assert_eq!(
        brands_of(&chosen(Some(UpscaledBy::Fsr)).expect("a choice")),
        [Brand::Fsr]
    );
}

#[test]
fn the_default_is_the_vendors_own_and_then_every_other_that_was_taken_in() {
    let both = [Brand::Fsr, Brand::Xess];
    let table = [
        (Vendor::Amd, &both[..], vec![Brand::Fsr, Brand::Xess]),
        (Vendor::Intel, &both[..], vec![Brand::Xess, Brand::Fsr]),
        (Vendor::Nvidia, &both[..], vec![Brand::Fsr, Brand::Xess]),
        (
            Vendor::Another(0x13b5),
            &both[..],
            vec![Brand::Fsr, Brand::Xess],
        ),
        (Vendor::Amd, &[Brand::Xess][..], vec![Brand::Xess]),
        (Vendor::Intel, &[Brand::Fsr][..], vec![Brand::Fsr]),
        (Vendor::Intel, &[][..], vec![]),
    ];

    for (vendor, taken_in, wanted) in table {
        let scratch = Scratch::new("upscaler-order");
        let folders = scratch.folders();

        takes_in(taken_in, &folders);

        let chosen = upscalers_for(None, vendor, &folders).expect("a choice");

        assert_eq!(brands_of(&chosen), wanted, "{vendor:?} with {taken_in:?}");
        assert!(!chosen.is_asked_for);
    }
}

#[test]
fn what_the_device_refuses_falls_to_the_next_and_last_to_laurus() {
    let both = [Brand::Fsr, Brand::Xess];
    let table = [
        (Vendor::Amd, &both[..], Some(Brand::Fsr), None),
        (Vendor::Amd, &[Brand::Xess][..], Some(Brand::Xess), None),
        (Vendor::Intel, &both[..], Some(Brand::Xess), None),
        (Vendor::Intel, &[Brand::Fsr][..], Some(Brand::Fsr), None),
        (
            Vendor::Nvidia,
            &[][..],
            None,
            Some(Unavailable::Refused(Brand::Xess)),
        ),
    ];

    for (vendor, runs, started, unavailable) in table {
        let scratch = Scratch::new("upscaler-runs");
        let folders = scratch.folders();

        takes_in(&both, &folders);

        let chosen = upscalers_for(None, vendor, &folders).expect("a choice");

        assert_eq!(
            started_where(&chosen, runs),
            (started, unavailable),
            "{vendor:?} running {runs:?}"
        );
    }
}

#[test]
fn a_preference_is_followed_alone_and_what_keeps_it_from_running_is_only_logged() {
    let scratch = Scratch::new("upscaler-preferred");
    let folders = scratch.folders();

    takes_in(&[Brand::Fsr, Brand::Xess], &folders);
    prefers("xess", &folders);

    let chosen = upscalers_for(None, Vendor::Amd, &folders).expect("a choice");

    assert_eq!(brands_of(&chosen), [Brand::Xess]);
    assert_eq!(
        started_where(&chosen, &[Brand::Fsr]),
        (None, Some(Unavailable::Refused(Brand::Xess)))
    );
}

#[test]
fn an_upscaler_asked_for_by_name_that_will_not_run_is_an_error() {
    let scratch = Scratch::new("upscaler-asked");
    let folders = scratch.folders();

    takes_in(&[Brand::Xess], &folders);

    let chosen = upscalers_for(Some(UpscaledBy::Xess), Vendor::Amd, &folders).expect("a choice");

    assert!(chosen.is_asked_for);
    assert!(chosen.started(|_, _| Err(Refused)).is_err());
}

#[test]
fn every_upscaler_is_named_by_one_word_and_known_by_it() {
    for by in UpscaledBy::ALL {
        assert_eq!(UpscaledBy::named(by.name()), Some(by));
        assert_eq!(UpscaledBy::of(by.brand()), by);
    }

    assert_eq!(UpscaledBy::named("dlss"), None);
}

#[test]
fn files_that_only_bear_the_names_of_the_upscaler_are_not_taken_in() {
    for brand in Brand::ALL {
        let scratch = Scratch::new("upscaler-taken");
        let folders = scratch.folders();
        let from = scratch.0.join("downloads");

        stands_in_for_the_parts(brand, &from);

        let refused = upscaler_taken_in(brand, &from, &folders);

        assert!(matches!(
            refused,
            Err(Error::PartsOfTheUpscalerMissing { missing, .. })
                if missing == parts_of(brand).collect::<Vec<_>>()
        ));
        assert!(!folders.upscalers.join(folder_of(brand)).exists());
    }
}

#[test]
fn frame_generation_waits_on_fsr_and_on_a_library_of_its_own() {
    let scratch = Scratch::new("generation-offered");
    let folders = scratch.folders();
    let fsr = folders.upscalers.join(folder_of(Brand::Fsr));

    takes_in(&[Brand::Fsr], &folders);

    let mut without_its_library = Upscaling::within(&folders, true);

    for part in parts_that_generate_frames() {
        fs::write(fsr.join(part), "MZ").expect("a file");
    }

    let mut offered = Upscaling::within(&folders, true);

    assert_eq!(offered.ungenerated(), Some(Ungenerated::WithoutFsr));

    without_its_library.running = Some(Brand::Fsr);
    offered.running = Some(Brand::Fsr);

    assert_eq!(
        without_its_library.ungenerated(),
        Some(Ungenerated::Missing)
    );
    assert_eq!(offered.ungenerated(), None);

    offered.running = Some(Brand::Xess);

    assert_eq!(offered.ungenerated(), Some(Ungenerated::WithoutFsr));
}
