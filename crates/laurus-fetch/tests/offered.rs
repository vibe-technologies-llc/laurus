use laurus_fetch::{Asked, Coding, Error, Giver, Kind, OFFERS_A_PAGE, Reach, Stop, Through};

use crate::served::{Answer, Served, a_port_nobody_listens_on, recorded};

pub const PURE_SKY: &str = "kloofendal_48d_partly_cloudy_puresky";
pub const NIGHT: &str = "NightEnvironmentHDRI012";
pub const MANGO: &str = "3DMango001";

pub fn reach(served: &Served) -> Reach {
    Reach::new(Through::Loopback(served.port())).expect("a way to reach it")
}

pub fn all_of(kind: Kind) -> Asked {
    seeking(kind, "")
}

pub fn seeking(kind: Kind, words: &str) -> Asked {
    Asked {
        kind,
        words: words.to_owned(),
        from: 0,
    }
}

#[test]
fn poly_haven_is_listed_once_by_what_is_taken_most_and_searched_without_asking_it_again() {
    let served = Served::as_recorded();
    let reach = reach(&served);
    let stop = Stop::default();
    let mut library = Giver::PolyHaven.opened();

    let page = library
        .offers(&all_of(Kind::Model), &reach, &stop)
        .expect("the models");
    let names: Vec<&str> = page
        .offers
        .iter()
        .map(|offer| offer.name.as_str())
        .collect();
    let chair = page
        .offers
        .iter()
        .find(|offer| offer.id == "ArmChair_01")
        .expect("the chair");

    assert_eq!(page.all, 5);
    assert_eq!(page.next, None);
    assert_eq!(names.last(), Some(&"Arm Chair 01"));
    assert_eq!(chair.by, "Kirill Sannikov");
    assert_eq!(chair.page(), "https://polyhaven.com/a/ArmChair_01");

    let picture = chair
        .picture(&reach, &stop)
        .expect("reached")
        .expect("a picture");

    assert_eq!(picture, recorded("poly-haven/small.webp"));
    assert_eq!(served.heard().len(), 2);

    let sought = library
        .offers(&seeking(Kind::Model, "Victorian WOOD"), &reach, &stop)
        .expect("what is sought");
    let nothing = library
        .offers(&seeking(Kind::Model, "zeppelin"), &reach, &stop)
        .expect("nothing");

    assert_eq!(sought.offers.len(), 1);
    assert_eq!(sought.offers[0].id, "ArmChair_01");
    assert_eq!((nothing.all, nothing.offers.len()), (0, 0));
    assert!(served.heard().is_empty());
}

#[test]
fn a_request_says_the_programs_name_and_version_and_nothing_of_who_asks() {
    let served = Served::as_recorded();
    let reach = reach(&served);
    let stop = Stop::default();

    Giver::AmbientCg
        .opened()
        .offers(&seeking(Kind::Material, "rusty metal"), &reach, &stop)
        .expect("the materials");
    Giver::PolyHaven
        .opened()
        .offers(&all_of(Kind::Material), &reach, &stop)
        .expect("the materials");

    let heard = served.heard();

    assert_eq!(heard.len(), 2);
    assert!(
        heard[0][0].contains("&offset=0&") && heard[0][0].contains("&q=rusty+metal "),
        "{}",
        heard[0][0]
    );

    for lines in heard {
        let mut said: Vec<String> = lines[1..]
            .iter()
            .filter_map(|line| line.split_once(':'))
            .map(|(name, said)| format!("{}:{said}", name.to_ascii_lowercase()))
            .collect();

        said.sort();

        assert_eq!(
            said,
            [
                "accept: */*".to_owned(),
                format!("host: 127.0.0.1:{}", served.port()),
                format!("user-agent: laurus/{}", env!("CARGO_PKG_VERSION")),
            ]
        );
    }
}

#[test]
fn a_form_is_a_size_and_a_format_with_the_bytes_it_takes() {
    let served = Served::as_recorded();
    let reach = reach(&served);
    let stop = Stop::default();

    let named_by = |giver: Giver, kind: Kind, id: &str| {
        let mut library = giver.opened();

        let page = library
            .offers(&all_of(kind), &reach, &stop)
            .expect("offers");
        let offer = page
            .offers
            .iter()
            .find(|offer| offer.id == id)
            .expect("the offer");

        library.forms(offer, &reach, &stop).expect("its forms")
    };
    let words = |forms: &[laurus_fetch::Form]| {
        forms
            .iter()
            .map(|form| (form.named(), form.word()))
            .collect::<Vec<_>>()
    };
    let owned = |pairs: &[(&str, &str)]| {
        pairs
            .iter()
            .map(|(named, word)| ((*named).to_owned(), (*word).to_owned()))
            .collect::<Vec<_>>()
    };

    let chair = named_by(Giver::PolyHaven, Kind::Model, "ArmChair_01");
    let mango = named_by(Giver::AmbientCg, Kind::Model, MANGO);
    let floor = named_by(Giver::PolyHaven, Kind::Material, "brick_floor");
    let metal = named_by(Giver::AmbientCg, Kind::Material, "Metal032");

    assert_eq!(words(&chair), owned(&[("1K JPG", "1k-jpg")]));
    assert_eq!(chair[0].bytes, 634 + 634 + 633 + 840 + 2520);
    assert_eq!(
        words(&mango),
        owned(&[
            ("1K JPG", "1k-jpg"),
            ("2K JPG", "2k-jpg"),
            ("1K PNG", "1k-png")
        ])
    );
    assert_eq!((mango[0].coding, mango[0].bytes), (Coding::Jpg, 3514));
    assert_eq!(
        words(&floor),
        owned(&[
            ("1K JPG", "1k-jpg"),
            ("2K JPG", "2k-jpg"),
            ("2K PNG", "2k-png")
        ])
    );
    assert_eq!(floor[0].bytes, 715 + 633 + 634);
    assert_eq!(
        words(&metal),
        owned(&[
            ("1K JPG", "1k-jpg"),
            ("2K JPG", "2k-jpg"),
            ("1K PNG", "1k-png")
        ])
    );
    assert_eq!((metal[0].coding, metal[0].bytes), (Coding::Jpg, 4182));
}

#[test]
fn a_sky_is_offered_up_to_the_largest_that_is_read_and_in_the_smaller_of_two_codings() {
    let forms_of = |giver: Giver, id: &str, served: &Served| {
        let reach = reach(served);
        let stop = Stop::default();
        let mut library = giver.opened();

        let page = library
            .offers(&all_of(Kind::Sky), &reach, &stop)
            .expect("the skies");
        let offer = page
            .offers
            .iter()
            .find(|offer| offer.id == id)
            .expect("the sky");

        library
            .forms(offer, &reach, &stop)
            .expect("its forms")
            .iter()
            .map(|form| (form.word(), form.bytes))
            .collect::<Vec<_>>()
    };
    let named = |forms: &[(String, u64)]| {
        forms
            .iter()
            .map(|(word, _)| word.clone())
            .collect::<Vec<_>>()
    };
    let recorded_once = Served::as_recorded();

    let noon = forms_of(Giver::PolyHaven, PURE_SKY, &recorded_once);
    let night = forms_of(Giver::AmbientCg, NIGHT, &recorded_once);

    assert_eq!(named(&noon), ["1k-hdr", "2k-hdr", "8k-hdr", "16k-hdr"]);
    assert_eq!(noon[0].1, 8495);
    assert_eq!(
        named(&night),
        ["1k-exr", "2k-exr", "4k-exr", "8k-exr", "12k-exr", "16k-exr"]
    );
    assert_eq!(night[0].1, 3947);

    let files = String::from_utf8(recorded(
        "poly-haven/files-kloofendal_48d_partly_cloudy_puresky.json",
    ))
    .expect("text");
    let served = Served::with(vec![(
        "api.polyhaven.com/files/",
        Answer::Whole(
            files
                .replace("20062163", "20062")
                .replace("\"16k\"", "\"32k\"")
                .into_bytes(),
        ),
    )]);

    let noon = forms_of(Giver::PolyHaven, PURE_SKY, &served);

    assert_eq!(named(&noon), ["1k-hdr", "2k-exr", "8k-hdr"]);
}

#[test]
fn skies_are_listed_beside_models_and_materials_and_said_to_be_whose_they_are() {
    let served = Served::as_recorded();
    let reach = reach(&served);
    let stop = Stop::default();

    let [noon, night] =
        [(Giver::PolyHaven, "pure"), (Giver::AmbientCg, "night")].map(|(giver, words)| {
            giver
                .opened()
                .offers(&seeking(Kind::Sky, words), &reach, &stop)
                .expect("the skies")
        });

    let heard: Vec<String> = served
        .heard()
        .into_iter()
        .map(|lines| lines[0].clone())
        .collect();

    assert_eq!(noon.offers[0].id, PURE_SKY);
    assert_eq!(noon.offers[0].by, "Greg Zaal, Jarod Guest");
    assert_eq!(noon.all, 1);
    assert_eq!(night.all, 2);
    assert!(
        night
            .offers
            .iter()
            .chain(&noon.offers)
            .all(|offer| offer.kind == Kind::Sky && offer.metres.is_none())
    );
    assert!(heard[0].contains("assets?type=hdris "), "{heard:?}");
    assert!(
        heard[1].contains("type=hdri&") && heard[1].contains("&q=night "),
        "{heard:?}"
    );
}

#[test]
fn a_material_is_as_wide_as_its_library_says_and_a_page_goes_on_where_there_is_more() {
    let answer = String::from_utf8(recorded("ambientcg/materials.json"))
        .expect("text")
        .replace("\"totalResults\": 4", "\"totalResults\": 2072");
    let served = Served::with(vec![(
        "ambientcg.com/api/v3/assets?",
        Answer::Whole(answer.into_bytes()),
    )]);
    let reach = reach(&served);

    let page = Giver::AmbientCg
        .opened()
        .offers(&all_of(Kind::Material), &reach, &Stop::default())
        .expect("the materials");
    let metres: Vec<_> = page
        .offers
        .iter()
        .map(|offer| (offer.id.as_str(), offer.metres))
        .collect();

    assert_eq!((page.all, page.next), (2072, Some(OFFERS_A_PAGE)));
    assert_eq!(
        metres[..2],
        [("Metal032", None), ("Concrete034", Some([1.1, 0.55]))]
    );
}

#[test]
fn what_a_library_answers_wrongly_is_refused_and_says_who_answered() {
    let asks = |answer: Answer| {
        let served = Served::with(vec![("api.polyhaven.com/assets", answer)]);
        let mut library = Giver::PolyHaven.opened();

        library
            .offers(&all_of(Kind::Model), &reach(&served), &Stop::default())
            .expect_err("no list")
    };

    assert!(matches!(
        asks(Answer::Whole(b"<html>".to_vec())),
        Error::NotUnderstood { host, .. } if host == "api.polyhaven.com"
    ));
    assert!(matches!(
        asks(Answer::Refused(503)),
        Error::Refused { status: 503, .. }
    ));
    assert!(matches!(
        asks(Answer::Refused(429)),
        Error::AskedTooOften { .. }
    ));
    assert!(matches!(
        asks(Answer::SentOn("https://example.org/assets".to_owned())),
        Error::LeadsElsewhere { .. }
    ));
    assert!(matches!(
        asks(Answer::SentOn(
            "http://api.polyhaven.com/assets/2".to_owned()
        )),
        Error::LeadsElsewhere { .. }
    ));
    assert!(matches!(
        asks(Answer::SentOn(
            "https://api.polyhaven.com/assets/2".to_owned()
        )),
        Error::SentOnWithoutEnd { .. }
    ));
    assert!(matches!(
        asks(Answer::Whole(vec![b' '; (16 << 20) + 1])),
        Error::TooLarge { .. }
    ));
    assert!(matches!(
        asks(Answer::WithoutItsLength(vec![b' '; (16 << 20) + 1])),
        Error::TooLarge { .. }
    ));
}

#[test]
fn a_library_that_cannot_be_reached_is_told_from_one_that_refuses() {
    let reach = Reach::new(Through::Loopback(a_port_nobody_listens_on())).expect("a way");

    let away = Giver::PolyHaven
        .opened()
        .offers(&all_of(Kind::Model), &reach, &Stop::default())
        .expect_err("nobody there");

    assert!(away.is_out_of_reach(), "{away}");
    assert!(
        !Error::Refused {
            host: "api.polyhaven.com".to_owned(),
            status: 500
        }
        .is_out_of_reach()
    );
}
