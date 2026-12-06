//! GitHub sign-in (device flow) and proposals to the official database by
//! pull request. The client id is
//! public; the user's token is kept in the Windows Credential Manager.

use std::time::Duration;

use windows::Win32::Security::Credentials::{
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW,
};
use windows::core::{HSTRING, PWSTR};

use buildorder::proposal::Proposal;
use support::json::{self, Value};

/// The OAuth app "Build Order Studio" (device flow enabled).
pub const CLIENT_ID: &str = "Ov23liyygOvwYDj3YoDt";
/// Name of the token in the Credential Manager.
const TARGET: &str = "BuildOrderStudio/github";
/// Asked when both sides changed the same lines of a file: (path, ours,
/// theirs) -> keep ours.
pub type Chooser<'a> = &'a mut dyn FnMut(&str, &[&str], &[&str]) -> bool;
const API: &str = "https://api.github.com";

/// What GitHub gives to start a sign-in: the code the user types.
#[derive(Clone, Debug)]
pub struct DeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub interval: u64,
}

/// The answer while waiting for the user to approve.
#[derive(Debug, PartialEq)]
pub enum Poll {
    Token(String),
    Pending,
    Failed(String),
}

fn form(url: &str, body: &str) -> Result<Value, String> {
    let (status, data) = crate::platform::net::request(
        "POST",
        url,
        "Accept: application/json\r\nContent-Type: application/x-www-form-urlencoded\r\n",
        body.as_bytes(),
    )?;
    let v = json::parse(&String::from_utf8_lossy(&data)).ok_or_else(|| format!("HTTP {status}"))?;
    Ok(v)
}

/// Starts a sign-in: the user opens `verification_uri` and types `user_code`.
pub fn start() -> Result<DeviceCode, String> {
    let v = form("https://github.com/login/device/code", &format!("client_id={CLIENT_ID}&scope=public_repo"))?;
    let s = |k: &str| v.str(k).map(str::to_owned).ok_or_else(|| v.str("error_description").unwrap_or(k).to_owned());
    Ok(DeviceCode {
        device_code: s("device_code")?,
        user_code: s("user_code")?,
        verification_uri: s("verification_uri")?,
        interval: v.num("interval").map_or(5, |n| n as u64),
    })
}

/// Asks once whether the user approved.
pub fn poll(code: &DeviceCode) -> Poll {
    let body = format!("client_id={CLIENT_ID}&device_code={}&grant_type=urn:ietf:params:oauth:grant-type:device_code", code.device_code);
    match form("https://github.com/login/oauth/access_token", &body) {
        Err(e) => Poll::Failed(e),
        Ok(v) => match (v.str("access_token"), v.str("error")) {
            (Some(t), _) => Poll::Token(t.to_owned()),
            (_, Some("authorization_pending" | "slow_down")) => Poll::Pending,
            (_, e) => Poll::Failed(v.str("error_description").or(e).unwrap_or("?").to_owned()),
        },
    }
}

/// Waits up to `tries` intervals for the approval.
pub fn wait(code: &DeviceCode, tries: u32) -> Poll {
    for i in 0..tries {
        if i > 0 {
            std::thread::sleep(Duration::from_secs(code.interval));
        }
        match poll(code) {
            Poll::Pending => continue,
            other => return other,
        }
    }
    Poll::Pending
}

/// The saved token, if the user signed in before.
pub fn saved_token() -> Option<String> {
    saved_secret(TARGET)
}

/// A secret kept in the Credential Manager under `target`.
pub fn saved_secret(target: &str) -> Option<String> {
    unsafe {
        let mut cred: *mut CREDENTIALW = std::ptr::null_mut();
        CredReadW(&HSTRING::from(target), CRED_TYPE_GENERIC, None, &mut cred).ok()?;
        let c = &*cred;
        let blob = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize);
        let token = String::from_utf8(blob.to_vec()).ok();
        CredFree(cred as *const _);
        token.filter(|t| !t.is_empty())
    }
}

/// Keeps the token for the next time.
pub fn save_token(token: &str) -> Result<(), String> {
    save_secret(TARGET, token)
}

/// Keeps a secret in the Credential Manager under `target`.
pub fn save_secret(name: &str, token: &str) -> Result<(), String> {
    let mut target: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let mut blob = token.as_bytes().to_vec();
    let cred = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_mut_ptr()),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    unsafe { CredWriteW(&cred, 0) }.map_err(|e| e.message())
}

/// Forgets the token (sign out).
pub fn forget_token() {
    forget_secret(TARGET);
}

/// Forgets a secret of the Credential Manager.
pub fn forget_secret(target: &str) {
    unsafe {
        let _ = CredDeleteW(&HSTRING::from(target), CRED_TYPE_GENERIC, None);
    }
}

/// A call to GitHub's API with the user's token.
fn api(token: &str, method: &str, path: &str, body: Option<String>) -> Result<(u32, Value), String> {
    let headers = format!(
        "Authorization: Bearer {token}\r\nAccept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28\r\nContent-Type: application/json\r\n"
    );
    let (status, data) = crate::platform::net::request(method, &format!("{API}{path}"), &headers, body.unwrap_or_default().as_bytes())?;
    let v = if data.is_empty() { Value::Null } else { json::parse(&String::from_utf8_lossy(&data)).unwrap_or(Value::Null) };
    Ok((status, v))
}

fn ok(r: Result<(u32, Value), String>, what: &str) -> Result<Value, String> {
    match r? {
        (200..=299, v) => Ok(v),
        (401, _) => Err(format!("{what}: the GitHub sign-in is no longer valid; sign in again")),
        (status, v) => Err(format!("{what}: HTTP {status} {}", v.str("message").unwrap_or_default())),
    }
}

/// A file of `repo` at `reference` (a branch or tag), if it is there.
fn raw(token: &str, repo: &str, path: &str, reference: &str) -> Option<String> {
    let headers =
        format!("Authorization: Bearer {token}\r\nAccept: application/vnd.github.raw+json\r\nX-GitHub-Api-Version: 2022-11-28\r\n");
    match crate::platform::net::request("GET", &format!("{API}/repos/{repo}/contents/{path}?ref={reference}"), &headers, &[]) {
        Ok((200, data)) => String::from_utf8(data).ok(),
        _ => None,
    }
}

/// A changed file put over the newest version when someone else changed the
/// same file since the version the contributor started from (`v<base>`).
fn rebase(token: &str, upstream: &str, base: &str, path: &str, ours: &[u8], choose: Chooser) -> Vec<u8> {
    let Ok(mine) = std::str::from_utf8(ours) else { return ours.to_vec() };
    if base.is_empty() {
        return ours.to_vec();
    }
    let (Some(old), Some(now)) = (raw(token, upstream, path, &format!("v{base}")), raw(token, upstream, path, "main")) else {
        return ours.to_vec();
    };
    if mine == old {
        return now.into_bytes();
    }
    if now == old {
        return ours.to_vec();
    }
    support::merge::merge3(&old, mine, &now, |o, t| choose(path, o, t)).0.into_bytes()
}

/// The signed-in user's login.
pub fn login(token: &str) -> Result<String, String> {
    let v = ok(api(token, "GET", "/user", None), "user")?;
    v.str("login").map(str::to_owned).ok_or_else(|| "user: no login".to_owned())
}

/// Sends a proposal to `upstream` ("owner/repo") as a pull request from the
/// user's fork (made once; the owner works on the repository itself).
/// Returns the pull request's address.
pub fn propose(token: &str, upstream: &str, p: &Proposal, title: &str, body: &str, choose: Chooser) -> Result<String, String> {
    let user = login(token)?;
    let (owner, name) = upstream.split_once('/').ok_or("bad repository")?;
    let repo = if user.eq_ignore_ascii_case(owner) {
        upstream.to_owned()
    } else {
        ok(api(token, "POST", &format!("/repos/{upstream}/forks"), Some("{}".into())), "fork")?;
        let fork = format!("{user}/{name}");
        // GitHub makes the fork in the background.
        for _ in 0..15 {
            if matches!(api(token, "GET", &format!("/repos/{fork}/branches/main"), None), Ok((200, _))) {
                break;
            }
            std::thread::sleep(Duration::from_secs(2));
        }
        let _ = api(token, "POST", &format!("/repos/{fork}/merge-upstream"), Some(r#"{"branch":"main"}"#.into()));
        fork
    };
    let head = ok(api(token, "GET", &format!("/repos/{upstream}/git/ref/heads/main"), None), "main")?;
    let sha = head.get("object").and_then(|o| o.str("sha")).ok_or("main: no commit")?.to_owned();
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let branch = format!("proposal-{secs}");
    let make = format!(r#"{{"ref":"refs/heads/{branch}","sha":"{sha}"}}"#);
    ok(api(token, "POST", &format!("/repos/{repo}/git/refs"), Some(make)), "branch")?;
    let message = json::quote(title);
    let existing = |path: &str| -> Option<String> {
        match api(token, "GET", &format!("/repos/{repo}/contents/{path}?ref={branch}"), None) {
            Ok((200, v)) => v.str("sha").map(str::to_owned),
            _ => None,
        }
    };
    for f in &p.files {
        let data = rebase(token, upstream, &p.base_version, &f.path, &f.data, choose);
        let sha = existing(&f.path).map_or(String::new(), |s| format!(r#","sha":"{s}""#));
        let put = format!(r#"{{"message":{message},"content":"{}","branch":"{branch}"{sha}}}"#, json::base64(&data));
        ok(api(token, "PUT", &format!("/repos/{repo}/contents/{}", f.path), Some(put)), &f.path)?;
    }
    for path in &p.deleted {
        let Some(sha) = existing(path) else { continue };
        let del = format!(r#"{{"message":{message},"sha":"{sha}","branch":"{branch}"}}"#);
        ok(api(token, "DELETE", &format!("/repos/{repo}/contents/{path}"), Some(del)), path)?;
    }
    let head = if repo == upstream { branch } else { format!("{user}:{branch}") };
    let pr = format!(
        r#"{{"title":{},"head":"{head}","base":"main","body":{},"maintainer_can_modify":true}}"#,
        json::quote(title),
        json::quote(body)
    );
    let v = ok(api(token, "POST", &format!("/repos/{upstream}/pulls"), Some(pr)), "pull request")?;
    v.str("html_url").map(str::to_owned).ok_or_else(|| "pull request: no address".to_owned())
}

/// Where a proposal stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Open,
    Merged,
    Closed,
}

/// One of the user's proposals.
#[derive(Clone, Debug)]
pub struct Sent {
    pub number: u64,
    pub title: String,
    pub state: State,
    /// The last comment of someone else (the maintainers' answer), if any.
    pub answer: String,
}

/// The pull requests the signed-in user opened on `upstream`, newest first.
pub fn proposals(token: &str, upstream: &str) -> Result<(String, Vec<Sent>), String> {
    let user = login(token)?;
    let list = ok(api(token, "GET", &format!("/repos/{upstream}/pulls?state=all&per_page=100"), None), "pull requests")?;
    let Value::Arr(items) = list else { return Ok((user, Vec::new())) };
    let mut out = Vec::new();
    for pr in items.iter().filter(|p| p.get("user").and_then(|u| u.str("login")).is_some_and(|l| l.eq_ignore_ascii_case(&user))) {
        let number = pr.num("number").unwrap_or(0.0) as u64;
        let state = match (pr.str("state"), pr.get("merged_at")) {
            (Some("open"), _) => State::Open,
            (_, Some(Value::Str(_))) => State::Merged,
            _ => State::Closed,
        };
        let mut answer = String::new();
        if let Ok((200, Value::Arr(comments))) =
            api(token, "GET", &format!("/repos/{upstream}/issues/{number}/comments?per_page=100"), None)
            && let Some(c) =
                comments.iter().rev().find(|c| c.get("user").and_then(|u| u.str("login")).is_some_and(|l| !l.eq_ignore_ascii_case(&user)))
        {
            answer = c.str("body").unwrap_or_default().trim().to_owned();
        }
        out.push(Sent { number, title: pr.str("title").unwrap_or_default().to_owned(), state, answer });
    }
    Ok((user, out))
}

/// Title and description of the pull request for a proposal.
pub fn describe(p: &Proposal) -> (String, String) {
    let ids: Vec<String> = p
        .files
        .iter()
        .filter(|f| f.path.ends_with(".bo"))
        .map(|f| f.path.rsplit('/').next().unwrap_or_default().trim_end_matches(".bo").to_owned())
        .collect();
    let title = format!("Propose {}", ids.join(", "));
    let mut body = format!("Proposed from Build Order Studio {}.\n\n", p.app_version);
    body += &format!("- Contributor: {}\n- Base version: {}\n- Files:\n", p.contributor, p.base_version);
    for f in &p.files {
        body += &format!("  - `{}`\n", f.path);
    }
    if !p.comment.is_empty() {
        body += &format!("\n{}\n", p.comment);
    }
    (title, body)
}
