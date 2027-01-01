use core::fmt::{self, Formatter};

/// Errors that can occur during parsing.
///
/// Only the variants that `Url::parse` of this crate makes: add the ones of the url crate, with
/// their messages, when something makes them.
#[derive(PartialEq, Eq, Clone, Copy, Debug)]
#[non_exhaustive]
pub enum ParseError {
    RelativeUrlWithoutBase,
    /// not in the url crate: `System.Uri` does not say why
    Invalid,
}

impl core::fmt::Display for ParseError {
    fn fmt(&self, fmt: &mut Formatter<'_>) -> fmt::Result {
        fmt.write_str(match *self {
            ParseError::RelativeUrlWithoutBase => "relative URL without a base",
            ParseError::Invalid => "invalid URL",
        })
    }
}

impl std::error::Error for ParseError {}
