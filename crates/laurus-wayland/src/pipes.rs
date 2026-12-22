use std::{
    fs::File,
    io::{self, ErrorKind, Read, Write},
    os::fd::{AsFd, BorrowedFd, OwnedFd},
    sync::Arc,
    time::{Duration, Instant},
};

use rustix::io::ioctl_fionbio;
use wayland_client::protocol::wl_data_offer::WlDataOffer;

const BYTES_A_READ: usize = 64 << 10;
const MOST_READS_A_PUMP: usize = 64;
const LONGEST_TRANSFER: Duration = Duration::from_secs(5);

pub struct Incoming {
    pub from: File,
    pub read: Vec<u8>,
    pub until: Instant,
    most: usize,
}

pub struct Outgoing {
    pub into: File,
    pub until: Instant,
    text: Arc<str>,
    written: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Went {
    Whole,
    Further,
    Nowhere,
}

impl Incoming {
    pub fn begun(offer: &WlDataOffer, kind: &str, most: usize) -> io::Result<Self> {
        Self::begun_by(most, |into| offer.receive(kind.to_owned(), into))
    }

    pub fn begun_by(most: usize, asks: impl FnOnce(BorrowedFd<'_>)) -> io::Result<Self> {
        let (from, into) = io::pipe()?;
        let incoming = Self::out_of(from.into(), most)?;

        asks(into.as_fd());

        Ok(incoming)
    }

    fn out_of(end: OwnedFd, most: usize) -> io::Result<Self> {
        Ok(Self {
            from: never_waiting(end)?,
            read: Vec::new(),
            until: Instant::now() + LONGEST_TRANSFER,
            most,
        })
    }

    pub fn waits_anew(&mut self) {
        self.until = Instant::now() + LONGEST_TRANSFER;
    }

    pub fn goes_on(&mut self, now: Instant) -> Went {
        let mut bytes = vec![0; BYTES_A_READ];

        for _ in 0..MOST_READS_A_PUMP {
            match self.from.read(&mut bytes) {
                Ok(0) => return Went::Whole,

                Ok(read) if self.read.len() + read <= self.most => {
                    self.read.extend_from_slice(&bytes[..read]);
                }

                Ok(_) => return Went::Nowhere,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(_) => return Went::Nowhere,
            }
        }

        further_until(self.until, now)
    }
}

impl Outgoing {
    pub fn begun(end: OwnedFd, text: Arc<str>) -> io::Result<Self> {
        Ok(Self {
            into: never_waiting(end)?,
            until: Instant::now() + LONGEST_TRANSFER,
            text,
            written: 0,
        })
    }

    pub fn goes_on(&mut self, now: Instant) -> Went {
        loop {
            let left = &self.text.as_bytes()[self.written..];

            if left.is_empty() {
                return Went::Whole;
            }

            match self.into.write(left) {
                Ok(0) => return Went::Nowhere,
                Ok(written) => self.written += written,
                Err(error) if error.kind() == ErrorKind::Interrupted => {}

                Err(error) if error.kind() == ErrorKind::WouldBlock => {
                    return further_until(self.until, now);
                }

                Err(_) => return Went::Nowhere,
            }
        }
    }
}

fn further_until(until: Instant, now: Instant) -> Went {
    if now < until {
        Went::Further
    } else {
        Went::Nowhere
    }
}

fn never_waiting(end: OwnedFd) -> io::Result<File> {
    ioctl_fionbio(&end, true)?;

    Ok(File::from(end))
}

#[cfg(test)]
mod tests {
    use std::{
        io::{self, Write as _},
        time::Instant,
    };

    use super::{Incoming, LONGEST_TRANSFER, Went};

    #[test]
    fn what_comes_is_read_to_its_end_and_given_up_when_it_is_too_much_or_too_late() {
        let begun = |most| {
            let (from, into) = io::pipe().expect("a pipe");

            (Incoming::out_of(from.into(), most).expect("an end"), into)
        };
        let now = Instant::now();

        let (mut whole, mut into) = begun(8);

        into.write_all(b"four").expect("written");

        assert_eq!(whole.goes_on(now), Went::Further);

        drop(into);

        assert_eq!(whole.goes_on(now), Went::Whole);
        assert_eq!(whole.read, b"four");

        let (mut too_much, mut into) = begun(3);

        into.write_all(b"four").expect("written");

        assert_eq!(too_much.goes_on(now), Went::Nowhere);

        let (mut too_late, _hangs) = begun(8);

        assert_eq!(too_late.goes_on(now + LONGEST_TRANSFER * 2), Went::Nowhere);
    }
}
