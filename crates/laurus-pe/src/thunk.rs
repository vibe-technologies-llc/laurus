use std::{
    collections::HashMap,
    sync::atomic::{AtomicUsize, Ordering},
};

use parking_lot::Mutex;

const SLOTS: usize = 256;

type Win64 = unsafe extern "win64" fn(
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
) -> usize;

type SysV = unsafe extern "sysv64" fn(
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
) -> usize;

#[derive(Debug, thiserror::Error)]
#[error("every one of the {SLOTS} Win64 thunks is spoken for")]
pub struct ThunksExhausted;

static TARGETS: [AtomicUsize; SLOTS] = [const { AtomicUsize::new(0) }; SLOTS];

struct Table {
    next: usize,
    issued: HashMap<usize, usize>,
}

static TABLE: Mutex<Option<Table>> = Mutex::new(None);

#[allow(clippy::too_many_arguments)]
unsafe extern "win64" fn slot<const I: usize>(
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
    h: usize,
    i: usize,
    j: usize,
    k: usize,
    l: usize,
    m: usize,
    n: usize,
) -> usize {
    let target: SysV = unsafe { std::mem::transmute(TARGETS[I].load(Ordering::Acquire)) };

    unsafe { target(a, b, c, d, e, f, g, h, i, j, k, l, m, n) }
}

macro_rules! thunks {
    ($($index:literal)*) => {
        [$(slot::<$index> as Win64),*]
    };
}

static THUNKS: [Win64; SLOTS] = thunks!(
    0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32 33 34
    35 36 37 38 39 40 41 42 43 44 45 46 47 48 49 50 51 52 53 54 55 56 57 58 59 60 61 62 63 64 65 66
    67 68 69 70 71 72 73 74 75 76 77 78 79 80 81 82 83 84 85 86 87 88 89 90 91 92 93 94 95 96 97 98
    99 100 101 102 103 104 105 106 107 108 109 110 111 112 113 114 115 116 117 118 119 120 121 122
    123 124 125 126 127 128 129 130 131 132 133 134 135 136 137 138 139 140 141 142 143 144 145 146
    147 148 149 150 151 152 153 154 155 156 157 158 159 160 161 162 163 164 165 166 167 168 169 170
    171 172 173 174 175 176 177 178 179 180 181 182 183 184 185 186 187 188 189 190 191 192 193 194
    195 196 197 198 199 200 201 202 203 204 205 206 207 208 209 210 211 212 213 214 215 216 217 218
    219 220 221 222 223 224 225 226 227 228 229 230 231 232 233 234 235 236 237 238 239 240 241 242
    243 244 245 246 247 248 249 250 251 252 253 254 255
);

pub fn win64(name: &str, target: usize) -> Result<usize, ThunksExhausted> {
    let mut table = TABLE.lock();

    let table = table.get_or_insert_with(|| Table {
        next: 0,
        issued: HashMap::new(),
    });

    if let Some(&thunk) = table.issued.get(&target) {
        return Ok(thunk);
    }

    if table.next == SLOTS {
        return Err(ThunksExhausted);
    }

    let index = table.next;

    TARGETS[index].store(target, Ordering::Release);

    let thunk = THUNKS[index] as usize;

    table.next += 1;
    table.issued.insert(target, thunk);

    tracing::trace!("{name} bridges through Win64 slot {index}");

    Ok(thunk)
}
