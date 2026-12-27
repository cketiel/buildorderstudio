//! Self-contained utilities shared by the other crates and the application.
//!
//! Nothing here knows about StarCraft or about Windows: each module is a small,
//! general tool written for this project so that it needs no extra library.
//!
//! | Module | Purpose |
//! | --- | --- |
//! | [`zip`] | Read and write zip archives (stored or deflated entries) |
//! | [`sha256`] | SHA-256 digests, to check downloads |
//! | [`json`] | A minimal JSON reader and writer |
//! | [`merge`] | Three-way merge of text files by lines |
//! | [`text`] | Message templates with numbered placeholders |

#![forbid(unsafe_code)]

pub mod json;
pub mod merge;
pub mod sha256;
pub mod text;
pub mod zip;
