//! Replay identifier: which build order (and which line of it) each player of
//! each replay followed.
//!
//! The orders of the first minutes are aligned with every line of every build
//! order of the matchup: an edit distance over the items in order, where a
//! missing key step (tech, an expansion) costs more than a moved supply
//! building, and a step done late or early costs part of its weight.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rep_core::build_order::{Item, Status};
use rep_core::data;
use rep_core::header::Race;

use crate::bo::{BoFile, Step};
use crate::database::Database;

/// The part of the game compared: the first six minutes.
pub const WINDOW: u32 = 8571;
/// A time difference of this many frames (one minute) costs a whole step.
const FULL_SHIFT: f64 = 1428.0;
/// Lines this close to the best one are reported with it.
pub const MARGIN: f64 = 0.05;
/// Name of the index file kept in the replay folder.
pub const INDEX: &str = ".buildorderstudio-identify.tsv";

/// One compared order: item and moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Order {
    pub item: Item,
    pub level: u8,
    pub frame: u32,
    /// Supply used before the order, in half units.
    pub supply_x2: u16,
}

/// How much a step weighs: workers are left out (build orders do not always
/// write them), supply is cheap, tech and expansions are dear.
pub fn weight(o: &Order) -> f64 {
    match o.item {
        Item::Tech(_) | Item::Upgrade(_) => 3.0,
        Item::Scout => 0.5,
        Item::Building(id) | Item::Unit(id) => match data::unit(id) {
            Some(d) if matches!(d.name, "Nexus" | "Command Center" | "Hatchery") => 3.0,
            Some(d) if d.provides_x2 > 0 => 1.0,
            Some(d) if d.kind == data::Kind::Building => 2.0,
            _ => 1.0,
        },
    }
}

fn is_worker(item: Item) -> bool {
    matches!(item, Item::Unit(id) if [Race::Protoss, Race::Terran, Race::Zerg].iter().any(|&r| data::worker(r) == id))
}

/// The orders of a list of steps inside the window, without workers.
pub fn orders(steps: &[Step], until: u32) -> Vec<Order> {
    steps
        .iter()
        .filter(|s| s.frame <= until && s.status == Status::Ok && !is_worker(s.item))
        .map(|s| Order { item: s.item, level: s.level, frame: s.frame, supply_x2: s.supply_x2 })
        .collect()
}

/// Similarity of a replay's orders with a line, from 0 to 1.
pub fn score(line: &[Order], played: &[Order]) -> f64 {
    let total: f64 = line.iter().chain(played).map(weight).sum();
    if total == 0.0 {
        return 0.0;
    }
    // d[i][j]: cost of the first i steps of the line against the first j played.
    let (n, m) = (line.len(), played.len());
    let mut prev: Vec<f64> =
        std::iter::once(0.0).chain(played.iter().scan(0.0, |a, o| Some(*a + weight(o)).inspect(|v| *a = *v))).collect();
    for i in 1..=n {
        let a = &line[i - 1];
        let mut cur = vec![prev[0] + weight(a); m + 1];
        for j in 1..=m {
            let b = &played[j - 1];
            let mut best = (prev[j] + weight(a)).min(cur[j - 1] + weight(b));
            if a.item == b.item && a.level == b.level {
                let shift = (f64::from(a.frame) - f64::from(b.frame)).abs() / FULL_SHIFT;
                best = best.min(prev[j - 1] + weight(a) * shift.min(1.0));
            }
            cur[j] = best;
        }
        prev = cur;
    }
    1.0 - prev[m] / total
}

/// Which played order each step of the line was matched with, by the same
/// alignment as [`score`].
pub fn align(line: &[Order], played: &[Order]) -> Vec<Option<usize>> {
    let (n, m) = (line.len(), played.len());
    let mut d = vec![vec![0.0f64; m + 1]; n + 1];
    for j in 1..=m {
        d[0][j] = d[0][j - 1] + weight(&played[j - 1]);
    }
    let pair = |a: &Order, b: &Order| {
        (a.item == b.item && a.level == b.level)
            .then(|| weight(a) * ((f64::from(a.frame) - f64::from(b.frame)).abs() / FULL_SHIFT).min(1.0))
    };
    for i in 1..=n {
        d[i][0] = d[i - 1][0] + weight(&line[i - 1]);
        for j in 1..=m {
            let mut best = (d[i - 1][j] + weight(&line[i - 1])).min(d[i][j - 1] + weight(&played[j - 1]));
            if let Some(c) = pair(&line[i - 1], &played[j - 1]) {
                best = best.min(d[i - 1][j - 1] + c);
            }
            d[i][j] = best;
        }
    }
    let mut out = vec![None; n];
    let (mut i, mut j) = (n, m);
    while i > 0 && j > 0 {
        if let Some(c) = pair(&line[i - 1], &played[j - 1])
            && (d[i][j] - (d[i - 1][j - 1] + c)).abs() < 1e-9
        {
            out[i - 1] = Some(j - 1);
            i -= 1;
            j -= 1;
        } else if (d[i][j] - (d[i - 1][j] + weight(&line[i - 1]))).abs() < 1e-9 {
            i -= 1;
        } else {
            j -= 1;
        }
    }
    out
}

/// One identified line.
#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    pub build: String,
    /// Variation id, empty for the main line.
    pub line: String,
    pub score: f64,
}

/// Every line of a build order: (variation id or "", steps).
fn lines(f: &BoFile) -> Vec<(String, Vec<Step>)> {
    std::iter::once((String::new(), f.steps.clone())).chain(f.variations.iter().map(|v| (v.id.clone(), f.line(Some(&v.id))))).collect()
}

/// Scores of every line of one build order for a player. `opponent` is the
/// other player's orders in a 1v1, compared with each variation's
/// opponent steps when it has them.
pub fn score_build(f: &BoFile, played: &[Step], opponent: Option<&[Step]>) -> Vec<(String, f64)> {
    lines(f)
        .into_iter()
        .map(|(id, steps)| {
            let line = orders(&steps, WINDOW);
            let until = line.last().map_or(WINDOW, |o| (o.frame + 714).min(WINDOW));
            let mut s = score(&line, &orders(played, until));
            let seen = f.variation(&id).map(|v| v.opponent_steps.as_slice()).unwrap_or_default();
            if let (false, Some(opp)) = (seen.is_empty(), opponent) {
                let seen = orders(seen, WINDOW);
                let until = seen.last().map_or(WINDOW, |o| (o.frame + 714).min(WINDOW));
                s = 0.8 * s + 0.2 * score(&seen, &orders(opp, until));
            }
            (id, s)
        })
        .collect()
}

/// The lines within [`MARGIN`] of the best, best first, at least `min`.
pub fn best(all: Vec<Match>, min: f64) -> Vec<Match> {
    let top = all.iter().map(|m| m.score).fold(0.0, f64::max);
    let mut out: Vec<Match> = all.into_iter().filter(|m| m.score >= min && m.score >= top - MARGIN).collect();
    out.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| a.build.cmp(&b.build)).then_with(|| a.line.cmp(&b.line)));
    out
}

/// A player of a replay, as the index keeps it.
#[derive(Clone, Debug)]
struct Player {
    name: String,
    matchup: String,
}

/// Replay hash, player, build order id and the hash of its file.
type Key = (String, usize, String, String);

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
                    let key = ((*hash).to_owned(), player, (*build).to_owned(), (*bhash).to_owned());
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
                out += &format!("P\t{hash}\t{}\t{}\n", p.name.replace('\t', " "), p.matchup);
            }
        }
        let mut rows: Vec<_> = self.scores.iter().filter(|((h, ..), _)| keep.contains(h)).collect();
        rows.sort_by(|a, b| a.0.cmp(b.0));
        for ((hash, player, build, bhash), lines) in rows {
            for (line, score) in lines {
                out += &format!("S\t{hash}\t{player}\t{build}\t{bhash}\t{line}\t{score:.4}\n");
            }
        }
        let _ = std::fs::write(path, out);
    }
}

/// One row of the result.
#[derive(Clone, Debug)]
pub struct Row {
    pub replay: String,
    /// Where the replay is.
    pub path: PathBuf,
    /// Index of the player in the replay.
    pub index: usize,
    pub player: String,
    pub matchup: String,
    pub found: Vec<Match>,
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("rep")) {
            out.push(path);
        }
    }
}

/// Identifies every replay under `folder` against the build orders of `db`
/// (only `build` when given), keeping the index in the folder.
pub fn identify(folder: &Path, db: &Database, build: Option<&str>, min: f64) -> Vec<Row> {
    let mut replays = Vec::new();
    collect(folder, &mut replays);
    replays.sort();
    let index_path = folder.join(INDEX);
    let mut ix = Index::load(&index_path);
    let builds: Vec<_> = db
        .entries
        .iter()
        .filter(|e| build.is_none_or(|b| e.id == b))
        .map(|e| (e, crate::sha256::hex(e.bo.to_text().as_bytes())[..16].to_owned()))
        .collect();
    let mut rows = Vec::new();
    let mut hashes = Vec::new();
    for path in &replays {
        let Ok(bytes) = std::fs::read(path) else { continue };
        let hash = crate::sha256::hex(&bytes)[..32].to_owned();
        hashes.push(hash.clone());
        let name = path.strip_prefix(folder).unwrap_or(path).display().to_string();
        let mut parsed = None;
        let mut parse = || parsed.get_or_insert_with(|| rep_core::parse(&bytes).ok()).clone();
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
                let key = (hash.clone(), i, e.id.clone(), bhash.clone());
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
pub fn to_study(rows: &[Row], title: &str, unmatched: &str) -> crate::study::Study {
    let mut st = crate::study::Study::new(title, None);
    for r in rows {
        let path = r.replay.replace('\\', "/");
        let mut add = |folder: String| {
            let f = st.folder_mut(&folder);
            if !f.entries.iter().any(|e| e.path == path) {
                f.entries.push(crate::study::Entry { kind: crate::study::Kind::Replay, path: path.clone() });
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
            out += &format!("{head},,,\n");
        }
        for m in &r.found {
            out += &format!("{head},{},{},{:.2}\n", m.build, m.line, m.score);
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
    let mut text = crate::i18n::fill(template, &[&rows.len(), &found, &csv]);
    for (build, n) in top.iter().take(12) {
        text += &format!("\n    {build}: {n}");
    }
    text
}

/// `--identify <folder> --db <root> [--build <id>] [--min-score 0.7] [--csv]`.
pub fn cli(args: &[String]) -> i32 {
    let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
    let (Some(folder), Some(root)) = (args.first(), opt("--db")) else {
        eprintln!("usage: --identify <folder> --db <root> [--build <id>] [--min-score 0.7] [--csv]");
        return 2;
    };
    let min = opt("--min-score").and_then(|v| v.parse().ok()).unwrap_or(0.7);
    let db = match Database::load(Path::new(root)) {
        Ok(db) => db,
        Err(e) => {
            eprintln!("{root}: {e:?}");
            return 1;
        }
    };
    let rows = identify(Path::new(folder), &db, opt("--build").map(String::as_str), min);
    if args.iter().any(|a| a == "--csv") {
        print!("{}", to_csv(&rows));
        return 0;
    }
    for r in &rows {
        if r.found.is_empty() {
            println!("{}\t{}\t{}\t-", r.replay, r.player, r.matchup);
        }
        for m in &r.found {
            let line = if m.line.is_empty() { String::new() } else { format!(" ({})", m.line) };
            println!("{}\t{}\t{}\t{}{line}\t{:.2}", r.replay, r.player, r.matchup, m.build, m.score);
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn o(item: Item, frame: u32) -> Order {
        Order { item, level: 0, frame, supply_x2: 0 }
    }

    #[test]
    fn scores() {
        let pylon = Item::Building(156);
        let gate = Item::Building(160);
        let nexus = Item::Building(154);
        let line = [o(pylon, 900), o(gate, 1500), o(nexus, 2600)];
        assert!((score(&line, &line) - 1.0).abs() < 1e-9);
        // Late by half a minute: a little less.
        let late = [o(pylon, 900), o(gate, 1500), o(nexus, 3314)];
        assert!(score(&line, &late) > 0.8 && score(&line, &late) < 1.0);
        // Missing the expansion costs more than missing the pylon.
        assert!(score(&line, &line[..2]) < score(&line, &line[1..]));
        assert_eq!(score(&[], &[]), 0.0);
    }

    #[test]
    fn margin() {
        let m = |b: &str, s| Match { build: b.into(), line: String::new(), score: s };
        let got = best(vec![m("a", 0.9), m("b", 0.87), m("c", 0.6), m("d", 0.95)], 0.7);
        assert_eq!(got.iter().map(|m| m.build.as_str()).collect::<Vec<_>>(), ["d", "a"]);
    }
}
