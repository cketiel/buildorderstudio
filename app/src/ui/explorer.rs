//! The file explorer of the side bar: a tree of folders with the files the
//! application opens (replays, build orders and studies).
//!
//! It has one or more roots: the replays
//! folder first, then the user's library once it exists.
//!
//! Folders are read when they are first expanded, and read again on
//! [`Explorer::refresh`] (F5, or when the window comes back to the front,
//! so a game just played shows up). Only the visible rows are drawn.

use std::path::{Path, PathBuf};

/// Height of a row, in logical pixels.
pub(crate) const ROW_H: f32 = 22.0;
/// Indentation per level.
pub(crate) const INDENT: f32 = 14.0;

/// What a row of the tree is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Folder,
    /// A StarCraft replay (`.rep`).
    Replay,
    /// A build order (`.bo`).
    BuildOrder,
    /// A study (`.bos`).
    Study,
    /// A StarCraft map (`.scm`, `.scx`).
    Map,
}

impl Kind {
    /// Kind of a file from its extension, if the application deals with it.
    pub(crate) fn of_file(path: &Path) -> Option<Kind> {
        let ext = path.extension()?.to_string_lossy().to_ascii_lowercase();
        match ext.as_str() {
            "rep" => Some(Kind::Replay),
            "bo" => Some(Kind::BuildOrder),
            "bos" => Some(Kind::Study),
            "scm" | "scx" => Some(Kind::Map),
            _ => None,
        }
    }
}

pub(crate) struct Node {
    pub path: PathBuf,
    pub name: String,
    pub kind: Kind,
    pub depth: u16,
    pub expanded: bool,
    loaded: bool,
    children: Vec<usize>,
}

/// Movement keys of the tree.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Key {
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Enter,
}

pub(crate) struct Explorer {
    nodes: Vec<Node>,
    /// Root nodes, top to bottom; the first is the replays folder.
    roots: Vec<usize>,
    /// Visible rows, as node indices, top to bottom.
    pub rows: Vec<usize>,
    /// Selected node.
    pub selected: Option<usize>,
    /// Scroll offset of the tree, in logical pixels.
    pub scroll: f32,
}

impl Explorer {
    /// A tree with these roots (at least one), expanded.
    pub(crate) fn new(roots: Vec<PathBuf>) -> Self {
        let mut ex = Self { nodes: Vec::new(), roots: Vec::new(), rows: Vec::new(), selected: None, scroll: 0.0 };
        for root in roots {
            let name = root.file_name().map_or_else(|| root.display().to_string(), |n| n.to_string_lossy().into_owned());
            ex.roots.push(ex.nodes.len());
            ex.nodes.push(Node { path: root, name, kind: Kind::Folder, depth: 0, expanded: true, loaded: false, children: Vec::new() });
        }
        for i in ex.roots.clone() {
            ex.load(i);
        }
        ex.rebuild_rows();
        ex
    }

    /// Folder at the root of the tree (the first root: the replays folder).
    pub(crate) fn root(&self) -> &Path {
        &self.nodes[0].path
    }

    /// Paths of the roots.
    pub(crate) fn root_paths(&self) -> Vec<PathBuf> {
        self.roots.iter().map(|&r| self.nodes[r].path.clone()).collect()
    }

    /// Changes the roots, keeping what was expanded and selected.
    pub(crate) fn set_roots(&mut self, roots: Vec<PathBuf>) {
        if roots != self.root_paths() {
            self.refresh_with(roots);
        }
    }

    /// The first root folder exists.
    pub(crate) fn exists(&self) -> bool {
        self.nodes[0].path.is_dir()
    }

    pub(crate) fn node(&self, i: usize) -> &Node {
        &self.nodes[i]
    }

    /// The selected node, if any.
    pub(crate) fn selection(&self) -> Option<&Node> {
        self.selected.map(|i| &self.nodes[i])
    }

    /// Number of entries a folder holds (once read).
    pub(crate) fn child_count(&self, i: usize) -> usize {
        self.nodes[i].children.len()
    }

    /// Reads the entries of a folder: subfolders first, then the files the
    /// application deals with, each group by name.
    fn load(&mut self, i: usize) {
        let depth = self.nodes[i].depth + 1;
        let mut entries: Vec<Node> = std::fs::read_dir(&self.nodes[i].path)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let path = e.path();
                let meta = e.metadata().ok()?;
                let name = e.file_name().to_string_lossy().into_owned();
                let kind = if meta.is_dir() {
                    // Hidden and system folders stay out, as in Explorer.
                    if name.starts_with('.') || is_hidden(&meta) {
                        return None;
                    }
                    Kind::Folder
                } else {
                    Kind::of_file(&path)?
                };
                Some(Node { path, name, kind, depth, expanded: false, loaded: false, children: Vec::new() })
            })
            .collect();
        entries.sort_by_cached_key(|n| (n.kind != Kind::Folder, n.name.to_lowercase()));
        let first = self.nodes.len();
        self.nodes.extend(entries);
        self.nodes[i].children = (first..self.nodes.len()).collect();
        self.nodes[i].loaded = true;
    }

    /// Lists the visible rows again after expanding or collapsing.
    fn rebuild_rows(&mut self) {
        fn walk(nodes: &[Node], i: usize, out: &mut Vec<usize>) {
            out.push(i);
            if nodes[i].expanded {
                for &c in &nodes[i].children {
                    walk(nodes, c, out);
                }
            }
        }
        self.rows.clear();
        for &r in &self.roots {
            walk(&self.nodes, r, &mut self.rows);
        }
    }

    /// Row of a node, if it is visible.
    pub(crate) fn row_of(&self, node: usize) -> Option<usize> {
        self.rows.iter().position(|&n| n == node)
    }

    /// Expands or collapses a folder.
    pub(crate) fn toggle(&mut self, i: usize) {
        if self.nodes[i].kind != Kind::Folder {
            return;
        }
        let open = !self.nodes[i].expanded;
        if open && !self.nodes[i].loaded {
            self.load(i);
        }
        self.nodes[i].expanded = open;
        self.rebuild_rows();
    }

    /// Collapses every folder but the roots.
    pub(crate) fn collapse_all(&mut self) {
        for n in self.nodes.iter_mut().filter(|n| n.depth > 0) {
            n.expanded = false;
        }
        self.rebuild_rows();
        if self.selected.is_some_and(|s| self.row_of(s).is_none()) {
            self.selected = None;
        }
        self.scroll = 0.0;
    }

    /// Reads every expanded folder again, keeping what was expanded and
    /// selected (by path).
    pub(crate) fn refresh(&mut self) {
        self.refresh_with(self.root_paths());
    }

    /// Reads the tree again with these roots (see [`Explorer::refresh`]).
    fn refresh_with(&mut self, roots: Vec<PathBuf>) {
        let expanded: Vec<PathBuf> = self.nodes.iter().filter(|n| n.expanded).map(|n| n.path.clone()).collect();
        let selected = self.selection().map(|n| n.path.clone());
        let mut fresh = Explorer::new(roots);
        // Folders open in order: a parent always comes before its children.
        let mut i = 0;
        while i < fresh.nodes.len() {
            if fresh.nodes[i].kind == Kind::Folder && !fresh.nodes[i].expanded && expanded.iter().any(|p| *p == fresh.nodes[i].path) {
                fresh.toggle(i);
            }
            i += 1;
        }
        fresh.selected = selected.and_then(|p| fresh.nodes.iter().position(|n| n.path == p));
        fresh.scroll = self.scroll;
        *self = fresh;
    }

    /// Selects a row.
    pub(crate) fn select_row(&mut self, row: usize) {
        if let Some(&n) = self.rows.get(row) {
            self.selected = Some(n);
        }
    }

    /// Selects a file by path, expanding the folders above it, if it is in
    /// the tree.
    pub(crate) fn reveal(&mut self, path: &Path) -> bool {
        let Some((mut at, rest)) = self.roots.iter().find_map(|&r| Some((r, path.strip_prefix(&self.nodes[r].path).ok()?.to_path_buf())))
        else {
            return false;
        };
        for part in rest.components() {
            if !self.nodes[at].expanded {
                self.toggle(at);
            }
            match self.nodes[at].children.iter().copied().find(|&c| self.nodes[c].path.file_name() == Some(part.as_os_str())) {
                Some(c) => at = c,
                None => return false,
            }
        }
        self.selected = Some(at);
        true
    }

    /// Scrolls so a row is inside a tree view of height `view_h`.
    pub(crate) fn ensure_visible(&mut self, row: usize, view_h: f32) {
        let top = row as f32 * ROW_H;
        if top < self.scroll {
            self.scroll = top;
        } else if top + ROW_H > self.scroll + view_h {
            self.scroll = top + ROW_H - view_h;
        }
        self.clamp_scroll(view_h);
    }

    /// Keeps the scroll offset inside the tree.
    pub(crate) fn clamp_scroll(&mut self, view_h: f32) {
        let max = (self.rows.len() as f32 * ROW_H - view_h).max(0.0);
        self.scroll = self.scroll.clamp(0.0, max);
    }

    /// Handles a movement key. Returns the file to open (Enter on a file).
    pub(crate) fn key(&mut self, key: Key, view_h: f32) -> Option<PathBuf> {
        let last = self.rows.len().saturating_sub(1);
        let row = self.selected.and_then(|s| self.row_of(s));
        let page = ((view_h / ROW_H) as usize).max(1);
        let target = match (key, row) {
            (Key::Enter, Some(r)) => {
                let n = self.rows[r];
                if self.nodes[n].kind == Kind::Folder {
                    self.toggle(n);
                    Some(r)
                } else {
                    return Some(self.nodes[n].path.clone());
                }
            }
            (Key::Up, Some(r)) => Some(r.saturating_sub(1)),
            (Key::Down, Some(r)) => Some((r + 1).min(last)),
            (_, None) | (Key::Home, _) => Some(0),
            (Key::End, _) => Some(last),
            (Key::PageUp, Some(r)) => Some(r.saturating_sub(page)),
            (Key::PageDown, Some(r)) => Some((r + page).min(last)),
            (Key::Left, Some(r)) => {
                let n = self.rows[r];
                if self.nodes[n].expanded && self.nodes[n].depth > 0 {
                    self.toggle(n);
                    Some(r)
                } else {
                    // To the parent folder: the nearest row above, one level up.
                    let depth = self.nodes[n].depth;
                    (0..r).rev().find(|&k| self.nodes[self.rows[k]].depth < depth).or(Some(r))
                }
            }
            (Key::Right, Some(r)) => {
                let n = self.rows[r];
                if self.nodes[n].kind == Kind::Folder && !self.nodes[n].expanded {
                    self.toggle(n);
                    Some(r)
                } else if self.nodes[n].expanded && !self.nodes[n].children.is_empty() {
                    Some(r + 1)
                } else {
                    Some(r)
                }
            }
        };
        if let Some(r) = target {
            self.select_row(r);
            self.ensure_visible(r, view_h);
        }
        None
    }
}

/// Tells whether a folder has the hidden or system attribute.
fn is_hidden(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN: u32 = 0x2;
    const SYSTEM: u32 = 0x4;
    meta.file_attributes() & (HIDDEN | SYSTEM) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A temporary folder tree for the tests.
    fn sample(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("buildorderstudio-explorer-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("b-folder").join("inner")).unwrap();
        std::fs::create_dir_all(root.join("a-folder")).unwrap();
        for f in ["z.rep", "A.REP", "notes.txt", "plan.bo", "rep.bos", "b-folder/inner/deep.rep"] {
            std::fs::write(root.join(f), b"x").unwrap();
        }
        root
    }

    #[test]
    fn lists_folders_then_known_files() {
        let root = sample("list");
        let ex = Explorer::new(vec![root.clone()]);
        let names: Vec<&str> = ex.rows.iter().skip(1).map(|&n| ex.node(n).name.as_str()).collect();
        assert_eq!(names, ["a-folder", "b-folder", "A.REP", "plan.bo", "rep.bos", "z.rep"]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn keys_expand_and_reveal_finds_deep_files() {
        let root = sample("keys");
        let mut ex = Explorer::new(vec![root.clone()]);
        assert!(ex.reveal(&root.join("b-folder").join("inner").join("deep.rep")));
        assert_eq!(ex.selection().unwrap().name, "deep.rep");
        assert_eq!(ex.key(Key::Enter, 200.0), Some(root.join("b-folder").join("inner").join("deep.rep")));
        // Left goes to the parent folder, then collapses it.
        ex.key(Key::Left, 200.0);
        assert_eq!(ex.selection().unwrap().name, "inner");
        ex.key(Key::Left, 200.0);
        assert!(!ex.selection().unwrap().expanded);
        let rows = ex.rows.len();
        ex.refresh();
        assert_eq!(ex.rows.len(), rows);
        assert_eq!(ex.selection().unwrap().name, "inner");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn second_root_follows_the_first() {
        let (a, b) = (sample("roots-a"), sample("roots-b"));
        let mut ex = Explorer::new(vec![a.clone()]);
        let first = ex.rows.len();
        ex.set_roots(vec![a.clone(), b.clone()]);
        assert_eq!(ex.rows.len(), first * 2);
        assert_eq!(ex.node(ex.rows[first]).path, b);
        assert!(ex.reveal(&b.join("b-folder").join("inner").join("deep.rep")));
        assert_eq!(ex.selection().unwrap().path, b.join("b-folder").join("inner").join("deep.rep"));
        ex.collapse_all();
        assert_eq!(ex.rows.len(), first * 2);
        let _ = std::fs::remove_dir_all(a);
        let _ = std::fs::remove_dir_all(b);
    }
}
