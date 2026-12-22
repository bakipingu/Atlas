// SPDX-FileCopyrightText: Copyright (c) 2026 Brandon "bakipingu" Saw Yew Lon <brandonsawyewlon@gmail.com>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::io;
use std::path::Path;
use std::process::Command;

use ratatui::DefaultTerminal;
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{EnterAlternateScreen, enable_raw_mode};

pub fn open(terminal: &mut DefaultTerminal, path: &Path, line: usize) -> io::Result<()> {
    let editor = std::env::var("VISUAL")
        .or_else(|_| std::env::var("EDITOR"))
        .unwrap_or_else(|_| "vi".into());
    // People put flags in $EDITOR too, like "code --wait".
    let mut words = editor.split_whitespace();
    let program = words.next().unwrap_or("vi");

    ratatui::restore();
    let status = Command::new(program)
        .args(words)
        .args(line_args(program, path, line))
        .status();
    enable_raw_mode()?;
    execute!(io::stdout(), EnterAlternateScreen)?;
    // Ratatui only redraws what changed, and it has no idea the editor just drew over everything.
    terminal.clear()?;

    match status {
        Ok(_) => Ok(()),
        Err(e) => Err(io::Error::new(
            e.kind(),
            format!("could not start editor `{program}`: {e}"),
        )),
    }
}

// Every editor has its own way to open a file at a line. +N is the most common one.
fn line_args(program: &str, path: &Path, line: usize) -> Vec<String> {
    let name = Path::new(program)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(program);
    let file = path.display();
    match name {
        "code" | "code-insiders" | "cursor" | "windsurf" | "codium" => {
            vec!["-g".into(), format!("{file}:{line}")]
        }
        "subl" | "zed" | "hx" | "helix" => vec![format!("{file}:{line}")],
        _ => vec![format!("+{line}"), file.to_string()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_syntax_per_editor() {
        let p = Path::new("/a/b.rs");
        assert_eq!(line_args("nvim", p, 7), ["+7", "/a/b.rs"]);
        assert_eq!(line_args("/usr/local/bin/code", p, 7), ["-g", "/a/b.rs:7"]);
        assert_eq!(line_args("hx", p, 7), ["/a/b.rs:7"]);
    }
}
