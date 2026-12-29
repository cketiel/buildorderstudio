//! What the Players space asks for, on background threads: the rankings, the games of an account and their replays.
//!
//! Each question is answered with a [`News`], which waits for the window after [`WM_PLAYERS`]. The rankings are
//! kept in `%APPDATA%\Build Order Studio\players`, so the space works without a connection. Questions to the same
//! server go one at a time, with a pause between them.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use players::battlenet::{self, Profile, Toon};
use players::bsl;
use players::game::{Game, Server};
use players::shieldbattery::{self, Ladder, Query};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::platform::{game_port, net};
use crate::settings;

/// Posted to the window when there is some news.
pub(crate) const WM_PLAYERS: u32 = WM_APP + 4;

/// Rankings older than this are downloaded again.
const FRESH: Duration = Duration::from_secs(12 * 60 * 60);
/// The site takes 20 questions a minute.
const SITE_PAUSE: Duration = Duration::from_millis(600);
/// The game asks its own servers: it is not hurried.
const GAME_PAUSE: Duration = Duration::from_millis(250);
/// Status of a server that is asked too much.
const TOO_MANY_REQUESTS: u32 = 429;

/// Why something could not be known.
#[derive(Debug)]
pub(crate) enum Error {
    /// The game is not open.
    GameClosed,
    /// The game is open and does not answer: it is not signed in to Battle.net.
    GameSilent,
    /// Too many questions in a short time.
    Busy,
    /// The server could not be reached, or refused.
    Net(net::Error),
    /// The answer is not what was asked for.
    Answer(players::AnswerError),
    /// The replay is not kept any more.
    NoReplay,
    /// The file could not be read or written.
    Io(std::io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let t = crate::strings::tr();
        match self {
            Error::GameClosed => f.write_str(t.players_game_closed),
            Error::GameSilent => f.write_str(t.players_game_silent),
            Error::Busy => f.write_str(t.players_busy),
            Error::Net(e) => e.fmt(f),
            Error::Answer(e) => e.fmt(f),
            Error::NoReplay => f.write_str(t.players_no_replay),
            Error::Io(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

impl From<net::Error> for Error {
    fn from(e: net::Error) -> Self {
        if matches!(e, net::Error::Status(TOO_MANY_REQUESTS)) { Error::Busy } else { Error::Net(e) }
    }
}

impl From<players::AnswerError> for Error {
    fn from(e: players::AnswerError) -> Self {
        Error::Answer(e)
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

/// The rankings, and when they were downloaded.
#[derive(Default)]
pub(crate) struct Rankings {
    pub bsl: Vec<bsl::Player>,
    pub ladder: Ladder,
    /// The ladder of the season before: a season that has just begun has hardly anyone.
    pub previous: Ladder,
    /// The oldest of the downloads.
    pub date: Option<SystemTime>,
    /// Why some of them could not be downloaded.
    pub problem: Option<Error>,
}

/// What a file is downloaded for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Purpose {
    /// To show it.
    Open,
    /// To leave it where the user said.
    Keep,
}

/// An answer for the window.
pub(crate) enum News {
    Rankings(Box<Rankings>),
    /// Some games of an account of `ShieldBattery`.
    Page {
        query: Query,
        result: Result<shieldbattery::Page, Error>,
    },
    /// An account of Battle.net, by the nick asked for; none when nobody has it.
    Profile {
        toon: Toon,
        result: Result<Option<Profile>, Error>,
    },
    Replay {
        purpose: Purpose,
        result: Result<PathBuf, Error>,
    },
}

/// The window the news goes to.
#[derive(Clone, Copy)]
pub(crate) struct Window(isize);

impl Window {
    pub(crate) fn new(hwnd: HWND) -> Self {
        Self(hwnd.0 as isize)
    }
}

static NEWS: Mutex<Vec<News>> = Mutex::new(Vec::new());

/// The news that arrived since the last time.
pub(crate) fn take_news() -> Vec<News> {
    std::mem::take(&mut NEWS.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Works something out on another thread.
fn run(window: Window, work: impl FnOnce() -> News + Send + 'static) {
    std::thread::spawn(move || {
        let news = work();
        NEWS.lock().unwrap_or_else(PoisonError::into_inner).push(news);
        // SAFETY: posting a message has no memory requirements; a closed window just drops it.
        unsafe {
            let _ = PostMessageW(Some(HWND(window.0 as *mut _)), WM_PLAYERS, WPARAM(0), LPARAM(0));
        }
    });
}

/// Asks the site one question at a time.
fn ask_site(url: &str) -> Result<Vec<u8>, Error> {
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let answer = net::get(url, "application/json");
    std::thread::sleep(SITE_PAUSE);
    Ok(answer?)
}

/// Asks the game one question at a time.
fn ask_game(path: &str) -> Result<Vec<u8>, Error> {
    /// The port the game answered on last.
    static PORT: Mutex<Option<u16>> = Mutex::new(None);
    let mut known = PORT.lock().unwrap_or_else(PoisonError::into_inner);
    let ports = game_port::candidates();
    if ports.is_empty() {
        *known = None;
        return Err(Error::GameClosed);
    }
    let port = match *known {
        Some(port) if ports.contains(&port) => port,
        // The game listens on some more ports, for other things.
        _ => ports.into_iter().find(|p| net::ask_game(*p, battlenet::GATEWAYS_PATH).is_ok()).ok_or(Error::GameSilent)?,
    };
    *known = Some(port);
    let answer = net::ask_game(port, path).map_err(|_| Error::GameSilent);
    std::thread::sleep(GAME_PAUSE);
    answer
}

// --- The rankings ------------------------------------------------------------------------

/// How the rankings are looked for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Refresh {
    /// Only those kept on this PC.
    Never,
    /// Those kept, unless they are old.
    IfOld,
    /// Downloaded again.
    Always,
}

fn folder() -> PathBuf {
    settings::data_dir().join("players")
}

/// Asks for the rankings.
pub(crate) fn load_rankings(window: Window, refresh: Refresh) {
    run(window, move || News::Rankings(Box::new(rankings(refresh))));
}

fn rankings(refresh: Refresh) -> Rankings {
    let mut all = Rankings::default();
    let mut dates = Vec::new();
    match ranking("bsl.json", bsl::RANKING_URL, refresh, bsl::ranking) {
        Ok(kept) => {
            all.bsl = kept.value;
            dates.push(kept.date);
            all.problem = kept.problem;
        }
        Err(e) => all.problem = Some(e),
    }
    match ranking("shieldbattery.json", shieldbattery::LADDER_URL, refresh, Ladder::read) {
        Ok(kept) => {
            all.ladder = kept.value;
            dates.push(kept.date);
            all.problem = all.problem.or(kept.problem);
        }
        Err(e) => all.problem = all.problem.or(Some(e)),
    }
    if let Some(url) = all.ladder.previous_url() {
        // It does not change: each season has its file. Without it, some players have no rating.
        let name = format!("shieldbattery-{}.json", url.rsplit('/').next().unwrap_or_default());
        let refresh = if refresh == Refresh::Never { Refresh::Never } else { Refresh::IfOld };
        if let Ok(kept) = ranking(&name, &url, refresh, Ladder::read) {
            all.previous = kept.value;
        }
    }
    all.date = dates.into_iter().min();
    all
}

/// A ranking, and when it was downloaded.
struct Kept<T> {
    value: T,
    date: SystemTime,
    /// Why it is not a newer one.
    problem: Option<Error>,
}

/// The ranking kept in a file, or downloaded again.
fn ranking<T>(file: &str, url: &str, refresh: Refresh, read: fn(&[u8]) -> Result<T, players::AnswerError>) -> Result<Kept<T>, Error> {
    let path = folder().join(file);
    let on_disk = || -> Result<Kept<T>, Error> {
        let date = std::fs::metadata(&path)?.modified()?;
        Ok(Kept { value: read(&std::fs::read(&path)?)?, date, problem: None })
    };
    let kept = on_disk();
    let is_old = |date: SystemTime| date.elapsed().is_ok_and(|age| age > FRESH);
    let enough = match refresh {
        Refresh::Never => true,
        Refresh::IfOld => kept.as_ref().is_ok_and(|k| !is_old(k.date)),
        Refresh::Always => false,
    };
    if enough {
        return kept;
    }
    let download = || -> Result<Kept<T>, Error> {
        let answer = ask_site(url)?;
        let value = read(&answer)?;
        // Without the file, the ranking is only downloaded again the next time.
        let _ = std::fs::create_dir_all(folder()).and_then(|()| std::fs::write(&path, &answer));
        Ok(Kept { value, date: SystemTime::now(), problem: None })
    };
    match (download(), kept) {
        (Err(e), Ok(kept)) => Ok(Kept { problem: Some(e), ..kept }),
        (result, _) => result,
    }
}

// --- The accounts ------------------------------------------------------------------------

/// Asks for some games of an account of `ShieldBattery`.
pub(crate) fn load_page(window: Window, query: Query) {
    run(window, move || {
        let result = ask_site(&query.url()).and_then(|answer| Ok(shieldbattery::games(&answer, &query.account)?));
        News::Page { query, result }
    });
}

/// Asks the game for the account of a nick.
pub(crate) fn load_profile(window: Window, toon: Toon) {
    run(window, move || {
        let result = ask_game(&toon.profile_path()).and_then(|answer| Ok(battlenet::profile(&answer)?));
        News::Profile { toon, result }
    });
}

// --- The replays -------------------------------------------------------------------------

/// Where the replays that are only opened go.
pub(crate) fn replays_folder() -> PathBuf {
    folder().join("replays")
}

/// Asks for the replay of a game, to leave it in `path`.
pub(crate) fn load_replay(window: Window, game: Game, path: PathBuf, purpose: Purpose) {
    run(window, move || {
        // One opened before is still there.
        let is_there = purpose == Purpose::Open && path.is_file();
        let result = if is_there { Ok(()) } else { download_replay(&game, &path) };
        News::Replay { purpose, result: result.map(|()| path) }
    });
}

fn download_replay(game: &Game, path: &Path) -> Result<(), Error> {
    let bytes = match game.server {
        Server::ShieldBattery => {
            // The address of the list is only good for a day.
            if let Some(bytes) = game.replay.as_ref().and_then(|url| net::get(url, "*/*").ok()) {
                bytes
            } else {
                let url = shieldbattery::replay(&ask_site(&shieldbattery::game_url(&game.id))?).map_err(|_| Error::NoReplay)?;
                net::get(&url, "*/*")?
            }
        }
        Server::BattleNet => {
            let url = battlenet::replay(&ask_game(&battlenet::match_path(&game.id))?)?.ok_or(Error::NoReplay)?;
            net::get(&url, "*/*").map_err(|e| if matches!(e, net::Error::Status(404)) { Error::NoReplay } else { e.into() })?
        }
    };
    if replay::parse(&bytes).is_err() {
        return Err(Error::Answer(players::AnswerError::Unexpected));
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    Ok(std::fs::write(path, bytes)?)
}
