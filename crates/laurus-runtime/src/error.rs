use crate::backend;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the window failed")]
    Window {
        #[source]
        source: backend::Error,
    },
    #[error("the renderer failed")]
    Render {
        #[source]
        source: laurus_render::Error,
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
