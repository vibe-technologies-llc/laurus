pub const FRAMES_OF_A_PACKET: usize = 960;

const RATE: u32 = 48_000;
const A_TONE: &[u8] = include_bytes!("../tests/tone.opus");
const PACKETS_OF_HEADERS: usize = 2;
const PACKETS_A_REPEAT_IS_SHIFTED_BY: usize = 7;
pub const BYTES_OF_A_PAGE_BEFORE_ITS_LACES: usize = 27;
pub const WHERE_A_PAGE_COUNTS_ITS_LACES: usize = 26;
pub const WHERE_A_PAGE_IS_SUMMED: usize = 22;
const A_FULL_LACE: usize = 255;
const SERIAL: u32 = 7;

const FIRST: u8 = 2;
const LAST: u8 = 4;

#[derive(Clone)]
pub struct Recording {
    pub version: u8,
    pub channels: u8,
    pub skipped: u16,
    pub gain: i16,
    pub mapping: Vec<u8>,
    pub begins: u64,
    pub padding: u64,
    pub packets_of_a_page: usize,
    pub packets: Vec<Vec<u8>>,
}

fn packets_in(mut bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut packets = vec![Vec::new()];

    while bytes.len() > BYTES_OF_A_PAGE_BEFORE_ITS_LACES {
        let laces = usize::from(bytes[WHERE_A_PAGE_COUNTS_ITS_LACES]);
        let (header, body) = bytes.split_at(BYTES_OF_A_PAGE_BEFORE_ITS_LACES + laces);

        bytes = body;

        for lace in &header[BYTES_OF_A_PAGE_BEFORE_ITS_LACES..] {
            let (piece, rest) = bytes.split_at((*lace).into());

            packets
                .last_mut()
                .expect("a packet begun")
                .extend_from_slice(piece);
            bytes = rest;

            if usize::from(*lace) < A_FULL_LACE {
                packets.push(Vec::new());
            }
        }
    }

    packets.pop();
    packets
}

pub fn summed(page: &[u8]) -> u32 {
    page.iter().fold(0, |sum, byte| {
        (0..8).fold(sum ^ u32::from(*byte) << 24, |sum: u32, _| {
            sum << 1 ^ if sum >> 31 == 1 { 0x04c1_1db7 } else { 0 }
        })
    })
}

fn page(kind: u8, reaches: u64, number: u32, packets: &[Vec<u8>]) -> Vec<u8> {
    let laces: Vec<u8> = packets
        .iter()
        .flat_map(|packet| {
            std::iter::repeat_n(u8::MAX, packet.len() / A_FULL_LACE)
                .chain([(packet.len() % A_FULL_LACE) as u8])
        })
        .collect();
    let mut page = [
        b"OggS\0".as_slice(),
        &[kind],
        &reaches.to_le_bytes(),
        &SERIAL.to_le_bytes(),
        &number.to_le_bytes(),
        &[0; 4],
        &[u8::try_from(laces.len()).expect("few enough laces for a page")],
        &laces,
        &packets.concat(),
    ]
    .concat();

    let sum = summed(&page);

    page[WHERE_A_PAGE_IS_SUMMED..][..4].copy_from_slice(&sum.to_le_bytes());

    page
}

impl Recording {
    pub fn of_packets(wanted: usize) -> Self {
        let packets = packets_in(A_TONE).split_off(PACKETS_OF_HEADERS);
        let of_the_tone = |packet: usize| {
            let repeat = packet / packets.len();

            packets[(packet + repeat * PACKETS_A_REPEAT_IS_SHIFTED_BY) % packets.len()].clone()
        };

        Self {
            version: 1,
            channels: 2,
            skipped: 312,
            gain: 0,
            mapping: vec![0],
            begins: 0,
            padding: 0,
            packets_of_a_page: 20,
            packets: (0..wanted).map(of_the_tone).collect(),
        }
    }

    pub fn lasting(seconds: usize) -> Self {
        let frames = seconds * RATE as usize;
        let recording = Self::of_packets(0);

        let decoded = frames + usize::from(recording.skipped);
        let packets = decoded.div_ceil(FRAMES_OF_A_PACKET);

        Self {
            padding: (packets * FRAMES_OF_A_PACKET - decoded) as u64,
            ..Self::of_packets(packets)
        }
    }

    pub fn written(&self) -> Vec<u8> {
        let head = [
            b"OpusHead".as_slice(),
            &[self.version, self.channels],
            &self.skipped.to_le_bytes(),
            &RATE.to_le_bytes(),
            &self.gain.to_le_bytes(),
            &self.mapping,
        ]
        .concat();
        let tags = [b"OpusTags".as_slice(), &[0; 8]].concat();

        let pages = self.packets.chunks(self.packets_of_a_page);
        let last = pages.len().saturating_sub(1);

        let sounding = pages
            .enumerate()
            .scan(self.begins, |reaches, (at, packets)| {
                *reaches += (packets.len() * FRAMES_OF_A_PACKET) as u64;

                let (kind, reaches) = if at == last {
                    (LAST, reaches.saturating_sub(self.padding))
                } else {
                    (0, *reaches)
                };

                Some(page(kind, reaches, at as u32 + 2, packets))
            });

        [page(FIRST, 0, 0, &[head]), page(0, 0, 1, &[tags])]
            .into_iter()
            .chain(sounding)
            .flatten()
            .collect()
    }
}
