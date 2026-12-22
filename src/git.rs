// SPDX-FileCopyrightText: Copyright (c) 2026 Brandon "bakipingu" Saw Yew Lon <brandonsawyewlon@gmail.com>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Author {
    pub name: Arc<str>,
    pub commits: usize,
    pub added: usize,
    pub removed: usize,
}

#[derive(Debug, Default)]
pub struct FileHistory {
    pub commits: usize,
    pub authors: Vec<(Arc<str>, usize)>,
}

#[derive(Debug, Default)]
pub struct History {
    pub authors: Vec<Author>,
    pub files: HashMap<PathBuf, FileHistory>,
}

// Nobody has this character in their name or file paths, so it safely marks where a commit starts.
const COMMIT_MARK: char = '\x1f';

pub fn load(root: &Path) -> Option<History> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        // %aN respects .mailmap, so someone with three emails doesn't show up as three people.
        // --relative gives us the same paths the file scan uses.
        // --no-renames saves us from parsing git's "old => new" paths.
        .args([
            "log",
            "--no-merges",
            "--no-renames",
            "--relative",
            "--numstat",
        ])
        .arg(format!("--format={COMMIT_MARK}%aN"))
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(parse(&String::from_utf8_lossy(&output.stdout)))
}

fn parse(log: &str) -> History {
    let mut authors: HashMap<Arc<str>, Author> = HashMap::new();
    let mut files: HashMap<PathBuf, (usize, HashMap<Arc<str>, usize>)> = HashMap::new();
    let mut current: Option<Arc<str>> = None;

    for line in log.lines() {
        if let Some(name) = line.strip_prefix(COMMIT_MARK) {
            let name: Arc<str> = match authors.get_key_value(name) {
                Some((existing, _)) => existing.clone(),
                None => Arc::from(name),
            };
            authors
                .entry(name.clone())
                .or_insert_with(|| Author {
                    name: name.clone(),
                    commits: 0,
                    added: 0,
                    removed: 0,
                })
                .commits += 1;
            current = Some(name);
            continue;
        }

        let (Some(author), Some((added, removed, path))) = (&current, parse_numstat(line)) else {
            continue;
        };
        let a = authors
            .get_mut(author)
            .expect("author recorded at commit line");
        a.added += added;
        a.removed += removed;

        let (commits, by_author) = files.entry(PathBuf::from(path)).or_default();
        *commits += 1;
        *by_author.entry(author.clone()).or_default() += added + removed;
    }

    let mut authors: Vec<Author> = authors.into_values().collect();
    authors.sort_by(|a, b| b.commits.cmp(&a.commits).then_with(|| a.name.cmp(&b.name)));

    let files = files
        .into_iter()
        .map(|(path, (commits, by_author))| {
            let mut authors: Vec<_> = by_author.into_iter().collect();
            authors.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            (path, FileHistory { commits, authors })
        })
        .collect();

    History { authors, files }
}

// Git prints "-" instead of line counts for binary files. They still count as a change.
fn parse_numstat(line: &str) -> Option<(usize, usize, &str)> {
    let mut parts = line.splitn(3, '\t');
    let added = parts.next()?;
    let removed = parts.next()?;
    let path = parts.next()?;
    Some((
        added.parse().unwrap_or(0),
        removed.parse().unwrap_or(0),
        path,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_log_into_authors_and_files() {
        let log = "\x1fAda\n\n10\t2\tsrc/a.rs\n3\t0\tsrc/b.rs\n\x1fBob\n\n1\t1\tsrc/a.rs\n\x1fAda\n\n-\t-\tlogo.png\n";
        let h = parse(log);

        assert_eq!(h.authors.len(), 2);
        assert_eq!(&*h.authors[0].name, "Ada");
        assert_eq!(
            (
                h.authors[0].commits,
                h.authors[0].added,
                h.authors[0].removed
            ),
            (2, 13, 2)
        );

        let a = &h.files[Path::new("src/a.rs")];
        assert_eq!(a.commits, 2);
        assert_eq!(&*a.authors[0].0, "Ada");
        assert_eq!(a.authors[0].1, 12);
        assert_eq!(h.files[Path::new("logo.png")].commits, 1);
    }
}
