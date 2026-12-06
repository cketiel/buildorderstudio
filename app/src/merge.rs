//! Three-way merge of text files by lines: a contributor's changes put over a
//! newer version of the same file (see `docs/MAINTENANCE.md`, stage 5). Lines
//! changed by only one side are taken from it; where both changed the same
//! lines differently, `choose` decides.

/// Pairs of equal lines of `a` and `b`, in order (longest common subsequence).
fn common(a: &[&str], b: &[&str]) -> Vec<(usize, usize)> {
    let (n, m) = (a.len(), b.len());
    let mut l = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            l[i][j] = if a[i] == b[j] { l[i + 1][j + 1] + 1 } else { l[i + 1][j].max(l[i][j + 1]) };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < n && j < m {
        if a[i] == b[j] {
            out.push((i, j));
            i += 1;
            j += 1;
        } else if l[i + 1][j] >= l[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

/// Merges `ours` and `theirs`, both made from `base`. `choose(ours, theirs)`
/// is asked for each conflict and returns true to keep ours. Returns the text
/// and the number of conflicts.
pub fn merge3(base: &str, ours: &str, theirs: &str, mut choose: impl FnMut(&[&str], &[&str]) -> bool) -> (String, usize) {
    let (b, o, t): (Vec<&str>, Vec<&str>, Vec<&str>) = (base.lines().collect(), ours.lines().collect(), theirs.lines().collect());
    let mo = common(&b, &o);
    let mt = common(&b, &t);
    // Base lines kept by both sides, with where they are in each.
    let mut sync = Vec::new();
    let mut k = 0;
    for &(bi, oi) in &mo {
        while k < mt.len() && mt[k].0 < bi {
            k += 1;
        }
        if k < mt.len() && mt[k].0 == bi {
            sync.push((bi, oi, mt[k].1));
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
    (text, conflicts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merging() {
        let base = "a\nb\nc\nd\ne\n";
        let ours = "a\nB\nc\nd\ne\n";
        let theirs = "a\nb\nc\nd\nE\nf\n";
        assert_eq!(merge3(base, ours, theirs, |_, _| panic!("no conflict")), ("a\nB\nc\nd\nE\nf\n".into(), 0));
        // Both changed b: the chooser decides.
        let theirs = "a\nX\nc\nd\ne\n";
        assert_eq!(merge3(base, ours, theirs, |o, t| o == ["B"] && t == ["X"]).0, "a\nB\nc\nd\ne\n");
        assert_eq!(merge3(base, ours, theirs, |_, _| false), ("a\nX\nc\nd\ne\n".into(), 1));
        // The same change on both sides is no conflict.
        assert_eq!(merge3(base, ours, ours, |_, _| panic!("no conflict")).1, 0);
    }
}
