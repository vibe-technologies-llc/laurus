use std::{
    fs,
    path::Path,
    thread,
    time::{Duration, Instant},
};

use laurus_fetch::{
    Came, Error, Form, Giver, Going, Kind, Map, Result, Staged, Standing, Stop, digests_in, staged,
    standing_as_in,
};

use crate::{
    Scratch,
    offered::{MANGO, NIGHT, PURE_SKY, all_of, reach},
    served::{Answer, Served, recorded},
};

const SOON: Duration = Duration::from_secs(2);

fn smallest(served: &Served, giver: Giver, kind: Kind, id: &str) -> Form {
    let reach = reach(served);
    let stop = Stop::default();
    let mut library = giver.opened();

    let page = library
        .offers(&all_of(kind), &reach, &stop)
        .expect("offers");
    let offer = page
        .offers
        .iter()
        .find(|offer| offer.id == id)
        .expect("the offer");
    let forms = library.forms(offer, &reach, &stop).expect("its forms");

    served.heard();
    forms[0].clone()
}

fn chair(served: &Served) -> Form {
    smallest(served, Giver::PolyHaven, Kind::Model, "ArmChair_01")
}

fn in_place(staged: Staged) -> Result<()> {
    staged.standing.lands()
}

fn stages(served: &Served, form: &Form, into: &Path) -> Result<Staged> {
    staged(&reach(served), form, into, &Going::default())
}

#[test]
fn a_model_comes_whole_with_what_it_links_to_and_is_not_there_before() {
    let served = Served::as_recorded();
    let scratch = Scratch::made();
    let into = scratch.path("models/ArmChair_01-1k-jpg");
    let form = chair(&served);
    let going = Going::default();

    let came = staged(&reach(&served), &form, &into, &going).expect("all of it");

    assert_eq!(
        came.came,
        Came::Model {
            file: "ArmChair_01.gltf".to_owned()
        }
    );
    assert_eq!(going.came(), form.bytes);
    assert!(!into.exists());

    came.standing.lands().expect("there");

    assert_eq!(
        scratch.holds(),
        [
            "models/ArmChair_01-1k-jpg/ArmChair_01.bin",
            "models/ArmChair_01-1k-jpg/ArmChair_01.gltf",
            "models/ArmChair_01-1k-jpg/textures/Armchair_01_arm_1k.jpg",
            "models/ArmChair_01-1k-jpg/textures/Armchair_01_diff_1k.jpg",
            "models/ArmChair_01-1k-jpg/textures/Armchair_01_nor_gl_1k.jpg",
        ]
    );
    assert_eq!(
        fs::read(into.join("ArmChair_01.gltf")).expect("the model"),
        recorded("poly-haven/ArmChair_01_1k.gltf")
    );
}

#[test]
fn a_model_comes_out_of_an_archive_with_its_library_and_pictures() {
    let served = Served::as_recorded();
    let scratch = Scratch::made();
    let into = scratch.path("models/3DMango001-1k-jpg");
    let form = smallest(&served, Giver::AmbientCg, Kind::Model, MANGO);

    let came = stages(&served, &form, &into).expect("the mango");

    assert_eq!(
        came.came,
        Came::Model {
            file: "3DMango001_HQ-1K-JPG.obj".to_owned()
        }
    );

    came.standing.lands().expect("there");

    assert_eq!(
        scratch.holds(),
        [
            "models/3DMango001-1k-jpg/3DMango001_HQ-1K-JPG.mtl",
            "models/3DMango001-1k-jpg/3DMango001_HQ-1K-JPG.obj",
            "models/3DMango001-1k-jpg/3DMango001_HQ-1K-JPG_AmbientOcclusion.jpg",
            "models/3DMango001-1k-jpg/3DMango001_HQ-1K-JPG_Color.jpg",
            "models/3DMango001-1k-jpg/3DMango001_HQ-1K-JPG_NormalGL.jpg",
            "models/3DMango001-1k-jpg/3DMango001_HQ-1K-JPG_Roughness.jpg",
        ]
    );
}

#[test]
fn what_was_fetched_is_not_asked_for_again() {
    let served = Served::as_recorded();
    let scratch = Scratch::made();
    let into = scratch.path("chair");
    let form = chair(&served);

    stages(&served, &form, &into)
        .and_then(in_place)
        .expect("the chair");

    assert_eq!(served.heard().len(), 5);
    assert!(matches!(
        stages(&served, &form, &into),
        Err(Error::AlreadyThere { .. })
    ));
    assert!(served.heard().is_empty());
}

#[test]
fn a_material_comes_as_its_maps_from_loose_files_and_out_of_an_archive_alike() {
    let served = Served::as_recorded();
    let scratch = Scratch::made();
    let floor = smallest(&served, Giver::PolyHaven, Kind::Material, "brick_floor");
    let metal = smallest(&served, Giver::AmbientCg, Kind::Material, "Metal032");

    let maps_of = |form: &Form, name: &str| {
        let staged = stages(&served, form, &scratch.path(name)).expect("the material");
        let Came::Material { maps } = staged.came.clone() else {
            panic!("a material was asked for");
        };

        staged.standing.lands().expect("there");
        maps.keys().copied().collect::<Vec<_>>()
    };

    assert_eq!(
        maps_of(&floor, "floor"),
        [Map::Colour, Map::Relief, Map::RoughAndMetal]
    );
    assert_eq!(
        maps_of(&metal, "metal"),
        [Map::Colour, Map::Relief, Map::Rough, Map::Metal]
    );
    assert_eq!(
        scratch.holds(),
        [
            "floor/colour.jpg",
            "floor/relief.jpg",
            "floor/rough_and_metal.jpg",
            "metal/colour.jpg",
            "metal/metal.jpg",
            "metal/relief.jpg",
            "metal/rough.jpg",
        ]
    );
}

#[test]
fn a_sky_comes_as_one_file_loose_and_out_of_an_archive_alike() {
    let served = Served::as_recorded();
    let scratch = Scratch::made();
    let noon = smallest(&served, Giver::PolyHaven, Kind::Sky, PURE_SKY);
    let night = smallest(&served, Giver::AmbientCg, Kind::Sky, NIGHT);

    let file_of = |form: &Form, name: &str| {
        let staged = stages(&served, form, &scratch.path(name)).expect("the sky");
        let Came::Sky { file } = staged.came.clone() else {
            panic!("a sky was asked for");
        };

        staged.standing.lands().expect("there");
        file
    };

    assert_eq!(file_of(&noon, "noon"), format!("{PURE_SKY}.hdr"));
    assert_eq!(file_of(&night, "night"), format!("{NIGHT}.exr"));
    assert_eq!(
        scratch.holds(),
        [format!("night/{NIGHT}.exr"), format!("noon/{PURE_SKY}.hdr")]
    );
}

#[test]
fn an_archive_without_a_sky_or_cut_short_leaves_nothing_behind() {
    let form = smallest(&Served::as_recorded(), Giver::AmbientCg, Kind::Sky, NIGHT);
    let whole = recorded(&format!("ambientcg/{NIGHT}_1K.zip"));

    let mut without = whole.clone();
    let mut cut_short = whole.clone();

    for at in 0..without.len() - 3 {
        if &without[at..at + 4] == b".exr" {
            without[at + 3] = b's';
        }
    }

    cut_short.truncate(whole.len() / 2);
    cut_short.resize(whole.len(), 0);

    let refused = |body: Vec<u8>| {
        let scratch = Scratch::made();
        let served = Served::with(vec![(
            "acg-download.struffelproductions.com/",
            Answer::Whole(body),
        )]);

        let error = stages(&served, &form, &scratch.path("skies/night"))
            .err()
            .expect("refused");

        assert!(scratch.holds().is_empty(), "{:?}", scratch.holds());

        error
    };

    assert!(matches!(refused(without), Error::NoSkyInTheArchive));
    assert!(matches!(refused(cut_short), Error::DamagedArchive { .. }));
    assert!(matches!(
        refused(whole[1..].to_vec()),
        Error::OfAnotherLength { said: 3947, .. }
    ));
}

#[test]
fn a_file_of_another_digest_or_length_leaves_nothing_behind() {
    let form = chair(&Served::as_recorded());
    let mut spoilt = recorded("poly-haven/ArmChair_01.bin");

    spoilt[0] ^= 1;

    let short = spoilt[1..].to_vec();
    let long = [&spoilt[..], b"more"].concat();

    let refused = |body: Answer| {
        let scratch = Scratch::made();
        let served = Served::with(vec![(
            "dl.polyhaven.org/file/ph-assets/Models/gltf/4k/ArmChair_01/ArmChair_01.bin",
            body,
        )]);
        let into = scratch.path("models/chair");

        let error = stages(&served, &form, &into).err().expect("refused");

        assert!(scratch.holds().is_empty(), "{:?}", scratch.holds());
        assert_eq!(
            fs::read_dir(scratch.path("models")).expect("there").count(),
            0
        );

        error
    };

    assert!(matches!(
        refused(Answer::Whole(spoilt)),
        Error::OfAnotherDigest { file } if file == "ArmChair_01.bin"
    ));
    assert!(matches!(
        refused(Answer::Whole(short)),
        Error::OfAnotherLength { said: 840, .. }
    ));
    assert!(matches!(
        refused(Answer::WithoutItsLength(long)),
        Error::OfAnotherLength { said: 840, .. }
    ));
    assert!(matches!(
        refused(Answer::Refused(404)),
        Error::Refused { status: 404, .. }
    ));
}

#[test]
fn a_model_that_names_a_file_out_of_its_folder_is_offered_in_no_form() {
    let answer = String::from_utf8(recorded("poly-haven/files-ArmChair_01.json")).expect("text");

    for named in ["../ArmChair_01.bin", "/tmp/a.bin", "run.rhai", ".git/a.bin"] {
        let served = Served::with(vec![(
            "api.polyhaven.com/files/",
            Answer::Whole(
                answer
                    .replace("\"ArmChair_01.bin\"", &format!("\"{named}\""))
                    .into_bytes(),
            ),
        )]);
        let reach = reach(&served);
        let stop = Stop::default();
        let mut library = Giver::PolyHaven.opened();

        let page = library
            .offers(&all_of(Kind::Model), &reach, &stop)
            .expect("the models");
        let offer = page
            .offers
            .iter()
            .find(|offer| offer.id == "ArmChair_01")
            .expect("the chair");

        assert!(
            matches!(
                library.forms(offer, &reach, &stop),
                Err(Error::InNoFormReadHere { .. })
            ),
            "{named}"
        );
    }
}

#[test]
fn a_fetch_given_up_stops_at_once_though_the_library_says_nothing_and_leaves_nothing() {
    let form = chair(&Served::as_recorded());
    let served = Served::with(vec![(
        "dl.polyhaven.org/",
        Answer::HeldAfter(recorded("poly-haven/ArmChair_01.bin")[..839].to_vec()),
    )]);
    let scratch = Scratch::made();
    let into = scratch.path("chair");
    let going = Going::default();

    let asks = thread::spawn({
        let going = going.clone();

        move || {
            while going.came() == 0 {
                thread::sleep(Duration::from_millis(5));
            }

            going.stop.asks();

            Instant::now()
        }
    });
    let given_up = staged(&reach(&served), &form, &into, &going)
        .err()
        .expect("given up");
    let asked = asks.join().expect("the one who gives it up");

    assert!(matches!(given_up, Error::GivenUp), "{given_up}");
    assert!(asked.elapsed() < SOON);
    assert!(scratch.holds().is_empty(), "{:?}", scratch.holds());
}

#[test]
fn what_lies_in_one_project_as_it_came_stands_in_another_and_what_was_changed_does_not() {
    let served = Served::as_recorded();
    let scratch = Scratch::made();
    let [first, second, third] = ["first", "second", "third"].map(|name| scratch.path(name));
    let going = Going::default();

    stages(&served, &chair(&served), &first)
        .and_then(in_place)
        .expect("the chair");
    served.heard();

    let digests = digests_in(&first, &going.stop).expect("its digests");

    standing_as_in(&first, &digests, &second, &going)
        .and_then(Standing::lands)
        .expect("the chair again");

    assert_eq!(digests.len(), 5);
    assert_eq!(digests_in(&second, &going.stop).ok(), Some(digests.clone()));
    assert!(served.heard().is_empty());

    fs::write(first.join("ArmChair_01.bin"), "changed since").expect("a change");

    let changed = standing_as_in(&first, &digests, &third, &going);

    assert!(matches!(changed, Err(Error::OfAnotherDigest { file }) if file == "ArmChair_01.bin"));

    fs::remove_file(first.join("ArmChair_01.bin")).expect("one file less");

    assert!(matches!(
        standing_as_in(&first, &digests, &third, &going),
        Err(Error::Reading { .. })
    ));

    let mut leading_out = digests.clone();

    leading_out.insert("../out.png".to_owned(), String::new());

    assert!(matches!(
        standing_as_in(&second, &leading_out, &third, &going),
        Err(Error::NotAName { .. })
    ));

    going.stop.asks();

    assert!(matches!(
        standing_as_in(&second, &digests, &third, &going),
        Err(Error::GivenUp)
    ));
    assert_eq!(
        fs::read_dir(scratch.path(".")).expect("the folder").count(),
        2
    );
}
