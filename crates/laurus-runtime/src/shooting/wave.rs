use std::io::{self, Seek, SeekFrom, Write};

const BYTES_A_SAMPLE: u32 = 4;
const BYTES_OF_THE_SHAPE: u32 = 16;
const BYTES_BEFORE_THE_SOUND: u32 = 44;
const BYTES_BEFORE_WHAT_THE_FILE_COUNTS: u32 = 8;
const OF_FLOATS: u16 = 3;

pub struct Wave<W> {
    into: W,
    speakers: u16,
    frames_a_second: u32,
    bytes: u32,
}

impl<W: Write + Seek> Wave<W> {
    pub fn begins(into: W, speakers: u16, frames_a_second: u32) -> io::Result<Self> {
        let mut wave = Self {
            into,
            speakers,
            frames_a_second,
            bytes: 0,
        };

        wave.writes_its_head()?;

        Ok(wave)
    }

    fn writes_its_head(&mut self) -> io::Result<()> {
        let bytes_a_frame = u32::from(self.speakers) * BYTES_A_SAMPLE;
        let bytes_of_the_file =
            self.bytes + BYTES_BEFORE_THE_SOUND - BYTES_BEFORE_WHAT_THE_FILE_COUNTS;

        self.into.write_all(b"RIFF")?;
        self.into.write_all(&bytes_of_the_file.to_le_bytes())?;
        self.into.write_all(b"WAVEfmt ")?;
        self.into.write_all(&BYTES_OF_THE_SHAPE.to_le_bytes())?;
        self.into.write_all(&OF_FLOATS.to_le_bytes())?;
        self.into.write_all(&self.speakers.to_le_bytes())?;
        self.into.write_all(&self.frames_a_second.to_le_bytes())?;
        self.into
            .write_all(&(self.frames_a_second * bytes_a_frame).to_le_bytes())?;
        self.into.write_all(&(bytes_a_frame as u16).to_le_bytes())?;
        self.into
            .write_all(&(BYTES_A_SAMPLE as u16 * 8).to_le_bytes())?;
        self.into.write_all(b"data")?;
        self.into.write_all(&self.bytes.to_le_bytes())
    }

    pub fn hears(&mut self, samples: &[f32]) -> io::Result<()> {
        let bytes: Vec<u8> = samples
            .iter()
            .flat_map(|sample| sample.to_le_bytes())
            .collect();

        self.bytes = u32::try_from(bytes.len())
            .ok()
            .and_then(|more| self.bytes.checked_add(more))
            .filter(|bytes| *bytes <= u32::MAX - BYTES_BEFORE_THE_SOUND)
            .ok_or(io::ErrorKind::FileTooLarge)?;

        self.into.write_all(&bytes)
    }

    pub fn ends(mut self) -> io::Result<W> {
        self.into.seek(SeekFrom::Start(0))?;
        self.writes_its_head()?;
        self.into.flush()?;

        Ok(self.into)
    }
}
