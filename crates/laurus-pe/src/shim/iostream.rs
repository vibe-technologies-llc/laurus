use std::{
    ffi::{CString, c_char},
    sync::LazyLock,
};

use super::msvcp::{locale_copy, locale_drop, locale_made};

const EOF: i32 = -1;

const GOOD: i32 = 0;
const AT_THE_END: i32 = 0x1;
const FAILED: i32 = 0x2;
const BROKEN: i32 = 0x4;
const STATE_MASK: i32 = 0x17;

const SKIPS_SPACE: i32 = 0x0001;
const FLUSHES_EACH: i32 = 0x0002;
const UPPER_CASE: i32 = 0x0004;
const SHOWS_BASE: i32 = 0x0008;
const SHOWS_POINT: i32 = 0x0010;
const SHOWS_PLUS: i32 = 0x0020;
const TO_THE_LEFT: i32 = 0x0040;
const WITHIN: i32 = 0x0100;
const DECIMAL: i32 = 0x0200;
const OCTAL: i32 = 0x0400;
const HEXADECIMAL: i32 = 0x0800;
const SCIENTIFIC: i32 = 0x1000;
const FIXED: i32 = 0x2000;
const ADJUSTED: i32 = TO_THE_LEFT | 0x0080 | WITHIN;
const BASE: i32 = DECIMAL | OCTAL | HEXADECIMAL;
const FLOATING: i32 = SCIENTIFIC | FIXED;

const SEEK_FROM_HERE: i32 = 1;
const READING: i32 = 0x01;

const PRECISION_AT_FIRST: i64 = 6;
const ERASED: i32 = 0;

mod ios {
    pub const TABLE: usize = 0;
    pub const STANDARD: usize = 8;
    pub const STATE: usize = 16;
    pub const THROWS_ON: usize = 20;
    pub const FLAGS: usize = 24;
    pub const PRECISION: usize = 32;
    pub const WIDTH: usize = 40;
    pub const WORDS: usize = 48;
    pub const CALLS: usize = 56;
    pub const LOCALE: usize = 64;
    pub const BUFFER: usize = 72;
    pub const TIED: usize = 80;
    pub const FILL: usize = 88;
    pub const BYTES: usize = 96;
}

mod buffer {
    pub const TABLE: usize = 0;
    pub const GET_FIRST: usize = 8;
    pub const PUT_FIRST: usize = 16;
    pub const GET_FIRST_AT: usize = 24;
    pub const PUT_FIRST_AT: usize = 32;
    pub const GET_NEXT: usize = 40;
    pub const PUT_NEXT: usize = 48;
    pub const GET_NEXT_AT: usize = 56;
    pub const PUT_NEXT_AT: usize = 64;
    pub const GET_COUNT: usize = 72;
    pub const PUT_COUNT: usize = 76;
    pub const GET_COUNT_AT: usize = 80;
    pub const PUT_COUNT_AT: usize = 88;
    pub const LOCALE: usize = 96;
}

mod slot {
    pub const LOCK: usize = 1;
    pub const UNLOCK: usize = 2;
    pub const OVERFLOW: usize = 3;
    pub const UNDERFLOW: usize = 6;
    pub const UFLOW: usize = 7;
    pub const GET_MANY: usize = 8;
    pub const PUT_MANY: usize = 9;
    pub const SEEK_BY: usize = 10;
    pub const SYNC: usize = 13;
}

const COUNT_IN_THE_INPUT: usize = 8;
const BASE_IN_THE_TABLE: usize = 1;

type Plain = unsafe extern "win64" fn(usize);
type Overflow = unsafe extern "win64" fn(usize, i32) -> i32;
type Underflow = unsafe extern "win64" fn(usize) -> i32;
type GetMany = unsafe extern "win64" fn(usize, *mut u8, i64) -> i64;
type PutMany = unsafe extern "win64" fn(usize, *const u8, i64) -> i64;
type SeekBy = unsafe extern "win64" fn(usize, *mut Position, i64, i32, i32) -> *mut Position;
type Sync = unsafe extern "win64" fn(usize) -> i32;
type Called = unsafe extern "win64" fn(i32, usize, i32);
type OfAStream = unsafe extern "win64" fn(usize) -> usize;
type SetsPrecision = unsafe extern "win64" fn(usize, i64);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Position {
    offset: i64,
    file: i64,
    state: u64,
}

const NOWHERE: Position = Position {
    offset: -1,
    file: 0,
    state: 0,
};

#[repr(C)]
struct Manipulator {
    function: SetsPrecision,
    argument: i64,
}

fn read<T: Copy>(at: usize) -> T {
    unsafe { std::ptr::read_unaligned(at as *const T) }
}

fn write<T>(at: usize, value: T) {
    unsafe { std::ptr::write_unaligned(at as *mut T, value) };
}

fn virtual_of<T: Copy>(object: usize, slot: usize) -> T {
    let table: usize = read(object);

    unsafe { std::mem::transmute_copy(&read::<usize>(table + slot * size_of::<usize>())) }
}

fn ios_of(stream: usize) -> usize {
    let table: usize = read(stream);
    let shift: i32 = read(table + BASE_IN_THE_TABLE * size_of::<i32>());

    stream.wrapping_add_signed(shift as isize)
}

fn state(ios: usize) -> i32 {
    read(ios + ios::STATE)
}

fn flags(ios: usize) -> i32 {
    read(ios + ios::FLAGS)
}

fn buffer_of(ios: usize) -> usize {
    read(ios + ios::BUFFER)
}

fn clear(ios: usize, wanted: i32) {
    let broken = match buffer_of(ios) {
        0 => BROKEN,
        _ => GOOD,
    };
    let now = (wanted | broken) & STATE_MASK;

    write(ios + ios::STATE, now);

    if now & read::<i32>(ios + ios::THROWS_ON) != 0 {
        tracing::error!("Windows code asked a stream to throw on its state; the process stops");

        std::process::abort()
    }
}

fn set_state(ios: usize, more: i32) {
    clear(ios, state(ios) | more);
}

fn indirect<T: Copy>(object: usize, at: usize) -> T {
    read(read::<usize>(object + at))
}

fn put_room(buffer: usize) -> i64 {
    match indirect::<usize>(buffer, buffer::PUT_NEXT_AT) {
        0 => 0,
        _ => indirect::<i32>(buffer, buffer::PUT_COUNT_AT) as i64,
    }
}

fn get_room(buffer: usize) -> i64 {
    match indirect::<usize>(buffer, buffer::GET_NEXT_AT) {
        0 => 0,
        _ => indirect::<i32>(buffer, buffer::GET_COUNT_AT) as i64,
    }
}

fn bump(buffer: usize, next_at: usize, count_at: usize, by: i64) {
    let next: usize = read(buffer + next_at);
    let count: usize = read(buffer + count_at);

    write(next, read::<usize>(next).wrapping_add_signed(by as isize));
    write(count, read::<i32>(count) - by as i32);
}

fn initialised(buffer: usize) {
    write(buffer + buffer::GET_FIRST_AT, buffer + buffer::GET_FIRST);
    write(buffer + buffer::PUT_FIRST_AT, buffer + buffer::PUT_FIRST);
    write(buffer + buffer::GET_NEXT_AT, buffer + buffer::GET_NEXT);
    write(buffer + buffer::PUT_NEXT_AT, buffer + buffer::PUT_NEXT);
    write(buffer + buffer::GET_COUNT_AT, buffer + buffer::GET_COUNT);
    write(buffer + buffer::PUT_COUNT_AT, buffer + buffer::PUT_COUNT);

    for at in [
        buffer::GET_FIRST,
        buffer::PUT_FIRST,
        buffer::GET_NEXT,
        buffer::PUT_NEXT,
    ] {
        write(buffer + at, 0usize);
    }

    write(buffer + buffer::GET_COUNT, 0i32);
    write(buffer + buffer::PUT_COUNT, 0i32);
}

static BUFFER_TABLE: LazyLock<Box<[usize; 15]>> = LazyLock::new(|| {
    Box::new([
        buffer_destroy as *const () as usize,
        buffer_lock as *const () as usize,
        buffer_unlock as *const () as usize,
        buffer_overflow as *const () as usize,
        buffer_overflow as *const () as usize,
        buffer_showmanyc as *const () as usize,
        buffer_underflow as *const () as usize,
        buffer_uflow as *const () as usize,
        buffer_xsgetn as *const () as usize,
        buffer_xsputn as *const () as usize,
        buffer_seekoff as *const () as usize,
        buffer_seekpos as *const () as usize,
        buffer_setbuf as *const () as usize,
        buffer_sync as *const () as usize,
        buffer_imbue as *const () as usize,
    ])
});

static IOS_TABLE: LazyLock<Box<[usize; 1]>> =
    LazyLock::new(|| Box::new([ios_destroy as *const () as usize]));

unsafe extern "win64" fn buffer_construct(this: usize) -> usize {
    write(this + buffer::TABLE, BUFFER_TABLE.as_ptr() as usize);
    write(this + buffer::LOCALE, locale_made());
    initialised(this);

    this
}

unsafe extern "win64" fn buffer_drop(this: usize) {
    locale_drop(read(this + buffer::LOCALE));
}

unsafe extern "win64" fn buffer_destroy(this: usize, flags: u32) -> usize {
    unsafe { buffer_drop(this) };

    if flags & 1 != 0 {
        unsafe { libc::free(this as *mut libc::c_void) };
    }

    this
}

unsafe extern "win64" fn buffer_init(this: usize) {
    initialised(this);
}

unsafe extern "win64" fn buffer_lock(_this: usize) {}

unsafe extern "win64" fn buffer_unlock(_this: usize) {}

unsafe extern "win64" fn buffer_overflow(_this: usize, _wanted: i32) -> i32 {
    EOF
}

unsafe extern "win64" fn buffer_showmanyc(_this: usize) -> i64 {
    0
}

unsafe extern "win64" fn buffer_underflow(_this: usize) -> i32 {
    EOF
}

unsafe extern "win64" fn buffer_uflow(this: usize) -> i32 {
    let underflow: Underflow = virtual_of(this, slot::UNDERFLOW);

    if unsafe { underflow(this) } == EOF {
        return EOF;
    }

    let next: usize = indirect(this, buffer::GET_NEXT_AT);

    bump(this, buffer::GET_NEXT_AT, buffer::GET_COUNT_AT, 1);

    read::<u8>(next) as i32
}

unsafe extern "win64" fn buffer_xsgetn(this: usize, into: *mut u8, count: i64) -> i64 {
    let mut done = 0;

    while done < count {
        let room = get_room(this);

        if room > 0 {
            let taken = room.min(count - done);
            let from: usize = indirect(this, buffer::GET_NEXT_AT);

            unsafe {
                std::ptr::copy_nonoverlapping(
                    from as *const u8,
                    into.add(done as usize),
                    taken as usize,
                )
            };

            bump(this, buffer::GET_NEXT_AT, buffer::GET_COUNT_AT, taken);
            done += taken;
        } else {
            let uflow: Underflow = virtual_of(this, slot::UFLOW);

            match unsafe { uflow(this) } {
                EOF => break,

                byte => {
                    unsafe { *into.add(done as usize) = byte as u8 };
                    done += 1;
                }
            }
        }
    }

    done
}

unsafe extern "win64" fn buffer_xsputn(this: usize, from: *const u8, count: i64) -> i64 {
    let mut done = 0;

    while done < count {
        let room = put_room(this);

        if room > 0 {
            let put = room.min(count - done);
            let to: usize = indirect(this, buffer::PUT_NEXT_AT);

            unsafe {
                std::ptr::copy_nonoverlapping(from.add(done as usize), to as *mut u8, put as usize)
            };

            bump(this, buffer::PUT_NEXT_AT, buffer::PUT_COUNT_AT, put);
            done += put;
        } else {
            let overflow: Overflow = virtual_of(this, slot::OVERFLOW);

            if unsafe { overflow(this, *from.add(done as usize) as i32) } == EOF {
                break;
            }

            done += 1;
        }
    }

    done
}

unsafe extern "win64" fn buffer_seekoff(
    _this: usize,
    to: *mut Position,
    _offset: i64,
    _from: i32,
    _mode: i32,
) -> *mut Position {
    unsafe { to.write(NOWHERE) };

    to
}

unsafe extern "win64" fn buffer_seekpos(
    _this: usize,
    to: *mut Position,
    _at: *const Position,
    _mode: i32,
) -> *mut Position {
    unsafe { to.write(NOWHERE) };

    to
}

unsafe extern "win64" fn buffer_setbuf(this: usize, _at: usize, _count: i64) -> usize {
    this
}

unsafe extern "win64" fn buffer_sync(_this: usize) -> i32 {
    0
}

unsafe extern "win64" fn buffer_imbue(_this: usize, _locale: usize) {}

unsafe extern "win64" fn buffer_getloc(this: usize, to: usize) -> usize {
    locale_copy(read(this + buffer::LOCALE), to);

    to
}

unsafe extern "win64" fn buffer_eback(this: usize) -> usize {
    indirect(this, buffer::GET_FIRST_AT)
}

unsafe extern "win64" fn buffer_gptr(this: usize) -> usize {
    indirect(this, buffer::GET_NEXT_AT)
}

unsafe extern "win64" fn buffer_egptr(this: usize) -> usize {
    indirect::<usize>(this, buffer::GET_NEXT_AT)
        .wrapping_add_signed(indirect::<i32>(this, buffer::GET_COUNT_AT) as isize)
}

unsafe extern "win64" fn buffer_pbase(this: usize) -> usize {
    indirect(this, buffer::PUT_FIRST_AT)
}

unsafe extern "win64" fn buffer_pptr(this: usize) -> usize {
    indirect(this, buffer::PUT_NEXT_AT)
}

unsafe extern "win64" fn buffer_pninc(this: usize) -> usize {
    let next: usize = indirect(this, buffer::PUT_NEXT_AT);

    bump(this, buffer::PUT_NEXT_AT, buffer::PUT_COUNT_AT, 1);

    next
}

fn put_one(buffer: usize, byte: u8) -> i32 {
    match put_room(buffer) > 0 {
        true => {
            write(unsafe { buffer_pninc(buffer) }, byte);

            byte as i32
        }

        false => {
            let overflow: Overflow = virtual_of(buffer, slot::OVERFLOW);

            unsafe { overflow(buffer, byte as i32) }
        }
    }
}

unsafe extern "win64" fn buffer_sputc(this: usize, byte: u8) -> i32 {
    put_one(this, byte)
}

unsafe extern "win64" fn buffer_sputn(this: usize, from: *const u8, count: i64) -> i64 {
    let put: PutMany = virtual_of(this, slot::PUT_MANY);

    unsafe { put(this, from, count) }
}

fn ios_initialised(ios: usize, buffer: usize) {
    write(ios + ios::LOCALE, 0usize);
    write(ios + ios::STANDARD, 0usize);
    write(ios + ios::THROWS_ON, GOOD);
    write(ios + ios::FLAGS, SKIPS_SPACE | DECIMAL);
    write(ios + ios::PRECISION, PRECISION_AT_FIRST);
    write(ios + ios::WIDTH, 0i64);
    write(ios + ios::WORDS, 0usize);
    write(ios + ios::CALLS, 0usize);
    write(ios + ios::BUFFER, buffer);
    clear(ios, GOOD);
    write(ios + ios::LOCALE, locale_made());
    write(ios + ios::TIED, 0usize);
    write(ios + ios::FILL, b' ');

    if buffer == 0 {
        set_state(ios, BROKEN);
    }
}

unsafe extern "win64" fn ios_construct(this: usize) -> usize {
    unsafe { std::ptr::write_bytes(this as *mut u8, 0, ios::BYTES) };

    write(this + ios::TABLE, IOS_TABLE.as_ptr() as usize);

    this
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Node {
    next: usize,
    index: i32,
    rest: [usize; 2],
}

unsafe extern "win64" fn ios_drop(this: usize) {
    let mut call: usize = read(this + ios::CALLS);

    while call != 0 {
        let node: Node = read(call);
        let callback: Called = unsafe { std::mem::transmute(node.rest[0]) };

        unsafe { callback(ERASED, this, node.index) };

        call = node.next;
    }

    for list in [ios::WORDS, ios::CALLS] {
        let mut at: usize = read(this + list);

        while at != 0 {
            let next: usize = read(at);

            unsafe { libc::free(at as *mut libc::c_void) };

            at = next;
        }

        write(this + list, 0usize);
    }

    locale_drop(read(this + ios::LOCALE));
    write(this + ios::LOCALE, 0usize);
}

unsafe extern "win64" fn ios_destroy(this: usize, flags: u32) -> usize {
    unsafe { ios_drop(this) };

    if flags & 1 != 0 {
        unsafe { libc::free(this as *mut libc::c_void) };
    }

    this
}

unsafe extern "win64" fn ios_setstate(this: usize, more: i32, _rethrow: bool) {
    set_state(this, more);
}

unsafe extern "win64" fn ios_widen(_this: usize, byte: u8) -> u8 {
    byte
}

fn refuse_the_whole(stream: &str) -> ! {
    tracing::error!(
        "Windows code made a {stream} that is not part of another; this loader builds none, so the process stops"
    );

    std::process::abort()
}

unsafe extern "win64" fn istream_construct(
    this: usize,
    buffer: usize,
    _standard: bool,
    whole: i32,
) -> usize {
    if whole != 0 {
        refuse_the_whole("basic_istream");
    }

    write(this + COUNT_IN_THE_INPUT, 0i64);
    ios_initialised(ios_of(this), buffer);

    this
}

unsafe extern "win64" fn ostream_construct(
    this: usize,
    buffer: usize,
    _standard: bool,
    whole: i32,
) -> usize {
    if whole != 0 {
        refuse_the_whole("basic_ostream");
    }

    ios_initialised(ios_of(this), buffer);

    this
}

unsafe extern "win64" fn iostream_construct(this: usize, buffer: usize, whole: i32) -> usize {
    if whole != 0 {
        refuse_the_whole("basic_iostream");
    }

    write(this + COUNT_IN_THE_INPUT, 0i64);
    ios_initialised(ios_of(this), buffer);

    this
}

unsafe extern "win64" fn stream_drop(_this: usize) {}

fn lock(ios: usize, slot: usize) {
    let buffer = buffer_of(ios);

    if buffer != 0 {
        let call: Plain = virtual_of(buffer, slot);

        unsafe { call(buffer) };
    }
}

fn output_begins(stream: usize) -> (usize, bool) {
    let ios = ios_of(stream);

    lock(ios, slot::LOCK);

    let tied: usize = read(ios + ios::TIED);

    if state(ios) == GOOD && tied != 0 && tied != stream {
        unsafe { ostream_flush(tied) };
    }

    (ios, state(ios) == GOOD)
}

fn output_ends(stream: usize, ios: usize) {
    unsafe { ostream_osfx(stream) };

    lock(ios, slot::UNLOCK);
}

fn input_begins(stream: usize) -> (usize, bool) {
    let ios = ios_of(stream);

    lock(ios, slot::LOCK);

    if state(ios) == GOOD {
        let tied: usize = read(ios + ios::TIED);

        if tied != 0 {
            unsafe { ostream_flush(tied) };
        }

        if state(ios) == GOOD {
            return (ios, true);
        }
    }

    set_state(ios, FAILED);

    (ios, false)
}

fn sync_of(buffer: usize) -> i32 {
    let sync: Sync = virtual_of(buffer, slot::SYNC);

    unsafe { sync(buffer) }
}

unsafe extern "win64" fn ostream_osfx(this: usize) {
    let ios = ios_of(this);

    if state(ios) == GOOD && flags(ios) & FLUSHES_EACH != 0 && sync_of(buffer_of(ios)) == EOF {
        set_state(ios, BROKEN);
    }
}

unsafe extern "win64" fn ostream_flush(this: usize) -> usize {
    let ios = ios_of(this);

    if buffer_of(ios) != 0 {
        let (ios, ok) = output_begins(this);

        if ok && sync_of(buffer_of(ios)) == EOF {
            set_state(ios, BROKEN);
        }

        output_ends(this, ios);
    }

    this
}

fn written(ios: usize, bytes: &[u8]) -> bool {
    let buffer = buffer_of(ios);

    let put = unsafe { buffer_sputn(buffer, bytes.as_ptr(), bytes.len() as i64) };

    put == bytes.len() as i64
}

fn put_out(stream: usize, bytes: impl FnOnce(usize) -> Vec<u8>) -> usize {
    let (ios, ok) = output_begins(stream);

    if ok && !written(ios, &bytes(ios)) {
        set_state(ios, BROKEN);
    }

    output_ends(stream, ios);

    stream
}

fn printed(format: &str, value: Printed) -> Vec<u8> {
    let format = CString::new(format).unwrap_or_default();
    let mut room = vec![0u8; 512];

    let length = unsafe {
        match value {
            Printed::Whole(whole) => libc::snprintf(
                room.as_mut_ptr() as *mut c_char,
                room.len(),
                format.as_ptr(),
                whole,
            ),

            Printed::Unsigned(whole) => libc::snprintf(
                room.as_mut_ptr() as *mut c_char,
                room.len(),
                format.as_ptr(),
                whole,
            ),

            Printed::Real { precision, value } => libc::snprintf(
                room.as_mut_ptr() as *mut c_char,
                room.len(),
                format.as_ptr(),
                precision,
                value,
            ),
        }
    };

    room.truncate(length.clamp(0, room.len() as i32 - 1) as usize);

    room
}

#[derive(Clone, Copy)]
enum Printed {
    Whole(i64),
    Unsigned(u64),
    Real { precision: i32, value: f64 },
}

fn padded(ios: usize, text: Vec<u8>) -> Vec<u8> {
    let flags = flags(ios);
    let width: i64 = read(ios + ios::WIDTH);
    let fill: u8 = read(ios + ios::FILL);

    let mut prefix = usize::from(matches!(text.first(), Some(b'+' | b'-')));

    if flags & BASE == HEXADECIMAL
        && text.len() >= prefix + 2
        && text[prefix] == b'0'
        && matches!(text[prefix + 1], b'x' | b'X')
    {
        prefix += 2;
    }

    let filled = usize::try_from(width)
        .unwrap_or(0)
        .saturating_sub(text.len());
    let fills = std::iter::repeat_n(fill, filled);

    write(ios + ios::WIDTH, 0i64);

    match flags & ADJUSTED {
        TO_THE_LEFT => text.into_iter().chain(fills).collect(),

        WITHIN => text[..prefix]
            .iter()
            .copied()
            .chain(fills)
            .chain(text[prefix..].iter().copied())
            .collect(),

        _ => fills.chain(text).collect(),
    }
}

fn whole_format(flags: i32, signed: bool) -> String {
    let mut format = String::from("%");

    if flags & SHOWS_PLUS != 0 {
        format.push('+');
    }

    if flags & SHOWS_BASE != 0 {
        format.push('#');
    }

    format.push_str("ll");

    format.push(match flags & BASE {
        OCTAL => 'o',
        HEXADECIMAL if flags & UPPER_CASE != 0 => 'X',
        HEXADECIMAL => 'x',
        _ if signed => 'd',
        _ => 'u',
    });

    format
}

fn put_whole(stream: usize, value: i64, narrowed_to: Option<u64>) -> usize {
    put_out(stream, |ios| {
        let flags = flags(ios);
        let by_bits = flags & BASE == OCTAL || flags & BASE == HEXADECIMAL;

        let shown = match (by_bits, narrowed_to) {
            (true, Some(mask)) => Printed::Unsigned(value as u64 & mask),
            _ => Printed::Whole(value),
        };

        padded(ios, printed(&whole_format(flags, true), shown))
    })
}

fn put_unsigned(stream: usize, value: u64) -> usize {
    put_out(stream, |ios| {
        padded(
            ios,
            printed(&whole_format(flags(ios), false), Printed::Unsigned(value)),
        )
    })
}

fn real_format(flags: i32) -> String {
    let mut format = String::from("%");

    if flags & SHOWS_PLUS != 0 {
        format.push('+');
    }

    if flags & SHOWS_POINT != 0 {
        format.push('#');
    }

    format.push_str(".*");

    let upper = flags & UPPER_CASE != 0;

    format.push(match (flags & FLOATING, upper) {
        (FIXED, false) => 'f',
        (FIXED, true) => 'F',
        (FLOATING, false) => 'a',
        (FLOATING, true) => 'A',
        (SCIENTIFIC, false) => 'e',
        (SCIENTIFIC, true) => 'E',
        (_, false) => 'g',
        (_, true) => 'G',
    });

    format
}

fn put_real(stream: usize, value: f64) -> usize {
    put_out(stream, |ios| {
        let flags = match value.is_finite() {
            true => flags(ios),
            false => flags(ios) & !SHOWS_POINT,
        };
        let precision = match flags & FLOATING {
            FLOATING => -1,
            _ => read::<i64>(ios + ios::PRECISION).clamp(i32::MIN as i64, i32::MAX as i64) as i32,
        };

        padded(
            ios,
            printed(&real_format(flags), Printed::Real { precision, value }),
        )
    })
}

unsafe extern "win64" fn put_int(this: usize, value: i32) -> usize {
    put_whole(this, value as i64, Some(u32::MAX as u64))
}

unsafe extern "win64" fn put_unsigned_int(this: usize, value: u32) -> usize {
    put_unsigned(this, value as u64)
}

unsafe extern "win64" fn put_long_long(this: usize, value: i64) -> usize {
    put_whole(this, value, None)
}

unsafe extern "win64" fn put_unsigned_long_long(this: usize, value: u64) -> usize {
    put_unsigned(this, value)
}

unsafe extern "win64" fn put_float(this: usize, value: f32) -> usize {
    put_real(this, value as f64)
}

unsafe extern "win64" fn put_stream_manipulator(this: usize, manipulator: OfAStream) -> usize {
    unsafe { manipulator(this) }
}

unsafe extern "win64" fn put_ios_manipulator(this: usize, manipulator: OfAStream) -> usize {
    unsafe { manipulator(ios_of(this)) };

    this
}

unsafe extern "win64" fn ostream_put(this: usize, byte: u8) -> usize {
    let (ios, ok) = output_begins(this);

    if ok && put_one(buffer_of(ios), byte) == EOF {
        set_state(ios, BROKEN);
    }

    output_ends(this, ios);

    this
}

unsafe extern "win64" fn ostream_write(this: usize, from: *const u8, count: i64) -> usize {
    put_out(this, |_| {
        unsafe { std::slice::from_raw_parts(from, count.max(0) as usize) }.to_vec()
    })
}

unsafe extern "win64" fn istream_read(this: usize, into: *mut u8, count: i64) -> usize {
    write(this + COUNT_IN_THE_INPUT, 0i64);

    let (ios, ok) = input_begins(this);

    if ok && count > 0 {
        let buffer = buffer_of(ios);
        let get: GetMany = virtual_of(buffer, slot::GET_MANY);

        let taken = unsafe { get(buffer, into, count) };

        write(this + COUNT_IN_THE_INPUT, taken);

        if taken != count {
            set_state(ios, AT_THE_END | FAILED);
        }
    }

    lock(ios, slot::UNLOCK);

    this
}

fn seek(ios: usize, by: i64, from: i32) -> Position {
    let buffer = buffer_of(ios);
    let seek: SeekBy = virtual_of(buffer, slot::SEEK_BY);
    let mut found = NOWHERE;

    unsafe { seek(buffer, &raw mut found, by, from, READING) };

    found
}

unsafe extern "win64" fn istream_seekg(this: usize, by: i64, from: i32) -> usize {
    let ios = ios_of(this);

    clear(ios, state(ios) & !AT_THE_END);

    let (ios, _) = input_begins(this);

    if state(ios) & (FAILED | BROKEN) == 0 && seek(ios, by, from).offset == -1 {
        set_state(ios, FAILED);
    }

    lock(ios, slot::UNLOCK);

    this
}

unsafe extern "win64" fn istream_tellg(this: usize, to: *mut Position) -> *mut Position {
    let (ios, _) = input_begins(this);

    let found = match state(ios) & (FAILED | BROKEN) {
        0 => seek(ios, 0, SEEK_FROM_HERE),
        _ => NOWHERE,
    };

    lock(ios, slot::UNLOCK);

    unsafe { to.write(found) };

    to
}

unsafe extern "win64" fn precision_set(ios: usize, precision: i64) {
    write(ios + ios::PRECISION, precision);
}

unsafe extern "win64" fn setprecision(to: *mut Manipulator, precision: i64) -> *mut Manipulator {
    unsafe {
        to.write(Manipulator {
            function: precision_set,
            argument: precision,
        })
    };

    to
}

static STANDARD_ERROR_TABLE: [i32; 2] = [0, size_of::<usize>() as i32];

static STANDARD_ERROR: LazyLock<usize> = LazyLock::new(|| {
    let stream =
        Box::leak(Box::new([0u64; (size_of::<usize>() + ios::BYTES) / 8])).as_mut_ptr() as usize;
    let ios = stream + size_of::<usize>();

    write(stream, STANDARD_ERROR_TABLE.as_ptr() as usize);
    unsafe { ios_construct(ios) };
    ios_initialised(ios, 0);

    stream
});

pub fn symbols() -> Vec<(&'static str, usize)> {
    vec![
        (
            "??0?$basic_streambuf@DU?$char_traits@D@std@@@std@@IEAA@XZ",
            buffer_construct as *const () as usize,
        ),
        (
            "??1?$basic_streambuf@DU?$char_traits@D@std@@@std@@UEAA@XZ",
            buffer_drop as *const () as usize,
        ),
        (
            "?_Init@?$basic_streambuf@DU?$char_traits@D@std@@@std@@IEAAXXZ",
            buffer_init as *const () as usize,
        ),
        (
            "?_Lock@?$basic_streambuf@DU?$char_traits@D@std@@@std@@UEAAXXZ",
            buffer_lock as *const () as usize,
        ),
        (
            "?_Unlock@?$basic_streambuf@DU?$char_traits@D@std@@@std@@UEAAXXZ",
            buffer_unlock as *const () as usize,
        ),
        (
            "?showmanyc@?$basic_streambuf@DU?$char_traits@D@std@@@std@@MEAA_JXZ",
            buffer_showmanyc as *const () as usize,
        ),
        (
            "?uflow@?$basic_streambuf@DU?$char_traits@D@std@@@std@@MEAAHXZ",
            buffer_uflow as *const () as usize,
        ),
        (
            "?xsgetn@?$basic_streambuf@DU?$char_traits@D@std@@@std@@MEAA_JPEAD_J@Z",
            buffer_xsgetn as *const () as usize,
        ),
        (
            "?xsputn@?$basic_streambuf@DU?$char_traits@D@std@@@std@@MEAA_JPEBD_J@Z",
            buffer_xsputn as *const () as usize,
        ),
        (
            "?setbuf@?$basic_streambuf@DU?$char_traits@D@std@@@std@@MEAAPEAV12@PEAD_J@Z",
            buffer_setbuf as *const () as usize,
        ),
        (
            "?sync@?$basic_streambuf@DU?$char_traits@D@std@@@std@@MEAAHXZ",
            buffer_sync as *const () as usize,
        ),
        (
            "?imbue@?$basic_streambuf@DU?$char_traits@D@std@@@std@@MEAAXAEBVlocale@2@@Z",
            buffer_imbue as *const () as usize,
        ),
        (
            "?getloc@?$basic_streambuf@DU?$char_traits@D@std@@@std@@QEBA?AVlocale@2@XZ",
            buffer_getloc as *const () as usize,
        ),
        (
            "?eback@?$basic_streambuf@DU?$char_traits@D@std@@@std@@IEBAPEADXZ",
            buffer_eback as *const () as usize,
        ),
        (
            "?gptr@?$basic_streambuf@DU?$char_traits@D@std@@@std@@IEBAPEADXZ",
            buffer_gptr as *const () as usize,
        ),
        (
            "?egptr@?$basic_streambuf@DU?$char_traits@D@std@@@std@@IEBAPEADXZ",
            buffer_egptr as *const () as usize,
        ),
        (
            "?pbase@?$basic_streambuf@DU?$char_traits@D@std@@@std@@IEBAPEADXZ",
            buffer_pbase as *const () as usize,
        ),
        (
            "?pptr@?$basic_streambuf@DU?$char_traits@D@std@@@std@@IEBAPEADXZ",
            buffer_pptr as *const () as usize,
        ),
        (
            "?_Pninc@?$basic_streambuf@DU?$char_traits@D@std@@@std@@IEAAPEADXZ",
            buffer_pninc as *const () as usize,
        ),
        (
            "?sputc@?$basic_streambuf@DU?$char_traits@D@std@@@std@@QEAAHD@Z",
            buffer_sputc as *const () as usize,
        ),
        (
            "?sputn@?$basic_streambuf@DU?$char_traits@D@std@@@std@@QEAA_JPEBD_J@Z",
            buffer_sputn as *const () as usize,
        ),
        (
            "??0?$basic_ios@DU?$char_traits@D@std@@@std@@IEAA@XZ",
            ios_construct as *const () as usize,
        ),
        (
            "??1?$basic_ios@DU?$char_traits@D@std@@@std@@UEAA@XZ",
            ios_drop as *const () as usize,
        ),
        (
            "?setstate@?$basic_ios@DU?$char_traits@D@std@@@std@@QEAAXH_N@Z",
            ios_setstate as *const () as usize,
        ),
        (
            "?widen@?$basic_ios@DU?$char_traits@D@std@@@std@@QEBADD@Z",
            ios_widen as *const () as usize,
        ),
        (
            "??0?$basic_istream@DU?$char_traits@D@std@@@std@@QEAA@PEAV?$basic_streambuf@DU?$char_traits@D@std@@@1@_N@Z",
            istream_construct as *const () as usize,
        ),
        (
            "??1?$basic_istream@DU?$char_traits@D@std@@@std@@UEAA@XZ",
            stream_drop as *const () as usize,
        ),
        (
            "??0?$basic_ostream@DU?$char_traits@D@std@@@std@@QEAA@PEAV?$basic_streambuf@DU?$char_traits@D@std@@@1@_N@Z",
            ostream_construct as *const () as usize,
        ),
        (
            "??1?$basic_ostream@DU?$char_traits@D@std@@@std@@UEAA@XZ",
            stream_drop as *const () as usize,
        ),
        (
            "??0?$basic_iostream@DU?$char_traits@D@std@@@std@@QEAA@PEAV?$basic_streambuf@DU?$char_traits@D@std@@@1@@Z",
            iostream_construct as *const () as usize,
        ),
        (
            "??1?$basic_iostream@DU?$char_traits@D@std@@@std@@UEAA@XZ",
            stream_drop as *const () as usize,
        ),
        (
            "??6?$basic_ostream@DU?$char_traits@D@std@@@std@@QEAAAEAV01@H@Z",
            put_int as *const () as usize,
        ),
        (
            "??6?$basic_ostream@DU?$char_traits@D@std@@@std@@QEAAAEAV01@I@Z",
            put_unsigned_int as *const () as usize,
        ),
        (
            "??6?$basic_ostream@DU?$char_traits@D@std@@@std@@QEAAAEAV01@K@Z",
            put_unsigned_int as *const () as usize,
        ),
        (
            "??6?$basic_ostream@DU?$char_traits@D@std@@@std@@QEAAAEAV01@_J@Z",
            put_long_long as *const () as usize,
        ),
        (
            "??6?$basic_ostream@DU?$char_traits@D@std@@@std@@QEAAAEAV01@_K@Z",
            put_unsigned_long_long as *const () as usize,
        ),
        (
            "??6?$basic_ostream@DU?$char_traits@D@std@@@std@@QEAAAEAV01@M@Z",
            put_float as *const () as usize,
        ),
        (
            "??6?$basic_ostream@DU?$char_traits@D@std@@@std@@QEAAAEAV01@P6AAEAV01@AEAV01@@Z@Z",
            put_stream_manipulator as *const () as usize,
        ),
        (
            "??6?$basic_ostream@DU?$char_traits@D@std@@@std@@QEAAAEAV01@P6AAEAVios_base@1@AEAV21@@Z@Z",
            put_ios_manipulator as *const () as usize,
        ),
        (
            "?put@?$basic_ostream@DU?$char_traits@D@std@@@std@@QEAAAEAV12@D@Z",
            ostream_put as *const () as usize,
        ),
        (
            "?write@?$basic_ostream@DU?$char_traits@D@std@@@std@@QEAAAEAV12@PEBD_J@Z",
            ostream_write as *const () as usize,
        ),
        (
            "?flush@?$basic_ostream@DU?$char_traits@D@std@@@std@@QEAAAEAV12@XZ",
            ostream_flush as *const () as usize,
        ),
        (
            "?_Osfx@?$basic_ostream@DU?$char_traits@D@std@@@std@@QEAAXXZ",
            ostream_osfx as *const () as usize,
        ),
        (
            "?read@?$basic_istream@DU?$char_traits@D@std@@@std@@QEAAAEAV12@PEAD_J@Z",
            istream_read as *const () as usize,
        ),
        (
            "?seekg@?$basic_istream@DU?$char_traits@D@std@@@std@@QEAAAEAV12@_JH@Z",
            istream_seekg as *const () as usize,
        ),
        (
            "?tellg@?$basic_istream@DU?$char_traits@D@std@@@std@@QEAA?AV?$fpos@U_Mbstatet@@@2@XZ",
            istream_tellg as *const () as usize,
        ),
        (
            "?setprecision@std@@YA?AU?$_Smanip@_J@1@_J@Z",
            setprecision as *const () as usize,
        ),
        (
            "?cerr@std@@3V?$basic_ostream@DU?$char_traits@D@std@@@1@A",
            *STANDARD_ERROR,
        ),
    ]
}

#[cfg(test)]
mod tests;
