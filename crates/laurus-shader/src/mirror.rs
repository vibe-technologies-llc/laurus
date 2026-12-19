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

fn padding(offset: u32) -> String {
    format!("padding_at_{offset}")
}

fn write_struct(out: &mut String, laid: &Struct) {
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

    writeln!(out, "    }};").ok();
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
        "        {vocabulary}::Binding {{ set: {}, binding: {}, kind: {}, count: {} }},",
        bound.set,
        bound.binding,
        kind(bound.kind, vocabulary),
        count(bound.count, vocabulary)
    )
    .ok();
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

    writeln!(
        out,
        "\n    pub const BINDINGS: [{vocabulary}::Binding; {}] = [",
        program.bindings.len()
    )
    .ok();

    for bound in &program.bindings {
        write_binding(out, bound, vocabulary);
    }

    let entries: Vec<String> = program
        .entries
        .iter()
        .map(|entry| shouting(&entry.name))
        .collect();

    writeln!(out, "    ];\n").ok();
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
    writeln!(out, "        spirv: &SPIRV,").ok();
    writeln!(out, "        entries: &[{}],", entries.join(", ")).ok();
    writeln!(out, "        bindings: &BINDINGS,").ok();
    writeln!(out, "        push_constant_bytes: PUSH_CONSTANT_BYTES,").ok();
    writeln!(out, "    }};").ok();
    writeln!(out, "}}\n").ok();
}

pub fn written(programs: &[Program], structs: &Structs, vocabulary: &str) -> String {
    let mut out = String::new();

    for laid in structs.values() {
        write_struct(&mut out, laid);
    }

    for program in programs {
        write_program(&mut out, program, vocabulary);
    }

    out
}
