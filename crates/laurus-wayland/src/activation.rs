use std::{env, ffi::OsStr};

use wayland_client::delegate_noop;
use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1;

use crate::state::State;

const HANDED_OVER_IN: &str = "XDG_ACTIVATION_TOKEN";
const MOST_BYTES: usize = 1024;

#[derive(Debug, PartialEq, Eq)]
pub struct Token(pub String);

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
enum NoToken {
    #[error("it is {bytes} bytes long, which no token is")]
    TooLong { bytes: usize },
    #[error("it is not text")]
    NotText,
    #[error("it has a null in it")]
    HoldsANull,
}

fn read(handed: &OsStr) -> Result<Option<Token>, NoToken> {
    let bytes = handed.len();

    if bytes > MOST_BYTES {
        return Err(NoToken::TooLong { bytes });
    }

    let token = handed.to_str().ok_or(NoToken::NotText)?;

    if token.contains('\0') {
        return Err(NoToken::HoldsANull);
    }

    Ok((!token.is_empty()).then(|| Token(token.to_owned())))
}

impl Token {
    pub fn of_the_launcher() -> Option<Self> {
        Self::out_of(&env::var_os(HANDED_OVER_IN)?)
    }

    pub fn out_of(handed: &OsStr) -> Option<Self> {
        read(handed).unwrap_or_else(|why| {
            tracing::warn!(
                why = &why as &dyn std::error::Error,
                "what the launcher handed over to take the focus with is passed over"
            );

            None
        })
    }
}

delegate_noop!(State: XdgActivationV1);

#[cfg(test)]
mod tests {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

    use super::{MOST_BYTES, NoToken, Token, read};

    #[test]
    fn a_token_is_taken_as_it_was_handed_over_and_nothing_is_none() {
        let longest = "k".repeat(MOST_BYTES);

        assert_eq!(read(OsStr::new("")), Ok(None));

        for token in ["kwin-12", "b5a4c1e0_TIME123", longest.as_str()] {
            assert_eq!(
                read(OsStr::new(token)),
                Ok(Some(Token(token.to_owned()))),
                "{token}"
            );
        }
    }

    #[test]
    fn a_token_no_launcher_would_hand_over_is_passed_over() {
        let too_long = "k".repeat(MOST_BYTES + 1);

        for (handed, why) in [
            (
                too_long.as_bytes(),
                NoToken::TooLong {
                    bytes: MOST_BYTES + 1,
                },
            ),
            (b"kwin\0-12".as_slice(), NoToken::HoldsANull),
            (b"kwin-\xff".as_slice(), NoToken::NotText),
        ] {
            let handed = OsStr::from_bytes(handed);

            assert_eq!(read(handed), Err(why));
            assert_eq!(Token::out_of(handed), None);
        }
    }
}
