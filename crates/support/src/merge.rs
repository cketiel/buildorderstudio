//! Three-way merge of text files by lines: a contributor's changes put over a
//! newer version of the same file. Lines
//! changed by only one side are taken from it; where both changed the same
//! lines differently, `choose` decides.

/// Pairs of equal lines of `a` and `b`, in order (longest common subsequence).
fn common(a: &[&str], b: &[&str]) -> Vec<(usize, usize)> {
    // Length of the common subsequence of what follows each pair of lines.
    let mut length = vec![vec![0u32; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            length[i][j] = if a[i] == b[j] { length[i + 1][j + 1] + 1 } else { length[i + 1][j].max(length[i][j + 1]) };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            out.push((i, j));
            i += 1;
            j += 1;
        } else if length[i + 1][j] >= length[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

/// What [`merge3`] returns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Merged {
    /// The merged text.
    pub text: String,
    /// How many groups of lines both sides changed differently.
    pub conflicts: usize,
}

/// Merges `ours` and `theirs`, both made from `base`. `choose(ours, theirs)`
/// is asked for each conflict and returns true to keep ours.
pub fn merge3(base: &str, ours: &str, theirs: &str, mut choose: impl FnMut(&[&str], &[&str]) -> bool) -> Merged {
    let b: Vec<&str> = base.lines().collect();
    let o: Vec<&str> = ours.lines().collect();
    let t: Vec<&str> = theirs.lines().collect();
    let in_ours = common(&b, &o);
    let in_theirs = common(&b, &t);
    // Base lines kept by both sides, with where they are in each.
    let mut sync = Vec::new();
    let mut k = 0;
    for &(bi, oi) in &in_ours {
        while k < in_theirs.len() && in_theirs[k].0 < bi {
            k += 1;
        }
        if k < in_theirs.len() && in_theirs[k].0 == bi {
            sync.push((bi, oi, in_theirs[k].1));
        }
    }
    sync.push((b.len(), o.len(), t.len()));
    let mut out: Vec<&str> = Vec::new();
    let mut conflicts = 0;
    let (mut pb, mut po, mut pt) = (0, 0, 0);
    for (sb, so, st) in sync {
        let (cb, co, ct) = (&b[pb..sb], &o[po..so], &t[pt..st]);
        if co == cb || co == ct {
            out.extend_from_slice(ct);
        } else if ct == cb {
            out.extend_from_slice(co);
        } else {
            conflicts += 1;
            out.extend_from_slice(if choose(co, ct) { co } else { ct });
        }
        if sb < b.len() {
            out.push(b[sb]);
        }
        (pb, po, pt) = (sb + 1, so + 1, st + 1);
    }
    let mut text = out.join("\n");
    if ours.ends_with('\n') || theirs.ends_with('\n') {
        text.push('\n');
    }
    Merged { text, conflicts }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_changes_of_both_sides_and_asks_about_conflicts() {
        let base = "a\nb\nc\nd\ne\n";
        let ours = "a\nB\nc\nd\ne\n";
        let theirs = "a\nb\nc\nd\nE\nf\n";
        let merged = |text: &str, conflicts| Merged { text: text.into(), conflicts };
        assert_eq!(merge3(base, ours, theirs, |_, _| panic!("no conflict")), merged("a\nB\nc\nd\nE\nf\n", 0));
        // Both changed b: the chooser decides.
        let theirs = "a\nX\nc\nd\ne\n";
        assert_eq!(merge3(base, ours, theirs, |o, t| o == ["B"] && t == ["X"]).text, "a\nB\nc\nd\ne\n");
        assert_eq!(merge3(base, ours, theirs, |_, _| false), merged("a\nX\nc\nd\ne\n", 1));
        // The same change on both sides is no conflict.
        assert_eq!(merge3(base, ours, ours, |_, _| panic!("no conflict")).conflicts, 0);
    }
}
