// SPDX-FileCopyrightText: Copyright (c) 2026 Brandon "bakipingu" Saw Yew Lon <brandonsawyewlon@gmail.com>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;

use crate::lang::{self, Lang};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub code: usize,
    pub comment: usize,
    pub blank: usize,
}

impl Counts {
    pub fn total(&self) -> usize {
        self.code + self.comment + self.blank
    }

    pub fn add(&mut self, other: Counts) {
        self.code += other.code;
        self.comment += other.comment;
        self.blank += other.blank;
    }
}

pub struct FileStats {
    pub path: PathBuf,
    pub lang: Option<&'static Lang>,
    pub counts: Counts,
}

// Mostly stuff nobody wrote by hand. Only used outside git repos, where git can't tell us what to ignore.
const SKIP_DIRS: &[&str] = &[
    "target",
    "node_modules",
    "vendor",
    "dist",
    "build",
    "__pycache__",
    "venv",
];

pub fn list_files(root: &Path) -> Vec<PathBuf> {
    git_files(root).unwrap_or_else(|| {
        let mut files = Vec::new();
        walk(root, Path::new(""), &mut files);
        files
    })
}

fn git_files(root: &Path) -> Option<Vec<PathBuf>> {
    // Without -z, git mangles file names that have quotes or newlines in them.
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Some(
        text.split('\0')
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .collect(),
    )
}

fn walk(root: &Path, rel: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(root.join(rel)) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with('.') {
            continue;
        }
        // file_type doesn't follow symlinks, so we can't get stuck in a loop of them.
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = rel.join(&name);
        if kind.is_dir() && !SKIP_DIRS.contains(&name_str.as_ref()) {
            walk(root, &path, out);
        } else if kind.is_file() {
            out.push(path);
        }
    }
}

pub fn scan(root: &Path, paths: Vec<PathBuf>) -> Vec<FileStats> {
    let workers = thread::available_parallelism().map_or(4, |n| n.get());
    let chunk_size = paths.len().div_ceil(workers).max(1);

    thread::scope(|s| {
        let handles: Vec<_> = paths
            .chunks(chunk_size)
            .map(|chunk| {
                s.spawn(move || {
                    chunk
                        .iter()
                        .filter_map(|p| scan_file(root, p))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("scan thread panicked"))
            .collect()
    })
}

fn scan_file(root: &Path, rel: &Path) -> Option<FileStats> {
    let bytes = fs::read(root.join(rel)).ok()?;
    if is_binary(&bytes) {
        return None;
    }
    let lang = lang::detect(rel);
    let counts = count_lines(&String::from_utf8_lossy(&bytes), lang);
    Some(FileStats {
        path: rel.to_path_buf(),
        lang,
        counts,
    })
}

// Git guesses the same way.
fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(8000).any(|&b| b == 0)
}

// This is a good guess, not a parser. A multi-line string with a line starting with
// "//" can fool it, but the total line count is always right.
pub fn count_lines(text: &str, lang: Option<&Lang>) -> Counts {
    let mut counts = Counts::default();
    let (line_markers, block) = match lang {
        Some(l) => (l.line_comment, l.block_comment),
        None => (&[][..], None),
    };
    let mut in_block = false;

    for line in text.lines() {
        let line = line.trim();
        if in_block {
            counts.comment += 1;
            if let Some((_, end)) = block {
                in_block = !line.contains(end);
            }
        } else if line.is_empty() {
            counts.blank += 1;
        // Check this before line comments: Lua's --[[ also starts with --, for example.
        } else if let Some((start, end)) = block.filter(|(start, _)| line.starts_with(start)) {
            counts.comment += 1;
            // Python opens and closes with the same """, so skip the first one or we'd match it as the end.
            in_block = !line[start.len()..].contains(end);
        } else if line_markers.iter().any(|m| line.starts_with(m)) {
            counts.comment += 1;
        } else {
            counts.code += 1;
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rust() -> Option<&'static Lang> {
        lang::detect(Path::new("x.rs"))
    }

    #[test]
    fn counts_code_comments_and_blanks() {
        let src = "// header\nfn main() {\n\n    /* one-line block */\n    /*\n     multi\n    */\n    x();\n}\n";
        assert_eq!(
            count_lines(src, rust()),
            Counts {
                code: 3,
                comment: 5,
                blank: 1
            }
        );
    }

    #[test]
    fn python_docstring_markers_are_symmetric() {
        let py = lang::detect(Path::new("x.py"));
        let src = "\"\"\"one line\"\"\"\n\"\"\"\nmulti\n\"\"\"\nx = 1\n";
        assert_eq!(
            count_lines(src, py),
            Counts {
                code: 1,
                comment: 4,
                blank: 0
            }
        );
    }

    #[test]
    fn block_opener_that_starts_with_line_marker() {
        let lua = lang::detect(Path::new("x.lua"));
        let src = "--[[\nnot code\n]]\n-- line\nx = 1\n";
        assert_eq!(
            count_lines(src, lua),
            Counts {
                code: 1,
                comment: 4,
                blank: 0
            }
        );
    }

    #[test]
    fn unknown_language_is_all_code_or_blank() {
        assert_eq!(
            count_lines("a\n\n# b\n", None),
            Counts {
                code: 2,
                comment: 0,
                blank: 1
            }
        );
    }

    #[test]
    fn detects_binary() {
        assert!(is_binary(b"PNG\0\x01"));
        assert!(!is_binary("héllo".as_bytes()));
    }
}
