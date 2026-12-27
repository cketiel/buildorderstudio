//! The lines of a build order: the main one, and each variation with the steps
//! it shares with the line it leaves.

use super::{BoFile, Step, Variation};

impl BoFile {
    /// A variation by its id.
    pub fn variation(&self, id: &str) -> Option<&Variation> {
        self.variations.iter().find(|v| v.id == id)
    }

    /// Variations that leave a line (`None` = the main line), in file order.
    pub fn branches_of<'a>(&'a self, line: Option<&'a str>) -> impl Iterator<Item = &'a Variation> + 'a {
        self.variations.iter().filter(move |v| v.parent() == line)
    }

    /// Every step of a line, from the start of the game: the main line's, or a
    /// variation's own steps after the steps of the line it leaves.
    pub fn line(&self, id: Option<&str>) -> Vec<Step> {
        let Some(v) = id.and_then(|id| self.variation(id)) else { return self.steps.clone() };
        let mut steps = self.line(v.parent());
        steps.truncate(v.from.saturating_sub(1));
        steps.extend(v.steps.iter().cloned());
        steps
    }

    /// Number of steps a line shares with the line it leaves.
    pub fn shared_steps(&self, id: &str) -> usize {
        self.variation(id).map_or(0, |v| v.from.saturating_sub(1))
    }

    /// A variation's whole line as a build order of its own, to edit it.
    pub fn variation_view(&self, id: &str) -> Option<BoFile> {
        self.variation(id)?;
        let mut v = self.clone();
        v.steps = self.line(Some(id));
        v.variations.clear();
        v.opponent = None;
        Some(v)
    }

    /// Takes back an edited whole line of a variation. Returns false (and
    /// changes nothing) when the steps it shares with its line were touched:
    /// those belong to that line.
    pub fn set_variation_line(&mut self, id: &str, line: &[Step]) -> bool {
        let shared = self.shared_steps(id);
        let base = self.line(Some(id));
        let key = |s: &Step| (s.frame, s.item, s.level, s.note.clone());
        if line.len() < shared || line[..shared].iter().map(key).ne(base[..shared].iter().map(key)) {
            return false;
        }
        match self.variations.iter_mut().find(|v| v.id == id) {
            Some(v) => {
                v.steps = line[shared..].to_vec();
                true
            }
            None => false,
        }
    }
}
