//! Proposals with a key, for contributors without a GitHub account.
//! The maintainer gives a code
//! `KEY@service-address`; the key service (`worker/`) checks the files and
//! opens the pull request with a bot account, naming the contributor.

use buildorder::proposal::Proposal;
use support::json::{self, Value};

/// Name of the code in the Credential Manager.
pub const TARGET: &str = "BuildOrderStudio/key";

/// A code split into key and service host, if it looks like one.
pub fn split(code: &str) -> Option<(String, String)> {
    let (key, host) = code.trim().split_once('@')?;
    let key = key.trim().to_uppercase();
    let host = host.trim().trim_start_matches("https://").trim_end_matches('/').to_owned();
    let shape = key.len() == 27 && key.split('-').count() == 4 && key.chars().all(|c| c == '-' || c.is_ascii_alphanumeric());
    (shape && host.contains('.') && !host.contains('/')).then_some((key, host))
}

/// A proposal sent with a key: number, title and state.
pub type Sent = (u64, String, crate::services::github::State);

fn call(method: &str, url: &str, body: &str) -> Result<(u32, Value), String> {
    let headers = "Content-Type: application/json\r\nAccept: application/json\r\n";
    let (status, data) = crate::platform::net::request(method, url, headers, body.as_bytes())?;
    let v = json::parse(&String::from_utf8_lossy(&data)).unwrap_or(Value::Null);
    Ok((status, v))
}

fn error(status: u32, v: &Value) -> String {
    let mut text = format!("HTTP {status}: {}", v.str("error").unwrap_or("?"));
    if let Some(Value::Arr(problems)) = v.get("problems") {
        for p in problems.iter().take(10) {
            if let Value::Str(p) = p {
                text += &format!("\n- {p}");
            }
        }
    }
    text
}

/// Sends a proposal with a code; returns the pull request's address. A
/// refused key comes back as `Err` starting with "403".
pub fn propose(code: &str, p: &Proposal) -> Result<String, String> {
    let (key, host) = split(code).ok_or("bad key")?;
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
        (200, v) => v.str("url").map(str::to_owned).ok_or_else(|| "no address".to_owned()),
        (status, v) => Err(if status == 403 { format!("403 {}", error(status, &v)) } else { error(status, &v) }),
    }
}

/// The proposals sent with a code: the name it credits, and (number, title,
/// state) of each, newest first.
pub fn proposals(code: &str) -> Result<(String, Vec<Sent>), String> {
    let (key, host) = split(code).ok_or("bad key")?;
    match call("GET", &format!("https://{host}/proposals?key={key}"), "")? {
        (200, v) => {
            let name = v.str("name").unwrap_or_default().to_owned();
            let Some(Value::Arr(list)) = v.get("proposals") else { return Ok((name, Vec::new())) };
            let items = list
                .iter()
                .map(|p| {
                    let state = match p.str("state") {
                        Some("open") => crate::services::github::State::Open,
                        Some("merged") => crate::services::github::State::Merged,
                        _ => crate::services::github::State::Closed,
                    };
                    (p.num("number").unwrap_or(0.0) as u64, p.str("title").unwrap_or_default().to_owned(), state)
                })
                .collect();
            Ok((name, items))
        }
        (status, v) => Err(error(status, &v)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes() {
        let (k, h) = split(" abcdef-ghjkmn-pqrstu-vwxyz2@buildorderstudio-keys.x.workers.dev ").unwrap();
        assert_eq!(k, "ABCDEF-GHJKMN-PQRSTU-VWXYZ2");
        assert_eq!(h, "buildorderstudio-keys.x.workers.dev");
        assert!(split("ABCDEF-GHJKMN-PQRSTU-VWXYZ2").is_none());
        assert!(split("short@x.dev").is_none());
    }
}
