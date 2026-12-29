//! Services outside the window: the build order library, the online
//! services of the official database and the graphics of the installed game.
//!
//! | Module | Purpose |
//! | --- | --- |
//! | [`game_art`] | Terrain and sprites of the installed StarCraft, for the big map |
//! | [`library`] | The user's library and the loaded databases, as rows for the panels |
//! | [`official`] | Downloading and updating the official database |
//! | [`github`] | GitHub sign-in and proposals as pull requests |
//! | [`keys`] | Proposals with a collaborator key, through the key service |
//! | [`players`] | Rankings, games and replays for the Players space |

pub(crate) mod game_art;
pub(crate) mod github;
pub(crate) mod keys;
pub(crate) mod library;
pub(crate) mod official;
pub(crate) mod players;
