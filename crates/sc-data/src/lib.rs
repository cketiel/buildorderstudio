//! Reads StarCraft's game files from the user's installation.
//!
//! - [`casc`]: the CASC storage of StarCraft: Remastered (`docs/engine/formats/casc.md`).
//! - [`dat`], [`iscript`], [`tbl`]: the files inside it, from bytes to types.
//! - [`dds`], [`anim`]: the HD graphics; [`tileset`] and [`sprite`] give the pictures of a map and of what is
//!   on it.
//! - [`md5`]: MD5, to check every extracted file against its content key.
//!
//! Only [`casc`] touches the disk: the storage holds gigabytes and is read piece by piece. The other
//! modules take bytes, or an open storage, and return values.

#![forbid(unsafe_code)]

pub mod anim;
mod bytes;
pub mod casc;
pub mod dat;
pub mod dds;
pub mod iscript;
pub mod md5;
pub mod sprite;
pub mod tbl;
pub mod tileset;

/// Errors of the readers.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// A file of the installation could not be read.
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

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(e) => Some(e),
            Error::Format(_) | Error::NotFound(_) => None,
        }
    }
}

/// The result of the readers.
pub type Result<T> = std::result::Result<T, Error>;
