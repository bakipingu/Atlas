// SPDX-FileCopyrightText: Copyright (c) 2026 Brandon "bakipingu" Saw Yew Lon <brandonsawyewlon@gmail.com>
// SPDX-License-Identifier: AGPL-3.0-or-later

mod app;
mod editor;
mod git;
mod lang;
mod scan;
mod tree;
mod ui;

use std::io;
use std::path::PathBuf;
use std::process::ExitCode;
use std::thread;

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyEventKind};

use app::{Action, App};

const USAGE: &str = "usage: atlas [PATH]\n\nExplore a codebase in the terminal. PATH defaults to the current directory.";

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let arg = args.next();
    if args.next().is_some() || matches!(arg.as_deref(), Some("-h" | "--help")) {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }

    // Get the full path so we can show a real name instead of ".", and the editor can start from anywhere.
    let root = match PathBuf::from(arg.unwrap_or_else(|| ".".into())).canonicalize() {
        Ok(p) if p.is_dir() => p,
        Ok(p) => return fail(&format!("{} is not a directory", p.display())),
        Err(e) => return fail(&e.to_string()),
    };

    eprintln!("scanning {} …", root.display());
    let (files, history) = thread::scope(|s| {
        let history = s.spawn(|| git::load(&root));
        let files = scan::scan(&root, scan::list_files(&root));
        (files, history.join().expect("git thread panicked"))
    });
    if files.is_empty() {
        return fail("no text files found");
    }

    let mut app = App::new(root, files, history);
    let mut terminal = ratatui::init();
    let result = run(&mut terminal, &mut app);
    ratatui::restore();

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => fail(&e.to_string()),
    }
}

fn run(terminal: &mut DefaultTerminal, app: &mut App) -> io::Result<()> {
    loop {
        terminal.draw(|frame| ui::draw(frame, app))?;
        let Event::Key(key) = event::read()? else {
            continue;
        };
        // Windows also tells us when a key is released, which would make every key fire twice.
        if key.kind != KeyEventKind::Press {
            continue;
        }
        match app.on_key(key) {
            Some(Action::Quit) => return Ok(()),
            Some(Action::Edit { path, line }) => editor::open(terminal, &path, line)?,
            None => {}
        }
    }
}

fn fail(msg: &str) -> ExitCode {
    eprintln!("atlas: {msg}");
    ExitCode::FAILURE
}
