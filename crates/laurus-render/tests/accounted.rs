use std::{iter::repeat_n, time::Duration};

use laurus_color::ImageDescription;
use laurus_platform::Size;
use laurus_render::{Account, Effort, Filmed, Named, Origin, Placings, Scene, Shot, Spot, Told};
use laurus_vk::Format;

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, NO_STOPS, down_at_the_floor, floor},
};

const SIZE: Size = Size {
    width: 48,
    height: 32,
};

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

        let spot = Spot {
            pass: "surface",
            nth: 0,
            through: "away",
        };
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
