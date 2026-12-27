//! Proposals to the official database: to a file and from one, or straight to
//! GitHub with the user's account or a collaborator key.

use std::fmt::Write as _;
use std::path::PathBuf;

use buildorder::proposal::Proposal;
use buildorder_store::{checkout, database};
use windows::Win32::Foundation::HWND;

use super::deferred::pick_database;
use crate::app::with_app;
use crate::i18n::fill;
use crate::platform::dialogs::{self, FileType, show_error};
use crate::platform::{clipboard, credentials, launch};
use crate::services::github::{self, Poll, State};
use crate::services::{keys, official};
use crate::settings;
use crate::strings as s;

/// Asks where to save the open build order as a proposal file.
pub(super) fn export(hwnd: HWND) {
    let t = s::tr();
    let Some(path) = with_app(|app| app.bo_doc().map(|d| d.path.clone())).flatten() else { return };
    let contributor = checkout::default_contributor();
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let request = dialogs::Save {
        title: t.proposal_export_title,
        types: &[FileType { name: t.proposal_filter, pattern: "*.bop" }],
        extension: "bop",
        folder: &settings::library_dir(),
        name: &format!("{contributor}-{stem}-{}.bop", checkout::today()),
    };
    if let Some(out) = dialogs::save(hwnd, &request) {
        let text = match checkout::export_build_order(&path, &out, &contributor) {
            Ok(n) => fill(t.proposal_exported, &[&n]),
            Err(e) => e.to_string(),
        };
        with_app(|app| app.set_notice(text));
    }
}

/// Asks for a proposal file and the database copy it goes into.
pub(super) fn import(hwnd: HWND) {
    let t = s::tr();
    let request = dialogs::Open {
        title: t.proposal_import_title,
        button: t.proposal_import_button,
        types: &[FileType { name: t.proposal_filter, pattern: "*.bop" }],
        start: &settings::library_dir(),
    };
    let Some(file) = dialogs::open(hwnd, &request) else { return };
    let read = std::fs::read(&file).map_err(checkout::Error::from).and_then(|bytes| Ok(Proposal::from_bytes(&bytes)?));
    let proposal = match read {
        Ok(p) => p,
        Err(e) => {
            show_error(&e.to_string());
            return;
        }
    };
    let Some(root) = pick_database(hwnd) else { return };
    let text = format!("{}\n\n{}", checkout::describe(&proposal, &root), t.proposal_confirm);
    if dialogs::confirm(hwnd, t.proposal_import_title, &text) {
        let notice = match checkout::apply(&proposal, &root) {
            Ok(()) => t.proposal_imported.to_owned(),
            Err(e) => e.to_string(),
        };
        with_app(|app| app.set_notice(notice));
    }
}

/// Sends the open build order as a pull request from the user's account.
pub(super) fn send_with_github(hwnd: HWND) {
    let t = s::tr();
    let Some(OpenProposal { mut proposal, root }) = open_proposal() else { return };
    let Some(token) = github::saved_token().or_else(|| sign_in(hwnd)) else { return };
    if let Ok(login) = github::login(&token) {
        proposal.contributor = login;
    }
    let request = github::describe(&proposal);
    let text = fill(t.propose_confirm, &[&request.title, &checkout::describe(&proposal, &root)]);
    if !dialogs::confirm(hwnd, t.propose_title, &text) {
        return;
    }
    let mut keep_ours = |path: &str, mine: &[&str], theirs: &[&str]| {
        dialogs::ask(hwnd, t.propose_title, &fill(t.propose_conflict, &[&path, &mine.join("\n"), &theirs.join("\n")]))
    };
    match github::propose(&token, official::REPO, &proposal, &request, &mut keep_ours) {
        Ok(url) => sent(&url),
        Err(e) => {
            forget_expired(&e);
            show_error(&e.to_string());
        }
    }
}

/// Sends the open build order with a collaborator key.
pub(super) fn send_with_key(hwnd: HWND) {
    let t = s::tr();
    let Some(OpenProposal { proposal, root }) = open_proposal() else { return };
    let Some(code) = key_code(hwnd) else { return };
    let title = github::describe(&proposal).title;
    if !dialogs::confirm(hwnd, t.key_title, &fill(t.propose_key_confirm, &[&title, &checkout::describe(&proposal, &root)])) {
        return;
    }
    match keys::propose(&code, &proposal) {
        Ok(url) => sent(&url),
        Err(e) => {
            if matches!(e, keys::Error::Refused(_)) {
                credentials::forget(keys::TARGET);
            }
            show_error(&e.to_string());
        }
    }
}

/// Opens the pull request just made and says so.
fn sent(url: &str) {
    launch::open_url(url);
    with_app(|app| app.set_notice(fill(s::tr().propose_sent, &[&url])));
}

/// Forgets the saved token if GitHub no longer accepts it.
fn forget_expired(e: &github::Error) {
    if matches!(e, github::Error::SignInExpired { .. }) {
        github::forget_token();
    }
}

/// Lists the user's proposals and where they stand: those of their key, or
/// those of their GitHub account.
pub(super) fn show_mine(hwnd: HWND) {
    let t = s::tr();
    if github::saved_token().is_none()
        && let Some(code) = credentials::load(keys::TARGET)
    {
        let text = match keys::proposals(&code) {
            Ok(mine) => list(&mine, usize::MAX),
            Err(e) => e.to_string(),
        };
        dialogs::inform(hwnd, t.key_title, &text);
        return;
    }
    let Some(token) = github::saved_token().or_else(|| sign_in(hwnd)) else { return };
    let mine = match github::proposals(&token, official::REPO) {
        Ok(mine) => mine,
        Err(e) => {
            forget_expired(&e);
            show_error(&e.to_string());
            return;
        }
    };
    let text = format!("{}\n\n{}", list(&mine, 15), t.my_proposals_open);
    if dialogs::offer(hwnd, t.cmd_my_proposals.replace('&', "").trim_end_matches('…'), &text) {
        launch::open_url(&format!("https://github.com/{}/pulls?q=is%3Apr+author%3A{}", official::REPO, mine.user));
    }
}

/// The newest proposals in words, with the maintainers' last answer to each.
fn list(mine: &github::Proposals, most: usize) -> String {
    let t = s::tr();
    let mut text = fill(t.my_proposals_head, &[&mine.user, &mine.sent.len()]);
    for p in mine.sent.iter().take(most) {
        let state = match p.state {
            State::Open => t.proposal_open,
            State::Merged => t.proposal_merged,
            State::Closed => t.proposal_closed,
        };
        let _ = write!(text, "\n\n#{} {} — {state}", p.number, p.title);
        if !p.answer.is_empty() {
            let short: String = p.answer.chars().take(200).collect();
            let _ = write!(text, "\n    “{short}”");
        }
    }
    text
}

/// Signs in to GitHub: shows the code (also copied), opens the page where it
/// is typed and waits for the approval. Returns the token, kept for next time.
pub(super) fn sign_in(hwnd: HWND) -> Option<String> {
    let t = s::tr();
    let code = match github::start() {
        Ok(c) => c,
        Err(e) => {
            show_error(&e.to_string());
            return None;
        }
    };
    clipboard::set_text(&code.user_code);
    launch::open_url(&code.verification_uri);
    let mut text = fill(t.github_code, &[&code.user_code, &code.verification_uri]);
    while dialogs::go_on(hwnd, t.github_title, &text) {
        match github::wait(&code, 3) {
            Poll::Token(token) => {
                if let Err(e) = github::save_token(&token) {
                    show_error(&e.message());
                }
                let who = github::login(&token).unwrap_or_default();
                with_app(|app| app.set_notice(fill(t.github_signed_in, &[&who])));
                return Some(token);
            }
            Poll::Pending => text = fill(t.github_waiting, &[&code.user_code, &code.verification_uri]),
            Poll::Failed(e) => {
                show_error(&e.to_string());
                return None;
            }
        }
    }
    None
}

/// The open build order as a proposal, and the database copy it is in.
struct OpenProposal {
    proposal: Proposal,
    root: PathBuf,
}

/// The open build order as a proposal to the official database, after
/// checking it is saved and in a copy of Build Order Base.
fn open_proposal() -> Option<OpenProposal> {
    let t = s::tr();
    let (path, dirty) = with_app(|app| app.bo_doc().map(|d| (d.path.clone(), d.dirty))).flatten()?;
    if dirty {
        show_error(t.rename_save_first);
        return None;
    }
    let Some(root) = checkout::database_root(&path) else {
        show_error(t.help_needs_copy);
        return None;
    };
    let is_official = std::fs::read_to_string(root.join(database::MANIFEST))
        .ok()
        .and_then(|text| database::Manifest::parse(&text).ok())
        .is_some_and(|m| m.id == official::ID);
    if !is_official {
        show_error(t.propose_not_official);
        return None;
    }
    match checkout::build_order_proposal(&path, &checkout::default_contributor()) {
        Ok(proposal) => Some(OpenProposal { proposal, root }),
        Err(e) => {
            show_error(&e.to_string());
            None
        }
    }
}

/// The saved key, or one copied now from the maintainer's message.
fn key_code(hwnd: HWND) -> Option<String> {
    let t = s::tr();
    if let Some(code) = credentials::load(keys::TARGET) {
        return Some(code);
    }
    while dialogs::go_on(hwnd, t.key_title, t.key_paste) {
        let code = clipboard::text().unwrap_or_default();
        if keys::split(&code).is_some() {
            let code = code.trim().to_owned();
            if let Err(e) = credentials::save(keys::TARGET, &code) {
                show_error(&e.message());
            }
            return Some(code);
        }
        show_error(t.key_bad);
    }
    None
}
