use std::{iter::repeat_n, time::Duration};

use glam::{DVec3, Mat3, Vec3};
use laurus_color::ImageDescription;
use laurus_platform::Size;
use laurus_render::{
    Account, Area, Clouds, Cover, Effort, Filmed, Fog, Form, Lamp, Lens, Lit as Lighting, Lying,
    Murk, Named, Origin, Outlines, Placings, Scene, Shot, Shutter, Sky, Spot, Thing, Told, View,
    What,
};
use laurus_vk::Format;

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, NO_STOPS, Shaders, checks_too, down_at_the_floor, floor},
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
const NEAR_THE_FLOOR: Lens = Lens {
    radius: 0.1,
    focused_at: 0.4,
    blades: 5,
};
const LONG_OPEN: Shutter = Shutter {
    seconds: 0.02,
    turning: 1.0,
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
        helped: None,
        glances: &[],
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

fn nothing_alive_at_once_meets_in_a_byte(account: &Account) {
    let living: Vec<(&Thing, Lying, usize, usize)> = account
        .things
        .iter()
        .filter_map(|thing| {
            let life = thing.lives?;

            Some((
                thing,
                thing.laid?,
                life.first,
                life.last.unwrap_or(usize::MAX),
            ))
        })
        .collect();

    for (index, (one, laid, first, last)) in living.iter().enumerate() {
        assert!(laid.offset + laid.bytes <= account.stretches[laid.stretch]);
        assert!(!one.is_kept && one.origin == Origin::Made);
        assert!(one.bytes == Some(laid.bytes) && !one.is_held_apart());

        for (other, beside, starts, ends) in &living[..index] {
            let are_apart = last < starts || ends < first;
            let is_past = |one: &Lying, other: &Lying| one.offset >= other.offset + other.bytes;

            assert!(
                are_apart
                    || laid.stretch != beside.stretch
                    || is_past(laid, beside)
                    || is_past(beside, laid),
                "{} and {}",
                one.named,
                other.named
            );
        }
    }
}

fn what_takes_memory_over_waits_for_who_had_it_last(account: &Account) {
    let last_of = |thing: usize| Some(account.things[thing].lives?.last.unwrap_or(usize::MAX));
    let touches = |pass: usize, thing: usize| {
        account.passes[account.order[pass]]
            .touches()
            .find(|touched| touched.thing == thing)
            .and_then(|touched| touched.barrier.clone())
    };
    let mut taken_over = 0;

    for (index, thing) in account.things.iter().enumerate() {
        let Some(life) = thing.lives.filter(|_| thing.laid.is_some()) else {
            continue;
        };
        let before = account
            .shares_with(index)
            .filter(|other| last_of(*other) < Some(life.first))
            .max_by_key(|other| last_of(*other));

        let Some((had, last)) = before.and_then(|had| Some((had, last_of(had)?))) else {
            continue;
        };
        let takes = touches(life.first, index).expect("a barrier before what is taken over");

        assert!(takes.flushes, "{}", thing.named);

        if let Some(used) = touches(last, had) {
            assert!(
                used.before.iter().all(|point| takes.after.contains(point)),
                "{} does not wait for {}",
                thing.named,
                account.things[had].named
            );

            taken_over += 1;
        }
    }

    assert!(taken_over > 10, "{taken_over}");
}

fn weighs_less_than_its_things_apart(account: &Account) {
    let laid: u64 = account
        .things
        .iter()
        .filter_map(|thing| Some(thing.laid?.bytes))
        .sum();

    assert!(account.bytes_shared() < laid);
    assert!(account.bytes_shared() < account.bytes());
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
        nothing_alive_at_once_meets_in_a_byte(&account);
        weighs_less_than_its_things_apart(&account);
        what_takes_memory_over_waits_for_who_had_it_last(&account);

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
fn a_frame_pays_for_a_lens_and_a_shutter_only_where_its_view_asks_for_them() {
    if gpu_is_skipped() {
        return;
    }

    const OF_A_LENS: [&str; 7] = [
        "focused",
        "narrowed",
        "reached",
        "widened",
        "evened",
        "dispersed",
        "lensed",
    ];
    const OF_A_SHUTTER: [&str; 4] = ["strode", "hurried", "neared", "smeared"];

    let mut lit = Lit::of(&[floor(0.5)]);

    lit.studio.accounts(true);

    let mut passes = |effort, lens, shutter| {
        let Lit {
            studio,
            world,
            placings,
            ..
        } = &mut lit;
        let whole = shot(placings, effort);
        let shot = Shot {
            view: View {
                lens,
                shutter,
                ..whole.view
            },
            ..whole
        };

        let account = studio
            .filmed(world, repeat_n(shot, 4), &ImageDescription::UNDESCRIBED)
            .expect("frames that ran")
            .spent
            .account
            .expect("an account");

        every_read_is_of_what_was_written_before_it(&account);
        nothing_alive_at_once_meets_in_a_byte(&account);
        what_takes_memory_over_waits_for_who_had_it_last(&account);

        account.ran().map(|(_, told)| told.name).collect::<Vec<_>>()
    };

    let plain = passes(Effort::LIVE, Lens::NONE, Shutter::NONE);
    let through_a_lens = passes(Effort::LIVE, NEAR_THE_FLOOR, Shutter::NONE);
    let while_open = passes(Effort::LIVE, Lens::NONE, LONG_OPEN);
    let still = passes(Effort::REFERENCE, Lens::NONE, Shutter::NONE);
    let still_of_both = passes(Effort::REFERENCE, NEAR_THE_FLOOR, LONG_OPEN);

    let besides = |more: &[&'static str], fewer: &[&'static str]| {
        let mut more = more.to_vec();

        for name in fewer {
            let at = more
                .iter()
                .position(|had| had == name)
                .expect("a pass both have");

            more.remove(at);
        }

        more
    };

    assert_eq!(besides(&through_a_lens, &plain), OF_A_LENS);
    assert_eq!(besides(&while_open, &plain), OF_A_SHUTTER);
    assert_eq!(still, still_of_both);

    lit.heard_nothing();
}

#[test]
fn a_frame_is_the_same_whatever_lay_in_its_memory_before() {
    if gpu_is_skipped() {
        return;
    }

    const NOT_A_NUMBER: u32 = u32::MAX;
    const TWELVE_AND_A_BIT: u32 = 0x4141_4141;

    let smoke = Murk {
        form: Form::Box,
        at: DVec3::new(0.0, 0.5, 0.0),
        turned: Mat3::IDENTITY,
        half: Vec3::splat(0.2),
        lost_a_metre: 1.0,
        reflects: Vec3::splat(0.5),
        forward: 0.0,
        thins_over: 0.1,
    };
    let lamp = Lamp {
        at: DVec3::new(0.3, 0.8, 0.0),
        toward: Vec3::NEG_Y,
        candela: Vec3::splat(2000.0),
        radius: 0.05,
        cone: None,
        pattern: None,
    };
    let fog = Fog {
        lost_a_metre: 0.1,
        reflects: Vec3::splat(0.9),
        forward: 0.5,
        level: 0.0,
        thins_over: 5.0,
    };
    let clouds = Clouds {
        covers: 0.5,
        base: 1500.0,
        thick: 800.0,
        lost_a_metre: 0.05,
        across: 2500.0,
        number: 0,
    };

    let seen = |effort, with| {
        let mut lit = Lit::of(&[floor(0.5)]);

        lit.studio.spoils_what_is_taken_over(with);

        let Lit {
            studio,
            world,
            placings,
            ..
        } = &mut lit;
        let whole = shot(placings, effort);
        let shot = Shot {
            scene: Scene {
                sky: Sky::default(),
                lamps: &[lamp],
                murks: &[smoke],
                fog: Some(fog),
                clouds: Some(clouds),
                ..whole.scene
            },
            view: View {
                lens: NEAR_THE_FLOOR,
                shutter: LONG_OPEN,
                ..whole.view
            },
            ..whole
        };

        let filmed = studio
            .filmed(world, repeat_n(shot, 4), &ImageDescription::UNDESCRIBED)
            .expect("frames that ran");

        lit.heard_nothing();

        filmed.light
    };

    let rasterized = |effort| Effort {
        lit: Lighting::Rasterized,
        ..effort
    };

    for effort in [
        Effort::LIVE,
        Effort::REFERENCE,
        rasterized(Effort::LIVE),
        rasterized(Effort::REFERENCE),
    ] {
        let untouched = seen(effort, None);

        assert!(untouched.iter().any(|pixel| pixel[0] > 0.0));

        for with in [0, NOT_A_NUMBER, TWELVE_AND_A_BIT] {
            assert!(untouched == seen(effort, Some(with)), "{with:x}");
        }
    }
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
    nothing_alive_at_once_meets_in_a_byte(&account);
    lit.heard_nothing();
}

#[test]
fn every_picture_written_before_the_frame_is_laid_together_can_be_peeked_at() {
    if gpu_is_skipped() {
        return;
    }

    checks_too(Shaders::All);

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
