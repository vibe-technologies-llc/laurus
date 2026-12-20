use std::fmt::Write as _;

use crate::{
    names::{shouting, snake},
    program::{Binding, Count, Field, Kind, Program, Scalar, Shape, Struct, Structs},
};

const WORDS_A_LINE: usize = 8;

fn rust_type(shape: &Shape) -> String {
    match shape {
        Shape::Scalar(of) => of.in_rust().to_owned(),
        Shape::Vector { of, count } => format!("[{}; {count}]", of.in_rust()),
        Shape::Matrix { of, rows, columns } => format!("[[{}; {rows}]; {columns}]", of.in_rust()),
        Shape::Array { of, count } => format!("[{}; {count}]", rust_type(of)),
        Shape::Struct(name) => name.clone(),
    }
}

fn zero(shape: &Shape) -> String {
    match shape {
        Shape::Scalar(Scalar::F32 | Scalar::F64) => "0.0".to_owned(),
        Shape::Scalar(_) => "0".to_owned(),
        Shape::Vector { of, count } => format!("[{}; {count}]", zero(&Shape::Scalar(*of))),

        Shape::Matrix { of, rows, columns } => {
            format!("[[{}; {rows}]; {columns}]", zero(&Shape::Scalar(*of)))
        }

        Shape::Array { of, count } => format!("[{}; {count}]", zero(of)),
        Shape::Struct(name) => format!("{name}::ZEROED"),
    }
}

const LAID_OUT: [Scalar; 10] = [
    Scalar::I8,
    Scalar::U8,
    Scalar::I16,
    Scalar::U16,
    Scalar::I32,
    Scalar::U32,
    Scalar::I64,
    Scalar::U64,
    Scalar::F32,
    Scalar::F64,
];

fn bytes_of(shape: &Shape, structs: &Structs) -> u32 {
    match shape {
        Shape::Scalar(of) => of.bytes(),
        Shape::Vector { of, count } => of.bytes() * count,
        Shape::Matrix { of, rows, columns } => of.bytes() * rows * columns,
        Shape::Array { of, count } => bytes_of(of, structs) * count,
        Shape::Struct(name) => structs.get(name).map_or(0, |laid| laid.bytes),
    }
}

fn write_laying_out(out: &mut String) {
    writeln!(out, "trait Laid {{").ok();
    writeln!(out, "    fn lay(&self, into: &mut [u8]);").ok();
    writeln!(out, "}}\n").ok();

    for scalar in LAID_OUT {
        let scalar = scalar.in_rust();

        writeln!(out, "impl Laid for {scalar} {{").ok();
        writeln!(out, "    fn lay(&self, into: &mut [u8]) {{").ok();
        writeln!(out, "        into.copy_from_slice(&self.to_ne_bytes());").ok();
        writeln!(out, "    }}").ok();
        writeln!(out, "}}\n").ok();
    }

    writeln!(out, "impl<T: Laid, const N: usize> Laid for [T; N] {{").ok();
    writeln!(out, "    fn lay(&self, into: &mut [u8]) {{").ok();
    writeln!(
        out,
        "        let each = into.len().checked_div(N).unwrap_or(0).max(1);\n"
    )
    .ok();
    writeln!(
        out,
        "        for (part, into) in self.iter().zip(into.chunks_exact_mut(each)) {{"
    )
    .ok();
    writeln!(out, "            part.lay(into);").ok();
    writeln!(out, "        }}").ok();
    writeln!(out, "    }}").ok();
    writeln!(out, "}}\n").ok();
}

fn padding(offset: u32) -> String {
    format!("padding_at_{offset}")
}

fn write_struct(out: &mut String, laid: &Struct, structs: &Structs) {
    let name = &laid.name;

    writeln!(out, "#[repr(C)]").ok();
    writeln!(out, "#[derive(Clone, Copy, Debug, PartialEq)]").ok();
    writeln!(out, "pub struct {name} {{").ok();

    for field in &laid.fields {
        match field {
            Field::Named { name, shape, .. } => {
                writeln!(out, "    pub {}: {},", snake(name), rust_type(shape))
            }

            Field::Padding { offset, bytes } => {
                writeln!(out, "    pub {}: [u8; {bytes}],", padding(*offset))
            }
        }
        .ok();
    }

    writeln!(out, "}}\n").ok();
    writeln!(out, "impl {name} {{").ok();
    writeln!(out, "    pub const ZEROED: Self = Self {{").ok();

    for field in &laid.fields {
        match field {
            Field::Named { name, shape, .. } => {
                writeln!(out, "        {}: {},", snake(name), zero(shape))
            }

            Field::Padding { offset, bytes } => {
                writeln!(out, "        {}: [0; {bytes}],", padding(*offset))
            }
        }
        .ok();
    }

    writeln!(out, "    }};\n").ok();
    writeln!(out, "    pub fn bytes(&self) -> [u8; {}] {{", laid.bytes).ok();
    writeln!(out, "        let mut bytes = [0; {}];\n", laid.bytes).ok();
    writeln!(out, "        self.lay(&mut bytes);").ok();
    writeln!(out, "        bytes").ok();
    writeln!(out, "    }}").ok();
    writeln!(out, "}}\n").ok();
    writeln!(out, "impl Laid for {name} {{").ok();
    writeln!(out, "    fn lay(&self, into: &mut [u8]) {{").ok();

    for field in &laid.fields {
        let (field, offset, bytes) = match field {
            Field::Named {
                name,
                shape,
                offset,
            } => (snake(name), *offset, bytes_of(shape, structs)),
            Field::Padding { offset, bytes } => (padding(*offset), *offset, *bytes),
        };

        writeln!(
            out,
            "        self.{field}.lay(&mut into[{offset}..{}]);",
            offset + bytes
        )
        .ok();
    }

    writeln!(out, "    }}").ok();
    writeln!(out, "}}\n").ok();
    writeln!(out, "const _: () = {{").ok();
    writeln!(
        out,
        "    assert!(core::mem::size_of::<{name}>() == {});",
        laid.bytes
    )
    .ok();
    writeln!(
        out,
        "    assert!(core::mem::align_of::<{name}>() == {});",
        laid.alignment
    )
    .ok();

    for field in &laid.fields {
        let (field, offset) = match field {
            Field::Named { name, offset, .. } => (snake(name), offset),
            Field::Padding { offset, .. } => (padding(*offset), offset),
        };

        writeln!(
            out,
            "    assert!(core::mem::offset_of!({name}, {field}) == {offset});"
        )
        .ok();
    }

    writeln!(out, "}};\n").ok();
}

fn kind(kind: Kind, vocabulary: &str) -> String {
    match kind {
        Kind::StorageBuffer { written } => {
            format!("{vocabulary}::Kind::StorageBuffer {{ written: {written} }}")
        }

        plain => format!("{vocabulary}::Kind::{plain:?}"),
    }
}

fn count(count: Count, vocabulary: &str) -> String {
    format!("{vocabulary}::Count::{count:?}")
}

fn write_binding(out: &mut String, bound: &Binding, vocabulary: &str) {
    writeln!(
        out,
        "        pub const {}: {vocabulary}::Binding = {vocabulary}::Binding {{ set: {}, binding: {}, kind: {}, count: {} }};",
        shouting(&bound.name),
        bound.set,
        bound.binding,
        kind(bound.kind, vocabulary),
        count(bound.count, vocabulary)
    )
    .ok();
}

fn named(program: &Program, wanted: impl Fn(&Binding) -> bool) -> Vec<String> {
    program
        .bindings
        .iter()
        .filter(|bound| wanted(bound))
        .map(|bound| format!("bound::{}", shouting(&bound.name)))
        .collect()
}

fn write_program(out: &mut String, program: &Program, vocabulary: &str) {
    writeln!(out, "pub mod {} {{", program.name).ok();
    writeln!(
        out,
        "    pub static SPIRV: [u32; {}] = [",
        program.spirv.len()
    )
    .ok();

    for line in program.spirv.chunks(WORDS_A_LINE) {
        let words: Vec<String> = line.iter().map(|word| format!("{word:#010x}")).collect();

        writeln!(out, "        {},", words.join(", ")).ok();
    }

    writeln!(out, "    ];\n").ok();

    for entry in &program.entries {
        writeln!(
            out,
            "    pub const {}: {vocabulary}::Entry = {vocabulary}::Entry {{ name: c{:?}, stage: {vocabulary}::Stage::{:?} }};",
            shouting(&entry.name),
            entry.name,
            entry.stage
        )
        .ok();
    }

    if !program.bindings.is_empty() {
        writeln!(out, "\n    pub mod bound {{").ok();

        for bound in &program.bindings {
            write_binding(out, bound, vocabulary);
        }

        writeln!(out, "    }}").ok();
    }

    let bindings = named(program, |_| true);
    let used = named(program, |bound| bound.used);

    writeln!(
        out,
        "\n    pub const BINDINGS: [{vocabulary}::Binding; {}] = [{}];\n",
        bindings.len(),
        bindings.join(", ")
    )
    .ok();

    writeln!(
        out,
        "    pub const USED: [{vocabulary}::Binding; {}] = [{}];\n",
        used.len(),
        used.join(", ")
    )
    .ok();

    let names: Vec<String> = program
        .bindings
        .iter()
        .map(|bound| format!("{:?}", snake(&bound.name)))
        .collect();

    writeln!(
        out,
        "    pub const NAMES: [&str; {}] = [{}];\n",
        names.len(),
        names.join(", ")
    )
    .ok();

    let entries: Vec<String> = program
        .entries
        .iter()
        .map(|entry| shouting(&entry.name))
        .collect();

    writeln!(
        out,
        "    pub const PUSH_CONSTANT_BYTES: u32 = {};\n",
        program.push_constant_bytes
    )
    .ok();
    writeln!(
        out,
        "    pub static PROGRAM: {vocabulary}::Program = {vocabulary}::Program {{"
    )
    .ok();
    writeln!(out, "        name: {:?},", program.name).ok();
    writeln!(out, "        spirv: &SPIRV,").ok();
    writeln!(out, "        entries: &[{}],", entries.join(", ")).ok();
    writeln!(out, "        bindings: &BINDINGS,").ok();
    writeln!(out, "        names: &NAMES,").ok();
    writeln!(out, "        used: &USED,").ok();
    writeln!(out, "        push_constant_bytes: PUSH_CONSTANT_BYTES,").ok();
    writeln!(out, "    }};").ok();
    writeln!(out, "}}\n").ok();
}

fn digest_of(programs: &[Program]) -> [u8; 32] {
    let mut digest = blake3::Hasher::new();

    for word in programs.iter().flat_map(|program| &program.spirv) {
        digest.update(&word.to_le_bytes());
    }

    *digest.finalize().as_bytes()
}

pub fn written(programs: &[Program], structs: &Structs, vocabulary: &str) -> String {
    let mut out = String::new();

    if !structs.is_empty() {
        write_laying_out(&mut out);
    }

    for laid in structs.values() {
        write_struct(&mut out, laid, structs);
    }

    for program in programs {
        write_program(&mut out, program, vocabulary);
    }

    writeln!(
        out,
        "pub const DIGEST: [u8; 32] = {:?};",
        digest_of(programs)
    )
    .ok();

    out
}
