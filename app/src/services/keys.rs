//! Proposals with a key, for contributors without a GitHub account.
//! The maintainer gives a code
//! `KEY@service-address`; the key service (`worker/`) checks the files and
//! opens the pull request with a bot account, naming the contributor.

use std::fmt;
use std::fmt::Write as _;

use buildorder::proposal::Proposal;
use support::json::{self, Value};

use crate::platform::net;
use crate::services::github::{Proposals, Sent, State};

/// Name of the code in the Credential Manager.
pub(crate) const TARGET: &str = "BuildOrderStudio/key";

/// Why the key service did not do what was asked.
#[derive(Debug)]
pub(crate) enum Error {
    /// The code does not have the shape of one.
    BadCode,
    /// The service could not be reached.
    Net(net::Error),
    /// The service refused the key: it was withdrawn or never existed.
    Refused(String),
    /// The service answered with an error, and what it says about it.
    Service(String),
    /// The pull request was opened, but its address did not come back.
    NoAddress,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::BadCode => f.write_str("bad key"),
            Error::Net(e) => e.fmt(f),
            Error::Refused(text) => write!(f, "403 {text}"),
            Error::Service(text) => f.write_str(text),
            Error::NoAddress => f.write_str("no address"),
        }
    }
}

impl std::error::Error for Error {}

impl From<net::Error> for Error {
    fn from(e: net::Error) -> Self {
        Error::Net(e)
    }
}

/// The code a maintainer gives, taken apart.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Code {
    pub key: String,
    /// Host of the key service.
    pub host: String,
}

/// A code split into key and service host, if it looks like one.
pub(crate) fn split(code: &str) -> Option<Code> {
    let (key, host) = code.trim().split_once('@')?;
    let key = key.trim().to_uppercase();
    let host = host.trim().trim_start_matches("https://").trim_end_matches('/').to_owned();
    let shape = key.len() == 27 && key.split('-').count() == 4 && key.chars().all(|c| c == '-' || c.is_ascii_alphanumeric());
    (shape && host.contains('.') && !host.contains('/')).then_some(Code { key, host })
}

fn call(method: &str, url: &str, body: &str) -> Result<(u32, Value), Error> {
    let headers = "Content-Type: application/json\r\nAccept: application/json\r\n";
    let r = net::request(method, url, headers, body.as_bytes())?;
    let v = json::parse(&String::from_utf8_lossy(&r.body)).unwrap_or(Value::Null);
    Ok((r.status, v))
}

/// The error an answer stands for, with the problems the service found.
fn error(status: u32, v: &Value) -> Error {
    let mut text = format!("HTTP {status}: {}", v.str("error").unwrap_or("?"));
    if let Some(Value::Array(problems)) = v.get("problems") {
        for p in problems.iter().take(10) {
            if let Value::String(p) = p {
                let _ = write!(text, "\n- {p}");
            }
        }
    }
    if status == 403 { Error::Refused(text) } else { Error::Service(text) }
}

/// Sends a proposal with a code; returns the pull request's address.
pub(crate) fn propose(code: &str, p: &Proposal) -> Result<String, Error> {
    let Code { key, host } = split(code).ok_or(Error::BadCode)?;
    let files: Vec<String> = p
        .files
        .iter()
        .map(|f| format!(r#"{{"path":{},"text":{}}}"#, json::quote(&f.path), json::quote(&String::from_utf8_lossy(&f.data))))
        .collect();
    let deleted: Vec<String> = p.deleted.iter().map(|d| json::quote(d)).collect();
    let body = format!(
        r#"{{"key":{},"files":[{}],"deleted":[{}],"comment":{},"base_version":{},"app_version":{}}}"#,
        json::quote(&key),
        files.join(","),
        deleted.join(","),
        json::quote(&p.comment),
        json::quote(&p.base_version),
        json::quote(&p.app_version)
    );
    match call("POST", &format!("https://{host}/propose"), &body)? {
        (200, v) => v.str("url").map(str::to_owned).ok_or(Error::NoAddress),
        (status, v) => Err(error(status, &v)),
    }
}

/// The proposals sent with a code, newest first, and the name it credits.
pub(crate) fn proposals(code: &str) -> Result<Proposals, Error> {
    let Code { key, host } = split(code).ok_or(Error::BadCode)?;
    match call("GET", &format!("https://{host}/proposals?key={key}"), "")? {
        (200, v) => {
            let name = v.str("name").unwrap_or_default().to_owned();
            let Some(Value::Array(list)) = v.get("proposals") else { return Ok(Proposals { user: name, sent: Vec::new() }) };
            let sent = list
                .iter()
                .map(|p| {
                    let state = match p.str("state") {
                        Some("open") => State::Open,
                        Some("merged") => State::Merged,
                        _ => State::Closed,
                    };
                    let number = p.number("number").unwrap_or(0.0) as u64;
                    Sent { number, title: p.str("title").unwrap_or_default().to_owned(), state, answer: String::new() }
                })
                .collect();
            Ok(Proposals { user: name, sent })
        }
        (status, v) => Err(error(status, &v)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes() {
        let code = split(" abcdef-ghjkmn-pqrstu-vwxyz2@buildorderstudio-keys.x.workers.dev ").unwrap();
        assert_eq!(code.key, "ABCDEF-GHJKMN-PQRSTU-VWXYZ2");
        assert_eq!(code.host, "buildorderstudio-keys.x.workers.dev");
        assert!(split("ABCDEF-GHJKMN-PQRSTU-VWXYZ2").is_none());
        assert!(split("short@x.dev").is_none());
    }
}
