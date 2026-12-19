use std::fmt;

use laurus_color::Transfer;
use rustix::io::Errno;
use wayland_client::{
    ConnectError, DispatchError,
    backend::WaylandError,
    globals::{BindError, GlobalError},
};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("there is no Wayland session to connect to")]
    NoSession {
        #[source]
        source: ConnectError,
    },
    #[error("the compositor's globals could not be listed")]
    Globals {
        #[source]
        source: GlobalError,
    },
    #[error("the compositor does not offer {protocol}, which a window cannot do without")]
    ProtocolRequired {
        protocol: &'static str,
        #[source]
        source: BindError,
    },
    #[error("the compositor does not offer {protocol}")]
    ProtocolMissing { protocol: &'static str },
    #[error("the connection to the compositor failed while {op}")]
    Connection {
        op: Op,
        #[source]
        source: WaylandError,
    },
    #[error("an event from the compositor could not be handled")]
    Dispatch {
        #[source]
        source: Box<DispatchError>,
    },
    #[error("waiting on the compositor's connection failed")]
    Wait {
        #[source]
        source: Errno,
    },
    #[error(
        "the compositor manages no colour here, so pixels can only be what an undescribed \
         surface is taken for"
    )]
    ColourUnmanaged,
    #[error("the compositor cannot be told of pixels like these: {why}")]
    Undeclarable { why: Undeclarable },
    #[error("the compositor refused the image description: {cause}")]
    DescriptionRefused { cause: Refused },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Undeclarable {
    Unsound,
    TransferNotAccepted(Transfer),
    LuminancesTooCloseToTellApart,
    TargetNotAccepted,
}

impl fmt::Display for Undeclarable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsound => formatter.write_str(
                "the primaries span no gamut, or the luminances are out of order or not numbers",
            ),
            Self::TransferNotAccepted(transfer) => write!(
                formatter,
                "it takes no pixels encoded with the {transfer:?} transfer function"
            ),
            Self::LuminancesTooCloseToTellApart => formatter
                .write_str("the luminances are closer together than the protocol can tell apart"),

            Self::TargetNotAccepted => {
                formatter.write_str("it takes no target volume beside the primary one")
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    VersionTooLow,
    Unsupported,
    OperatingSystem,
    NoOutput,
    Unnamed { cause: u32 },
}

impl fmt::Display for Refused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::VersionTooLow => formatter.write_str("the protocol version bound is too low"),
            Self::Unsupported => formatter.write_str("it does not support this combination"),
            Self::OperatingSystem => formatter.write_str("the system failed underneath it"),
            Self::NoOutput => formatter.write_str("the output it belonged to is gone"),
            Self::Unnamed { cause } => write!(formatter, "for a cause it numbers {cause}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Flushing,
    Reading,
}

impl fmt::Display for Op {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Flushing => "sending requests",
            Self::Reading => "reading events",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn error_stays_small_enough_for_result_large_err() {
        assert!(size_of::<Error>() <= 128, "{}", size_of::<Error>());
    }
}
