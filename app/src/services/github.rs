//! GitHub sign-in (device flow) and proposals to the official database by
//! pull request. The client id is
//! public; the user's token is kept in the Windows Credential Manager.

use std::fmt;
use std::fmt::Write as _;
use std::time::Duration;

use buildorder::proposal::Proposal;
use support::json::{self, Value};

use crate::platform::{credentials, net};

/// The OAuth app "Build Order Studio" (device flow enabled).
pub(crate) const CLIENT_ID: &str = "Ov23liyygOvwYDj3YoDt";
/// Name of the token in the Credential Manager.
const TARGET: &str = "BuildOrderStudio/github";
/// Asked when both sides changed the same lines of a file, given its path,
/// our lines and theirs: whether to keep ours.
pub(crate) type Chooser<'a> = &'a mut dyn FnMut(&str, &[&str], &[&str]) -> bool;
const API: &str = "https://api.github.com";

/// Why a call to GitHub failed.
#[derive(Debug)]
pub(crate) enum Error {
    /// GitHub could not be reached.
    Net(net::Error),
    /// An answer that is not JSON, with its HTTP status.
    NotJson(u32),
    /// The sign-in could not start; what GitHub says about it.
    SignIn(String),
    /// The saved token is no longer accepted. `step` is what was being done.
    SignInExpired { step: String },
    /// GitHub turned a step down.
    Refused { step: String, status: u32, message: String },
    /// An answer without the field a step needs.
    Missing { step: &'static str, what: &'static str },
    /// The repository is not written `owner/repo`.
    BadRepository,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Net(e) => e.fmt(f),
            Error::NotJson(status) => write!(f, "HTTP {status}"),
            Error::SignIn(text) => f.write_str(text),
            Error::SignInExpired { step } => write!(f, "{step}: the GitHub sign-in is no longer valid; sign in again"),
            Error::Refused { step, status, message } => write!(f, "{step}: HTTP {status} {message}"),
            Error::Missing { step, what } => write!(f, "{step}: no {what}"),
            Error::BadRepository => f.write_str("bad repository"),
        }
    }
}

impl std::error::Error for Error {}

impl From<net::Error> for Error {
    fn from(e: net::Error) -> Self {
        Error::Net(e)
    }
}

/// What GitHub gives to start a sign-in: the code the user types.
#[derive(Clone, Debug)]
#[expect(clippy::struct_field_names, reason = "the fields keep the names of GitHub's answer")]
pub(crate) struct DeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub interval: u64,
}

/// The answer while waiting for the user to approve.
#[derive(Debug)]
pub(crate) enum Poll {
    Token(String),
    Pending,
    Failed(Error),
}

/// Sends a form and reads the JSON answer.
fn form(url: &str, body: &str) -> Result<Value, Error> {
    let r = net::request("POST", url, "Accept: application/json\r\nContent-Type: application/x-www-form-urlencoded\r\n", body.as_bytes())?;
    json::parse(&String::from_utf8_lossy(&r.body)).map_err(|_| Error::NotJson(r.status))
}

/// Starts a sign-in: the user opens `verification_uri` and types `user_code`.
pub(crate) fn start() -> Result<DeviceCode, Error> {
    let v = form("https://github.com/login/device/code", &format!("client_id={CLIENT_ID}&scope=public_repo"))?;
    let s = |k: &str| v.str(k).map(str::to_owned).ok_or_else(|| Error::SignIn(v.str("error_description").unwrap_or(k).to_owned()));
    Ok(DeviceCode {
        device_code: s("device_code")?,
        user_code: s("user_code")?,
        verification_uri: s("verification_uri")?,
        interval: v.number("interval").map_or(5, |n| n as u64),
    })
}

/// Asks once whether the user approved.
pub(crate) fn poll(code: &DeviceCode) -> Poll {
    let body = format!("client_id={CLIENT_ID}&device_code={}&grant_type=urn:ietf:params:oauth:grant-type:device_code", code.device_code);
    match form("https://github.com/login/oauth/access_token", &body) {
        Err(e) => Poll::Failed(e),
        Ok(v) => match (v.str("access_token"), v.str("error")) {
            (Some(t), _) => Poll::Token(t.to_owned()),
            (_, Some("authorization_pending" | "slow_down")) => Poll::Pending,
            (_, e) => Poll::Failed(Error::SignIn(v.str("error_description").or(e).unwrap_or("?").to_owned())),
        },
    }
}

/// Waits up to `tries` intervals for the approval.
pub(crate) fn wait(code: &DeviceCode, tries: u32) -> Poll {
    for i in 0..tries {
        if i > 0 {
            std::thread::sleep(Duration::from_secs(code.interval));
        }
        match poll(code) {
            Poll::Pending => {}
            other => return other,
        }
    }
    Poll::Pending
}

/// The saved token, if the user signed in before.
pub(crate) fn saved_token() -> Option<String> {
    credentials::load(TARGET)
}

/// Keeps the token for the next time.
pub(crate) fn save_token(token: &str) -> windows::core::Result<()> {
    credentials::save(TARGET, token)
}

/// Forgets the token (sign out).
pub(crate) fn forget_token() {
    credentials::forget(TARGET);
}

/// GitHub's answer to a call: its HTTP status and the JSON body (`Null` if none).
struct Answer {
    status: u32,
    body: Value,
}

impl Answer {
    /// The body if the call went well, else the error, naming the `step` it belongs to.
    fn ok(self, step: &str) -> Result<Value, Error> {
        match self.status {
            200..=299 => Ok(self.body),
            401 => Err(Error::SignInExpired { step: step.to_owned() }),
            status => {
                let message = self.body.str("message").unwrap_or_default().to_owned();
                Err(Error::Refused { step: step.to_owned(), status, message })
            }
        }
    }
}

/// A call to GitHub's API with the user's token.
fn api(token: &str, method: &str, path: &str, body: Option<&str>) -> Result<Answer, Error> {
    let headers = format!(
        "Authorization: Bearer {token}\r\nAccept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28\r\nContent-Type: application/json\r\n"
    );
    let r = net::request(method, &format!("{API}{path}"), &headers, body.unwrap_or_default().as_bytes())?;
    let body = if r.body.is_empty() { Value::Null } else { json::parse(&String::from_utf8_lossy(&r.body)).unwrap_or(Value::Null) };
    Ok(Answer { status: r.status, body })
}

/// A file of `repo` at `reference` (a branch or tag), if it is there.
fn raw(token: &str, repo: &str, path: &str, reference: &str) -> Option<String> {
    let headers =
        format!("Authorization: Bearer {token}\r\nAccept: application/vnd.github.raw+json\r\nX-GitHub-Api-Version: 2022-11-28\r\n");
    let r = net::request("GET", &format!("{API}/repos/{repo}/contents/{path}?ref={reference}"), &headers, &[]).ok()?;
    if r.status == 200 { String::from_utf8(r.body).ok() } else { None }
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
    support::merge::merge3(&old, mine, &now, |o, t| choose(path, o, t)).text.into_bytes()
}

/// The signed-in user's login.
pub(crate) fn login(token: &str) -> Result<String, Error> {
    let v = api(token, "GET", "/user", None)?.ok("user")?;
    v.str("login").map(str::to_owned).ok_or(Error::Missing { step: "user", what: "login" })
}

/// Sends a proposal to `upstream` ("owner/repo") as a pull request from the
/// user's fork (made once; the owner works on the repository itself).
/// Returns the pull request's address.
pub(crate) fn propose(token: &str, upstream: &str, p: &Proposal, request: &PullRequest, choose: Chooser) -> Result<String, Error> {
    let user = login(token)?;
    let (owner, name) = upstream.split_once('/').ok_or(Error::BadRepository)?;
    let repo = if user.eq_ignore_ascii_case(owner) {
        upstream.to_owned()
    } else {
        api(token, "POST", &format!("/repos/{upstream}/forks"), Some("{}"))?.ok("fork")?;
        let fork = format!("{user}/{name}");
        // GitHub makes the fork in the background.
        for _ in 0..15 {
            if matches!(api(token, "GET", &format!("/repos/{fork}/branches/main"), None), Ok(a) if a.status == 200) {
                break;
            }
            std::thread::sleep(Duration::from_secs(2));
        }
        let _ = api(token, "POST", &format!("/repos/{fork}/merge-upstream"), Some(r#"{"branch":"main"}"#));
        fork
    };
    let head = api(token, "GET", &format!("/repos/{upstream}/git/ref/heads/main"), None)?.ok("main")?;
    let sha = head.get("object").and_then(|o| o.str("sha")).ok_or(Error::Missing { step: "main", what: "commit" })?.to_owned();
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let branch = format!("proposal-{secs}");
    let make = format!(r#"{{"ref":"refs/heads/{branch}","sha":"{sha}"}}"#);
    api(token, "POST", &format!("/repos/{repo}/git/refs"), Some(&make))?.ok("branch")?;
    let message = json::quote(&request.title);
    let existing = |path: &str| -> Option<String> {
        let a = api(token, "GET", &format!("/repos/{repo}/contents/{path}?ref={branch}"), None).ok()?;
        if a.status == 200 { a.body.str("sha").map(str::to_owned) } else { None }
    };
    for f in &p.files {
        let data = rebase(token, upstream, &p.base_version, &f.path, &f.data, choose);
        let sha = existing(&f.path).map_or(String::new(), |s| format!(r#","sha":"{s}""#));
        let put = format!(r#"{{"message":{message},"content":"{}","branch":"{branch}"{sha}}}"#, json::base64(&data));
        api(token, "PUT", &format!("/repos/{repo}/contents/{}", f.path), Some(&put))?.ok(&f.path)?;
    }
    for path in &p.deleted {
        let Some(sha) = existing(path) else { continue };
        let del = format!(r#"{{"message":{message},"sha":"{sha}","branch":"{branch}"}}"#);
        api(token, "DELETE", &format!("/repos/{repo}/contents/{path}"), Some(&del))?.ok(path)?;
    }
    let head = if repo == upstream { branch } else { format!("{user}:{branch}") };
    let pr = format!(
        r#"{{"title":{},"head":"{head}","base":"main","body":{},"maintainer_can_modify":true}}"#,
        json::quote(&request.title),
        json::quote(&request.body)
    );
    let v = api(token, "POST", &format!("/repos/{upstream}/pulls"), Some(&pr))?.ok("pull request")?;
    v.str("html_url").map(str::to_owned).ok_or(Error::Missing { step: "pull request", what: "address" })
}

/// Where a proposal stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    Open,
    Merged,
    Closed,
}

/// One of the user's proposals.
#[derive(Clone, Debug)]
pub(crate) struct Sent {
    pub number: u64,
    pub title: String,
    pub state: State,
    /// The last comment of someone else (the maintainers' answer), if any.
    pub answer: String,
}

/// The proposals of a contributor.
pub(crate) struct Proposals {
    /// Who sent them.
    pub user: String,
    /// Newest first.
    pub sent: Vec<Sent>,
}

/// The pull requests the signed-in user opened on `upstream`, newest first.
pub(crate) fn proposals(token: &str, upstream: &str) -> Result<Proposals, Error> {
    let user = login(token)?;
    let list = api(token, "GET", &format!("/repos/{upstream}/pulls?state=all&per_page=100"), None)?.ok("pull requests")?;
    let Value::Array(items) = list else { return Ok(Proposals { user, sent: Vec::new() }) };
    let mut sent = Vec::new();
    for pr in items.iter().filter(|p| p.get("user").and_then(|u| u.str("login")).is_some_and(|l| l.eq_ignore_ascii_case(&user))) {
        let number = pr.number("number").unwrap_or(0.0) as u64;
        let state = match (pr.str("state"), pr.get("merged_at")) {
            (Some("open"), _) => State::Open,
            (_, Some(Value::String(_))) => State::Merged,
            _ => State::Closed,
        };
        let mut answer = String::new();
        if let Ok(Answer { status: 200, body: Value::Array(comments) }) =
            api(token, "GET", &format!("/repos/{upstream}/issues/{number}/comments?per_page=100"), None)
            && let Some(c) =
                comments.iter().rev().find(|c| c.get("user").and_then(|u| u.str("login")).is_some_and(|l| !l.eq_ignore_ascii_case(&user)))
        {
            c.str("body").unwrap_or_default().trim().clone_into(&mut answer);
        }
        sent.push(Sent { number, title: pr.str("title").unwrap_or_default().to_owned(), state, answer });
    }
    Ok(Proposals { user, sent })
}

/// Title and description of a pull request.
pub(crate) struct PullRequest {
    pub title: String,
    pub body: String,
}

/// The pull request for a proposal, in words.
pub(crate) fn describe(p: &Proposal) -> PullRequest {
    let ids: Vec<String> = p
        .files
        .iter()
        .filter(|f| std::path::Path::new(&f.path).extension().is_some_and(|e| e.eq_ignore_ascii_case("bo")))
        .map(|f| f.path.rsplit('/').next().unwrap_or_default().trim_end_matches(".bo").to_owned())
        .collect();
    let title = format!("Propose {}", ids.join(", "));
    let mut body = format!("Proposed from Build Order Studio {}.\n\n", p.app_version);
    let _ = write!(body, "- Contributor: {}\n- Base version: {}\n- Files:\n", p.contributor, p.base_version);
    for f in &p.files {
        let _ = writeln!(body, "  - `{}`", f.path);
    }
    if !p.comment.is_empty() {
        let _ = write!(body, "\n{}\n", p.comment);
    }
    PullRequest { title, body }
}
