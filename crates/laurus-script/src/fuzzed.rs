use std::{
    borrow::Cow,
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use bevy_ecs::{entity::Entity, world::World};
use glam::DVec3;
use laurus_fuzz::{Fuzzer, Verdict};
use laurus_scene::{Clock, Id, Known, Lamp, Place, Registry, Value};

use crate::{
    About, Attended, Halt, Halts, Hook, Onward, Outcome, OwnTool, Result, Resumes, Said, Script,
    Scripting, Scripts, Settable, Simple, Slate, THAT_ONLY_ASK, Trials, VERBS, VERBS_OF_TESTS,
    VERBS_OF_TOOLS, defined_in, faults_of, files_used_by, own_tools::tests::Desk, quoted_in,
    script_keeps, scripts_answer_each, scripts_are_known, scripts_begin, scripts_each_frame,
    scripts_each_step, scripts_hear, span_of, tongue::LONGEST_TEXT, trials::tests::Stand, used_in,
    what_is_wrong_with_a_condition, where_it_halts,
};

const SHIPPED: [&str; 4] = [
    include_str!("../../../scenes/scripts/lantern.rhai"),
    include_str!("../../../scenes/scripts/menu.rhai"),
    include_str!("../../../scenes/scripts/taps.rhai"),
    include_str!("../../../scenes/scripts/throws.rhai"),
];
const EVERY_HOOK: &str = r#"use "shared.rhai";

let speed = 1.0;
let names = ["a", "b"];
let table = #{ lit: true, deep: #{ it: [1, 2, (3)] } };
const LIMIT = 8;

fn walks(by) { me.place.at += vec(by, 0, 1 / 2) * speed; }
fn begins() {
    let lamp = make("lamp-2");
    lamp.parent = me;
    lamp.lamp = #{ lumens: 40, kelvin: 2700.0 };
    lamp.name = `lamp ${names.len() + 1}`;
    tell(lamp, "hello", table);
    after(0.1, "later");
}
fn comes_back() { speed = 3; }
fn each_frame(seconds) {
    walks(seconds);
    for it in all_with("lamp") { it.place.at = me.place.at.toward(stands_at(it), 0.5); }
    if names.len() > LIMIT { names.shift(); } else { names.push("c".to_upper()); }
}
fn each_step(seconds) {
    let i = 0;
    while i < 4 { i += 1; if i == 2 { continue; } speed *= 1.01; }
    print(speed);
}
fn touches(other, blow) {
    if blow.speed != () && blow.speed > 1 { me.place.at += blow.facing * blow.push + blow.at; }
    if other != me && exists(other) { remove(other); }
}
fn lets_go(other) { throw "let go"; }
fn told(what, with_it) {
    switch what { "later" => twice(), "hello" if speed > 1 => { me.lamp = (); } _ => tell(me, what) }
    try { let gone = find("not there"); gone.place.at.x = 4; } catch (error) { debug(error); }
}
"#;
const GREEDY: &str = r#"let kept = [];
fn begins() { let text = "a"; loop { text += text; } }
fn told(what, with_it) { tell(me, what); tell(me, what); }
fn each_step(seconds) { let list = [1]; loop { list += list; } }
fn each_frame(seconds) { let it = []; loop { it = [#{ it: it }]; } }
fn touches(other) { loop { kept.push("a".pad(10000, "b")); } }
fn lets_go(other) { loop { make(); after(1e9, "again"); } }
"#;
const A_TEST: &str = r#"use "shared.rhai";
let scene = "yard.toml";
fn opens() {
    let gate = find("gate");
    press("leap");
    let took = wait_until(gate == () || gate.place.at.x > 1.0, 2.0);
    stick("walk", 0, 1);
    push("look", 12, -3.5);
    release("leap");
    claim_near(took, 0.0, 0.1);
    claim(!has_left());
    claim_equal([1, #{ a: 2.0 }], [1.0, #{ a: 2 }]);
}
private fn helps() { tap("leap"); }
fn waits() { helps(); loop { wait(7.5); print(`${1 + 1}`); } }
fn plays_one() { try { plays("run.tape"); } catch { claim(false); } }
"#;
const A_TOOL: &str = r#"use "shared.rhai";
const MOST = 40;
fn tool() {
    #{
        name: "Set out in a ring",
        says: "Sets copies out around one.",
        takes: [
            #{ name: "radius", kind: "number", first: 2.5, least: 0.1, most: 1000, says: "How far." },
            #{ name: "how_many", kind: "whole", first: 8, least: 1, most: 200 },
            #{ name: "called", kind: "text", first: "post" },
            #{ name: "faces_in", kind: "flag", first: true },
            #{ name: "tint", kind: "colour", first: vec(1, 0.5, 0) },
            #{ name: "about", kind: "one_of", of: ["x", "y"], first: "y" },
            #{ name: "centre", kind: "entity", first: "yard/post" },
            #{ name: "what", kind: "chosen" },
        ],
    }
}
fn runs(given) {
    seed(given.how_many);
    for nth in 0..given.how_many {
        let id = add(#{ id: free_id(given.called), parts: #{ place: #{ at: vec(random(), 0, given.radius) } } });
        if is_there(id) { set_parts([id], #{ lamp: #{ lumens: 40 } }); }
    }
    try { hang(chosen(), #{ under: given.centre }); } catch (why) { print(why); }
    pick(duplicate(given.what));
}
"#;
const DEEP: &str = r#"fn deeper(by) { if by > 0 { if by > 1 { switch by { _ => { for i in 0..1 { deeper(by + 1 * (1 + (1 + (1 + (1 + 0)))));
} } } } } }
fn begins() { [deeper(2)]; }
"#;
const LINES: [&str; 6] = [
    "speed * 2",
    "let lamp = find(\"other\"); lamp.lamp.lumens = 40;",
    "me.place.at += vec(1, 0, 0); print(names); [1, #{ near: me }]",
    "names.push(\"c\"); walks!(2); names.len()",
    "fn doubled(it) { it * 2 } doubled(speed)",
    "let many = []; for one in 0..100 { many.push(`${one}`); } many",
];
const MOST_STANDS: usize = 24;
const MOST_CASES: usize = 3;
const WAYS_ON: [Onward; 5] = [
    Onward::Sets {
        name: Cow::Borrowed("speed"),
        to: Simple::Whole(7),
    },
    Onward::IntoACall,
    Onward::ToTheNextLine,
    Onward::OutOfTheCall,
    Onward::RunsOn,
];
const SHARED: &str = "fn twice() { speed = speed * 2 % 100; } fn begins() { twice(); }";
const WORDS: [&str; 78] = [
    "let",
    "const",
    "fn",
    "if",
    "else",
    "for",
    "in",
    "while",
    "loop",
    "do",
    "until",
    "break",
    "continue",
    "return",
    "throw",
    "try",
    "catch",
    "switch",
    "true",
    "false",
    "this",
    "me",
    "use",
    "\"shared.rhai\"",
    "\"a.rhai\"",
    "()",
    "[]",
    "#{}",
    "||",
    "&&",
    "==",
    "!=",
    "+=",
    "*=",
    "**",
    "<<",
    ">>",
    "%",
    "..",
    "..=",
    "?.",
    "??",
    "`${",
    "}`",
    "/*",
    "'a'",
    "0x7fffffffffffffff",
    "1e308",
    "vec(1, 2, 3)",
    "place",
    "lamp",
    "script",
    "at",
    "x",
    "parent",
    "children",
    "name",
    "lumens",
    "push",
    "pad",
    "insert",
    "len",
    "sort",
    "split",
    "splice",
    "drain",
    "repeat",
    "extract",
    "reverse",
    "to_string",
    "to_int",
    "parse_int",
    "keys",
    "values",
    "speed",
    "normalized",
    "loop { speed += speed }",
    "fn each_frame(seconds) {",
];
const A_FRAME: Duration = Duration::from_millis(100);
const FRAMES: usize = 2;
const MEMORY: u64 = 512 << 20;
const LONGEST: Duration = Duration::from_secs(4);

fn words() -> Vec<String> {
    VERBS
        .iter()
        .map(|verb| verb.name)
        .chain(Hook::ALL.map(Hook::name))
        .chain(WORDS)
        .map(str::to_owned)
        .collect()
}

struct Stood {
    world: World,
    one: Entity,
    other: Entity,
}

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

impl Stood {
    fn with(text: &str) -> (Self, Result<()>) {
        let mut world = World::new();

        world.init_resource::<Known>();
        world.insert_resource(Clock {
            passed: A_FRAME,
            ..Clock::default()
        });
        world.insert_resource(Registry::default().with::<Script>());
        scripts_are_known(&mut world);

        let script = Script {
            file: "a.rhai".to_owned(),
            variables: BTreeMap::from([
                ("speed".to_owned(), Value::Number(2.0)),
                ("names".to_owned(), Value::Three([1.0, 2.0, 3.0])),
            ]),
        };
        let one = world.spawn((id("one"), Place::default(), script)).id();
        let other = world
            .spawn((id("other"), Place::default(), Lamp::default()))
            .id();

        let mut scripts = world.resource_mut::<Scripts>();

        scripts
            .read("shared.rhai", SHARED)
            .expect("what is shared is a script");

        let read = scripts.read("a.rhai", text);

        (Self { world, one, other }, read)
    }

    fn stops_at_every_line(&mut self, text: &str) -> Arc<AtomicUsize> {
        let stands = Arc::new(AtomicUsize::new(0));
        let counts = Arc::clone(&stands);

        let halts = (1..=text.lines().count())
            .map(|line| Halt {
                file: "a.rhai".to_owned(),
                line,
                only_if: (line % 3 == 0).then(|| "me.id == \"one\"".to_owned()),
            })
            .collect();

        self.world.resource_mut::<Scripts>().halt_at(
            halts,
            &Attended {
                by: Arc::new(move |_, still| {
                    assert!(!still.levels.is_empty(), "{still:?}");

                    match counts.fetch_add(1, Ordering::Relaxed) {
                        stood if stood < MOST_STANDS => WAYS_ON[stood % WAYS_ON.len()].clone(),
                        _ => Onward::RunsOn,
                    }
                }),
                only_ask: THAT_ONLY_ASK,
            },
        );

        stands
    }

    fn plays(&mut self) {
        for _ in 0..FRAMES {
            self.world.resource_mut::<Clock>().since_the_start += A_FRAME;
            self.world.increment_change_tick();
            scripts_each_step(&mut self.world);
            scripts_begin(&mut self.world);
            scripts_hear(&mut self.world);
            scripts_each_frame(&mut self.world);
        }

        let blow = Said::Table(BTreeMap::from([
            ("at".to_owned(), Said::Vector(DVec3::ONE)),
            ("facing".to_owned(), Said::Vector(DVec3::Y)),
            ("speed".to_owned(), Said::Number(4.0)),
            ("push".to_owned(), Said::Number(2.0)),
        ]));

        for blow in [blow, Said::Table(BTreeMap::new())] {
            let felt = vec![(self.one, vec![Said::Entity(self.other), blow])];

            scripts_answer_each(&mut self.world, Hook::Touches, felt);
        }

        let let_go = vec![(self.one, vec![Said::Entity(self.other)])];

        scripts_answer_each(&mut self.world, Hook::LetsGo, let_go);
    }

    fn is_sound(&mut self) -> bool {
        let mut places = self.world.query::<&Place>();

        places.iter(&self.world).all(|place| {
            place.at.iter().all(|along| along.is_finite())
                && [place.bearing, place.pitch, place.roll, place.scale]
                    .iter()
                    .all(|number| number.is_finite())
        })
    }
}

#[test]
fn a_script_of_any_text_plays_within_its_bounds_or_is_refused() {
    let seeds = SHIPPED.into_iter().chain([EVERY_HOOK, GREEDY, DEEP]);

    Fuzzer::of_text(seeds, words())
        .within(MEMORY)
        .no_longer_than(LONGEST)
        .texts(|text| {
            let (mut stood, read) = Stood::with(text);

            stood.plays();

            let kept = script_keeps(&stood.world, stood.one);
            let (mut again, _) = Stood::with(text);

            again.world.entity_mut(again.one).insert(Resumes(kept));
            again.plays();
            again
                .world
                .resource_mut::<Scripts>()
                .read("a.rhai", EVERY_HOOK)
                .expect("a script that is sound");
            again.plays();

            assert!(stood.is_sound() && again.is_sound());

            Verdict::of(&read)
        });
}

#[test]
fn a_test_of_any_text_plays_its_cases_within_their_bounds_or_is_refused() {
    let seeds = [A_TEST, EVERY_HOOK, DEEP];
    let verbs = VERBS_OF_TESTS.iter().map(|verb| verb.name.to_owned());

    Fuzzer::of_text(seeds, words().into_iter().chain(verbs))
        .within(MEMORY)
        .no_longer_than(LONGEST)
        .texts(|text| {
            let texts = [("a.rhai", text), ("shared.rhai", SHARED)]
                .map(|(file, text)| (file.to_owned(), text.to_owned()));
            let read = Trials::read(VERBS, "a.rhai", texts.into());

            if let Ok(trials) = &read {
                for case in trials.cases().iter().take(MOST_CASES) {
                    assert!((1..=text.lines().count()).contains(&case.line), "{case:?}");

                    let (stood, _) = Stood::with(SHARED);
                    let stand = Stand::over(stood.world);
                    let (tried, _) = trials.tries(&case.name, Box::new(stand));

                    if let Outcome::Missed(missed) = tried.outcome {
                        assert!(missed.at.line > 0, "{missed:?}");
                    }
                }
            }

            Verdict::of(&read)
        });
}

fn is_sound(about: &About) {
    let mut names: Vec<&str> = about.takes.iter().map(|row| row.name.as_str()).collect();

    names.sort_unstable();
    names.dedup();

    assert_eq!(names.len(), about.takes.len());
    assert!(!about.name.is_empty() && !about.name.contains('\n'));
    assert!(about.given(&BTreeMap::new(), &[]).is_ok(), "{about:?}");
}

#[test]
fn a_tool_of_any_text_says_what_it_is_and_runs_within_its_bounds_or_is_refused() {
    let verbs = VERBS_OF_TOOLS.iter().map(|verb| verb.name.to_owned());
    let kinds = [
        "\"one_of\"",
        "\"whole\"",
        "\"chosen\"",
        "first:",
        "least:",
        "of:",
    ];

    Fuzzer::of_text(
        [A_TOOL],
        words()
            .into_iter()
            .chain(verbs)
            .chain(kinds.map(str::to_owned)),
    )
    .within(MEMORY)
    .no_longer_than(LONGEST)
    .texts(|text| {
        let texts = [("a.rhai", text), ("shared.rhai", SHARED)]
            .map(|(file, text)| (file.to_owned(), text.to_owned()));
        let read = OwnTool::read("a.rhai", &texts.into());

        if let Ok(tool) = &read {
            is_sound(&tool.about);

            let given = tool
                .about
                .given(&BTreeMap::new(), &["post".to_owned()])
                .expect("what it is at first");
            let (went, desk) = tool.runs(given, Desk::default());

            assert!(desk.printed.len() + desk.warned.len() <= crate::MOST_LINES_OF_A_RUN);

            if let Err(error) = went {
                assert!(error.at().line > 0, "{error:?}");
            }
        }

        Verdict::of(&read)
    });
}

#[test]
fn a_line_of_any_text_is_helped_and_run_on_a_world_within_its_bounds_or_refused() {
    let scripting = Scripting::of(&Registry::default().with::<Script>(), VERBS);

    Fuzzer::of_text(LINES, words())
        .within(MEMORY)
        .no_longer_than(LONGEST)
        .texts(|text| {
            let (mut stood, read) = Stood::with(EVERY_HOOK);
            let one = stood.one;
            let mut slate = Slate::default();

            read.expect("a script that is sound");
            stood.plays();

            for caret in [0, text.len() / 2, text.len()] {
                let helped = slate.helps((&stood.world, &scripting), (text, caret), one);

                assert!(
                    helped.offers.offers.is_empty()
                        || text.get(helped.offers.from..caret).is_some()
                        || !text.is_char_boundary(caret)
                );
            }

            let first = slate.runs(&mut stood.world, text, one).gives;

            slate.runs(&mut stood.world, text, one).gives.ok();
            stood.plays();

            assert!(stood.is_sound());

            Verdict::of(&first)
        });
}

#[test]
fn what_a_script_quotes_and_takes_is_found_in_any_text() {
    let seeds = SHIPPED.into_iter().chain([EVERY_HOOK]);

    Fuzzer::of_text(seeds, words()).texts(|text| {
        let lines = text.lines().count().max(1);

        for quoted in quoted_in(text) {
            assert!(
                text.contains(&quoted.text) && (1..=lines).contains(&quoted.line),
                "{quoted:?}"
            );
        }

        let used = used_in(text);

        for used in &used {
            assert!(
                text.get(used.span.clone())
                    .is_some_and(|quoted| quoted.contains(&used.file)),
                "{used:?}"
            );
        }

        for file in files_used_by(text) {
            let is_plain =
                |letter: char| letter.is_ascii_alphanumeric() || "./-_ ".contains(letter);

            assert!(
                file.is_empty()
                    || !file.chars().all(is_plain)
                    || used.iter().any(|used| used.file == file),
                "{file} among {used:?}"
            );
        }

        Verdict::Taken
    });
}

#[test]
fn the_tokens_faults_and_names_of_any_text_lie_within_it() {
    let seeds = SHIPPED.into_iter().chain([EVERY_HOOK, GREEDY, DEEP]);
    let scripting = Scripting::of(&Registry::default().with::<Script>(), VERBS);

    Fuzzer::of_text(seeds, words()).texts(|text| {
        let tokens = scripting.tokens_of(text);

        assert!(
            tokens
                .windows(2)
                .all(|pair| pair[0].span.end <= pair[1].span.start)
        );
        assert!(
            tokens
                .iter()
                .all(|token| !token.span.is_empty() && text.get(token.span.clone()).is_some())
        );

        for defined in defined_in(text) {
            assert_eq!(text.get(defined.span.clone()), Some(defined.name.as_str()));
        }

        for fault in faults_of(text) {
            assert!(text.get(fault.span.clone()).is_some(), "{fault:?}");
            assert!(text.get(span_of(text, fault.at)).is_some(), "{fault:?}");
        }

        Verdict::Taken
    });
}

#[test]
fn a_script_of_any_text_that_stands_at_its_lines_comes_to_what_it_would_have() {
    let seeds = SHIPPED.into_iter().chain([EVERY_HOOK]);

    Fuzzer::of_text(seeds, words())
        .within(MEMORY)
        .no_longer_than(LONGEST)
        .texts(|text| {
            let (mut plain, read) = Stood::with(text);
            let (mut halted, _) = Stood::with(text);

            halted.stops_at_every_line(text);
            plain.plays();
            halted.plays();

            assert_eq!(
                format!("{:?}", script_keeps(&halted.world, halted.one)),
                format!("{:?}", script_keeps(&plain.world, plain.one))
            );
            assert!(halted.is_sound());

            Verdict::of(&read)
        });
}

#[test]
fn a_mark_on_any_line_of_any_text_goes_to_one_of_its_lines_and_any_condition_is_read() {
    let seeds = SHIPPED.into_iter().chain([EVERY_HOOK, DEEP]);

    Fuzzer::of_text(seeds, words()).texts(|text| {
        let lines = text.lines().count().max(1);

        for line in [1, lines.div_ceil(2), lines, lines + 1] {
            if let Halts::At(runs_at) = where_it_halts(text, line) {
                assert!((line..=lines).contains(&runs_at), "{runs_at} from {line}");
            }
        }

        what_is_wrong_with_a_condition(text);

        for takes in [
            Settable::Whole,
            Settable::Number,
            Settable::Flag,
            Settable::Text(String::new()),
        ] {
            match takes.reads(text) {
                Ok(Simple::Number(number)) => assert!(number.is_finite(), "{number}"),
                Ok(Simple::Text(read)) => assert!(read.len() <= LONGEST_TEXT, "{}", read.len()),
                Ok(Simple::Whole(_) | Simple::Flag(_)) | Err(_) => {}
            }
        }

        Verdict::Taken
    });
}
