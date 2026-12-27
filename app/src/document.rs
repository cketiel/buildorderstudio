//! Open documents: what happens to a replay or a build order while it is open.
//!
//! | Module | Purpose |
//! | --- | --- |
//! | [`editing`] | Changes to an open build order, with undo and redo |
//! | [`saving`] | Saving and exporting: where to, in which format, with which players |

pub(crate) mod editing;
pub(crate) mod saving;
