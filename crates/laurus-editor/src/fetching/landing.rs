use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

use laurus_asset::{
    Picture, Roughness, Swatch, cut_out, decoded, links_of, rough_and_metal, sky_shown, write_whole,
};
use laurus_fetch::{Came, Coding, Form, Giver, Going, Kind, LICENCE, Map, Offer, Reach, staged};
use laurus_runtime::MANIFEST;
use laurus_scene::{ALPHA_CUT, Credit, Item, Licence, Manifest, Material, MaterialFile, Sort};

use super::{NotFetched, lent::Lent};
use crate::{bench::NITS_OF_A_GLOW, bringing::Missing};

const MODELS: &str = "models";
const MATERIALS: &str = "materials";
const SKIES: &str = "skies";
const COLOUR_CUT_OUT: &str = "colour.png";
const ROUGH_AND_METAL: &str = "rough_and_metal.png";
const METRES_WHERE_NONE_ARE_SAID: [f32; 2] = [1.0; 2];

type Maps = BTreeMap<Map, String>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taken {
    pub file: String,
    pub is_from_another_project: bool,
}

const fn extension_of(kind: Kind, coding: Coding) -> &'static str {
    match kind {
        Kind::Model => "gltf",
        Kind::Material => "glb",
        Kind::Sky => coding.word(),
    }
}

const fn shelf_of(kind: Kind) -> &'static str {
    match kind {
        Kind::Model => MODELS,
        Kind::Material => MATERIALS,
        Kind::Sky => SKIES,
    }
}

fn beginning_of(offer: &Offer) -> String {
    format!(
        "{}/{}/{}-",
        shelf_of(offer.kind),
        offer.giver.word(),
        offer.id
    )
}

fn main_file_of(offer: &Offer, coding: Coding) -> String {
    format!("{}.{}", offer.id, extension_of(offer.kind, coding))
}

fn folder_of(offer: &Offer, form: &Form) -> String {
    format!("{}{}", beginning_of(offer), form.word())
}

fn is_main_of(offer: &Offer, coding: Coding, main: &str) -> bool {
    match offer.kind {
        Kind::Model if offer.giver == Giver::AmbientCg => {
            !main.contains('/')
                && main
                    .rsplit_once('.')
                    .is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("obj"))
        }

        _ => main == main_file_of(offer, coding),
    }
}

pub fn file_here<'a>(files: &'a BTreeSet<String>, offer: &Offer, form: &Form) -> Option<&'a str> {
    let prefix = format!("{}/", folder_of(offer, form));

    files
        .range(prefix.clone()..)
        .take_while(|file| file.starts_with(&prefix))
        .find(|file| is_main_of(offer, form.coding, &file[prefix.len()..]))
        .map(String::as_str)
}

fn coding_of_a_form(word: &str) -> Option<Coding> {
    let (thousands, coding) = word.split_once("k-")?;
    let is_a_size = !thousands.is_empty() && thousands.bytes().all(|digit| digit.is_ascii_digit());

    Coding::ALL
        .into_iter()
        .find(|known| is_a_size && known.word() == coding)
}

pub fn any_here<'a>(files: &'a BTreeSet<String>, offer: &Offer) -> Option<&'a str> {
    let beginning = beginning_of(offer);

    files
        .range(beginning.clone()..)
        .take_while(|file| file.starts_with(&beginning))
        .find(|file| {
            file[beginning.len()..]
                .split_once('/')
                .is_some_and(|(form, main)| {
                    coding_of_a_form(form).is_some_and(|coding| is_main_of(offer, coding, main))
                })
        })
        .map(String::as_str)
}

fn existing_main(folder: &Path, offer: &Offer, coding: Coding) -> Option<String> {
    if offer.kind == Kind::Model && offer.giver == Giver::AmbientCg {
        return fs::read_dir(folder)
            .ok()?
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .find(|name| is_main_of(offer, coding, name));
    }

    let main = main_file_of(offer, coding);

    folder.join(&main).is_file().then_some(main)
}

fn asset(source: laurus_asset::Error) -> NotFetched {
    NotFetched::Asset { source }
}

fn picture(path: &Path) -> Result<Picture, NotFetched> {
    let bytes = fs::read(path).map_err(|source| {
        asset(laurus_asset::Error::Reading {
            path: path.to_owned(),
            source,
        })
    })?;

    decoded(&bytes).map_err(asset)
}

fn joined(
    folder: &Path,
    [one, other]: [&str; 2],
    into: &str,
    joins: impl FnOnce(&Picture, &Picture) -> laurus_asset::Result<Vec<u8>>,
) -> Result<(), NotFetched> {
    let paths = [one, other].map(|file| folder.join(file));
    let made = joins(&picture(&paths[0])?, &picture(&paths[1])?).map_err(asset)?;

    for path in paths {
        fs::remove_file(&path).map_err(|source| {
            asset(laurus_asset::Error::Writing {
                path: path.clone(),
                source,
            })
        })?;
    }

    write_whole(&folder.join(into), &[&made]).map_err(asset)
}

fn colour_in(folder: &Path, maps: &mut Maps) -> Result<(String, bool), NotFetched> {
    let colour = maps.remove(&Map::Colour).ok_or(NotFetched::NoColour)?;

    let Some(lets_through) = maps.remove(&Map::LetsThrough) else {
        return Ok((colour, false));
    };

    joined(folder, [&colour, &lets_through], COLOUR_CUT_OUT, cut_out)?;

    Ok((COLOUR_CUT_OUT.to_owned(), true))
}

fn roughness_in(folder: &Path, maps: &mut Maps) -> Result<Option<Roughness>, NotFetched> {
    if let Some(both) = maps.remove(&Map::RoughAndMetal) {
        return Ok(Some(Roughness::WithMetal(both)));
    }

    match (maps.remove(&Map::Rough), maps.remove(&Map::Metal)) {
        (Some(rough), Some(metal)) => {
            joined(folder, [&rough, &metal], ROUGH_AND_METAL, rough_and_metal)?;

            Ok(Some(Roughness::WithMetal(ROUGH_AND_METAL.to_owned())))
        }

        (rough, _) => Ok(rough.map(Roughness::Alone)),
    }
}

fn worn(swatch: &Swatch, lands_in: &str) -> MaterialFile {
    let lying = |file: &String| format!("{lands_in}/{file}");
    let picture = |file: &Option<String>| file.as_ref().map(lying).unwrap_or_default();

    let mut says = Material {
        colour_picture: lying(&swatch.colour),
        relief_picture: picture(&swatch.relief),
        glow_picture: picture(&swatch.glow),
        ..Material::default()
    };

    if let Some(Roughness::Alone(file) | Roughness::WithMetal(file)) = &swatch.rough {
        says.finish_picture = lying(file);
    }

    if matches!(swatch.rough, Some(Roughness::WithMetal(_))) {
        says.metal = 1.0;
    }

    if swatch.glow.is_some() {
        says.nits = NITS_OF_A_GLOW;
    }

    if swatch.is_cut {
        ALPHA_CUT.clone_into(&mut says.alpha);
    }

    MaterialFile::saying(says)
}

fn swatched(
    offer: &Offer,
    main: &str,
    (folder, lands_in): (&Path, &str),
    mut maps: Maps,
) -> Result<(), NotFetched> {
    let (colour, is_cut) = colour_in(folder, &mut maps)?;
    let rough = roughness_in(folder, &mut maps)?;

    let swatch = Swatch {
        metres: offer.metres.unwrap_or(METRES_WHERE_NONE_ARE_SAID),
        colour,
        relief: maps.remove(&Map::Relief),
        rough,
        glow: maps.remove(&Map::Glow),
        is_cut,
    };

    write_whole(
        &folder.join(main).with_extension("toml"),
        &[worn(&swatch, lands_in).written().as_bytes()],
    )
    .map_err(asset)?;
    write_whole(&folder.join(main), &[&swatch.as_glb(&offer.name)]).map_err(asset)
}

fn is_whole(kind: Kind, main: &Path, folder: &Path) -> Result<(), NotFetched> {
    match kind {
        Kind::Model | Kind::Material => holds_all_it_links_to(main, folder),
        Kind::Sky => sky_shown(main).map(|_| ()).map_err(asset),
    }
}

fn holds_all_it_links_to(model: &Path, folder: &Path) -> Result<(), NotFetched> {
    for link in links_of(model).map_err(asset)? {
        let came_with_it = link.starts_with(folder) && link.is_file();

        if !came_with_it {
            return Err(NotFetched::Lacks {
                file: link.strip_prefix(folder).unwrap_or(&link).to_owned(),
            });
        }
    }

    Ok(())
}

fn said_of(offer: &Offer, main: &str) -> Manifest {
    let mut manifest = Manifest::named(&offer.name);

    let mut item = Item::of(main);

    item.is = match offer.kind {
        Kind::Model => Sort::Model,
        Kind::Material => Sort::Material,
        Kind::Sky => Sort::Picture,
    };
    manifest.files.insert(main.to_owned(), item);
    manifest.credit = Credit {
        from: Some(offer.page()),
        by: Some(offer.by.clone()).filter(|by| !by.is_empty()),
        licence: Licence::read(LICENCE),
        text: None,
    };

    manifest
}

pub fn taken_in(
    reach: &Reach,
    wanted: (&Offer, &Form),
    places: (&Path, &Path),
    going: &Going,
) -> Result<Taken, NotFetched> {
    let (offer, form) = wanted;
    let (project, _) = places;

    let missing = project
        .join(folder_of(offer, form))
        .parent()
        .map(Missing::down_to);

    let taken = lands(reach, wanted, places, going);

    if let (Err(_), Some(missing)) = (&taken, missing) {
        missing.taken_away();
    }

    taken
}

fn lands(
    reach: &Reach,
    (offer, form): (&Offer, &Form),
    (project, settings): (&Path, &Path),
    going: &Going,
) -> Result<Taken, NotFetched> {
    let folder_name = folder_of(offer, form);
    let into = project.join(&folder_name);
    let taken = |main: String, is_from_another_project| Taken {
        file: format!("{folder_name}/{main}"),
        is_from_another_project,
    };

    if let Some(main) = existing_main(&into, offer, form.coding) {
        return Ok(taken(main, false));
    }

    let lent = Lent::of(settings, offer, form);
    let fetch = |source| NotFetched::Fetch { source };

    if let Some(standing) = lent.standing(&into, going)
        && let Some(main) = existing_main(standing.folder(), offer, form.coding)
    {
        standing.lands().map_err(fetch)?;
        lent.lies_in(&into);

        return Ok(taken(main, true));
    }

    let staged = staged(reach, form, &into, going).map_err(fetch)?;
    let folder = staged.standing.folder();

    let main = match staged.came.clone() {
        Came::Model { file }
            if offer.giver == Giver::AmbientCg && is_main_of(offer, form.coding, &file) =>
        {
            file
        }

        Came::Model { file } | Came::Sky { file } if file == main_file_of(offer, form.coding) => {
            file
        }

        Came::Model { file } | Came::Sky { file } => {
            return Err(NotFetched::Lacks { file: file.into() });
        }

        Came::Material { maps } => {
            let main = main_file_of(offer, form.coding);

            swatched(offer, &main, (folder, &folder_name), maps)?;

            main
        }
    };

    is_whole(offer.kind, &folder.join(&main), folder)?;
    write_whole(
        &folder.join(MANIFEST),
        &[said_of(offer, &main).written().as_bytes()],
    )
    .map_err(asset)?;
    staged.standing.lands().map_err(fetch)?;
    lent.lies_in(&into);

    Ok(taken(main, false))
}
