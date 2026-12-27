//! Replay identifier: which build order (and which line of it) each player of
//! each replay followed.
//!
//! The orders of the first minutes are compared with every line of every
//! build order of the matchup (see [`buildorder::similarity`]). The scores are
//! kept in an index next to the replays, so a second run only reads what is
//! new.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use buildorder::bo::BoFile;
use buildorder::similarity::{Match, best, score_build};
use buildorder::study::{Entry, Kind, Study};

use crate::database::Database;
use crate::files::files_with_extension;

/// Name of the index file kept in the replay folder.
pub const INDEX: &str = ".buildorderstudio-identify.tsv";

/// A player of a replay, as the index keeps it.
#[derive(Clone, Debug)]
struct Player {
    name: String,
    matchup: String,
}

/// What a score belongs to.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Key {
    /// Hash of the replay.
    replay: String,
    /// Index of the player in the replay.
    player: usize,
    /// Id of the build order.
    build: String,
    /// Hash of its file.
    build_hash: String,
}

/// Results kept between runs: per replay hash its players, and per replay,
/// player and build order (with the hash of its file) the score of each line.
#[derive(Default)]
struct Index {
    players: HashMap<String, Vec<Player>>,
    scores: HashMap<Key, Vec<(String, f64)>>,
}

impl Index {
    fn load(path: &Path) -> Index {
        let mut ix = Index::default();
        for l in std::fs::read_to_string(path).unwrap_or_default().lines() {
            let p: Vec<&str> = l.split('\t').collect();
            match p.as_slice() {
                ["P", hash, name, matchup] => ix
                    .players
                    .entry((*hash).to_owned())
                    .or_default()
                    .push(Player { name: (*name).to_owned(), matchup: (*matchup).to_owned() }),
                ["S", hash, player, build, bhash, line, score] => {
                    let (Ok(player), Ok(score)) = (player.parse(), score.parse()) else { continue };
                    let key = Key { replay: (*hash).to_owned(), player, build: (*build).to_owned(), build_hash: (*bhash).to_owned() };
                    ix.scores.entry(key).or_default().push(((*line).to_owned(), score));
                }
                _ => {}
            }
        }
        ix
    }

    fn save(&self, path: &Path, keep: &[String]) {
        let mut out = String::from("# Build Order Studio replay index: P hash name matchup | S hash player build build-hash line score\n");
        for hash in keep {
            for p in self.players.get(hash).into_iter().flatten() {
                let _ = writeln!(out, "P\t{hash}\t{}\t{}", p.name.replace('\t', " "), p.matchup);
            }
        }
        let mut rows: Vec<_> = self.scores.iter().filter(|(key, _)| keep.contains(&key.replay)).collect();
        rows.sort_by(|a, b| a.0.cmp(b.0));
        for (Key { replay: hash, player, build, build_hash }, lines) in rows {
            for (line, score) in lines {
                let _ = writeln!(out, "S\t{hash}\t{player}\t{build}\t{build_hash}\t{line}\t{score:.4}");
            }
        }
        let _ = std::fs::write(path, out);
    }
}

/// One row of the result.
#[derive(Clone, Debug)]
pub struct Row {
    /// The replay, by its path inside the folder.
    pub replay: String,
    /// Where the replay is.
    pub path: PathBuf,
    /// Index of the player in the replay.
    pub index: usize,
    /// Name of the player.
    pub player: String,
    /// The matchup from the player's side, as `PvZ`.
    pub matchup: String,
    /// The lines it followed, best first; empty if none was close enough.
    pub found: Vec<Match>,
}

/// Identifies every replay under `folder` against the build orders of `db`
/// (only `build` when given), keeping the index in the folder.
pub fn identify(folder: &Path, db: &Database, build: Option<&str>, min: f64) -> Vec<Row> {
    let replays = files_with_extension(folder, "rep");
    let index_path = folder.join(INDEX);
    let mut ix = Index::load(&index_path);
    let builds: Vec<_> = db
        .entries
        .iter()
        .filter(|e| build.is_none_or(|b| e.id == b))
        .map(|e| (e, support::sha256::hex(e.bo.to_text().as_bytes())[..16].to_owned()))
        .collect();
    let mut rows = Vec::new();
    let mut hashes = Vec::new();
    for path in &replays {
        let Ok(bytes) = std::fs::read(path) else { continue };
        let hash = support::sha256::hex(&bytes)[..32].to_owned();
        hashes.push(hash.clone());
        let name = path.strip_prefix(folder).unwrap_or(path).display().to_string();
        let mut parsed = None;
        let mut parse = || parsed.get_or_insert_with(|| replay::parse(&bytes).ok()).clone();
        if !ix.players.contains_key(&hash) {
            let Some(bo) = parse() else { continue };
            let list = (0..bo.players.len()).map(|i| {
                let f = BoFile::from_replay(&bo, i, "");
                Player { name: f.player, matchup: f.matchup }
            });
            ix.players.insert(hash.clone(), list.collect());
        }
        let players = ix.players[&hash].clone();
        for (i, p) in players.iter().enumerate() {
            let mut all = Vec::new();
            for (e, bhash) in builds.iter().filter(|(e, _)| e.bo.matchup.eq_ignore_ascii_case(&p.matchup)) {
                let key = Key { replay: hash.clone(), player: i, build: e.id.clone(), build_hash: bhash.clone() };
                if !ix.scores.contains_key(&key) {
                    let Some(bo) = parse() else { break };
                    let own = BoFile::from_replay(&bo, i, "");
                    let opp = (bo.players.len() == 2).then(|| BoFile::from_replay(&bo, 1 - i, ""));
                    ix.scores.insert(key.clone(), score_build(&e.bo, &own.steps, opp.as_ref().map(|o| o.steps.as_slice())));
                }
                all.extend(ix.scores[&key].iter().map(|(line, score)| Match { build: e.id.clone(), line: line.clone(), score: *score }));
            }
            rows.push(Row {
                replay: name.clone(),
                path: path.clone(),
                index: i,
                player: p.name.clone(),
                matchup: p.matchup.clone(),
                found: best(all, min),
            });
        }
    }
    ix.save(&index_path, &hashes);
    rows
}

/// The result as a study kept in the replay folder: a folder per build order
/// (and one inside it per variation), with each replay that follows it one
/// click away, and the replays nothing matched apart.
pub fn to_study(rows: &[Row], title: &str, unmatched: &str) -> Study {
    let mut st = Study::new(title, None);
    for r in rows {
        let path = r.replay.replace('\\', "/");
        let mut add = |folder: String| {
            let f = st.folder_mut(&folder);
            if !f.entries.iter().any(|e| e.path == path) {
                f.entries.push(Entry { kind: Kind::Replay, path: path.clone() });
            }
        };
        if r.found.is_empty() {
            add(unmatched.to_owned());
        }
        for m in &r.found {
            add(if m.line.is_empty() { m.build.clone() } else { format!("{}/{}", m.build, m.line) });
        }
    }
    st
}

/// The result as CSV: one row per line found (one empty row for a player
/// nothing matched).
pub fn to_csv(rows: &[Row]) -> String {
    let quote = |s: &str| if s.contains([',', '"']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_owned() };
    let mut out = String::from("replay,player,matchup,build,line,score\n");
    for r in rows {
        let head = format!("{},{},{}", quote(&r.replay), quote(&r.player), r.matchup);
        if r.found.is_empty() {
            let _ = writeln!(out, "{head},,,");
        }
        for m in &r.found {
            let _ = writeln!(out, "{head},{},{},{:.2}", m.build, m.line, m.score);
        }
    }
    out
}

/// A short report: `template` gets players, identified and the CSV path,
/// followed by the build orders found most.
pub fn summary(rows: &[Row], template: &str, csv: &str) -> String {
    let found = rows.iter().filter(|r| !r.found.is_empty()).count();
    let mut count: HashMap<&str, usize> = HashMap::new();
    for r in rows {
        if let Some(m) = r.found.first() {
            *count.entry(&m.build).or_default() += 1;
        }
    }
    let mut top: Vec<_> = count.into_iter().collect();
    top.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let mut text = support::text::fill(template, &[&rows.len(), &found, &csv]);
    for (build, n) in top.iter().take(12) {
        let _ = write!(text, "\n    {build}: {n}");
    }
    text
}
