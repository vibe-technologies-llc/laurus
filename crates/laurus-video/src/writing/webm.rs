use std::io::{self, Seek, SeekFrom, Write};

use super::{
    Rate,
    colours::Colours,
    ebml::{
        bytes_of, count_in_eight_bytes, count_of, holding, number_of, signed_in_eight_bytes,
        size_in_eight_bytes, words_of,
    },
    sound::{FRAMES_A_SECOND, SPEAKERS, Spoken},
};

const EBML: u32 = 0x1a45_dfa3;
const EBML_VERSION: u32 = 0x4286;
const EBML_READ_VERSION: u32 = 0x42f7;
const EBML_LONGEST_ID: u32 = 0x42f2;
const EBML_LONGEST_SIZE: u32 = 0x42f3;
const DOC_TYPE: u32 = 0x4282;
const DOC_TYPE_VERSION: u32 = 0x4287;
const DOC_TYPE_READ_VERSION: u32 = 0x4285;

const SEGMENT: u32 = 0x1853_8067;
const SEEK_HEAD: u32 = 0x114d_9b74;
const SEEK: u32 = 0x4dbb;
const SEEK_ID: u32 = 0x53ab;
const SEEK_POSITION: u32 = 0x53ac;

const INFO: u32 = 0x1549_a966;
const TIMESTAMP_SCALE: u32 = 0x2a_d7b1;
const DURATION: u32 = 0x4489;
const MUXING_APP: u32 = 0x4d80;
const WRITING_APP: u32 = 0x5741;

const TRACKS: u32 = 0x1654_ae6b;
const TRACK_ENTRY: u32 = 0xae;
const TRACK_NUMBER: u32 = 0xd7;
const TRACK_UID: u32 = 0x73c5;
const TRACK_TYPE: u32 = 0x83;
const FLAG_LACING: u32 = 0x9c;
const LANGUAGE: u32 = 0x22_b59c;
const CODEC_ID: u32 = 0x86;
const CODEC_PRIVATE: u32 = 0x63a2;
const CODEC_DELAY: u32 = 0x56aa;
const SEEK_PRE_ROLL: u32 = 0x56bb;
const DEFAULT_DURATION: u32 = 0x23_e383;

const VIDEO: u32 = 0xe0;
const PIXEL_WIDTH: u32 = 0xb0;
const PIXEL_HEIGHT: u32 = 0xba;
const COLOUR: u32 = 0x55b0;
const MATRIX: u32 = 0x55b1;
const BITS_OF_A_CHANNEL: u32 = 0x55b2;
const SUBSAMPLED_ACROSS: u32 = 0x55b3;
const SUBSAMPLED_DOWN: u32 = 0x55b4;
const CHROMA_SITED_ACROSS: u32 = 0x55b7;
const CHROMA_SITED_DOWN: u32 = 0x55b8;
const RANGE: u32 = 0x55b9;
const CURVE: u32 = 0x55ba;
const PRIMARIES: u32 = 0x55bb;
const MASTERED: u32 = 0x55d0;
const MASTERED_RED: [u32; 2] = [0x55d1, 0x55d2];
const MASTERED_GREEN: [u32; 2] = [0x55d3, 0x55d4];
const MASTERED_BLUE: [u32; 2] = [0x55d5, 0x55d6];
const MASTERED_WHITE: [u32; 2] = [0x55d7, 0x55d8];
const MASTERED_BRIGHTEST: u32 = 0x55d9;
const MASTERED_DARKEST: u32 = 0x55da;

const AUDIO: u32 = 0xe1;
const SAMPLES_A_SECOND: u32 = 0xb5;
const CHANNELS: u32 = 0x9f;

const CLUSTER: u32 = 0x1f43_b675;
const TIMESTAMP: u32 = 0xe7;
const SIMPLE_BLOCK: u32 = 0xa3;
const BLOCK_GROUP: u32 = 0xa0;
const BLOCK: u32 = 0xa1;
const DISCARD_PADDING: u32 = 0x75a2;

const CUES: u32 = 0x1c53_bb6b;
const CUE_POINT: u32 = 0xbb;
const CUE_TIME: u32 = 0xb3;
const CUE_TRACK_POSITIONS: u32 = 0xb7;
const CUE_TRACK: u32 = 0xf7;
const CUE_CLUSTER_POSITION: u32 = 0xf1;

const WEBM_VERSION: u64 = 4;
const WEBM_READ_VERSION: u64 = 2;
const NANOSECONDS_OF_A_TICK: u64 = 1_000_000;
const TICKS_A_SECOND: u64 = 1000;
const NANOSECONDS_A_SECOND: u64 = 1_000_000_000;
const PICTURES: u64 = 1;
const SOUND: u64 = 2;
const TYPE_OF_PICTURES: u64 = 1;
const TYPE_OF_SOUND: u64 = 2;
const IS_A_KEY: u8 = 0x80;
const LONGEST_CLUSTER_IN_TICKS: u64 = 5 * TICKS_A_SECOND;
const NANOSECONDS_HEARD_AGAIN_AFTER_A_JUMP: u64 = 80_000_000;
const SITED_AT_THE_LEFT: u64 = 1;
const SITED_HALF_WAY: u64 = 2;
const LIMITED_RANGE: u64 = 1;
const BYTES_OF_A_WHOLE_SIZE: u64 = 8;
const WRITTEN_BY: &str = concat!("laurus ", env!("CARGO_PKG_VERSION"));

pub struct Shape<'a> {
    pub size: [u32; 2],
    pub rate: Rate,
    pub colours: Colours,
    pub bits: u32,
    pub pictures_told_by: &'a [u8],
    pub sound_told_by: &'a [u8],
    pub frames_before_the_sound: u32,
}

struct Cluster {
    begins: u64,
    is_begun_by_a_key: bool,
    blocks: Vec<u8>,
}

struct Turning {
    ticks: u64,
    from_the_segment: u64,
}

pub struct Webm<W> {
    into: W,
    segment_begins: u64,
    lasts_at: u64,
    turns: Vec<Turning>,
    cluster: Option<Cluster>,
}

fn nanoseconds_of(frames: u64) -> u64 {
    frames * NANOSECONDS_A_SECOND / u64::from(FRAMES_A_SECOND)
}

fn head() -> Vec<u8> {
    holding(
        EBML,
        [
            count_of(EBML_VERSION, 1),
            count_of(EBML_READ_VERSION, 1),
            count_of(EBML_LONGEST_ID, 4),
            count_of(EBML_LONGEST_SIZE, 8),
            words_of(DOC_TYPE, "webm"),
            count_of(DOC_TYPE_VERSION, WEBM_VERSION),
            count_of(DOC_TYPE_READ_VERSION, WEBM_READ_VERSION),
        ],
    )
}

fn where_to_find(cues_from_the_segment: u64) -> Vec<u8> {
    holding(
        SEEK_HEAD,
        [holding(
            SEEK,
            [
                bytes_of(SEEK_ID, &CUES.to_be_bytes()),
                count_in_eight_bytes(SEEK_POSITION, cues_from_the_segment),
            ],
        )],
    )
}

fn told(ticks: f64) -> Vec<u8> {
    holding(
        INFO,
        [
            count_of(TIMESTAMP_SCALE, NANOSECONDS_OF_A_TICK),
            words_of(MUXING_APP, WRITTEN_BY),
            words_of(WRITING_APP, WRITTEN_BY),
            number_of(DURATION, ticks),
        ],
    )
}

fn mastered(colours: Colours) -> Vec<u8> {
    let Some(mastered) = colours.mastered() else {
        return Vec::new();
    };
    let [red, green, blue] = [
        mastered.primaries.red,
        mastered.primaries.green,
        mastered.primaries.blue,
    ];
    let at = |ids: [u32; 2], x: f64, y: f64| [number_of(ids[0], x), number_of(ids[1], y)].concat();

    holding(
        MASTERED,
        [
            at(MASTERED_RED, red.x, red.y),
            at(MASTERED_GREEN, green.x, green.y),
            at(MASTERED_BLUE, blue.x, blue.y),
            at(
                MASTERED_WHITE,
                mastered.primaries.white.x,
                mastered.primaries.white.y,
            ),
            number_of(MASTERED_BRIGHTEST, mastered.maximum),
            number_of(MASTERED_DARKEST, mastered.minimum),
        ],
    )
}

fn track_of_pictures(shape: &Shape<'_>) -> Vec<u8> {
    let described = shape.colours.described();
    let [width, height] = shape.size.map(u64::from);

    let colour = holding(
        COLOUR,
        [
            count_of(MATRIX, u64::from(described.matrix)),
            count_of(BITS_OF_A_CHANNEL, u64::from(shape.bits)),
            count_of(SUBSAMPLED_ACROSS, 1),
            count_of(SUBSAMPLED_DOWN, 1),
            count_of(CHROMA_SITED_ACROSS, SITED_AT_THE_LEFT),
            count_of(CHROMA_SITED_DOWN, SITED_HALF_WAY),
            count_of(RANGE, LIMITED_RANGE),
            count_of(CURVE, u64::from(described.curve)),
            count_of(PRIMARIES, u64::from(described.primaries)),
            mastered(shape.colours),
        ],
    );

    holding(
        TRACK_ENTRY,
        [
            count_of(TRACK_NUMBER, PICTURES),
            count_of(TRACK_UID, PICTURES),
            count_of(TRACK_TYPE, TYPE_OF_PICTURES),
            count_of(FLAG_LACING, 0),
            words_of(LANGUAGE, "und"),
            words_of(CODEC_ID, "V_AV1"),
            bytes_of(CODEC_PRIVATE, shape.pictures_told_by),
            count_of(
                DEFAULT_DURATION,
                NANOSECONDS_A_SECOND / u64::from(shape.rate.a_second()),
            ),
            holding(
                VIDEO,
                [
                    count_of(PIXEL_WIDTH, width),
                    count_of(PIXEL_HEIGHT, height),
                    colour,
                ],
            ),
        ],
    )
}

fn track_of_sound(shape: &Shape<'_>) -> Vec<u8> {
    holding(
        TRACK_ENTRY,
        [
            count_of(TRACK_NUMBER, SOUND),
            count_of(TRACK_UID, SOUND),
            count_of(TRACK_TYPE, TYPE_OF_SOUND),
            count_of(FLAG_LACING, 0),
            words_of(LANGUAGE, "und"),
            words_of(CODEC_ID, "A_OPUS"),
            bytes_of(CODEC_PRIVATE, shape.sound_told_by),
            count_of(
                CODEC_DELAY,
                nanoseconds_of(u64::from(shape.frames_before_the_sound)),
            ),
            count_of(SEEK_PRE_ROLL, NANOSECONDS_HEARD_AGAIN_AFTER_A_JUMP),
            holding(
                AUDIO,
                [
                    number_of(SAMPLES_A_SECOND, f64::from(FRAMES_A_SECOND)),
                    count_of(CHANNELS, SPEAKERS as u64),
                ],
            ),
        ],
    )
}

fn block(track: u64, since_the_cluster: u64, flags: u8, data: &[u8]) -> Vec<u8> {
    let since = i16::try_from(since_the_cluster).unwrap_or(i16::MAX);

    let mut block = Vec::with_capacity(data.len() + 4);

    block.push(0x80 | track as u8);
    block.extend(since.to_be_bytes());
    block.push(flags);
    block.extend(data);

    block
}

impl<W: Write + Seek> Webm<W> {
    pub fn begins(mut into: W, shape: &Shape<'_>) -> io::Result<Self> {
        into.write_all(&head())?;
        into.write_all(&SEGMENT.to_be_bytes())?;
        into.write_all(&size_in_eight_bytes(0).collect::<Vec<_>>())?;

        let segment_begins = into.stream_position()?;

        into.write_all(&where_to_find(0))?;

        let lasts_at = into.stream_position()?;

        into.write_all(&told(0.0))?;
        into.write_all(&holding(
            TRACKS,
            [track_of_pictures(shape), track_of_sound(shape)],
        ))?;

        Ok(Self {
            into,
            segment_begins,
            lasts_at,
            turns: Vec::new(),
            cluster: None,
        })
    }

    fn finishes_the_cluster(&mut self) -> io::Result<()> {
        let Some(cluster) = self.cluster.take() else {
            return Ok(());
        };

        if cluster.is_begun_by_a_key {
            self.turns.push(Turning {
                ticks: cluster.begins,
                from_the_segment: self.into.stream_position()? - self.segment_begins,
            });
        }

        self.into.write_all(&holding(
            CLUSTER,
            [count_of(TIMESTAMP, cluster.begins), cluster.blocks],
        ))
    }

    fn cluster_for(&mut self, ticks: u64, is_a_key: bool) -> io::Result<&mut Cluster> {
        let is_done = self
            .cluster
            .as_ref()
            .is_some_and(|cluster| is_a_key || ticks > cluster.begins + LONGEST_CLUSTER_IN_TICKS);

        if is_done {
            self.finishes_the_cluster()?;
        }

        Ok(self.cluster.get_or_insert_with(|| Cluster {
            begins: ticks,
            is_begun_by_a_key: is_a_key,
            blocks: Vec::new(),
        }))
    }

    pub fn shows(&mut self, ticks: u64, is_a_key: bool, data: &[u8]) -> io::Result<()> {
        let cluster = self.cluster_for(ticks, is_a_key)?;
        let flags = if is_a_key { IS_A_KEY } else { 0 };

        cluster.blocks.extend(bytes_of(
            SIMPLE_BLOCK,
            &block(PICTURES, ticks - cluster.begins, flags, data),
        ));

        Ok(())
    }

    pub fn sounds(&mut self, spoken: &Spoken) -> io::Result<()> {
        let ticks = spoken.ticks();
        let cluster = self.cluster_for(ticks, false)?;

        let since = ticks - cluster.begins;

        cluster.blocks.extend(if spoken.frames_too_many == 0 {
            bytes_of(SIMPLE_BLOCK, &block(SOUND, since, IS_A_KEY, &spoken.data))
        } else {
            let silent = nanoseconds_of(u64::from(spoken.frames_too_many));

            holding(
                BLOCK_GROUP,
                [
                    bytes_of(BLOCK, &block(SOUND, since, 0, &spoken.data)),
                    signed_in_eight_bytes(DISCARD_PADDING, silent.cast_signed()),
                ],
            )
        });

        Ok(())
    }

    pub fn ends(mut self, seconds: f64) -> io::Result<W> {
        self.finishes_the_cluster()?;

        let cues = self.into.stream_position()? - self.segment_begins;
        let points: Vec<u8> = self
            .turns
            .iter()
            .flat_map(|turning| {
                holding(
                    CUE_POINT,
                    [
                        count_of(CUE_TIME, turning.ticks),
                        holding(
                            CUE_TRACK_POSITIONS,
                            [
                                count_of(CUE_TRACK, PICTURES),
                                count_of(CUE_CLUSTER_POSITION, turning.from_the_segment),
                            ],
                        ),
                    ],
                )
            })
            .collect();

        self.into.write_all(&bytes_of(CUES, &points))?;

        let ends = self.into.stream_position()?;

        self.into.seek(SeekFrom::Start(self.segment_begins))?;
        self.into.write_all(&where_to_find(cues))?;
        self.into.seek(SeekFrom::Start(self.lasts_at))?;
        self.into
            .write_all(&told(seconds * TICKS_A_SECOND as f64))?;
        self.into
            .seek(SeekFrom::Start(self.segment_begins - BYTES_OF_A_WHOLE_SIZE))?;
        self.into
            .write_all(&size_in_eight_bytes(ends - self.segment_begins).collect::<Vec<_>>())?;
        self.into.seek(SeekFrom::Start(ends))?;

        Ok(self.into)
    }
}
