use std::fmt::Write as _;

use crate::{
    coded::Tabled,
    developing, grade,
    matrix::Matrix,
    primaries::Primaries,
    transfer::{self, Transfer},
};

const CURVES: [(&str, Transfer); 4] = [
    ("TRANSFER_LINEAR", Transfer::Linear),
    ("TRANSFER_SRGB", Transfer::Srgb),
    ("TRANSFER_GAMMA_22", Transfer::Gamma22),
    ("TRANSFER_PQ", Transfer::Pq),
];
const SPACES_BROUGHT_IN: [(&str, Primaries, Primaries); 3] = [
    ("WORKING_FROM_BT709", Primaries::BT709, Primaries::WORKING),
    (
        "WORKING_FROM_DISPLAY_P3",
        Primaries::DISPLAY_P3,
        Primaries::WORKING,
    ),
    ("BT709_FROM_WORKING", Primaries::WORKING, Primaries::BT709),
];

fn single(value: f64) -> String {
    format!("{:?}", value as f32)
}

fn write_scalar(out: &mut String, name: &str, value: f64) {
    writeln!(out, "public static const float {name} = {};", single(value)).ok();
}

fn write_matrix(out: &mut String, name: &str, matrix: Matrix) {
    let rows: Vec<String> = matrix
        .rows
        .iter()
        .map(|row| {
            format!(
                "    {}, {}, {}",
                single(row[0]),
                single(row[1]),
                single(row[2])
            )
        })
        .collect();

    writeln!(
        out,
        "public static const float3x3 {name} = float3x3(\n{}\n);",
        rows.join(",\n")
    )
    .ok();
}

pub fn constants(module: &str) -> String {
    let mut out = format!("module {module};\n\n");

    for (name, value) in transfer::CONSTANTS
        .into_iter()
        .chain(developing::CONSTANTS)
        .chain(grade::CONSTANTS)
    {
        write_scalar(&mut out, name, value);
    }

    write_scalar(&mut out, "CURVE_READ_FROM", f64::from(Tabled::READ_FROM));
    write_scalar(&mut out, "CURVE_READ_UP_TO", f64::from(Tabled::READ_UP_TO));
    writeln!(out).ok();

    for (name, count) in [
        ("STEPS_OF_A_CURVE", Tabled::STEPS),
        ("ACROSS_A_CURVE", Tabled::ACROSS),
    ] {
        writeln!(out, "public static const uint {name} = {count};").ok();
    }

    writeln!(out).ok();

    for (name, curve) in CURVES {
        writeln!(
            out,
            "public static const uint {name} = {};",
            curve.in_a_shader()
        )
        .ok();
    }

    writeln!(out).ok();

    for (name, from, to) in SPACES_BROUGHT_IN {
        if let Some(matrix) = from.to(to) {
            write_matrix(&mut out, name, matrix);
        }
    }

    if let Some([red, green, blue]) = Primaries::WORKING.luminance_weights() {
        writeln!(
            out,
            "public static const float3 WORKING_LUMINANCE = float3({}, {}, {});",
            single(red),
            single(green),
            single(blue)
        )
        .ok();
    }

    out
}

#[cfg(test)]
mod tests {
    use super::constants;
    use crate::{coded::Tabled, primaries::Primaries, transfer::Transfer};

    fn value_of(module: &str, name: &str) -> f32 {
        let said = module
            .lines()
            .find_map(|line| line.strip_prefix(&format!("public static const float {name} = ")))
            .unwrap_or_else(|| panic!("{name} is not in the module"));

        said.trim_end_matches(';').parse().expect("a number")
    }

    #[test]
    fn the_module_is_named_as_asked_and_says_nothing_twice() {
        let module = constants("colour");
        let names: Vec<&str> = module
            .lines()
            .filter_map(|line| line.strip_prefix("public static const "))
            .filter_map(|said| said.split_whitespace().nth(1))
            .collect();
        let mut once = names.clone();

        once.sort_unstable();
        once.dedup();

        assert!(module.starts_with("module colour;\n"));
        assert_eq!(names.len(), once.len(), "{names:?}");
        assert!(names.len() >= 17, "{names:?}");
    }

    #[test]
    fn a_shader_is_given_the_constants_the_curves_are_computed_with() {
        let module = constants("colour");
        let through_pq = |linear: f64| {
            let powered = linear.powf(f64::from(value_of(&module, "PQ_M1")));
            let above = f64::from(value_of(&module, "PQ_C1"))
                + f64::from(value_of(&module, "PQ_C2")) * powered;
            let below = 1.0 + f64::from(value_of(&module, "PQ_C3")) * powered;

            (above / below).powf(f64::from(value_of(&module, "PQ_M2")))
        };

        for linear in [0.0001, 0.01, 0.0203, 0.1, 1.0] {
            assert!(
                (through_pq(linear) - Transfer::Pq.encoded(linear)).abs() < 1e-6,
                "{linear}"
            );
        }

        assert!((value_of(&module, "PQ_PEAK_NITS") - 10_000.0).abs() < f32::EPSILON);
        assert!((value_of(&module, "SRGB_SLOPE") - 12.92).abs() < f32::EPSILON);
        assert!((value_of(&module, "GAMMA_22") - 2.2).abs() < f32::EPSILON);
    }

    #[test]
    fn a_shader_reads_the_table_of_a_curve_as_it_was_written() {
        let module = constants("colour");

        assert_eq!(value_of(&module, "CURVE_READ_FROM"), Tabled::READ_FROM);
        assert_eq!(value_of(&module, "CURVE_READ_UP_TO"), Tabled::READ_UP_TO);
        assert!(module.contains("uint STEPS_OF_A_CURVE = 16384;"));
        assert!(module.contains("uint ACROSS_A_CURVE = 128;"));
    }

    #[test]
    fn each_curve_is_numbered_as_rust_numbers_it() {
        let module = constants("colour");

        for (name, curve) in super::CURVES {
            let line = format!("public static const uint {name} = {};", curve.in_a_shader());

            assert!(module.contains(&line), "{line}");
        }
    }

    #[test]
    fn the_matrices_are_the_ones_derived_and_written_a_row_at_a_time() {
        let module = constants("colour");
        let derived = Primaries::BT709.to(Primaries::WORKING).expect("a matrix");
        let written = format!(
            "public static const float3x3 WORKING_FROM_BT709 = float3x3(\n    {:?}, {:?}, {:?},\n",
            derived.rows[0][0] as f32, derived.rows[0][1] as f32, derived.rows[0][2] as f32
        );

        assert!(module.contains(&written), "{module}");
        assert!(module.contains("WORKING_FROM_DISPLAY_P3"));
        assert!(module.contains("public static const float3 WORKING_LUMINANCE = float3(0.2627"));
    }

    #[test]
    fn the_module_carries_no_comment() {
        let module = constants("colour");

        assert!(!module.contains("//"));
        assert!(!module.contains("/*"));
    }
}
