use std::time::Duration;

use glam::Vec3;
use laurus_color::ImageDescription;
use laurus_platform::Size;
use laurus_render::{
    Account, Effort, Eye, Guide, Origin, Placings, ReconstructedBy, Scene, Shot, Traced, What,
};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, NO_STOPS, Square, down_at_the_floor, floor, matt},
};

const SHOWN: Size = Size {
    width: 48,
    height: 32,
};
const SMALLER: Size = Size {
    width: 40,
    height: 24,
};
const ONE_PIXEL: Size = Size {
    width: 1,
    height: 1,
};
const HALF_OF_EACH_SIDE: u32 = 50;
const FRAMES_BEFORE: usize = 2;
const PASSES_THAT_REMEMBER: [&str; 5] = ["merged", "shaded", "leaned", "blended", "resolved"];

fn shot(placings: &Placings, effort: Effort, size: Size) -> Shot<'_> {
    Shot {
        scene: Scene {
            placings,
            sky: NIGHT,
            ..Scene::default()
        },
        view: down_at_the_floor(NO_STOPS),
        effort,
        size,
        since_the_last: Duration::from_millis(16),
        reveals: None,
    }
}

fn account_of_the_last(lit: &mut Lit, effort: Effort, size: Size) -> Account {
    let Lit {
        studio,
        world,
        placings,
        ..
    } = lit;
    let shots = (0..FRAMES_BEFORE)
        .map(|_| shot(placings, Effort::LIVE, SHOWN))
        .chain([shot(placings, effort, size)]);

    studio
        .filmed(world, shots, &ImageDescription::UNDESCRIBED)
        .expect("frames that ran")
        .spent
        .account
        .expect("an account")
}

fn remembers(account: &Account, pass: &str) -> bool {
    account
        .ran()
        .filter(|(_, told)| told.name == pass)
        .flat_map(|(_, told)| &told.reads)
        .map(|read| &account.things[read.thing])
        .any(|thing| {
            thing.origin == Origin::LeftByAnEarlierGraph
                && !matches!(thing.what, What::Picture { size, .. } if size == ONE_PIXEL)
        })
}

#[test]
fn every_guide_a_reconstruction_is_handed_is_made_at_the_traced_size_in_its_stated_format() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]);
    let halved = Effort {
        traced: Traced::percent_of_each_side(HALF_OF_EACH_SIDE),
        ..Effort::LIVE
    };

    lit.studio.accounts(true);

    let account = account_of_the_last(&mut lit, halved, SHOWN);
    let traced = Size {
        width: SHOWN.width / 2,
        height: SHOWN.height / 2,
    };

    for guide in Guide::ALL {
        let (_, write) = account
            .written_at(&guide.written())
            .unwrap_or_else(|| panic!("{guide:?} is not written"));

        assert_eq!(
            account.things[write.thing].what,
            What::Picture {
                format: guide.format(),
                size: traced,
            },
            "{guide:?}"
        );
    }

    lit.heard_nothing();
}

#[test]
fn a_view_that_does_not_follow_starts_the_reconstruction_over_and_a_change_of_what_is_traced_does_not()
 {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]);
    let less_traced = Effort {
        traced: Traced::percent_of_each_side(HALF_OF_EACH_SIDE),
        ..Effort::LIVE
    };

    lit.studio.accounts(true);

    let followed = account_of_the_last(&mut lit, Effort::LIVE, SHOWN);
    let resized = account_of_the_last(&mut lit, Effort::LIVE, SMALLER);
    let traced_less = account_of_the_last(&mut lit, less_traced, SHOWN);
    let unreconstructed = account_of_the_last(&mut lit, Effort::REFERENCE, SHOWN);

    for pass in PASSES_THAT_REMEMBER {
        assert!(remembers(&followed, pass), "{pass}");
        assert!(!remembers(&resized, pass), "{pass}");
        assert!(remembers(&traced_less, pass), "{pass}");
        assert!(
            unreconstructed.ran().all(|(_, told)| told.name != pass),
            "{pass}"
        );
    }

    lit.heard_nothing();
}

#[test]
fn a_cut_remembers_nothing_of_what_was_seen_and_the_frame_after_it_remembers_again() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.5)]);
    let mut eye = Eye::new();
    let Lit {
        studio,
        world,
        placings,
        ..
    } = &mut lit;

    studio.accounts(true);

    let mut account_after = |eye: &mut Eye, frames: usize| {
        studio
            .filmed_through(
                world,
                eye,
                (0..frames).map(|_| shot(placings, Effort::LIVE, SHOWN)),
                &ImageDescription::UNDESCRIBED,
            )
            .expect("frames that ran")
            .spent
            .account
            .expect("an account")
    };

    let before = account_after(&mut eye, FRAMES_BEFORE);

    eye.start_over();

    let begun_anew = account_after(&mut eye, 1);

    eye.jumps();

    let cut = account_after(&mut eye, 1);
    let after = account_after(&mut eye, 1);

    for pass in PASSES_THAT_REMEMBER {
        assert!(remembers(&before, pass), "{pass}");
        assert!(remembers(&begun_anew, pass), "{pass}");
        assert!(!remembers(&cut, pass), "{pass}");
        assert!(remembers(&after, pass), "{pass}");
    }

    lit.heard_nothing();
}

#[test]
fn laurus_reconstructs_on_any_card_until_a_vendors_library_is_taken_in() {
    if gpu_is_skipped() {
        return;
    }

    let lit = Lit::of(&[floor(0.5)]);

    assert_eq!(lit.studio.reconstructed_by(), ReconstructedBy::Laurus);
}

#[test]
fn a_walk_played_keeps_the_light_of_the_frames_asked_for_and_times_every_one() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[
        floor(0.5),
        Square {
            centre: Vec3::Y * 2.0,
            right: Vec3::X * 1.5,
            up: Vec3::Z * 1.5,
            material: matt(0.5, 10.0),
        },
    ]);

    let Lit {
        studio,
        world,
        placings,
        ..
    } = &mut lit;

    let played = studio
        .played(
            world,
            (0..6).map(|_| shot(placings, Effort::LIVE, SHOWN)),
            |frame| frame % 2 == 1,
        )
        .expect("frames that ran");
    let pixels = SHOWN.width as usize * SHOWN.height as usize;

    assert_eq!(played.light.len(), 3);
    assert!(played.light.iter().all(|light| light.len() == pixels));
    assert!(
        played
            .light
            .iter()
            .flatten()
            .flatten()
            .all(|part| part.is_finite())
    );
    assert!(
        played
            .light
            .iter()
            .all(|light| light.iter().any(|pixel| pixel[1] > 0.0))
    );
    assert!(played.spent.timed.iter().any(|timed| timed.pass == "lit"));

    lit.heard_nothing();
}
