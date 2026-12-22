use std::{env, sync::OnceLock};

const SETS_READ_ONLY: &str = "GIT_LFS_SET_LOCKABLE_READONLY";
const YES: [&str; 5] = ["true", "1", "on", "yes", "t"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Surroundings {
    pub(crate) lockable_files_are_read_only: bool,
}

impl Default for Surroundings {
    fn default() -> Self {
        Self::said_by(None)
    }
}

impl Surroundings {
    pub fn said_by(sets_lockable_files_read_only: Option<&str>) -> Self {
        let said = sets_lockable_files_read_only.unwrap_or_default();

        Self {
            lockable_files_are_read_only: said.is_empty()
                || YES.contains(&said.to_lowercase().as_str()),
        }
    }

    pub fn of_this_process() -> Self {
        static READ_ONCE: OnceLock<Surroundings> = OnceLock::new();

        *READ_ONCE.get_or_init(|| {
            Self::said_by(
                env::var_os(SETS_READ_ONLY)
                    .map(|said| said.to_string_lossy().into_owned())
                    .as_deref(),
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Surroundings;

    #[test]
    fn what_the_environment_says_of_lockable_files_is_read_as_git_lfs_reads_it() {
        let are_read_only = |said| Surroundings::said_by(said).lockable_files_are_read_only;

        assert!(
            [
                None,
                Some(""),
                Some("1"),
                Some("TRUE"),
                Some("on"),
                Some("yes"),
                Some("t")
            ]
            .into_iter()
            .all(are_read_only)
        );
        assert!(
            ![
                Some("0"),
                Some("no"),
                Some("False"),
                Some("off"),
                Some("f"),
                Some("never")
            ]
            .into_iter()
            .any(are_read_only)
        );
    }
}
