// SPDX-FileCopyrightText: Copyright (c) 2026 Brandon "bakipingu" Saw Yew Lon <brandonsawyewlon@gmail.com>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::cmp::Reverse;
use std::path::PathBuf;

use crate::scan::FileStats;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(usize);

#[derive(Debug)]
pub struct Node {
    pub name: String,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    pub file: Option<usize>,
    pub lines: usize,
    pub depth: usize,
    pub expanded: bool,
}

impl Node {
    pub fn is_dir(&self) -> bool {
        self.file.is_none()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortBy {
    Lines,
    Name,
}

#[derive(Debug)]
pub struct Tree {
    nodes: Vec<Node>,
}

impl Tree {
    pub const ROOT: NodeId = NodeId(0);

    pub fn build(root_name: &str, files: &[FileStats]) -> Tree {
        let mut tree = Tree { nodes: vec![] };
        tree.push(root_name.to_owned(), None, None);
        tree.nodes[0].expanded = true;

        for (index, file) in files.iter().enumerate() {
            let mut dir = Self::ROOT;
            let components: Vec<_> = file.path.iter().map(|c| c.to_string_lossy()).collect();
            let Some((file_name, dirs)) = components.split_last() else {
                continue;
            };
            for name in dirs {
                dir = match tree.child_named(dir, name) {
                    Some(existing) => existing,
                    None => tree.push(name.to_string(), Some(dir), None),
                };
            }
            let leaf = tree.push(file_name.to_string(), Some(dir), Some(index));
            tree.add_lines(leaf, file.counts.total());
        }

        tree.sort(SortBy::Lines);
        tree
    }

    fn push(&mut self, name: String, parent: Option<NodeId>, file: Option<usize>) -> NodeId {
        let id = NodeId(self.nodes.len());
        let depth = parent.map_or(0, |p| self[p].depth + 1);
        self.nodes.push(Node {
            name,
            parent,
            children: vec![],
            file,
            lines: 0,
            depth,
            expanded: false,
        });
        if let Some(p) = parent {
            self.nodes[p.0].children.push(id);
        }
        id
    }

    fn child_named(&self, dir: NodeId, name: &str) -> Option<NodeId> {
        self[dir]
            .children
            .iter()
            .copied()
            .find(|&c| self[c].name == name)
    }

    fn add_lines(&mut self, from: NodeId, lines: usize) {
        let mut current = Some(from);
        while let Some(id) = current {
            self.nodes[id.0].lines += lines;
            current = self[id].parent;
        }
    }

    pub fn sort(&mut self, by: SortBy) {
        for i in 0..self.nodes.len() {
            let mut children = std::mem::take(&mut self.nodes[i].children);
            match by {
                SortBy::Lines => {
                    children
                        .sort_by_key(|&c| (Reverse(self[c].lines), self[c].name.to_lowercase()));
                }
                SortBy::Name => {
                    children.sort_by_key(|&c| (!self[c].is_dir(), self[c].name.to_lowercase()));
                }
            }
            self.nodes[i].children = children;
        }
    }

    pub fn visible(&self) -> Vec<NodeId> {
        let mut rows = vec![];
        let mut stack = vec![Self::ROOT];
        while let Some(id) = stack.pop() {
            rows.push(id);
            if self[id].expanded {
                stack.extend(self[id].children.iter().rev());
            }
        }
        rows
    }

    pub fn toggle(&mut self, id: NodeId) {
        let node = &mut self.nodes[id.0];
        if node.is_dir() {
            node.expanded = !node.expanded;
        }
    }

    pub fn set_expanded(&mut self, id: NodeId, expanded: bool) {
        if self[id].is_dir() {
            self.nodes[id.0].expanded = expanded;
        }
    }

    pub fn reveal(&mut self, id: NodeId) {
        let mut current = self[id].parent;
        while let Some(p) = current {
            self.nodes[p.0].expanded = true;
            current = self[p].parent;
        }
    }

    pub fn find_file(&self, file: usize) -> Option<NodeId> {
        self.nodes
            .iter()
            .position(|n| n.file == Some(file))
            .map(NodeId)
    }

    pub fn path(&self, id: NodeId) -> PathBuf {
        let mut parts = vec![];
        let mut current = Some(id);
        while let Some(c) = current.filter(|&c| c != Self::ROOT) {
            parts.push(self[c].name.as_str());
            current = self[c].parent;
        }
        parts.iter().rev().collect::<PathBuf>()
    }
}

impl std::ops::Index<NodeId> for Tree {
    type Output = Node;

    fn index(&self, id: NodeId) -> &Node {
        &self.nodes[id.0]
    }
}

#[cfg(test)]
pub fn file(path: &str, lines: usize) -> FileStats {
    use crate::scan::Counts;
    FileStats {
        path: PathBuf::from(path),
        lang: None,
        counts: Counts {
            code: lines,
            comment: 0,
            blank: 0,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn names(tree: &Tree) -> Vec<&str> {
        tree.visible()
            .into_iter()
            .map(|id| tree[id].name.as_str())
            .collect()
    }

    #[test]
    fn sums_lines_up_the_tree() {
        let files = [
            file("src/a.rs", 10),
            file("src/deep/b.rs", 5),
            file("README.md", 3),
        ];
        let tree = Tree::build("proj", &files);
        assert_eq!(tree[Tree::ROOT].lines, 18);
        let src = tree.child_named(Tree::ROOT, "src").unwrap();
        assert_eq!(tree[src].lines, 15);
    }

    #[test]
    fn visible_respects_expansion_and_sorting() {
        let files = [file("src/a.rs", 10), file("README.md", 30)];
        let mut tree = Tree::build("proj", &files);
        assert_eq!(names(&tree), ["proj", "README.md", "src"]);

        let src = tree.child_named(Tree::ROOT, "src").unwrap();
        tree.toggle(src);
        assert_eq!(names(&tree), ["proj", "README.md", "src", "a.rs"]);

        tree.sort(SortBy::Name);
        assert_eq!(names(&tree), ["proj", "src", "a.rs", "README.md"]);
    }

    #[test]
    fn path_and_reveal() {
        let files = [file("src/deep/b.rs", 5)];
        let mut tree = Tree::build("proj", &files);
        let leaf = tree.find_file(0).unwrap();
        assert_eq!(tree.path(leaf), Path::new("src/deep/b.rs"));
        assert!(!tree.visible().contains(&leaf));
        tree.reveal(leaf);
        assert!(tree.visible().contains(&leaf));
    }
}
