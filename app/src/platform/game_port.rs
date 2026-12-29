//! Where the running game answers: StarCraft: Remastered opens a server on this PC, on ports that change each time.

use std::ffi::c_void;

use windows::Win32::Foundation::{CloseHandle, NO_ERROR};
use windows::Win32::NetworkManagement::IpHelper::{GetExtendedTcpTable, TCP_TABLE_OWNER_PID_LISTENER};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows::core::PWSTR;

/// `AF_INET`: the table of version 4 of the protocol.
const IPV4: u32 = 2;
/// The program of the game.
const PROGRAM: &str = "\\starcraft.exe";

/// A program listening on a port.
#[derive(Clone, Copy)]
struct Listener {
    port: u16,
    process: u32,
}

/// The ports the game listens on, from the lowest; none while it is closed.
pub(crate) fn candidates() -> Vec<u16> {
    let rows = listeners();
    let mut owners: Vec<u32> = rows.iter().map(|r| r.process).collect();
    owners.sort_unstable();
    owners.dedup();
    owners.retain(|&process| program_of(process).is_some_and(|path| path.to_lowercase().ends_with(PROGRAM)));
    let mut ports: Vec<u16> = rows.iter().filter(|r| owners.contains(&r.process)).map(|r| r.port).collect();
    ports.sort_unstable();
    ports.dedup();
    ports
}

/// Every port some program listens on.
fn listeners() -> Vec<Listener> {
    let mut size = 0u32;
    // Another program can open a port between asking for the size and for the table.
    for _ in 0..4 {
        // In words of four bytes, as the rows are aligned.
        let mut table = vec![0u32; (size as usize).div_ceil(4)];
        let buffer = (size > 0).then(|| table.as_mut_ptr().cast::<c_void>());
        // SAFETY: the buffer is a local with at least `size` bytes.
        let status = unsafe { GetExtendedTcpTable(buffer, &raw mut size, false, IPV4, TCP_TABLE_OWNER_PID_LISTENER, 0) };
        if status == NO_ERROR.0 && !table.is_empty() {
            // The number of rows, then the rows (`MIB_TCPROW_OWNER_PID`) of six words each.
            let rows = table[1..].as_chunks::<6>().0.iter().take(table[0] as usize);
            // The port is in the first two bytes of its word, the high one first.
            let port = |word: u32| u16::from_be_bytes([word.to_ne_bytes()[0], word.to_ne_bytes()[1]]);
            return rows.map(|&[_, _, own_port, _, _, process]| Listener { port: port(own_port), process }).collect();
        }
    }
    Vec::new()
}

/// The path of the program of a process, if it can be known.
fn program_of(process: u32) -> Option<String> {
    let mut path = [0u16; 1024];
    let mut length = path.len() as u32;
    // SAFETY: the handle is closed once, here; the buffer and its length are locals that outlive the call.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let result = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &raw mut length);
        let _ = CloseHandle(handle);
        result.ok()?;
    }
    Some(String::from_utf16_lossy(&path[..length as usize]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_port_of_this_program_is_among_the_listeners() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let own = listener.local_addr().unwrap().port();
        let row = listeners().into_iter().find(|r| r.port == own).unwrap();
        assert_eq!(row.process, std::process::id());
        assert!(program_of(row.process).unwrap().to_lowercase().ends_with(".exe"));
    }
}
