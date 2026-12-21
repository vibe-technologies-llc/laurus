use std::ffi::c_char;

const STANDARD_SNPRINTF: u64 = 0x2;
const LEGACY_WIDE_SPECIFIERS: u64 = 0x4;

pub trait Unit: Copy + PartialEq + Default {
    fn of(byte: u8) -> Self;
    fn ascii(self) -> Option<u8>;
    fn push_str(out: &mut Vec<Self>, text: &str);
}

impl Unit for u8 {
    fn of(byte: u8) -> Self {
        byte
    }

    fn ascii(self) -> Option<u8> {
        Some(self)
    }

    fn push_str(out: &mut Vec<Self>, text: &str) {
        out.extend_from_slice(text.as_bytes());
    }
}

impl Unit for u16 {
    fn of(byte: u8) -> Self {
        byte as u16
    }

    fn ascii(self) -> Option<u8> {
        u8::try_from(self).ok()
    }

    fn push_str(out: &mut Vec<Self>, text: &str) {
        out.extend(text.encode_utf16());
    }
}

pub struct Arguments {
    at: *const u64,
}

impl Arguments {
    pub fn new(list: *const u64) -> Self {
        Self { at: list }
    }

    fn next(&mut self) -> u64 {
        let value = unsafe { std::ptr::read_unaligned(self.at) };

        self.at = unsafe { self.at.add(1) };

        value
    }
}

#[derive(Default)]
struct Spec {
    left: bool,
    plus: bool,
    space: bool,
    alternate: bool,
    zero: bool,
    width: Option<usize>,
    precision: Option<usize>,
    length: Length,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Length {
    #[default]
    Default,
    Char,
    Short,
    Long,
    Wide,
}

fn integer(value: u64, length: Length, signed: bool) -> (bool, u64) {
    match (length, signed) {
        (Length::Char, true) => split(value as i8 as i64),
        (Length::Short, true) => split(value as i16 as i64),
        (Length::Default, true) => split(value as i32 as i64),
        (Length::Long | Length::Wide, true) => split(value as i64),
        (Length::Char, false) => (false, value as u8 as u64),
        (Length::Short, false) => (false, value as u16 as u64),
        (Length::Default, false) => (false, value as u32 as u64),
        (Length::Long | Length::Wide, false) => (false, value),
    }
}

fn split(value: i64) -> (bool, u64) {
    (value < 0, value.unsigned_abs())
}

fn exponent(mantissa_and_exponent: String, upper: bool) -> String {
    let (mantissa, exponent) = mantissa_and_exponent
        .split_once('e')
        .unwrap_or((&mantissa_and_exponent, "0"));

    let exponent: i32 = exponent.parse().unwrap_or(0);
    let sign = if exponent < 0 { '-' } else { '+' };
    let marker = if upper { 'E' } else { 'e' };

    format!("{mantissa}{marker}{sign}{:02}", exponent.unsigned_abs())
}

fn trim_zeros(text: String) -> String {
    let (body, tail) = match text.find(['e', 'E']) {
        Some(at) => (text[..at].to_owned(), text[at..].to_owned()),
        None => (text, String::new()),
    };

    let body = match body.contains('.') {
        true => body.trim_end_matches('0').trim_end_matches('.').to_owned(),
        false => body,
    };

    body + &tail
}

fn float(value: f64, conversion: u8, spec: &Spec) -> String {
    let upper = conversion.is_ascii_uppercase();

    if value.is_nan() {
        return if upper { "NAN" } else { "nan" }.to_owned();
    }

    if value.is_infinite() {
        return if upper { "INF" } else { "inf" }.to_owned();
    }

    let precision = spec.precision.unwrap_or(6);
    let magnitude = value.abs();

    match conversion.to_ascii_lowercase() {
        b'f' => format!("{magnitude:.precision$}"),
        b'e' => exponent(format!("{magnitude:.precision$e}"), upper),
        b'a' => format!("{magnitude:e}"),

        _ => {
            let precision = precision.max(1);

            let scale = match magnitude {
                0.0 => 0,
                _ => format!("{magnitude:.*e}", precision - 1)
                    .split_once('e')
                    .and_then(|(_, exponent)| exponent.parse::<i32>().ok())
                    .unwrap_or(0),
            };

            let text = match scale < -4 || scale >= precision as i32 {
                true => exponent(format!("{magnitude:.*e}", precision - 1), upper),
                false => format!(
                    "{magnitude:.*}",
                    (precision as i32 - 1 - scale).max(0) as usize
                ),
            };

            match spec.alternate {
                true => text,
                false => trim_zeros(text),
            }
        }
    }
}

fn pad<U: Unit>(out: &mut Vec<U>, spec: &Spec, sign: &str, body: &[U], numeric: bool) {
    let len = sign.len() + body.len();
    let width = spec.width.unwrap_or(0);

    let fill = width.saturating_sub(len);

    if !spec.left && !(spec.zero && numeric) {
        out.extend(std::iter::repeat_n(U::of(b' '), fill));
    }

    U::push_str(out, sign);

    if !spec.left && spec.zero && numeric {
        out.extend(std::iter::repeat_n(U::of(b'0'), fill));
    }

    out.extend_from_slice(body);

    if spec.left {
        out.extend(std::iter::repeat_n(U::of(b' '), fill));
    }
}

unsafe fn narrow_text(pointer: u64, precision: Option<usize>) -> String {
    match pointer {
        0 => "(null)".to_owned(),

        _ => {
            let text = pointer as *const u8;
            let limit = precision.unwrap_or(usize::MAX);

            let len = (0..limit)
                .take_while(|&i| unsafe { *text.add(i) } != 0)
                .count();

            String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(text, len) }).into_owned()
        }
    }
}

unsafe fn wide_text(pointer: u64, precision: Option<usize>) -> String {
    match pointer {
        0 => "(null)".to_owned(),

        _ => {
            let text = pointer as *const u16;
            let limit = precision.unwrap_or(usize::MAX);

            let len = (0..limit)
                .take_while(|&i| unsafe { *text.add(i) } != 0)
                .count();

            String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, len) })
        }
    }
}

pub fn format<U: Unit>(format: &[U], arguments: &mut Arguments, wide_default: bool) -> Vec<U> {
    let mut out = Vec::with_capacity(format.len() * 2);
    let mut at = 0;

    let byte = |at: usize| format.get(at).and_then(|unit| unit.ascii()).unwrap_or(0);

    while at < format.len() {
        if byte(at) != b'%' {
            out.push(format[at]);
            at += 1;
            continue;
        }

        at += 1;

        let mut spec = Spec::default();

        loop {
            match byte(at) {
                b'-' => spec.left = true,
                b'+' => spec.plus = true,
                b' ' => spec.space = true,
                b'#' => spec.alternate = true,
                b'0' => spec.zero = true,
                _ => break,
            }

            at += 1;
        }

        if byte(at) == b'*' {
            let width = arguments.next() as i32;

            spec.left |= width < 0;
            spec.width = Some(width.unsigned_abs() as usize);
            at += 1;
        } else {
            let start = at;

            while byte(at).is_ascii_digit() {
                at += 1;
            }

            if at > start {
                spec.width = Some(digits(format, start, at));
            }
        }

        if byte(at) == b'.' {
            at += 1;

            if byte(at) == b'*' {
                let precision = arguments.next() as i32;

                spec.precision = (precision >= 0).then_some(precision as usize);
                at += 1;
            } else {
                let start = at;

                while byte(at).is_ascii_digit() {
                    at += 1;
                }

                spec.precision = Some(digits(format, start, at));
            }
        }

        loop {
            match (byte(at), byte(at + 1), byte(at + 2)) {
                (b'h', b'h', _) => {
                    spec.length = Length::Char;
                    at += 2;
                }

                (b'l', b'l', _) => {
                    spec.length = Length::Long;
                    at += 2;
                }

                (b'I', b'6', b'4') => {
                    spec.length = Length::Long;
                    at += 3;
                }

                (b'I', b'3', b'2') => {
                    spec.length = Length::Default;
                    at += 3;
                }

                (b'h', _, _) => {
                    spec.length = Length::Short;
                    at += 1;
                }

                (b'l' | b'w', _, _) => {
                    spec.length = Length::Wide;
                    at += 1;
                }

                (b'I' | b'z' | b'j' | b't' | b'L', _, _) => {
                    spec.length = Length::Long;
                    at += 1;
                }

                _ => break,
            }
        }

        let conversion = byte(at);

        at += 1;

        match conversion {
            b'%' => out.push(U::of(b'%')),

            b'd' | b'i' | b'u' | b'x' | b'X' | b'o' => {
                let length = match spec.length {
                    Length::Wide => Length::Default,
                    length => length,
                };

                let (negative, magnitude) =
                    integer(arguments.next(), length, matches!(conversion, b'd' | b'i'));

                let mut body = match conversion {
                    b'x' => format!("{magnitude:x}"),
                    b'X' => format!("{magnitude:X}"),
                    b'o' => format!("{magnitude:o}"),
                    _ => format!("{magnitude}"),
                };

                if let Some(precision) = spec.precision {
                    body = match (precision, magnitude) {
                        (0, 0) => String::new(),
                        _ => format!("{body:0>precision$}"),
                    };
                }

                let sign = match (negative, spec.plus, spec.space) {
                    (true, _, _) => "-",
                    (false, true, _) => "+",
                    (false, false, true) => " ",
                    _ => "",
                };

                let prefix = match (spec.alternate && magnitude != 0, conversion) {
                    (true, b'x') => "0x",
                    (true, b'X') => "0X",
                    _ => "",
                };

                let mut text = Vec::new();

                U::push_str(&mut text, &body);

                pad(
                    &mut out,
                    &Spec {
                        zero: spec.zero && spec.precision.is_none(),
                        ..spec
                    },
                    &format!("{sign}{prefix}"),
                    &text,
                    true,
                );
            }

            b'p' => {
                let mut text = Vec::new();

                U::push_str(&mut text, &format!("{:016X}", arguments.next()));
                pad(&mut out, &spec, "", &text, false);
            }

            b'f' | b'F' | b'e' | b'E' | b'g' | b'G' | b'a' | b'A' => {
                let value = f64::from_bits(arguments.next());

                let sign = match (
                    value.is_sign_negative() && !value.is_nan(),
                    spec.plus,
                    spec.space,
                ) {
                    (true, _, _) => "-",
                    (false, true, _) => "+",
                    (false, false, true) => " ",
                    _ => "",
                };

                let mut text = Vec::new();

                U::push_str(&mut text, &float(value, conversion, &spec));
                pad(&mut out, &spec, sign, &text, value.is_finite());
            }

            b'c' | b'C' => {
                let value = arguments.next();

                let wide = match (conversion, spec.length) {
                    (_, Length::Wide) => true,
                    (_, Length::Short) => false,
                    (b'C', _) => !wide_default,
                    _ => wide_default,
                };

                let text = match wide {
                    true => String::from_utf16_lossy(&[value as u16]),
                    false => String::from_utf8_lossy(&[value as u8]).into_owned(),
                };

                let mut body = Vec::new();

                U::push_str(&mut body, &text);
                pad(&mut out, &spec, "", &body, false);
            }

            b's' | b'S' => {
                let pointer = arguments.next();

                let wide = match (conversion, spec.length) {
                    (_, Length::Wide) => true,
                    (_, Length::Short) => false,
                    (b'S', _) => !wide_default,
                    _ => wide_default,
                };

                let text = match wide {
                    true => unsafe { wide_text(pointer, spec.precision) },
                    false => unsafe { narrow_text(pointer, spec.precision) },
                };

                let mut body = Vec::new();

                U::push_str(&mut body, &text);
                pad(&mut out, &spec, "", &body, false);
            }

            b'n' => {
                arguments.next();
            }

            _ => {}
        }
    }

    out
}

fn digits<U: Unit>(format: &[U], start: usize, end: usize) -> usize {
    format[start..end]
        .iter()
        .filter_map(|unit| unit.ascii())
        .fold(0usize, |value, digit| {
            value
                .saturating_mul(10)
                .saturating_add((digit - b'0') as usize)
        })
}

fn terminated<U: Unit>(text: *const U) -> &'static [U] {
    let len = (0..)
        .take_while(|&i| unsafe { *text.add(i) } != U::default())
        .count();

    unsafe { std::slice::from_raw_parts(text, len) }
}

fn deliver<U: Unit>(options: u64, buffer: *mut U, count: usize, text: &[U], secure: bool) -> i32 {
    if buffer.is_null() || count == 0 {
        return text.len() as i32;
    }

    if text.len() < count {
        unsafe {
            std::ptr::copy_nonoverlapping(text.as_ptr(), buffer, text.len());
            *buffer.add(text.len()) = U::default();
        }

        return text.len() as i32;
    }

    if secure {
        unsafe { *buffer = U::default() };
        return -1;
    }

    unsafe {
        std::ptr::copy_nonoverlapping(text.as_ptr(), buffer, count - 1);
        *buffer.add(count - 1) = U::default();
    }

    match options & STANDARD_SNPRINTF {
        0 => -1,
        _ => text.len() as i32,
    }
}

pub fn narrow_printed(format: *const c_char, arguments: *const u64) -> Vec<u8> {
    self::format(
        terminated(format as *const u8),
        &mut Arguments::new(arguments),
        false,
    )
}

pub unsafe extern "win64" fn vsprintf(
    options: u64,
    buffer: *mut c_char,
    count: usize,
    format: *const c_char,
    _locale: usize,
    arguments: *const u64,
) -> i32 {
    let text = self::format(
        terminated(format as *const u8),
        &mut Arguments::new(arguments),
        false,
    );

    deliver(options, buffer as *mut u8, count, &text, false)
}

pub unsafe extern "win64" fn vswprintf(
    options: u64,
    buffer: *mut u16,
    count: usize,
    format: *const u16,
    _locale: usize,
    arguments: *const u64,
) -> i32 {
    let text = self::format(
        terminated(format),
        &mut Arguments::new(arguments),
        options & LEGACY_WIDE_SPECIFIERS != 0,
    );

    deliver(options, buffer, count, &text, false)
}

pub unsafe extern "win64" fn vswprintf_s(
    options: u64,
    buffer: *mut u16,
    count: usize,
    format: *const u16,
    _locale: usize,
    arguments: *const u64,
) -> i32 {
    let text = self::format(
        terminated(format),
        &mut Arguments::new(arguments),
        options & LEGACY_WIDE_SPECIFIERS != 0,
    );

    deliver(options, buffer, count, &text, true)
}

#[cfg(test)]
mod tests;
