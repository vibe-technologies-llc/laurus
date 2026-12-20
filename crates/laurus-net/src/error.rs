use std::{io, net::SocketAddr, path::PathBuf};

use crate::endpoint::PeerId;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("no socket could be bound at {address}")]
    Bind {
        address: SocketAddr,
        #[source]
        source: io::Error,
    },
    #[error("the socket could not be told not to wait")]
    NotWaiting {
        #[source]
        source: io::Error,
    },
    #[error("the socket would not say where it is bound")]
    Unbound {
        #[source]
        source: io::Error,
    },
    #[error("a datagram could not be taken in")]
    Receive {
        #[source]
        source: io::Error,
    },
    #[error("the handshake could not be made")]
    Noise {
        #[source]
        source: Box<snow::Error>,
    },
    #[error("nothing random could be had of the system")]
    NoChance {
        #[source]
        source: getrandom::Error,
    },
    #[error("{length} bytes is more than the {most} a message on this channel may be")]
    TooLarge { length: usize, most: usize },
    #[error("there is no one met as {peer:?}")]
    NoSuchPeer { peer: PeerId },
    #[error("{peer:?} is still being met")]
    NotMetYet { peer: PeerId },
    #[error("the key at {} could not be read", path.display())]
    ReadKey {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the key at {} is {length} bytes, where a key is 32", path.display())]
    NotAKey { path: PathBuf, length: usize },
    #[error("the key could not be written to {}", path.display())]
    WriteKey {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn noise(source: snow::Error) -> Error {
    Error::Noise {
        source: Box::new(source),
    }
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn error_stays_small_enough_for_result_large_err() {
        assert!(size_of::<Error>() <= 128);
    }
}
