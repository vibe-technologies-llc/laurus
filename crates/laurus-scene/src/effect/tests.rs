use glam::Vec3;
use laurus_core::{PropertyKind, steps::Own};

use super::*;
use crate::{
    id::Id,
    nodes::{Making, What},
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
