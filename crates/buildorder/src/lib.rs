//! The build order domain: everything Build Order Studio knows about build
//! orders, independent of the window that shows them and of the disk that
//! keeps them.
//!
//! | Module | Purpose |
//! | --- | --- |
//! | [`bo`] | The `.bo` file: steps, variations, anchors, help and credits |
//! | [`retime`] | Works out the times of a hand-written build order |
//! | [`variations`] | Edits the variation tree: add, move, promote, delete |
//! | [`study`] | The `.bos` study: a repertoire of build orders in folders |
//! | [`proposal`] | Proposal files (`.bop`) for the official database |
//! | [`similarity`] | How much a replay's orders look like a line |
//! | [`corrections`] | Correction suggestions for a line, from replays that follow it |
//! | [`field`] | Values on one line, as the files write them |
//! | [`suggest`] | Id suggestions while an id is typed |
//!
//! Replays are read with the `replay` crate; general tools (zip, templates)
//! come from `support`. Folders of these files are in `buildorder-store`.

#![forbid(unsafe_code)]

pub mod bo;
pub mod corrections;
pub mod field;
pub mod proposal;
pub mod retime;
pub mod similarity;
pub mod study;
pub mod suggest;
pub mod variations;
