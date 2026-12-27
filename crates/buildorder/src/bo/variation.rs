//! A variation: another line of steps.

use super::Step;

/// A variation: another line of steps that leaves the main line (or another
/// variation) at one of its steps, usually as an answer to something the
/// opponent does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Variation {
    /// "2", or "2.1" for a variation of variation 2.
    pub id: String,
    /// Its name, as `vs 9 Pool`.
    pub name: String,
    /// Step of the line it leaves (from 1) where it starts: its own steps
    /// replace that line's from there on.
    pub from: usize,
    /// What makes the player take it: "1:45 | Two Gateways and no Nexus".
    pub trigger: String,
    /// The opponent's steps that lead to it (what is seen), if written.
    pub opponent_steps: Vec<Step>,
    /// The opponent's line as a build order of the database, by its id
    /// (`zvp-9-pool`), written instead of its steps. It is shown, not edited.
    pub opponent_id: String,
    /// Its own steps, from the one where it leaves the line.
    pub steps: Vec<Step>,
}

impl Variation {
    /// Id of the line it leaves: `None` for the main line.
    pub fn parent(&self) -> Option<&str> {
        self.id.rsplit_once('.').map(|(p, _)| p)
    }

    /// Number shown on its badge: the last part of its id.
    pub fn number(&self) -> &str {
        self.id.rsplit_once('.').map_or(self.id.as_str(), |(_, n)| n)
    }

    /// Time and text of the trigger ("1:45", "Two Gateways"), either may be empty.
    pub fn trigger_parts(&self) -> (&str, &str) {
        match self.trigger.split_once('|') {
            Some((t, x)) => (t.trim(), x.trim()),
            None => ("", self.trigger.trim()),
        }
    }
}

/// The full name of a variation: "Variation 1 (vs 9 Pool)".
pub fn variation_title(word: &str, v: &Variation) -> String {
    if v.name.is_empty() { format!("{word} {}", v.id) } else { format!("{word} {} ({})", v.id, v.name) }
}
