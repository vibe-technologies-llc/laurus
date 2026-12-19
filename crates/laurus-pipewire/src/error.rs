use std::io;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("no thread could be started for sound")]
    NoThread {
        #[source]
        source: io::Error,
    },
    #[error("no sound server could be spoken to")]
    NoServer {
        #[source]
        source: pipewire::Error,
    },
    #[error("the sound server took no stream")]
    NoStream {
        #[source]
        source: pipewire::Error,
    },
    #[error("a form of sound could not be put into words for the server")]
    FormNotWritten,
    #[error("the thread for sound ended before it had begun")]
    EndedAtOnce,
}

pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn error_stays_small_enough_for_result_large_err() {
        assert!(size_of::<Error>() <= 128);
    }
}
