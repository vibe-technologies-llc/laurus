use std::{iter::repeat_n, time::Duration};

use laurus_color::ImageDescription;
use laurus_platform::Size;
use laurus_render::{
    Account, Area, Cover, Effort, Filmed, Named, Origin, Outlines, Placings, Scene, Shot, Spot,
    Told, What,
};
use laurus_vk::Format;

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, NO_STOPS, down_at_the_floor, floor},
};

const SIZE: Size = Size {
    width: 48,
    height: 32,
};

const WHOLE: Size = Size {
    width: 64,
    height: 48,
};
const WORLD_IN: Area = Area {
    at: [8, 8],
    size: SIZE,
};
const COLOUR_OF_THE_FLOOR: f32 = 0.5;

const fn written(pass: &'static str, through: &'static str) -> Spot {
    Spot {
        pass,
        nth: 0,
        through,
    }
}

fn shot(placings: &Placings, effort: Effort) -> Shot<'_> {
    Shot {
        scene: Scene {
            placings,
            sky: NIGHT,
            ..Scene::default()
        },
        view: down_at_the_floor(NO_STOPS),
        effort,
        size: SIZE,
        since_the_last: Duration::from_millis(16),
        reveals: None,
    }
}

fn filmed(lit: &mut Lit, effort: Effort, frames: usize) -> Filmed {
    let Lit {
        studio,
        world,
        placings,
        ..
    } = lit;

    studio
        .filmed(
            world,
            repeat_n(shot(placings, effort), frames),
            &ImageDescription::UNDESCRIBED,
        )
        .expect("frames that ran")
}

fn peeked(lit: &mut Lit, spot: Option<Spot>) -> Filmed {
    let Lit {
        studio,
        world,
        placings,
        ..
    } = lit;
    let cover = Cover {
        world_in: WORLD_IN,
        overlays: &[],
        outlines: Outlines::default(),
    };

    studio.peeks_at(spot);
    studio
        .filmed_under(
            world,
            repeat_n(shot(placings, Effort::LIVE), 4),
            &ImageDescription::UNDESCRIBED,
            Some((&cover, WHOLE)),
        )
        .expect("frames that ran")
}

fn at(developed: &[[f32; 4]], x: u32, y: u32) -> [f32; 4] {
    developed[(y * WHOLE.width + x) as usize]
}

fn every_read_is_of_what_was_written_before_it(account: &Account) {
    for (at, (_, told)) in account.ran().enumerate() {
        for read in &told.reads {
            let was_there = account.things[read.thing].origin != Origin::Made
                || account.ran().take(at).any(|(_, earlier)| {
                    earlier
                        .writes
                        .iter()
                        .any(|write| write.thing == read.thing && write.version == read.version)
                });

            assert!(was_there, "{told} reads {}", account.name_of(read));
        }
    }
}

fn nothing_in_one_place_lives_at_once(account: &Account) {
    for (index, thing) in account.things.iter().enumerate() {
        for other in account.shares_with(index) {
            let [one, another] = [thing, &account.things[other]]
                .map(|thing| thing.lives.expect("a life"))
                .map(|life| (life.first, life.last.unwrap_or(usize::MAX)));

            assert!(
                one.1 < another.0 || another.1 < one.0,
                "{} and {}",
                thing.named,
                account.things[other].named
            );
        }
    }
}

#[test]
fn the_account_of_a_frame_of_a_scene_holds_together_and_names_what_it_is_made_of() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]);

    assert!(
        filmed(&mut lit, Effort::LIVE, 2).spent.account.is_none(),
        "an account nobody asked for"
    );

    lit.studio.accounts(true);

    for (effort, traces) in [(Effort::LIVE, "bounced"), (Effort::REFERENCE, "traced")] {
        let account = filmed(&mut lit, effort, 4)
            .spent
            .account
            .expect("an account");

        every_read_is_of_what_was_written_before_it(&account);
        nothing_in_one_place_lives_at_once(&account);

        assert!(
            account
                .passes
                .iter()
                .flat_map(Told::touches)
                .all(|touched| !touched.through.is_empty())
        );
        assert!(account.ran().all(|(_, told)| told.took().is_some()));
        assert!(account.ran().any(|(_, told)| told.name == traces));

        let spot = written("surface", "away");
        let (_, write) = account.written_at(&spot).expect("how far away all is");
        let away = &account.things[write.thing];

        assert_eq!(away.named, Named::Written(spot));
        assert_eq!(away.is_kept, effort == Effort::LIVE);
        assert!(away.bytes >= Some(Format::OneFloat.bytes_of(SIZE)));

        let report = account.to_string();

        for word in [traces, "surface.diffuse", "metered.metered", "left for"] {
            assert!(report.contains(word), "{word} is not in:\n{report}");
        }
    }

    lit.heard_nothing();
}

#[test]
fn a_picture_peeked_at_is_shown_where_the_world_is_and_the_frame_is_made_as_ever() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(COLOUR_OF_THE_FLOOR)]);

    lit.studio.accounts(true);

    let plain = peeked(&mut lit, None);
    let unknown = peeked(&mut lit, Some(written("surface", "nothing")));
    let colour = peeked(&mut lit, Some(written("surface", "diffuse")));

    let middle = [WHOLE.width / 2, WHOLE.height / 2];
    let encoded = COLOUR_OF_THE_FLOOR.powf(1.0 / 2.2);
    let is_the_colour = |[red, green, blue, _]: [f32; 4]| {
        [red, green, blue].map(|part| (part - encoded).abs() < 0.01)
    };

    assert_eq!(unknown.developed, plain.developed);
    assert_eq!(colour.light, plain.light);

    for [x, y] in [WORLD_IN.at, middle] {
        let found = at(&colour.developed, x, y);

        assert_eq!(is_the_colour(found), [true; 3], "{found:?}");
    }

    assert_ne!(
        is_the_colour(at(&plain.developed, middle[0], middle[1])),
        [true; 3]
    );
    assert_eq!(at(&colour.developed, 0, 0), at(&plain.developed, 0, 0));

    let account = colour.spent.account.expect("an account");
    let (_, write) = account
        .written_at(&written("surface", "diffuse"))
        .expect("the colour of what is seen");

    let (reads_last, _) = account
        .ran()
        .filter(|(_, told)| told.reads.iter().any(|read| read.thing == write.thing))
        .last()
        .expect("a pass that reads it");

    assert_eq!(account.passes[reads_last].name, "peeked");

    every_read_is_of_what_was_written_before_it(&account);
    nothing_in_one_place_lives_at_once(&account);
    lit.heard_nothing();
}

#[test]
fn every_picture_written_before_the_frame_is_laid_together_can_be_peeked_at() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(COLOUR_OF_THE_FLOOR)]);

    lit.studio.accounts(true);

    let plain = peeked(&mut lit, None);
    let account = plain.spent.account.expect("an account");
    let [x, y] = [WHOLE.width / 2, WHOLE.height / 2];

    let pictures: Vec<Spot> = account
        .ran()
        .filter(|(_, told)| told.name != "laid")
        .flat_map(|(_, told)| {
            told.writes
                .iter()
                .map(|write| (told.spot(write.through), write))
        })
        .filter(|(_, write)| matches!(account.things[write.thing].what, What::Picture { .. }))
        .map(|(spot, _)| spot)
        .collect();

    assert!(pictures.len() > 20, "{pictures:?}");

    for spot in pictures {
        let filmed = peeked(&mut lit, Some(spot));
        let ran = filmed.spent.account.expect("an account");
        let found = at(&filmed.developed, x, y);

        assert!(
            found.iter().all(|part| part.is_finite()),
            "{spot}: {found:?}"
        );
        assert!(ran.ran().any(|(_, told)| told.name == "framed"), "{spot}");
        assert_eq!(filmed.light, plain.light, "{spot}");
    }

    lit.heard_nothing();
}
