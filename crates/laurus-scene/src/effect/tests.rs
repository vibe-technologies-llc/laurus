use glam::Vec3;
use laurus_core::{PropertyKind, steps::Own};

use super::*;
use crate::{
    id::Id,
    nodes::{Making, What},
    parts::Particles,
};

pub const SPARKLER: &str = r#"laurus = "effect"
version = 1

[nodes.shell]
is = "emitter"
lies = [900, 0]
births = "shells"
life = 2
varies = 0
motion = "rises"
look = "shell-looks"

[nodes.shells]
is = "births"
a_second = 1
from = "point"

[nodes.rises]
is = "moves"
speed = "how-fast"
spread = 5
weight = 1

[nodes.how-fast]
is = "number"
usual = 10
least = 5
most = 20
offered = true
hint = "How fast the shells rise, in metres a second."

[nodes.shell-looks]
is = "looks"
size = 0.1
colour = [1, 0.5, 0.25]
nits = 1000

[nodes.sparks]
is = "emitter"
births = "at-its-end"
life = "how-long"
look = "spark-looks"
motion = "every-way"

[nodes.at-its-end]
is = "let-go"
of = "shell"
when = "its end"
how_many = 40
keeps_speed = 0.5

[nodes.how-long]
is = "chance"
least = 0.5
most = 1.5

[nodes.every-way]
is = "moves"
speed = 6
spread = 180

[nodes.spark-looks]
is = "looks"
size = "shrinks"
colour = "handed.colour"
nits = "burns"

[nodes.handed]
is = "handed"

[nodes.shrinks]
is = "life-curve"
stops = [[0, 0.1], [1, 0]]

[nodes.burns]
is = "life-curve"
stops = [[0, 2000], [0.5, 1000], [1, 0]]
"#;

fn read(text: &str) -> EffectFile {
    EffectFile::read(text).unwrap()
}

fn flows(text: &str, given: &Given) -> Vec<Flow> {
    read(text)
        .nodes()
        .flows("sparkler.toml", given, &Others::new())
        .unwrap()
}

fn refused(text: &str) -> What {
    read(text)
        .nodes()
        .flows("sparkler.toml", &Given::new(), &Others::new())
        .unwrap_err()
        .what
}

fn without_a_header(text: &str) -> &str {
    text.split_once("version = 1\n").unwrap().1
}

#[test]
fn an_effect_is_written_as_it_is_read() {
    let sparkler = read(SPARKLER);

    assert_eq!(read(&sparkler.written()), sparkler);
    assert!(EffectFile::is_one(SPARKLER));
    assert_eq!(sparkler.nodes().faults_of(Making::Effect), []);
}

#[test]
fn an_effect_begun_from_nothing_plays_and_is_read_back_as_it_was_written() {
    let begun = EffectFile::of(Nodes::plain_effect());

    assert_eq!(
        EffectFile::read(&begun.written()).expect("an effect"),
        begun
    );

    let flows = begun
        .nodes()
        .flows("new.toml", &Given::new(), &Others::new())
        .expect("it plays");

    assert_eq!(flows.len(), 1);
}

#[test]
fn what_an_effect_carries_goes_into_a_group_and_out_of_it_and_is_read_back() {
    let effect = read(SPARKLER);
    let ids = |all: &[&str]| all.iter().filter_map(|id| Id::new(id)).collect();

    for chosen in [
        ids(&["shells", "rises", "how-fast"]),
        ids(&["shell", "shell-looks"]),
    ] {
        let mut nodes = effect.nodes().clone();

        nodes.groups(&chosen).expect("a group");

        let grouped = EffectFile::of(nodes);
        let read = EffectFile::read(&grouped.written()).expect("what was written is read");

        assert_eq!(read, grouped);
        assert_eq!(read.nodes().faults_of(Making::Effect), []);
        assert_eq!(
            read.nodes()
                .flows("sparks.toml", &Given::new(), &Others::new())
                .map(|flows| flows.len()),
            Ok(2)
        );
    }
}

#[test]
fn a_file_an_effect_names_is_named_anew_and_nothing_else_is() {
    let within = "[nodes.other]\nis = \"effect\"\nfile = \"effects/smoke.toml\"\n";
    let effect = read(&format!("{SPARKLER}\n{within}"));

    let renamed = effect
        .renamed(|file| (file == "effects/smoke.toml").then(|| "smoke/thick.toml".to_owned()))
        .expect("it names it");

    assert_eq!(renamed.nodes().effects(), ["smoke/thick.toml"]);
    assert_eq!(effect.renamed(|_| None), None);
}

#[test]
fn an_effect_says_nothing_but_its_nodes() {
    let more = SPARKLER.replace("version = 1\n", "version = 1\nroughness = 0.5\n");

    assert!(matches!(
        EffectFile::read(&more),
        Err(Error::EffectSaysMore { field }) if field == "roughness"
    ));
    assert!(EffectFile::read(&SPARKLER.replace("\"effect\"", "\"material\"")).is_err());
}

#[test]
fn what_lets_go_another_comes_before_what_it_lets_go() {
    let flows = flows(SPARKLER, &Given::new());

    assert_eq!(flows.len(), 2);
    assert_eq!(flows[0].id.as_str(), "shell");
    assert_eq!(
        flows[1].begins,
        Begins::LetGo {
            of: 0,
            when: When::AtItsEnd,
            how_many: 40.0,
            keeps_speed: 0.5,
        }
    );
    assert!(flows[1].heeds_what_let_it_go);
    assert!(!flows[0].heeds_what_let_it_go);
}

#[test]
fn how_far_a_particle_can_go_is_told_before_any_is_let_go() {
    let flows = flows(SPARKLER, &Given::new());

    assert_eq!(flows[0].reach(Gives::Speed), Reach::at(Vec3::splat(10.0)));
    assert_eq!(flows[1].reach(Gives::Life).most.x, 1.5);
    assert_eq!(flows[1].reach(Gives::Life).least.x, 0.5);
    assert_eq!(flows[1].reach(Gives::Size).most.x, 0.1);
    assert_eq!(
        flows[1].reach(Gives::Colour),
        Reach::at(Vec3::new(1.0, 0.5, 0.25))
    );
    assert!((flows[1].fastest - (6.0 + 0.5 * (10.0 + 9.81 * 2.0))).abs() < 1e-3);
}

#[test]
fn what_an_effect_offers_is_told_with_its_bounds_and_its_hint_and_from_within_groups_too() {
    let text = SPARKLER.replace(
        "[nodes.shell-looks]",
        r#"[nodes.wind]
is = "group"

[nodes.wind.nodes.gusts]
is = "switch"
usual = false

[nodes.wind.nodes.kept]
is = "number"
offered = false

[nodes.glows]
is = "colour"
usual = [1, 0.5, 0]

[nodes.shell-looks]"#,
    );
    let offered = read(&text).nodes().offers_an_effect();
    let told: Vec<(&str, PropertyKind)> = offered
        .iter()
        .map(|property| (property.name.as_str(), property.kind))
        .collect();

    assert_eq!(
        told,
        [
            (
                "glows",
                PropertyKind::Colour {
                    usual: [1.0, 0.5, 0.0]
                }
            ),
            (
                "how-fast",
                PropertyKind::Number {
                    usual: 10.0,
                    least: 5.0,
                    most: 20.0
                }
            ),
            ("wind/gusts", PropertyKind::Switch { usual: false }),
        ]
    );
    assert_eq!(
        offered[1].hint,
        "How fast the shells rise, in metres a second."
    );
}

#[test]
fn a_value_given_is_kept_within_what_it_is_offered_in() {
    let how_fast = |given: f64| {
        let given = Given::from([("how-fast".to_owned(), Value::Number(given))]);

        flows(SPARKLER, &given)[0].reach(Gives::Speed).most.x
    };

    assert_eq!(how_fast(7.0), 7.0);
    assert_eq!(how_fast(700.0), 20.0);
}

#[test]
fn how_one_moves_is_settled_as_it_is_let_go() {
    let bends = SPARKLER.replace("speed = 6", "speed = \"shrinks\"");

    assert_eq!(
        refused(&bends),
        What::IsSettledAtItsBirth {
            socket: "speed".to_owned()
        }
    );

    let varies = SPARKLER.replace("a_second = 1", "a_second = \"how-long\"");

    assert_eq!(
        refused(&varies),
        What::IsTheSameForAll {
            socket: "a_second".to_owned()
        }
    );
}

#[test]
fn a_ring_of_emitters_is_refused() {
    let ring = SPARKLER.replace("births = \"shells\"", "births = \"round-again\"")
        + "\n[nodes.round-again]\nis = \"let-go\"\nof = \"sparks\"\n";

    assert_eq!(refused(&ring), What::LeadsBackToItself);
}

#[test]
fn a_chain_of_emitters_goes_only_so_deep() {
    let mut chain = SPARKLER.to_owned();
    let mut last = "sparks".to_owned();

    for link in 0..DEEPEST_LET_GO {
        assert!(
            read(&chain)
                .nodes()
                .flows("", &Given::new(), &Others::new())
                .is_ok()
        );

        chain += &format!(
            "\n[nodes.l{link}]\nis = \"let-go\"\nof = \"{last}\"\nhow_many = 2\n\n[nodes.e{link}]\nis = \"emitter\"\nbirths = \"l{link}\"\n"
        );
        last = format!("e{link}");
    }

    assert_eq!(
        refused(&chain),
        What::IsLetGoTooDeep {
            most: DEEPEST_LET_GO + 1
        }
    );
}

#[test]
fn what_strikes_lets_go_only_as_it_strikes() {
    let strikes = SPARKLER.replace(
        "look = \"shell-looks\"",
        "look = \"shell-looks\"\nstrikes = \"walls\"",
    ) + "\n[nodes.walls]\nis = \"strikes\"\n";

    assert_eq!(refused(&strikes), What::StrikesAndKeepsNoWay);

    let as_it_strikes = strikes.replace("its end", "as it strikes");

    assert!(
        read(&as_it_strikes)
            .nodes()
            .flows("", &Given::new(), &Others::new())
            .is_ok()
    );
    assert_eq!(
        refused(&SPARKLER.replace("its end", "as it strikes")),
        What::NothingItStrikes
    );
}

#[test]
fn an_effect_lies_within_another_and_never_within_itself() {
    let around = format!(
        "{}\n[nodes.bursts]\nis = \"let-go\"\nof = \"sparks\"\nhow_many = 3\n\n[nodes.inner]\nis = \"effect\"\nfile = \"puff.toml\"\nbirths = \"bursts\"\n",
        SPARKLER
    );
    let puff = "laurus = \"effect\"\nversion = 1\n\n[nodes.puff]\nis = \"emitter\"\n";
    let nodes = read(&around);
    let read_one = |file: &str| (file == "puff.toml").then(|| read(puff)).ok_or(());

    let (others, lacks) = others_named_by("around.toml", nodes.nodes(), read_one);
    let flows = nodes
        .nodes()
        .flows("around.toml", &Given::new(), &others)
        .unwrap();

    assert_eq!(lacks, []);
    assert_eq!(flows.len(), 3);

    let inner = flows
        .iter()
        .find(|flow| flow.id.as_str() == "inner/puff")
        .unwrap();

    assert_eq!(flows[inner.let_go_by().unwrap()].id.as_str(), "sparks");

    let itself = Others::from([("puff.toml".to_owned(), nodes.nodes().clone())]);

    assert_eq!(
        nodes
            .nodes()
            .flows("around.toml", &Given::new(), &itself)
            .unwrap_err()
            .what,
        What::IsWithinItself {
            file: "puff.toml".to_owned()
        }
    );
    assert_eq!(
        nodes
            .nodes()
            .flows("around.toml", &Given::new(), &Others::new())
            .unwrap_err()
            .what,
        What::NamesNoEffect {
            file: "puff.toml".to_owned()
        }
    );
}

#[test]
fn an_effect_and_a_material_refuse_the_nodes_of_one_another() {
    let surface = SPARKLER.to_owned() + "\n[nodes.surface]\nis = \"surface\"\n";

    assert!(
        read(&surface)
            .nodes()
            .faults_of(Making::Effect)
            .iter()
            .any(|fault| fault.what == What::IsOfAnother(Making::Material))
    );
    assert!(
        read(SPARKLER)
            .nodes()
            .faults()
            .iter()
            .any(|fault| fault.what == What::IsOfAnother(Making::Effect))
    );
}

#[test]
fn steps_give_what_the_graph_says_by_hand() {
    let worked = without_a_header(SPARKLER).replace("size = \"shrinks\"", "size = \"halved\"")
        + r#"
[nodes.halved]
is = "reckon"
way = "multiply"
a = "shrinks"
b = "how-long"
"#;
    let text = format!("laurus = \"effect\"\nversion = 1\n{worked}");
    let flows = flows(&text, &Given::new());
    let sparks = &flows[1];
    let own = |own: Own| match own {
        Own::Share => Vec3::splat(0.25),
        _ => Vec3::ZERO,
    };

    let seen = sparks
        .steps
        .run((&sparks.gives, GIVEN_AT_ITS_BIRTH), &own, &|_| 0.5);

    assert!(sparks.steps.at_its_birth > 0);
    assert!((seen[Gives::Life as usize].x - 1.0).abs() < 1e-6);
    assert!((seen[Gives::Size as usize].x - 0.075).abs() < 1e-6);
    assert!((seen[Gives::Nits as usize].x - 1500.0).abs() < 1e-2);
}

fn throws() -> Particles {
    Particles {
        a_second: 12.5,
        burst: 40,
        already_going: false,
        life: 1.5,
        varies: 0.25,
        from: "box".to_owned(),
        size: [1.0, 0.5, 2.0],
        speed: 7.0,
        spread: 35.0,
        weight: 1.0,
        drag: 0.75,
        swirls: 0.5,
        spin: 90.0,
        streaks: 0.05,
        strikes: "bounces".to_owned(),
        keeps_along: 0.6,
        keeps_against: 0.3,
        solid: 0.25,
        most_strikes: 3,
        ripe: 0.2,
        young_size: 0.1,
        ripe_size: 0.3,
        old_size: 0.05,
        young_colour: [1.0, 0.8, 0.4],
        ripe_colour: [1.0, 0.8, 0.4],
        old_colour: [1.0, 0.8, 0.4],
        young_opacity: 1.0,
        ripe_opacity: 0.6,
        old_opacity: 0.0,
        young_nits: 8000.0,
        ripe_nits: 2000.0,
        old_nits: 0.0,
        ragged: 0.1,
        picture: "smoke/sheet.png".to_owned(),
        columns: 4,
        rows: 2,
        number: 9,
        ..Particles::default()
    }
}

fn flow_of(particles: &Particles) -> Flow {
    let effect = EffectFile::of_particles(particles);

    assert_eq!(read(&effect.written()), effect);

    let [flow] = effect
        .nodes()
        .flows("made.toml", &Given::new(), &Others::new())
        .unwrap()
        .try_into()
        .unwrap();

    flow
}

fn seen_at(flow: &Flow, share: f32) -> [Vec3; Gives::ALL.len()] {
    let own = |own: Own| match own {
        Own::Share => Vec3::splat(share),
        _ => Vec3::ZERO,
    };

    flow.steps
        .run((&flow.gives, GIVEN_AT_ITS_BIRTH), &own, &|_| 0.5)
}

#[test]
fn an_effect_made_of_particles_lets_them_go_as_they_did_and_they_fly_and_strike_as_they_did() {
    let throws = throws();
    let flow = flow_of(&throws);
    let seen = seen_at(&flow, 0.5);
    let settled = [
        (Gives::Life, throws.life),
        (Gives::Speed, throws.speed),
        (Gives::Spread, throws.spread),
        (Gives::Weight, throws.weight),
        (Gives::Swirls, throws.swirls),
        (Gives::Spin, throws.spin),
    ];

    assert_eq!(
        flow.begins,
        Begins::ByItself {
            a_second: 12.5,
            burst: 40.0,
            waits: 0.0,
            goes_on: 0.0,
            already_going: false,
        }
    );
    assert_eq!(flow.starts, Starts::InABox);
    assert_eq!(flow.size, Vec3::new(1.0, 0.5, 2.0));
    assert_eq!((flow.at, flow.seed), (Vec3::ZERO, 0));
    assert_eq!(
        [flow.varies, flow.drag, flow.streaks, flow.ragged],
        [throws.varies, throws.drag, throws.streaks, throws.ragged]
    );
    assert_eq!(
        flow.drawn,
        Drawn {
            picture: "smoke/sheet.png".to_owned(),
            columns: 4,
            rows: 2,
        }
    );
    assert_eq!(
        flow.struck,
        Some(Struck {
            does: Meeting::Bounces,
            keeps_along: throws.keeps_along,
            keeps_against: throws.keeps_against,
            solid: throws.solid,
            at_most: 3,
        })
    );

    for (gives, meant) in settled {
        assert_eq!(seen[gives as usize].x, meant, "{gives:?}");
    }

    assert_eq!(seen[Gives::Toward as usize], Vec3::Y);
    assert_eq!(EffectFile::leaves_unsaid(&throws), []);
}

fn as_a_part_says(particles: &Particles, share: f32) -> [Vec3; 4] {
    let is_young = share < particles.ripe;
    let ages = [
        (
            particles.young_size,
            particles.young_colour,
            particles.young_opacity,
            particles.young_nits,
        ),
        (
            particles.ripe_size,
            particles.ripe_colour,
            particles.ripe_opacity,
            particles.ripe_nits,
        ),
        (
            particles.old_size,
            particles.old_colour,
            particles.old_opacity,
            particles.old_nits,
        ),
    ];
    let looks = |(size, colour, opacity, nits): (f32, [f32; 3], f32, f32)| {
        [
            Vec3::splat(size),
            Vec3::from(colour),
            Vec3::splat(opacity),
            Vec3::from(colour) * nits,
        ]
    };

    let [from, to] = if is_young {
        [looks(ages[0]), looks(ages[1])]
    } else {
        [looks(ages[1]), looks(ages[2])]
    };
    let along = if is_young {
        share / particles.ripe
    } else {
        (share - particles.ripe) / (1.0 - particles.ripe)
    };

    [0, 1, 2, 3].map(|at| from[at].lerp(to[at], along))
}

fn farthest_from_the_part(particles: &Particles) -> [f32; 4] {
    let flow = flow_of(particles);
    let mut farthest = [0.0_f32; 4];

    for age in 0..100 {
        let share = age as f32 / 100.0;
        let seen = seen_at(&flow, share);
        let looks = [
            seen[Gives::Size as usize],
            seen[Gives::Colour as usize],
            seen[Gives::Opacity as usize],
            seen[Gives::Colour as usize] * seen[Gives::Nits as usize],
        ];

        for ((farthest, looks), meant) in farthest
            .iter_mut()
            .zip(looks)
            .zip(as_a_part_says(particles, share))
        {
            *farthest = farthest.max((looks - meant).abs().max_element());
        }
    }

    farthest
}

#[test]
fn an_effect_made_of_particles_looks_as_they_did_all_along_their_life() {
    let glows_in_one_colour = throws();
    let changes_its_colour = Particles {
        ripe_colour: [0.6, 0.3, 0.1],
        old_colour: [0.1, 0.1, 0.1],
        ripe_nits: 8000.0,
        old_nits: 8000.0,
        ..throws()
    };
    let is_ripe_at_once = Particles {
        ripe: 0.0,
        ..throws()
    };
    let is_ripe_as_it_goes = Particles {
        ripe: 1.0,
        ..throws()
    };

    for particles in [
        glows_in_one_colour,
        changes_its_colour,
        is_ripe_at_once,
        is_ripe_as_it_goes,
    ] {
        let [size, colour, opacity, glow] = farthest_from_the_part(&particles);

        assert!(size.max(colour).max(opacity) < 1e-5, "{particles:?}");
        assert!(glow < 0.01, "{glow}");
        assert_eq!(EffectFile::leaves_unsaid(&particles), []);
    }
}

#[test]
fn a_glow_that_changes_with_its_colour_is_followed_and_how_far_it_is_off_is_told() {
    let to_black = Particles {
        old_colour: [0.0; 3],
        ..throws()
    };
    let fire = Particles {
        young_colour: [1.0, 0.8, 0.3],
        ripe_colour: [1.0, 0.3, 0.05],
        old_colour: [0.1, 0.1, 0.1],
        ..throws()
    };

    let [_, _, _, glow] = farthest_from_the_part(&fire);
    let [Unsaid::GlowsOtherwise { share }] = EffectFile::leaves_unsaid(&fire)[..] else {
        panic!("{:?}", EffectFile::leaves_unsaid(&fire));
    };

    assert!((0.01..0.15).contains(&share), "{share}");
    assert!((glow / 8000.0 - share).abs() < 0.005, "{glow} and {share}");

    let [_, _, _, glow] = farthest_from_the_part(&to_black);

    assert!(glow < 80.0, "{glow}");
    assert_eq!(EffectFile::leaves_unsaid(&to_black), []);
}

#[test]
fn what_no_node_says_of_particles_is_told() {
    let particles = Particles {
        a_second: 0.0,
        already_going: true,
        splashes: "drops".to_owned(),
        old_size: 2000.0,
        size: [2e4, 1.0, 1.0],
        ..throws()
    };
    let is_as_large_as_a_boulder = Particles {
        old_size: 3.0,
        ripe: 0.8,
        ..throws()
    };
    let passes = Particles {
        strikes: "passes".to_owned(),
        splashes: "drops".to_owned(),
        ..throws()
    };

    assert_eq!(
        EffectFile::leaves_unsaid(&particles),
        [
            Unsaid::Splash {
                of: "drops".to_owned()
            },
            Unsaid::ItsBurstWasLongAgo { burst: 40 },
            Unsaid::IsSolidOtherwise { metres: 37.479378 },
            Unsaid::IsLarger {
                across: 2000.0,
                most: 1000.0
            },
            Unsaid::StartFartherApart {
                across: 2e4,
                most: 1e4
            },
        ]
    );
    assert!(matches!(
        EffectFile::leaves_unsaid(&is_as_large_as_a_boulder)[..],
        [Unsaid::IsSolidOtherwise { metres }] if (0.1..0.3).contains(&metres)
    ));
    assert_eq!(EffectFile::leaves_unsaid(&passes), []);
    assert_eq!(flow_of(&passes).struck, None);
}

#[test]
fn particles_that_are_carried_are_carried_as_an_effect_and_no_other_is() {
    let carried = Particles {
        carried: true,
        ..throws()
    };

    assert!(flow_of(&carried).carried);
    assert!(!flow_of(&throws()).carried);
    assert_eq!(EffectFile::leaves_unsaid(&carried), []);
}
