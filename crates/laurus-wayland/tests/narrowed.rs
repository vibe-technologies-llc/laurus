use std::{
    fmt,
    io::{self, IoSlice, IoSliceMut},
    mem::MaybeUninit,
    net::Shutdown,
    os::{
        fd::{AsFd, BorrowedFd, OwnedFd},
        unix::net::UnixStream,
    },
    sync::{
        Arc,
        mpsc::{Sender, channel},
    },
    thread,
};

use rustix::net::{
    RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, SendAncillaryBuffer,
    SendAncillaryMessage, SendFlags, recvmsg, sendmsg,
};
use tracing::{
    Event, Metadata, Subscriber,
    field::{Field, Visit},
    span::{Attributes, Id, Record},
    subscriber::with_default,
};

const MOST_READ_AT_ONCE: usize = 4096;
const MOST_FDS_AT_ONCE: usize = 28;
const ROOM_FOR_FDS: usize = rustix::cmsg_space!(ScmRights(MOST_FDS_AT_ONCE));
const THE_REGISTRY: u32 = 2;
const A_GLOBAL: u32 = 0;
const HEADER: usize = 8;
const NAME_BEGINS: usize = HEADER + 8;

struct Carried {
    bytes: Vec<u8>,
    fds: Vec<OwnedFd>,
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    let word = bytes.get(at..at + 4)?;

    word.try_into().ok().map(u32::from_ne_bytes)
}

fn offers_one_of(message: &[u8], hidden: &[&str]) -> bool {
    let is_a_global = word(message, 0) == Some(THE_REGISTRY)
        && word(message, 4).is_some_and(|sized| sized & 0xffff == A_GLOBAL);

    is_a_global
        && hidden.iter().any(|name| {
            message[NAME_BEGINS..].starts_with(name.as_bytes())
                && message.get(NAME_BEGINS + name.len()) == Some(&0)
        })
}

fn whole_messages_but(held: &mut Vec<u8>, hidden: &[&str]) -> Vec<u8> {
    let mut passed_on = Vec::new();
    let mut begins = 0;

    while let Some(sized) = word(held, begins + 4) {
        let ends = begins + (sized >> 16) as usize;
        let Some(message) = held.get(begins..ends) else {
            break;
        };

        if !offers_one_of(message, hidden) {
            passed_on.extend_from_slice(message);
        }

        begins = ends;
    }

    held.drain(..begins);

    passed_on
}

fn received(from: &UnixStream) -> io::Result<Carried> {
    let mut bytes = vec![0; MOST_READ_AT_ONCE];
    let mut room = [MaybeUninit::uninit(); ROOM_FOR_FDS];

    let mut beside = RecvAncillaryBuffer::new(&mut room);

    let read = recvmsg(
        from,
        &mut [IoSliceMut::new(&mut bytes)],
        &mut beside,
        RecvFlags::CMSG_CLOEXEC,
    )?;
    let fds = beside
        .drain()
        .filter_map(|message| match message {
            RecvAncillaryMessage::ScmRights(fds) => Some(fds),
            _ => None,
        })
        .flatten()
        .collect();

    bytes.truncate(read.bytes);

    Ok(Carried { bytes, fds })
}

fn sent(into: &UnixStream, mut bytes: &[u8], fds: &[OwnedFd]) -> io::Result<()> {
    let fds: Vec<BorrowedFd<'_>> = fds.iter().map(AsFd::as_fd).collect();
    let mut room = [MaybeUninit::uninit(); ROOM_FOR_FDS];

    let mut beside = SendAncillaryBuffer::new(&mut room);

    if !fds.is_empty() {
        beside.push(SendAncillaryMessage::ScmRights(&fds));
    }

    while !bytes.is_empty() {
        let written = sendmsg(
            into,
            &[IoSlice::new(bytes)],
            &mut beside,
            SendFlags::NOSIGNAL,
        )?;

        beside.clear();
        bytes = &bytes[written..];
    }

    Ok(())
}

fn carry(from: &UnixStream, into: &UnixStream, hidden: &[&str]) -> io::Result<()> {
    let mut held = Vec::new();
    let mut fds = Vec::new();

    loop {
        let carried = received(from)?;

        if carried.bytes.is_empty() {
            return Ok(());
        }

        held.extend(carried.bytes);
        fds.extend(carried.fds);

        let passed_on = whole_messages_but(&mut held, hidden);

        if !passed_on.is_empty() {
            sent(into, &passed_on, &fds)?;
            fds.clear();
        }
    }
}

fn carried_on(from: &UnixStream, into: &UnixStream, hidden: &'static [&'static str]) {
    let [from, into] = [from, into].map(|end| end.try_clone().expect("another hold of a socket"));

    thread::spawn(move || {
        carry(&from, &into, hidden).ok();

        for end in [from, into] {
            end.shutdown(Shutdown::Both).ok();
        }
    });
}

pub fn without(compositor: UnixStream, hidden: &'static [&'static str]) -> UnixStream {
    let (ours, theirs) = UnixStream::pair().expect("a pair of sockets");

    carried_on(&compositor, &theirs, hidden);
    carried_on(&theirs, &compositor, &[]);

    ours
}

struct Missed(Sender<String>);

impl Visit for &Missed {
    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "protocol" {
            self.0.send(value.to_owned()).ok();
        }
    }

    fn record_debug(&mut self, _: &Field, _: &dyn fmt::Debug) {}
}

impl Subscriber for Missed {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, _: &Record<'_>) {}

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn event(&self, event: &Event<'_>) {
        event.record(&mut &*self);
    }

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}

pub fn what_is_missed<T>(done: impl FnOnce() -> T) -> (T, Vec<String>) {
    let (send, missed) = channel();

    let given = with_default(Arc::new(Missed(send)), done);

    (given, missed.try_iter().collect())
}
