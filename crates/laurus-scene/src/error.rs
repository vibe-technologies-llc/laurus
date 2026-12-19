pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("this is not text that a scene is written in")]
    NotText {
        #[source]
        source: Box<toml::de::Error>,
    },
    #[error("this says it is no laurus scene")]
    NotAScene,
    #[error("this scene was written by a newer laurus, as version {held} where {known} is known")]
    FromTheFuture { held: u32, known: u32 },
    #[error("this scene says something no scene says")]
    Unreadable {
        #[source]
        source: Box<toml::de::Error>,
    },
    #[error("the {number} of the scene's {named} is not a number that can be used")]
    OutOfRange {
        named: &'static str,
        number: &'static str,
    },
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn error_stays_small_enough_for_result_large_err() {
        assert!(size_of::<Error>() <= 128, "{}", size_of::<Error>());
    }
}
