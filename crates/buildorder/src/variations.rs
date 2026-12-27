//! Editing the variation tree of a build order: add, delete, move the branch
//! point and promote a variation to main line. Ids stay `1`, `2`, `1.1`…:
//! whenever a branch changes place, it and its descendants are renumbered.

use std::fmt;

use crate::bo::{BoFile, Variation};

/// Why an operation was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// There is no variation with this id.
    NoSuchVariation,
    /// The line to leave does not exist.
    NoSuchLine,
    /// The branch point is outside the line it leaves.
    BadStep,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::NoSuchVariation => "there is no such variation",
            Error::NoSuchLine => "there is no such line",
            Error::BadStep => "the step is outside the line",
        })
    }
}

impl std::error::Error for Error {}

fn parent_of(id: &str) -> Option<&str> {
    id.rsplit_once('.').map(|(p, _)| p)
}

/// `child` is `id` or one of its descendants.
fn is_within(child: &str, id: &str) -> bool {
    child == id || child.strip_prefix(id).is_some_and(|r| r.starts_with('.'))
}

/// Rewrites the prefix `from` of an id as `to`.
fn reprefix(child: &str, from: &str, to: &str) -> String {
    format!("{to}{}", &child[from.len()..])
}

impl BoFile {
    /// Next free number for a branch of a line.
    fn next_id(&self, line: Option<&str>) -> String {
        let n = self.branches_of(line).filter_map(|v| v.number().parse::<u32>().ok()).max().unwrap_or(0) + 1;
        match line {
            Some(p) => format!("{p}.{n}"),
            None => n.to_string(),
        }
    }

    /// Adds an empty variation that leaves `line` at step `from` (from 1).
    /// Its steps start as a copy of the line's from that step, ready to edit.
    ///
    /// # Errors
    ///
    /// An [`Error`] if the line does not exist or is shorter than that.
    pub fn add_variation(&mut self, line: Option<&str>, from: usize, name: &str) -> Result<String, Error> {
        if line.is_some_and(|l| self.variation(l).is_none()) {
            return Err(Error::NoSuchLine);
        }
        let steps = self.line(line);
        if from == 0 || from > steps.len() + 1 {
            return Err(Error::BadStep);
        }
        let id = self.next_id(line);
        self.variations.push(Variation {
            id: id.clone(),
            name: name.to_owned(),
            from,
            steps: steps[from - 1..].to_vec(),
            ..Default::default()
        });
        self.sort_variations();
        Ok(id)
    }

    /// Deletes a variation and every variation of it. Returns how many went.
    ///
    /// # Errors
    ///
    /// [`Error::NoSuchVariation`].
    pub fn delete_variation(&mut self, id: &str) -> Result<usize, Error> {
        if self.variation(id).is_none() {
            return Err(Error::NoSuchVariation);
        }
        let before = self.variations.len();
        self.variations.retain(|v| !is_within(&v.id, id));
        Ok(before - self.variations.len())
    }

    /// Moves the step where a variation leaves its line. The steps of the
    /// line between the old and new points are taken into the variation or
    /// given back, so the variation's whole line does not change.
    ///
    /// # Errors
    ///
    /// An [`Error`] if it does not exist, or its line and the one it leaves are
    /// not the same up to that step.
    pub fn move_branch(&mut self, id: &str, from: usize) -> Result<(), Error> {
        let v = self.variation(id).ok_or(Error::NoSuchVariation)?.clone();
        let parent = self.line(v.parent());
        let whole = self.line(Some(id));
        if from == 0 || from > parent.len() + 1 || from > whole.len() + 1 || parent[..from - 1] != whole[..from - 1] {
            return Err(Error::BadStep);
        }
        // Its own variations count steps of its whole line, which is unchanged.
        let c = self.variations.iter_mut().find(|c| c.id == id).ok_or(Error::NoSuchVariation)?;
        c.from = from;
        c.steps = whole[from - 1..].to_vec();
        Ok(())
    }

    /// Makes a variation the line it leaves, and that line one of its
    /// variations. The variation's whole line and the old line's both stay as
    /// they were; only which one is "main" changes. Returns the id the old
    /// line now has. `main_name` names the old main line when it is demoted.
    ///
    /// # Errors
    ///
    /// [`Error::NoSuchVariation`].
    pub fn promote(&mut self, id: &str, main_name: &str) -> Result<String, Error> {
        let v = self.variation(id).ok_or(Error::NoSuchVariation)?.clone();
        let parent = v.parent().map(str::to_owned);
        let old_line = self.line(parent.as_deref());
        let new_line = self.line(Some(id));
        let from = v.from;

        // Branches of the old line from the branch point on belonged to its
        // tail, which now lives in the demoted line.
        let moving: Vec<String> =
            self.branches_of(parent.as_deref()).filter(|b| b.id != id && b.from >= from).map(|b| b.id.clone()).collect();

        // Temporary prefixes so renumbering never collides.
        let demoted_tmp = "#d".to_owned();
        let promoted_tmp = "#p".to_owned();
        let mut renames: Vec<(String, String)> = vec![(id.to_owned(), promoted_tmp.clone())];
        for (i, m) in moving.iter().enumerate() {
            renames.push((m.clone(), format!("{demoted_tmp}.#{}", i + 1)));
        }
        for c in &mut self.variations {
            if let Some((from_p, to_p)) = renames.iter().find(|(f, _)| is_within(&c.id, f)) {
                c.id = reprefix(&c.id, from_p, to_p);
            }
        }

        // The promoted line's steps become the parent's.
        let tail = old_line[from - 1..].to_vec();
        match parent.as_deref() {
            None => self.steps = new_line,
            Some(p) => {
                let pv = self.variations.iter_mut().find(|x| x.id == p).ok_or(Error::NoSuchLine)?;
                pv.steps = new_line[pv.from - 1..].to_vec();
            }
        }
        // The old tail becomes a new branch of the parent line.
        let old_name = match parent.as_deref() {
            None => main_name.to_owned(),
            Some(p) => self.variation(p).map(|x| x.name.clone()).unwrap_or_default(),
        };
        self.variations.retain(|x| x.id != promoted_tmp);
        self.variations.push(Variation { id: demoted_tmp.clone(), name: old_name, from, steps: tail, ..Default::default() });
        // Children of the promoted variation now hang from the parent line.
        let line = parent.as_deref();
        let mut kids: Vec<String> =
            self.variations.iter().filter(|x| parent_of(&x.id) == Some(promoted_tmp.as_str())).map(|x| x.id.clone()).collect();
        kids.sort();
        for k in kids {
            let n = self.next_id(line);
            for c in self.variations.iter_mut().filter(|c| is_within(&c.id, &k)) {
                c.id = reprefix(&c.id, &k, &n);
            }
        }
        let demoted = self.next_id(line);
        for c in self.variations.iter_mut().filter(|c| is_within(&c.id, &demoted_tmp)) {
            c.id = reprefix(&c.id, &demoted_tmp, &demoted);
        }
        // Branches of the old tail hang from the demoted line, numbered in order.
        let mut moved: Vec<String> = self
            .variations
            .iter()
            .filter(|x| parent_of(&x.id) == Some(demoted.as_str()) && x.id.contains('#'))
            .map(|x| x.id.clone())
            .collect();
        moved.sort();
        for (i, m) in moved.iter().enumerate() {
            let n = format!("{demoted}.{}", i + 1);
            for c in self.variations.iter_mut().filter(|c| is_within(&c.id, m)) {
                c.id = reprefix(&c.id, m, &n);
            }
        }
        self.sort_variations();
        Ok(demoted)
    }

    /// File order: by id, numerically part by part.
    fn sort_variations(&mut self) {
        let key = |id: &str| id.split('.').map(|p| p.parse::<u32>().unwrap_or(u32::MAX)).collect::<Vec<_>>();
        self.variations.sort_by_key(|v| key(&v.id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bo::BoFile;

    fn file() -> BoFile {
        BoFile::parse(
            "BuildOrderStudio build-order 1\ntitle = T\nrace = Protoss\nmatchup = PvZ\n\n[steps]\n\
0:00    0      4/9     Probe\n0:10    240    5/9     Probe\n0:20    480    6/9     Probe\n0:30    720    7/9     Pylon\n\n\
[variation 1 \"Gate\" from 3]\n0:20    480    6/9     Gateway\n\n\
[variation 1.1 \"Zealot\" from 4]\n0:40    960    6/9     Zealot\n\n\
[variation 2 \"Late\" from 4]\n0:30    720    7/9     Forge\n",
        )
        .unwrap()
    }

    fn names(f: &BoFile, id: Option<&str>) -> Vec<String> {
        f.line(id).iter().map(|s| format!("{:?}", s.item)).collect()
    }

    #[test]
    fn add_and_delete() {
        let mut f = file();
        assert_eq!(f.add_variation(None, 2, "New").unwrap(), "3");
        assert_eq!(f.add_variation(Some("1"), 2, "Sub").unwrap(), "1.2");
        assert_eq!(f.add_variation(Some("9"), 1, "x"), Err(Error::NoSuchLine));
        assert_eq!(f.add_variation(None, 99, "x"), Err(Error::BadStep));
        assert_eq!(f.delete_variation("1").unwrap(), 3);
        assert!(f.variation("1.1").is_none());
    }

    #[test]
    fn move_branch_keeps_the_whole_line() {
        let mut f = file();
        let before = names(&f, Some("2"));
        f.move_branch("2", 2).unwrap();
        assert_eq!(f.variation("2").unwrap().from, 2);
        assert_eq!(names(&f, Some("2")), before);
        assert_eq!(f.move_branch("2", 5), Err(Error::BadStep));
    }

    #[test]
    fn promote_swaps_lines_and_keeps_every_line() {
        let mut f = file();
        let main = names(&f, None);
        let gate = names(&f, Some("1"));
        let zealot = names(&f, Some("1.1"));
        let late = names(&f, Some("2"));
        let demoted = f.promote("1", "Old").unwrap();
        assert_eq!(names(&f, None), gate);
        assert_eq!(names(&f, Some(&demoted)), main);
        // 1.1 now leaves the main line; 2 left the old tail, so it follows it.
        let all: Vec<Vec<String>> = f.variations.iter().map(|v| names(&f, Some(&v.id))).collect();
        assert!(all.contains(&zealot));
        assert!(all.contains(&late));
        assert!(f.variations.iter().all(|v| !v.id.contains('#')));
        assert_eq!(f.variations.len(), 3);
    }

    #[test]
    fn variation_line_edits_only_its_own_steps() {
        let mut f = file();
        let mut view = f.variation_view("2").unwrap();
        assert_eq!(view.steps.len(), 4);
        view.steps.pop();
        assert!(f.set_variation_line("2", &view.steps));
        assert_eq!(f.variation("2").unwrap().steps, []);
        view.steps.remove(0);
        assert!(!f.set_variation_line("2", &view.steps));
    }
}
