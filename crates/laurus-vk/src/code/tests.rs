pub mod running;

use super::{
    Code, EXTENDED_SET, MOST_WORDS, Passed, Reaches, Refused, Result, Seam, Signature, Step,
    grammar::op, joined, words::put,
};

const HEADER: [u32; 5] = [0x0723_0203, 0x0001_0500, 0, 200, 0];
pub const HOOK: &str = "chosen";
pub const SEAM: Seam = Seam {
    works: Signature {
        name: "works",
        gives: Passed::Nothing,
        takes: &[Passed::Unsigned(1), Passed::ChangedFloat(3)],
    },
    asks: &[Signature {
        name: "word",
        gives: Passed::Unsigned(1),
        takes: &[Passed::Unsigned(1)],
    }],
};
pub const AS_THE_HOOK_IS_CALLED: Seam = Seam {
    works: Signature {
        name: HOOK,
        ..SEAM.works
    },
    ..SEAM
};

const SET: u32 = 1;
const NOTHING: u32 = 2;
const FLOAT: u32 = 3;
const UNSIGNED: u32 = 4;
const FLOATS: u32 = 5;
const INTO_FLOATS: u32 = 6;
const WORKS_AS: u32 = 7;
const WORD_AS: u32 = 8;
const HALF: u32 = 9;
const WORKS: u32 = 10;
const GIVEN: u32 = 11;
const INTO: u32 = 12;
const WORD: u32 = 14;
const CHOSEN: u32 = 16;
const ASKED: u32 = 17;
const AS_A_FLOAT: u32 = 18;
const FOUND: u32 = 20;
const FREE: u32 = 100;
const IN_A_FUNCTION: u32 = 7;
const SQUARE_ROOT: u32 = 31;
const COUNTS_A_TURN: [u32; 8] = [
    op::BRANCH,
    op::LABEL,
    op::LOAD,
    op::UNSIGNED_LESS,
    op::SELECTION_MERGE,
    op::BRANCH_IF,
    op::LABEL,
    op::STORE,
];

impl Code {
    fn loops(&self) -> impl Iterator<Item = &[Step]> {
        self.functions.iter().flat_map(|function| {
            function
                .steps
                .iter()
                .enumerate()
                .filter(|(_, step)| step.op == op::LOOP_MERGE)
                .map(|(at, _)| &function.steps[at + 1..])
        })
    }

    pub fn counts_every_loop(&self) -> bool {
        self.loops().all(is_counted)
    }

    pub fn says_whether_it_counts(&self) -> bool {
        self.is_counted == self.loops().any(is_counted)
    }
}

fn is_counted(loop_goes_on: &[Step]) -> bool {
    loop_goes_on
        .iter()
        .map(|step| step.op)
        .take(COUNTS_A_TURN.len())
        .eq(COUNTS_A_TURN)
}

type Said = Vec<(u32, Vec<u32>)>;

pub struct Module {
    named: Vec<(u32, &'static str)>,
    declared: Said,
    works: Said,
    others: Said,
    is_chosen_by_a_number: bool,
}

fn text(says: &str) -> Vec<u32> {
    let mut bytes = says.as_bytes().to_vec();

    bytes.resize(bytes.len() / 4 * 4 + 4, 0);

    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| u32::from_le_bytes(*word))
        .collect()
}

impl Module {
    pub fn of_a_material() -> Self {
        let one_label = FREE + 50;

        Self {
            named: vec![(WORKS, "works"), (WORD, "word")],
            declared: vec![
                (op::TYPE_VOID, vec![NOTHING]),
                (op::TYPE_FLOAT, vec![FLOAT, 32]),
                (op::TYPE_INT, vec![UNSIGNED, 32, 0]),
                (op::TYPE_VECTOR, vec![FLOATS, FLOAT, 3]),
                (op::TYPE_POINTER, vec![INTO_FLOATS, IN_A_FUNCTION, FLOATS]),
                (
                    op::TYPE_FUNCTION,
                    vec![WORKS_AS, NOTHING, UNSIGNED, INTO_FLOATS],
                ),
                (op::TYPE_FUNCTION, vec![WORD_AS, UNSIGNED, UNSIGNED]),
                (op::CONSTANT, vec![FLOAT, HALF, 0.5_f32.to_bits()]),
            ],
            works: vec![
                (op::CALL, vec![UNSIGNED, ASKED, WORD, GIVEN]),
                (op::UNSIGNED_TO_FLOAT, vec![FLOAT, AS_A_FLOAT, ASKED]),
                (
                    op::EXTENDED,
                    vec![FLOAT, FREE, SET, SQUARE_ROOT, AS_A_FLOAT],
                ),
                (op::CONSTRUCT, vec![FLOATS, FOUND, FREE, HALF, AS_A_FLOAT]),
                (op::STORE, vec![INTO, FOUND]),
                (op::RETURN, vec![]),
            ],
            others: vec![
                (op::FUNCTION, vec![UNSIGNED, WORD, 0, WORD_AS]),
                (op::PARAMETER, vec![UNSIGNED, 15]),
                (op::LABEL, vec![one_label]),
                (op::RETURN_VALUE, vec![15]),
                (op::FUNCTION_END, vec![]),
            ],
            is_chosen_by_a_number: false,
        }
    }

    pub fn choosing_among_several() -> Self {
        let mut module = Self::of_the_engine();

        for (op, operands) in &mut module.declared {
            if *op == op::TYPE_FUNCTION && operands[0] == WORKS_AS {
                operands.insert(2, UNSIGNED);
            }
        }

        module.is_chosen_by_a_number = true;

        module
    }

    pub fn of_the_engine() -> Self {
        let mut module = Self::of_a_material();

        module.named[0].1 = HOOK;
        module.works = vec![(op::RETURN, vec![])];

        module
    }

    fn declaring(mut self, step: (u32, Vec<u32>)) -> Self {
        self.declared.push(step);
        self
    }

    fn doing(mut self, steps: impl IntoIterator<Item = (u32, Vec<u32>)>) -> Self {
        self.works.splice(0..0, steps);
        self
    }

    fn doing_only(mut self, steps: impl IntoIterator<Item = (u32, Vec<u32>)>) -> Self {
        self.works = steps.into_iter().collect();
        self
    }

    fn beside(mut self, steps: impl IntoIterator<Item = (u32, Vec<u32>)>) -> Self {
        self.others.extend(steps);
        self
    }

    pub fn written(&self) -> Vec<u32> {
        let mut words = HEADER.to_vec();

        put(
            &mut words,
            op::EXTENDED_SET,
            &[&[SET], text(EXTENDED_SET).as_slice()].concat(),
        );

        for (id, name) in &self.named {
            put(
                &mut words,
                op::NAME,
                &[&[*id], text(name).as_slice()].concat(),
            );
        }

        let opened = [(op::FUNCTION, vec![NOTHING, WORKS, 0, WORKS_AS])];
        let chosen = self
            .is_chosen_by_a_number
            .then(|| (op::PARAMETER, vec![UNSIGNED, CHOSEN]));
        let given = [
            (op::PARAMETER, vec![UNSIGNED, GIVEN]),
            (op::PARAMETER, vec![INTO_FLOATS, INTO]),
            (op::LABEL, vec![13]),
        ];
        let closed = [(op::FUNCTION_END, vec![])];

        for (op, operands) in self
            .declared
            .iter()
            .chain(&opened)
            .chain(&chosen)
            .chain(&given)
            .chain(&self.works)
            .chain(&closed)
            .chain(&self.others)
        {
            put(&mut words, *op, operands);
        }

        words
    }

    fn read(&self) -> Result<Code> {
        Code::read(&self.written(), &SEAM)
    }
}

fn a_function(id: u32, steps: Said) -> Said {
    let label = id + 1;

    [
        (op::FUNCTION, vec![NOTHING, id, 0, FREE]),
        (op::LABEL, vec![label]),
    ]
    .into_iter()
    .chain(steps)
    .chain([(op::RETURN, vec![]), (op::FUNCTION_END, vec![])])
    .collect()
}

fn calls(id: u32, by: u32) -> (u32, Vec<u32>) {
    (op::CALL, vec![NOTHING, by, id])
}

#[test]
fn code_that_reckons_asks_and_gives_back_is_taken_and_joined_where_the_hook_was() {
    let code = Module::of_a_material().read().expect("code to take");
    let engine = Module::of_the_engine().written();

    let joined = joined(&engine, HOOK, &SEAM, &code).expect("code that joins");
    let whole = Code::read(&joined, &AS_THE_HOOK_IS_CALLED).expect("a whole again");

    assert!(whole.words() > code.words());
    assert_eq!(whole.functions.len(), 2);
}

#[test]
fn what_is_joined_twice_over_declares_nothing_twice() {
    let code = Module::of_a_material().read().expect("code to take");
    let engine = Module::of_the_engine().written();

    let once = joined(&engine, HOOK, &SEAM, &code).expect("code that joins");
    let kinds = |words: &[u32]| {
        super::words::all_of(words)
            .expect("SPIR-V")
            .iter()
            .filter(|one| (op::TYPE_VOID..=op::LAST_OF_THE_TYPES).contains(&one.op))
            .count()
    };

    assert_eq!(kinds(&once), kinds(&engine));
}

#[test]
fn what_code_asks_for_is_known_of_it_where_it_is_called_and_not_where_it_is_only_there() {
    let asks = |code: Result<Code>| code.expect("code to take").asks_for(&SEAM, "word");

    assert!(asks(Module::of_a_material().read()));
    assert!(!asks(
        Module::of_a_material()
            .doing_only([(op::RETURN, vec![])])
            .read()
    ));
}

#[test]
fn code_is_joined_only_where_the_engine_asks_for_it_as_it_was_written() {
    let code = Module::of_a_material().read().expect("code to take");
    let mut nameless = Module::of_the_engine();
    let mut engine = Module::of_the_engine();

    nameless.named.clear();
    engine.named.remove(1);

    assert_eq!(
        joined(&nameless.written(), HOOK, &SEAM, &code),
        Err(Refused::NoSuchFunction { name: HOOK })
    );
    assert_eq!(
        joined(&engine.written(), HOOK, &SEAM, &code),
        Err(Refused::NoSuchFunction { name: "word" })
    );
}

#[test]
fn what_is_no_spirv_or_too_much_of_it_is_refused() {
    let whole = Module::of_a_material().written();
    let too_long = MOST_WORDS + 1;

    for short in [&whole[..0], &whole[..4], &whole[..whole.len() - 1]] {
        assert_eq!(Code::read(short, &SEAM), Err(Refused::NotSpirv));
    }

    assert_eq!(
        Code::read(&vec![0; too_long], &SEAM),
        Err(Refused::TooLong {
            words: too_long,
            most: MOST_WORDS
        })
    );
}

#[test]
fn a_function_gone_or_taking_something_else_is_named() {
    let mut nameless = Module::of_a_material();
    let mut otherwise = Module::of_a_material();

    nameless.named.remove(0);
    otherwise.named[0].0 = WORD;
    otherwise.named[1].0 = WORKS;

    assert_eq!(
        nameless.read(),
        Err(Refused::NoSuchFunction { name: "works" })
    );
    assert_eq!(
        otherwise.read(),
        Err(Refused::TakesSomethingElse { name: "works" })
    );
}

#[test]
fn nothing_is_reached_for_but_what_is_handed_over() {
    const IN_A_BUFFER: u32 = 12;
    const PRIVATE: u32 = 6;

    let reaching = |storage: u32| {
        Module::of_a_material()
            .declaring((op::TYPE_POINTER, vec![FREE + 1, storage, FLOAT]))
            .declaring((op::VARIABLE, vec![FREE + 1, FREE + 2, storage]))
            .doing([(op::LOAD, vec![FLOAT, FREE + 3, FREE + 2])])
            .read()
    };
    let over_the_screen = Module::of_a_material()
        .doing([(op::DERIVATIVE, vec![FLOAT, FREE + 1, HALF])])
        .read();

    for (found, what) in [
        (reaching(IN_A_BUFFER), Reaches::Resource),
        (reaching(PRIVATE), Reaches::Kept),
        (over_the_screen, Reaches::Screen),
    ] {
        assert_eq!(found, Err(Refused::ReachesFor { what }));
    }
}

#[test]
fn what_only_lies_beside_the_code_and_is_never_reached_is_no_matter() {
    let beside = Module::of_a_material()
        .declaring((op::TYPE_POINTER, vec![FREE + 1, 12, FLOAT]))
        .declaring((op::VARIABLE, vec![FREE + 1, FREE + 2, 12]));

    assert_eq!(beside.read(), Module::of_a_material().read());
}

#[test]
fn an_instruction_no_material_needs_is_refused_by_its_number() {
    const KILL: u32 = 252;
    const TRACE: u32 = 4445;
    const CONTROL_BARRIER: u32 = 224;

    for op in [KILL, TRACE, CONTROL_BARRIER] {
        let found = Module::of_a_material().doing([(op, vec![NOTHING, FREE + 1])]);

        assert_eq!(found.read(), Err(Refused::NotAllowed { op }));
    }
}

#[test]
fn numbers_of_other_widths_are_refused() {
    let found = Module::of_a_material()
        .declaring((op::TYPE_FLOAT, vec![FREE + 1, 64]))
        .declaring((op::TYPE_FUNCTION, vec![FREE + 2, FREE + 1]))
        .doing([(op::UNDEFINED, vec![FREE + 1, FREE + 3])]);

    assert_eq!(found.read(), Err(Refused::NumbersOf { bits: 64 }));
}

#[test]
fn what_does_not_fit_is_refused_where_it_does_not() {
    for (op, operands) in [
        (op::FLOAT_ADD, vec![FLOAT, FREE + 1, HALF, GIVEN]),
        (op::FLOAT_ADD, vec![FLOATS, FREE + 1, HALF, HALF]),
        (op::LOAD, vec![FLOAT, FREE + 1, INTO]),
        (op::STORE, vec![INTO, HALF]),
        (op::CALL, vec![UNSIGNED, FREE + 1, WORD, HALF]),
        (op::EXTENDED, vec![FLOAT, FREE + 1, SET, 9999, HALF]),
        (op::COPY, vec![FLOAT, FREE + 1, FREE + 90]),
    ] {
        let found = Module::of_a_material().doing([(op, operands)]);

        assert_eq!(found.read(), Err(Refused::MakesNoSense { op }), "{op}");
    }
}

#[test]
fn what_is_used_before_it_is_worked_out_is_refused() {
    let found = Module::of_a_material().doing([
        (op::FLOAT_ADD, vec![FLOAT, FREE + 1, FREE + 2, HALF]),
        (op::FLOAT_ADD, vec![FLOAT, FREE + 2, HALF, HALF]),
    ]);

    assert!(found.read().is_err());
}

#[test]
fn a_number_given_to_two_things_is_refused_be_it_that_of_the_set_of_functions() {
    for twice in [SET, HALF, WORD] {
        let found =
            Module::of_a_material().doing([(op::FLOAT_ADD, vec![FLOAT, twice, HALF, HALF])]);

        assert_eq!(found.read(), Err(Refused::NotSpirv), "{twice}");
    }
}

#[test]
fn a_function_that_calls_itself_is_refused_and_one_called_a_thousand_times_over_too() {
    let nothing = (op::TYPE_FUNCTION, vec![FREE, NOTHING]);
    let itself = Module::of_a_material()
        .declaring(nothing.clone())
        .doing([calls(FREE + 1, FREE + 9)])
        .beside(a_function(FREE + 1, vec![calls(FREE + 1, FREE + 8)]));

    let twice_over = (0..24).fold(
        Module::of_a_material()
            .declaring(nothing)
            .doing([calls(1000, FREE + 9)])
            .beside(a_function(1000 + 24 * 10, Vec::new())),
        |module, step| {
            let id = 1000 + step * 10;
            let next = id + 10;

            module.beside(a_function(
                id,
                vec![calls(next, id + 2), calls(next, id + 3)],
            ))
        },
    );

    assert_eq!(itself.read(), Err(Refused::CallsItself));
    assert!(matches!(
        twice_over.read(),
        Err(Refused::TooMuchWrittenOut { .. })
    ));
}

#[test]
fn variables_that_would_fill_what_a_thread_is_given_are_refused() {
    let [length, array, into, first] = [FREE + 1, FREE + 2, FREE + 3, 1000];

    let holding = (0..40).fold(
        Module::of_a_material()
            .declaring((op::CONSTANT, vec![UNSIGNED, length, 4000]))
            .declaring((op::TYPE_ARRAY, vec![array, FLOAT, length]))
            .declaring((op::TYPE_POINTER, vec![into, IN_A_FUNCTION, array])),
        |module, one| module.doing([(op::VARIABLE, vec![into, first + one, IN_A_FUNCTION])]),
    );

    assert!(matches!(holding.read(), Err(Refused::HoldsTooMuch { .. })));
}

#[test]
fn branches_that_lead_nowhere_are_refused() {
    let nowhere = Module::of_a_material().doing_only([(op::BRANCH, vec![FREE + 1])]);
    let falling = Module::of_a_material().doing_only([(op::STORE, vec![INTO, INTO])]);
    let into_a_block_twice = Module::of_a_material().doing_only([
        (op::BRANCH, vec![FREE + 1]),
        (op::LABEL, vec![FREE + 1]),
        (op::BRANCH, vec![FREE + 1]),
    ]);

    for module in [nowhere, falling, into_a_block_twice] {
        assert!(module.read().is_err());
    }
}

pub fn going_round() -> Module {
    const FLAG: u32 = FREE + 30;
    const ROUND: u32 = FREE + 31;
    const WITHIN: u32 = FREE + 32;
    const AGAIN: u32 = FREE + 33;
    const OUT: u32 = FREE + 34;
    const TURN: u32 = FREE + 35;
    const NEXT: u32 = FREE + 36;
    const IS_DONE: u32 = FREE + 37;

    Module::of_a_material()
        .declaring((op::TYPE_BOOL, vec![FLAG]))
        .doing([
            (op::BRANCH, vec![ROUND]),
            (op::LABEL, vec![ROUND]),
            (op::PHI, vec![UNSIGNED, TURN, GIVEN, 13, NEXT, AGAIN]),
            (op::INT_EQUAL, vec![FLAG, IS_DONE, TURN, GIVEN]),
            (op::LOOP_MERGE, vec![OUT, AGAIN, 0]),
            (op::BRANCH_IF, vec![IS_DONE, OUT, WITHIN]),
            (op::LABEL, vec![WITHIN]),
            (op::BRANCH, vec![AGAIN]),
            (op::LABEL, vec![AGAIN]),
            (op::INT_ADD, vec![UNSIGNED, NEXT, TURN, GIVEN]),
            (op::BRANCH, vec![ROUND]),
            (op::LABEL, vec![OUT]),
        ])
}
