//! Open documents: what happens to a replay or a build order while it is open.
//!
//! | Module | Purpose |
//! | --- | --- |
//! | [`editing`] | Changes to an open build order, with undo and redo |
//! | [`places`] | Places of a build order on a map: from words to positions, and back |
//! | [`saving`] | Saving and exporting: where to, in which format, with which players |

pub(crate) mod editing;
pub(crate) mod places;
pub(crate) mod saving;
