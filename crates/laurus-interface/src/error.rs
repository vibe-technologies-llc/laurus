pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("it is no table of words")]
    NotWords {
        #[source]
        source: Box<laurus_scene::Error>,
    },
    #[error("it holds more than {most} keys")]
    TooManyKeys { most: usize },
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn error_stays_small_enough_for_result_large_err() {
        assert!(size_of::<Error>() <= 128);
    }
}
