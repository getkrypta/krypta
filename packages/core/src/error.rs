use core::fmt;

/// Every failure is a unit variant: an error never carries key or plaintext
/// bytes, and its text is a short generic sentence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Decode,
    Open,
    Malformed,
    InvalidInput,
    NotReady,
    KeyMismatch,
    Unsupported,
}

pub type Result<T> = core::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::Decode => "could not decode the value",
            Error::Open => "could not open the data",
            Error::Malformed => "the data is malformed",
            Error::InvalidInput => "the input is not valid",
            Error::NotReady => "not ready yet",
            Error::KeyMismatch => "the key does not match",
            Error::Unsupported => "not supported",
        })
    }
}

impl std::error::Error for Error {}
