//! The people credited on a build order.

/// Someone credited on a build order: `contributor = name | what | date | link`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Contributor {
    /// The name they chose to be credited with.
    pub name: String,
    /// What they did, in a few words.
    pub what: String,
    /// When, as `YYYY-MM-DD`.
    pub date: String,
    /// Where to find them (a profile, a channel, a site); may be empty.
    pub link: String,
}

impl Contributor {
    /// Reads a `contributor` value; `None` without a name.
    pub fn parse(v: &str) -> Option<Contributor> {
        let mut parts = v.splitn(4, '|').map(str::trim);
        let name = parts.next().filter(|n| !n.is_empty())?.to_owned();
        let mut next = || parts.next().unwrap_or("").to_owned();
        Some(Contributor { name, what: next(), date: next(), link: next() })
    }

    /// The value as written in the file.
    pub fn text(&self) -> String {
        let base = format!("{} | {} | {}", self.name, self.what.replace('|', "/"), self.date);
        if self.link.is_empty() { base } else { format!("{base} | {}", self.link) }
    }
}
