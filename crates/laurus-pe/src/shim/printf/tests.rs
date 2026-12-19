use super::*;

fn render(text: &str, arguments: &[u64]) -> String {
    let output = format(
        text.as_bytes(),
        &mut Arguments::new(arguments.as_ptr()),
        false,
    );

    String::from_utf8(output).expect("the formatter writes UTF-8 for UTF-8 input")
}

#[test]
fn an_int_is_read_as_thirty_two_bits_whatever_the_slot_holds() {
    assert_eq!(render("%d", &[0xffff_ffff]), "-1");
    assert_eq!(render("%u", &[0x1_0000_0002]), "2");
}

#[test]
fn a_sixty_four_bit_length_reads_the_whole_slot() {
    assert_eq!(
        render("%llu %I64d %zx", &[1 << 40, u64::MAX, 255]),
        "1099511627776 -1 ff"
    );
}

#[test]
fn width_precision_and_flags_pad_the_way_the_c_library_does() {
    assert_eq!(render("[%5d]", &[42]), "[   42]");
    assert_eq!(render("[%-5d]", &[42]), "[42   ]");
    assert_eq!(render("[%05d]", &[42]), "[00042]");
    assert_eq!(render("[%+d]", &[42]), "[+42]");
    assert_eq!(render("[%.3d]", &[7]), "[007]");
    assert_eq!(render("[%*d]", &[4, 9]), "[   9]");
    assert_eq!(render("[%#x]", &[255]), "[0xff]");
}

#[test]
fn floats_follow_fixed_exponent_and_shortest_forms() {
    let value = 1234.5678f64.to_bits();

    assert_eq!(render("%f", &[value]), "1234.567800");
    assert_eq!(render("%.2f", &[value]), "1234.57");
    assert_eq!(render("%e", &[value]), "1.234568e+03");
    assert_eq!(render("%g", &[value]), "1234.57");
    assert_eq!(render("%g", &[0.0001f64.to_bits()]), "0.0001");
    assert_eq!(render("%g", &[1e-5f64.to_bits()]), "1e-05");
    assert_eq!(render("%.1f", &[(-0.25f64).to_bits()]), "-0.2");
}

#[test]
fn a_string_argument_is_read_through_its_pointer_and_a_null_one_says_so() {
    let text = c"fsr";

    assert_eq!(render("<%s>", &[text.as_ptr() as u64]), "<fsr>");
    assert_eq!(render("<%.2s>", &[text.as_ptr() as u64]), "<fs>");
    assert_eq!(render("<%s>", &[0]), "<(null)>");
}

#[test]
fn a_wide_specifier_reads_utf16_inside_a_narrow_format() {
    let text: Vec<u16> = "ffx\0".encode_utf16().collect();

    assert_eq!(
        render("%ls|%S", &[text.as_ptr() as u64, text.as_ptr() as u64]),
        "ffx|ffx"
    );
}

#[test]
fn a_pointer_prints_as_sixteen_uppercase_hex_digits() {
    assert_eq!(render("%p", &[0xabc]), "0000000000000ABC");
}

#[test]
fn a_literal_percent_survives() {
    assert_eq!(render("100%%", &[]), "100%");
}

#[test]
fn a_truncated_snprintf_answers_minus_one_unless_standard_behaviour_is_asked_for() {
    let text = b"overflowing";
    let mut buffer = [0u8; 4];

    assert_eq!(deliver(0, buffer.as_mut_ptr(), 4, text, false), -1);
    assert_eq!(&buffer, b"ove\0");

    assert_eq!(
        deliver(STANDARD_SNPRINTF, buffer.as_mut_ptr(), 4, text, false),
        11
    );
    assert_eq!(deliver(0, std::ptr::null_mut(), 0, text, false), 11);
}

#[test]
fn a_secure_printf_that_overflows_leaves_an_empty_string_behind() {
    let mut buffer = [b'x'; 4];

    assert_eq!(deliver(0, buffer.as_mut_ptr(), 4, b"overflowing", true), -1);
    assert_eq!(buffer[0], 0);
}
