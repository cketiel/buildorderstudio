//! Open documents: what happens to a replay or a build order while it is open.
//!
//! | Module | Purpose |
//! | --- | --- |
//! | [`editing`] | Changes to an open build order, with undo and redo |
//! | [`places`] | Places of a build order on a map: from words to positions, and back |
//! | [`scene`] | What the big map shows of a document |
//! | [`source`] | The positions of a build order, from its replay |
//! | [`saving`] | Saving and exporting: where to, in which format, with which players |

pub(crate) mod editing;
pub(crate) mod places;
pub(crate) mod saving;
pub(crate) mod scene;
pub(crate) mod source;
