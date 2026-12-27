//! Suggestions of build order ids while one is typed (the `id`, `counters`
//! and `counters-soft` fields): every word typed has to appear somewhere in
//! the id, the title or another name, in any order, so "muta" finds
//! `zvt-2-hatch-muta` and "hatch zvt" finds it too.

/// A build order that can be suggested.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Candidate {
    /// Its id.
    pub id: String,
    /// Its title.
    pub title: String,
    /// Its other names.
    pub aliases: Vec<String>,
}

/// How well a candidate matches: lower is better, `None` = no match.
fn score(query: &str, words: &[&str], c: &Candidate) -> Option<u32> {
    let id = c.id.to_lowercase();
    let title = c.title.to_lowercase();
    let aliases: Vec<String> = c.aliases.iter().map(|a| a.to_lowercase()).collect();
    let found = |w: &str| id.contains(w) || title.contains(w) || aliases.iter().any(|a| a.contains(w));
    if !words.iter().all(|w| found(w)) {
        return None;
    }
    let boundary = |hay: &str, w: &str| hay.starts_with(w) || hay.contains(&format!("-{w}")) || hay.contains(&format!(" {w}"));
    Some(if id == query {
        0
    } else if id.starts_with(query) {
        1
    } else if id.contains(query) && boundary(&id, query) {
        2
    } else if id.contains(query) {
        3
    } else if words.iter().all(|w| boundary(&id, w)) {
        4
    } else if words.iter().all(|w| id.contains(w)) {
        5
    } else {
        6
    })
}

/// The candidates that match `query`, best first, at most `limit`, leaving
/// out the ids in `exclude`.
pub fn rank<'a>(query: &str, candidates: &'a [Candidate], exclude: &[&str], limit: usize) -> Vec<&'a Candidate> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let words: Vec<&str> = query.split(|c: char| c.is_whitespace() || c == '-').filter(|w| !w.is_empty()).collect();
    let mut found: Vec<(u32, &Candidate)> =
        candidates.iter().filter(|c| !exclude.contains(&c.id.as_str())).filter_map(|c| score(&query, &words, c).map(|s| (s, c))).collect();
    found.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.id.len().cmp(&b.1.id.len())).then(a.1.id.cmp(&b.1.id)));
    found.dedup_by(|a, b| a.1.id == b.1.id);
    found.into_iter().take(limit).map(|(_, c)| c).collect()
}

/// The part of a field's text the suggestions are for: after the last comma.
pub fn segment(text: &str) -> &str {
    text.rsplit(',').next().unwrap_or("").trim()
}

/// The field's text with its last part replaced by `id`.
pub fn accept(text: &str, id: &str) -> String {
    match text.rfind(',') {
        Some(i) => format!("{}, {id}", text[..i].trim_end()),
        None => id.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(id: &str, title: &str, alias: &[&str]) -> Candidate {
        Candidate { id: id.into(), title: title.into(), aliases: alias.iter().map(ToString::to_string).collect() }
    }

    fn ids(v: Vec<&Candidate>) -> Vec<&str> {
        v.into_iter().map(|c| c.id.as_str()).collect()
    }

    #[test]
    fn words_anywhere() {
        let all = [
            c("zvt-2-hatch-muta", "2 Hatch Mutalisk", &[]),
            c("zvp-3-hatch-muta", "3 Hatch Muta", &[]),
            c("zvz-9-pool", "9 Pool", &["Muta-free opener"]),
            c("pvz-2-gateway", "2 Gateway", &["Proxy Gateways"]),
        ];
        assert_eq!(ids(rank("muta", &all, &[], 8)), ["zvp-3-hatch-muta", "zvt-2-hatch-muta", "zvz-9-pool"]);
        assert_eq!(ids(rank("hatch zvt", &all, &[], 8)), ["zvt-2-hatch-muta"]);
        assert_eq!(ids(rank("zvt", &all, &[], 8)), ["zvt-2-hatch-muta"]);
        assert_eq!(ids(rank("proxy", &all, &[], 8)), ["pvz-2-gateway"]);
        assert_eq!(ids(rank("muta", &all, &["zvp-3-hatch-muta"], 1)), ["zvt-2-hatch-muta"]);
        assert_eq!(ids(rank("  ", &all, &[], 8)), [""; 0]);
    }

    #[test]
    fn segments() {
        assert_eq!(segment("pvz-a, mut"), "mut");
        assert_eq!(accept("pvz-a, mut", "zvt-2-hatch-muta"), "pvz-a, zvt-2-hatch-muta");
        assert_eq!(accept("mut", "zvt-2-hatch-muta"), "zvt-2-hatch-muta");
    }
}
