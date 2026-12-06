//! The build order domain: everything Build Order Studio knows about build
//! orders, independent of the window that shows them.
//!
//! | Module | Purpose |
//! | --- | --- |
//! | [`bo`] | The `.bo` file: steps, variations, anchors, help and credits |
//! | [`retime`] | Works out the times of a hand-written build order |
//! | [`variations`] | Edits the variation tree: add, move, promote, delete |
//! | [`study`] | The `.bos` study: a repertoire of build orders in folders |
//! | [`database`] | Build order databases: manifest, loading, counters |
//! | [`proposal`] | Proposal files (`.bop`) for the official database |
//! | [`identify`] | Which build order each player of a replay followed |
//! | [`corrections`] | Correction suggestions for a line, from the replays that follow it |
//! | [`maintainer`] | Tools for a clone of the official database |
//! | [`suggest`] | Id suggestions while an id is typed |
//!
//! Replays are read with the `replay` crate; general tools (zip, SHA-256,
//! templates) come from `support`.

pub mod bo;
pub mod corrections;
pub mod database;
pub mod identify;
pub mod maintainer;
pub mod proposal;
pub mod retime;
pub mod study;
pub mod suggest;
pub mod variations;
