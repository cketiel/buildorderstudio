//! HTTPS through `WinHTTP`, part of Windows: no extra library. Used only when
//! the user asks for it: the official database (or its updates), GitHub
//! sign-in and proposals, the files of maps, and the rankings, games and
//! replays of the Players space. The game running on this PC is asked too,
//! without encryption: what it says does not leave the PC.

use std::ffi::c_void;
use std::fmt;

use windows::Win32::Networking::WinHttp::{
    INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ACCESS_TYPE_NO_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_OPEN_REQUEST_FLAGS, WINHTTP_OPTION_DECOMPRESSION, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle,
    WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetOption, WinHttpSetTimeouts,
};
use windows::core::{HSTRING, PCWSTR};

/// Agent name sent to servers; no personal data.
const AGENT: &str = concat!("BuildOrderStudio/", env!("CARGO_PKG_VERSION"));
/// Largest download accepted (the database is a few megabytes at most).
const MAX_BYTES: usize = 64 << 20;
/// Kinds of compression `WinHTTP` undoes by itself: gzip and deflate.
const DECOMPRESSION: u32 = 3;
/// How long the game is waited for, in milliseconds.
const GAME_TIMEOUT: i32 = 20_000;

/// Why a request failed.
#[derive(Debug)]
pub(crate) enum Error {
    /// The address is not an `https://` one.
    NotHttps,
    /// `WinHTTP` could not connect, send or read.
    Windows(windows::core::Error),
    /// The server answered with a status other than 200.
    Status(u32),
    /// The answer is larger than [`MAX_BYTES`].
    TooLarge,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotHttps => f.write_str("only https:// addresses"),
            Error::Windows(e) => f.write_str(&e.message()),
            Error::Status(status) => write!(f, "HTTP {status}"),
            Error::TooLarge => f.write_str("download too large"),
        }
    }
}

impl std::error::Error for Error {}

impl From<windows::core::Error> for Error {
    fn from(e: windows::core::Error) -> Self {
        Error::Windows(e)
    }
}

/// What a server answered.
pub(crate) struct Response {
    pub status: u32,
    pub body: Vec<u8>,
}

/// A `WinHTTP` handle closed when dropped.
struct Handle(*mut c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: the handle is ours, open, and closed only here.
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

/// Takes ownership of a handle just opened; a null one is the thread's last error.
fn handle(h: *mut c_void) -> Result<Handle, Error> {
    if h.is_null() { Err(windows::core::Error::from_thread().into()) } else { Ok(Handle(h)) }
}

/// Downloads an `https://` URL (following redirects) and returns its body.
/// A status other than 200 is an error that names it.
pub(crate) fn get(url: &str, accept: &str) -> Result<Vec<u8>, Error> {
    let r = request("GET", url, &format!("Accept: {accept}\r\n"), &[])?;
    if r.status == 200 { Ok(r.body) } else { Err(Error::Status(r.status)) }
}

/// Sends a request to an `https://` URL with extra header lines (each ending
/// in `\r\n`) and a body, and returns the answer.
pub(crate) fn request(method: &str, url: &str, headers: &str, body: &[u8]) -> Result<Response, Error> {
    let rest = url.strip_prefix("https://").ok_or(Error::NotHttps)?;
    let (host, path) = rest.split_once('/').map_or((rest, "/".to_owned()), |(h, p)| (h, format!("/{p}")));
    send(&Server::Internet(host), method, &path, headers, body)
}

/// Asks the game running on this PC, which answers on `port`; a status other than 200 is an error.
pub(crate) fn ask_game(port: u16, path: &str) -> Result<Vec<u8>, Error> {
    let r = send(&Server::ThisPc(port), "GET", path, "Accept: application/json\r\n", &[])?;
    if r.status == 200 { Ok(r.body) } else { Err(Error::Status(r.status)) }
}

/// Who is asked.
enum Server<'a> {
    /// A site, encrypted and through the proxy of the PC if it has one.
    Internet(&'a str),
    /// A port of this PC.
    ThisPc(u16),
}

fn send(server: &Server<'_>, method: &str, path: &str, headers: &str, body: &[u8]) -> Result<Response, Error> {
    let (host, port, proxy, flags) = match *server {
        Server::Internet(host) => (host, INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE),
        Server::ThisPc(port) => ("127.0.0.1", port, WINHTTP_ACCESS_TYPE_NO_PROXY, WINHTTP_OPEN_REQUEST_FLAGS(0)),
    };
    // SAFETY: every handle is wrapped in `Handle` and closed once when dropped; buffers passed are locals that outlive the calls.
    unsafe {
        let session = handle(WinHttpOpen(&HSTRING::from(AGENT), proxy, PCWSTR::null(), PCWSTR::null(), 0))?;
        // An old Windows without it only downloads more.
        let _ = WinHttpSetOption(Some(session.0), WINHTTP_OPTION_DECOMPRESSION, Some(&DECOMPRESSION.to_ne_bytes()));
        if matches!(server, Server::ThisPc(_)) {
            WinHttpSetTimeouts(session.0, GAME_TIMEOUT, GAME_TIMEOUT, GAME_TIMEOUT, GAME_TIMEOUT)?;
        }
        let connect = handle(WinHttpConnect(session.0, &HSTRING::from(host), port, 0))?;
        let request = handle(WinHttpOpenRequest(
            connect.0,
            &HSTRING::from(method),
            &HSTRING::from(path),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        ))?;
        let headers: Vec<u16> = headers.encode_utf16().collect();
        let data = (!body.is_empty()).then_some(body.as_ptr().cast::<c_void>());
        WinHttpSendRequest(request.0, Some(&headers), data, body.len() as u32, body.len() as u32, 0)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;
        let mut status = 0u32;
        let mut size = 4u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status).cast::<c_void>()),
            &raw mut size,
            std::ptr::null_mut(),
        )?;
        let mut body = Vec::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut read = 0u32;
            WinHttpReadData(request.0, buf.as_mut_ptr().cast::<c_void>(), buf.len() as u32, &raw mut read)?;
            if read == 0 {
                break;
            }
            body.extend_from_slice(&buf[..read as usize]);
            if body.len() > MAX_BYTES {
                return Err(Error::TooLarge);
            }
        }
        Ok(Response { status, body })
    }
}
