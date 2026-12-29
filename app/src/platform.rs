//! Windows platform layer: the native window, drawing and the network.
//!
//! Everything that talks to Win32, Direct2D, DirectWrite or `WinHTTP` directly
//! lives here, so the rest of the application deals with plain Rust types.
//!
//! | Module | Purpose |
//! | --- | --- |
//! | [`window`] | The main window, its message loop and the routing of input |
//! | [`dialogs`] | Message boxes and the system's file dialogs |
//! | [`clipboard`] | The clipboard, as text |
//! | [`credentials`] | Secrets kept in the Credential Manager |
//! | [`launch`] | Opening things outside: the browser, Explorer, an editor |
//! | [`gfx`] | Direct2D and DirectWrite: device, fonts, brushes and painting helpers |
//! | [`net`] | HTTPS requests through WinHTTP, and those to the running game |
//! | [`game_port`] | Where the running game answers on this PC |

pub(crate) mod clipboard;
pub(crate) mod credentials;
pub(crate) mod dialogs;
pub(crate) mod game_port;
pub(crate) mod gfx;
pub(crate) mod launch;
pub(crate) mod net;
pub(crate) mod window;
