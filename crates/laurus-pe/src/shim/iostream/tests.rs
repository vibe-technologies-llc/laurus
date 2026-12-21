use super::{
    ADJUSTED, DECIMAL, FIXED, HEXADECIMAL, OCTAL, Printed, SCIENTIFIC, SHOWS_BASE, SHOWS_PLUS,
    TO_THE_LEFT, UPPER_CASE, WITHIN, ios, padded, printed, read, real_format, whole_format, write,
};

fn whole(flags: i32, value: i64) -> String {
    String::from_utf8(printed(&whole_format(flags, true), Printed::Whole(value))).expect("text")
}

fn real(flags: i32, precision: i32, value: f64) -> String {
    String::from_utf8(printed(
        &real_format(flags),
        Printed::Real { precision, value },
    ))
    .expect("text")
}

#[test]
fn a_whole_number_is_written_in_the_base_and_case_the_stream_asks_for() {
    assert_eq!(whole(DECIMAL, -42), "-42");
    assert_eq!(whole(DECIMAL | SHOWS_PLUS, 42), "+42");
    assert_eq!(whole(HEXADECIMAL | SHOWS_BASE | UPPER_CASE, 42), "0X2A");
    assert_eq!(whole(HEXADECIMAL, 255), "ff");
    assert_eq!(whole(OCTAL | SHOWS_BASE, 8), "010");
    assert_eq!(
        String::from_utf8(printed(
            &whole_format(DECIMAL, false),
            Printed::Unsigned(u64::MAX)
        ))
        .expect("text"),
        "18446744073709551615"
    );
}

#[test]
fn a_real_number_follows_the_notation_and_precision_the_stream_asks_for() {
    assert_eq!(real(0, 6, 12.345_678), "12.3457");
    assert_eq!(real(FIXED, 2, 12.345_678), "12.35");
    assert_eq!(real(SCIENTIFIC, 3, 1234.5), "1.234e+03");
    assert_eq!(real(SCIENTIFIC | UPPER_CASE, 1, 0.5), "5.0E-01");
}

fn stream_state(flags: i32, width: i64, fill: u8) -> Vec<u64> {
    let mut state = vec![0_u64; ios::BYTES / 8];

    let at = state.as_mut_ptr() as usize;

    write(at + ios::FLAGS, flags);
    write(at + ios::WIDTH, width);
    write(at + ios::FILL, fill);

    state
}

#[test]
fn a_number_is_padded_on_the_side_the_stream_asks_for_and_the_width_is_spent() {
    for (adjusted, wanted) in [(0, "***-42"), (TO_THE_LEFT, "-42***"), (WITHIN, "-***42")] {
        let state = stream_state(DECIMAL | (adjusted & ADJUSTED), 6, b'*');
        let at = state.as_ptr() as usize;

        assert_eq!(padded(at, b"-42".to_vec()), wanted.as_bytes());
        assert_eq!(read::<i64>(at + ios::WIDTH), 0);
    }
}

#[test]
fn a_base_shown_stays_before_the_padding_within() {
    let state = stream_state(HEXADECIMAL | WITHIN, 8, b'0');

    assert_eq!(
        padded(state.as_ptr() as usize, b"0x2a".to_vec()),
        b"0x00002a"
    );
}
