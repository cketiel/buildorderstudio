//! Reads StarCraft's game files from the user's installation.
//!
//! - [`casc`]: the CASC storage of StarCraft: Remastered (`docs/engine/formats/casc.md`).
//! - [`md5`]: MD5, to check every extracted file against its content key.

pub mod casc;
pub mod dat;
pub mod iscript;
pub mod md5;
pub mod tbl;

/// Errors of the readers.
#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    /// The data does not follow the format; the text says where.
    Format(&'static str),
    /// The storage has no file with this path.
    NotFound(String),
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::Format(w) => write!(f, "invalid data: {w}"),
            Error::NotFound(p) => write!(f, "file not found: {p}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;
