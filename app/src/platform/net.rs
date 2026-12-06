//! HTTPS through WinHTTP, part of Windows: no extra library. Used only when
//! the user asks for it: the official database (or its updates), and GitHub
//! sign-in and proposals.

use std::ffi::c_void;

use windows::Win32::Networking::WinHttp::*;
use windows::core::{HSTRING, PCWSTR};

/// Agent name sent to servers; no personal data.
const AGENT: &str = concat!("BuildOrderStudio/", env!("CARGO_PKG_VERSION"));
/// Largest download accepted (the database is a few megabytes at most).
const MAX_BYTES: usize = 64 << 20;

/// A WinHTTP handle closed when dropped.
struct Handle(*mut c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn handle(h: *mut c_void) -> Result<Handle, String> {
    if h.is_null() { Err(windows::core::Error::from_thread().message()) } else { Ok(Handle(h)) }
}

/// Downloads an `https://` URL (following redirects) and returns its body.
/// A status other than 200 is an error that names it.
pub fn get(url: &str, accept: &str) -> Result<Vec<u8>, String> {
    match request("GET", url, &format!("Accept: {accept}\r\n"), &[])? {
        (200, body) => Ok(body),
        (status, _) => Err(format!("HTTP {status}")),
    }
}

/// Sends a request to an `https://` URL with extra header lines (each ending
/// in `\r\n`) and a body, and returns the status and the response body.
pub fn request(method: &str, url: &str, headers: &str, body: &[u8]) -> Result<(u32, Vec<u8>), String> {
    let rest = url.strip_prefix("https://").ok_or("only https:// addresses")?;
    let (host, path) = rest.split_once('/').map_or((rest, "/".to_owned()), |(h, p)| (h, format!("/{p}")));
    unsafe {
        let session = handle(WinHttpOpen(&HSTRING::from(AGENT), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        let connect = handle(WinHttpConnect(session.0, &HSTRING::from(host), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
        let request = handle(WinHttpOpenRequest(
            connect.0,
            &HSTRING::from(method),
            &HSTRING::from(path),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let headers: Vec<u16> = headers.encode_utf16().collect();
        let data = (!body.is_empty()).then_some(body.as_ptr() as *const c_void);
        WinHttpSendRequest(request.0, Some(&headers), data, body.len() as u32, body.len() as u32, 0).map_err(|e| e.message())?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(|e| e.message())?;
        let mut status = 0u32;
        let mut size = 4u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status as *mut u32 as *mut c_void),
            &mut size,
            std::ptr::null_mut(),
        )
        .map_err(|e| e.message())?;
        let mut body = Vec::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut read = 0u32;
            WinHttpReadData(request.0, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut read).map_err(|e| e.message())?;
            if read == 0 {
                break;
            }
            body.extend_from_slice(&buf[..read as usize]);
            if body.len() > MAX_BYTES {
                return Err("download too large".into());
            }
        }
        Ok((status, body))
    }
}
