//! Windows platform layer: the native window, drawing and the network.
//!
//! Everything that talks to Win32, Direct2D, DirectWrite or WinHTTP directly
//! lives here, so the rest of the application deals with plain Rust types.
//!
//! | Module | Purpose |
//! | --- | --- |
//! | [`window`] | The main window, its message loop and the routing of input |
//! | [`gfx`] | Direct2D and DirectWrite: device, fonts, brushes and painting helpers |
//! | [`net`] | HTTPS requests through WinHTTP |

pub mod gfx;
pub mod net;
pub mod window;
