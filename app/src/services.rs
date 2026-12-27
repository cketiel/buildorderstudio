//! Services outside the window: the build order library and the online
//! services of the official database.
//!
//! | Module | Purpose |
//! | --- | --- |
//! | [`library`] | The user's library and the loaded databases, as rows for the panels |
//! | [`official`] | Downloading and updating the official database |
//! | [`github`] | GitHub sign-in and proposals as pull requests |
//! | [`keys`] | Proposals with a collaborator key, through the key service |

pub(crate) mod github;
pub(crate) mod keys;
pub(crate) mod library;
pub(crate) mod official;
