use laurus_platform::PadModel;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("this is not text that {kind} are written in")]
    NotText {
        kind: &'static str,
        #[source]
        source: Box<toml::de::Error>,
    },
    #[error("this says it holds no laurus {kind}")]
    NotOfItsKind { kind: &'static str },
    #[error(
        "these {kind} were written by something newer, as version {held} where {known} is known"
    )]
    FromTheFuture {
        kind: &'static str,
        held: u32,
        known: u32,
    },
    #[error("{action} of {context} is bound as another kind of action is")]
    BoundAsAnotherKind { context: String, action: String },
    #[error(
        "there is no {action} in {context} to bind, or it is written as nothing an action reads"
    )]
    NothingToBind { context: String, action: String },
    #[error("a dead zone is a share of how far a stick goes, from 0 to 0.9")]
    NoSuchDeadZone,
    #[error("what is pressed once in {context} is no list of its actions")]
    NoListOfActions { context: String },
    #[error("{name} is nothing an action can be bound to")]
    NoSuchSource { name: String },
    #[error("{name} is no model of a pad, as its maker, its number and its version are")]
    NoSuchModel { name: String },
    #[error("{part} of the pad {model} is nothing a pad has, or is on no wire")]
    OnNoWire { model: PadModel, part: String },
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn error_stays_small_enough_for_result_large_err() {
        assert!(size_of::<Error>() <= 128, "{}", size_of::<Error>());
    }
}
