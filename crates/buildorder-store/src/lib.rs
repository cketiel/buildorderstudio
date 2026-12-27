//! Build orders on disk: everything that reads or writes folders of them.
//!
//! | Module | Purpose |
//! | --- | --- |
//! | [`database`] | Build order databases: manifest, loading, counters |
//! | [`study_folder`] | The files a study keeps in its own folder |
//! | [`identify`] | Which build order each player of a folder of replays followed |
//! | [`corrections`] | Correction suggestions for a line, from a folder of replays |
//! | [`checkout`] | Proposals from and into a copy of the official database |
//! | [`maintainer`] | Tools for a clone of the official database |
//!
//! The files themselves (`.bo`, `.bos`, `.bop`) and every rule about them are
//! in the `buildorder` crate, which never touches the disk.

#![forbid(unsafe_code)]

pub mod checkout;
pub mod corrections;
pub mod database;
mod files;
pub mod identify;
pub mod maintainer;
pub mod study_folder;
