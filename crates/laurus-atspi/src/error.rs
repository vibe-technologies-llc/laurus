use std::io;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("no thread could be started for what is told to a screen reader")]
    NoThread {
        #[source]
        source: io::Error,
    },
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
