// SPDX-FileCopyrightText: Copyright (c) 2026 Brandon "bakipingu" Saw Yew Lon <brandonsawyewlon@gmail.com>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::widgets::{ListState, TableState};

use crate::git::History;
use crate::scan::{Counts, FileStats};
use crate::tree::{SortBy, Tree};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Tree,
    Hotspots,
    Languages,
    Contributors,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Tree, Tab::Hotspots, Tab::Languages, Tab::Contributors];

    pub fn title(self) -> &'static str {
        match self {
            Tab::Tree => "Tree",
            Tab::Hotspots => "Hotspots",
            Tab::Languages => "Languages",
            Tab::Contributors => "Contributors",
        }
    }

    fn index(self) -> usize {
        Tab::ALL
            .iter()
            .position(|&t| t == self)
            .expect("every tab is in ALL")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    List,
    Preview,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Quit,
    Edit { path: PathBuf, line: usize },
}

pub struct LangRow {
    pub name: &'static str,
    pub files: usize,
    pub counts: Counts,
}

pub struct Hotspot {
    pub file: usize,
    pub commits: usize,
    pub score: usize,
}

pub struct Preview {
    pub file: usize,
    pub lines: Vec<String>,
    pub state: ListState,
}

pub struct App {
    pub root: PathBuf,
    pub files: Vec<FileStats>,
    pub history: Option<History>,
    pub tree: Tree,
    pub languages: Vec<LangRow>,
    pub hotspots: Vec<Hotspot>,
    pub tab: Tab,
    pub focus: Focus,
    pub sort: SortBy,
    pub tree_state: ListState,
    pub hotspot_state: ListState,
    pub author_state: TableState,
    pub preview: Option<Preview>,
}

const PAGE: isize = 15;

impl App {
    pub fn new(root: PathBuf, files: Vec<FileStats>, history: Option<History>) -> App {
        let root_name = root.file_name().map_or_else(
            || root.display().to_string(),
            |n| n.to_string_lossy().into(),
        );
        let tree = Tree::build(&root_name, &files);
        let languages = languages(&files);
        let hotspots = hotspots(&files, history.as_ref());
        let mut app = App {
            root,
            files,
            history,
            tree,
            languages,
            hotspots,
            tab: Tab::Tree,
            focus: Focus::List,
            sort: SortBy::Lines,
            tree_state: ListState::default().with_selected(Some(0)),
            hotspot_state: ListState::default().with_selected(Some(0)),
            author_state: TableState::default().with_selected(Some(0)),
            preview: None,
        };
        app.sync_preview();
        app
    }

    pub fn total_lines(&self) -> usize {
        self.tree[Tree::ROOT].lines
    }

    pub fn on_key(&mut self, key: KeyEvent) -> Option<Action> {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            return Some(Action::Quit);
        }
        let action = match key.code {
            KeyCode::Char('q') => Some(Action::Quit),
            KeyCode::Tab => self.switch_tab(1),
            KeyCode::BackTab => self.switch_tab(-1),
            KeyCode::Char(c @ '1'..='4') => {
                self.tab = Tab::ALL[c as usize - '1' as usize];
                self.focus = Focus::List;
                None
            }
            code => match self.focus {
                Focus::List => self.on_list_key(code),
                Focus::Preview => self.on_preview_key(code),
            },
        };
        self.sync_preview();
        action
    }

    fn switch_tab(&mut self, delta: isize) -> Option<Action> {
        let n = Tab::ALL.len() as isize;
        let next = (self.tab.index() as isize + delta).rem_euclid(n);
        self.tab = Tab::ALL[next as usize];
        self.focus = Focus::List;
        None
    }

    fn on_list_key(&mut self, code: KeyCode) -> Option<Action> {
        if let Some(delta) = movement(code) {
            match self.tab {
                Tab::Tree => move_list(&mut self.tree_state, self.tree.visible().len(), delta),
                Tab::Hotspots => move_list(&mut self.hotspot_state, self.hotspots.len(), delta),
                Tab::Contributors => {
                    let len = self.history.as_ref().map_or(0, |h| h.authors.len());
                    let next = step(self.author_state.selected(), len, delta);
                    self.author_state.select(next);
                }
                Tab::Languages => {}
            }
            return None;
        }

        match (self.tab, code) {
            (_, KeyCode::Char('e')) => self.edit_selected(1),
            (Tab::Tree, KeyCode::Char('s')) => {
                self.sort = match self.sort {
                    SortBy::Lines => SortBy::Name,
                    SortBy::Name => SortBy::Lines,
                };
                let selected = self.selected_node();
                self.tree.sort(self.sort);
                self.select_node(selected);
                None
            }
            (Tab::Tree, KeyCode::Enter | KeyCode::Right | KeyCode::Char('l')) => {
                let id = self.selected_node();
                if self.tree[id].is_dir() {
                    if code == KeyCode::Enter {
                        self.tree.toggle(id);
                    } else {
                        self.tree.set_expanded(id, true);
                    }
                } else {
                    self.focus_preview();
                }
                None
            }
            (Tab::Tree, KeyCode::Left | KeyCode::Char('h')) => {
                let id = self.selected_node();
                if self.tree[id].is_dir() && self.tree[id].expanded && id != Tree::ROOT {
                    self.tree.set_expanded(id, false);
                } else if let Some(parent) = self.tree[id].parent {
                    self.select_node(parent);
                }
                None
            }
            (Tab::Hotspots, KeyCode::Char('t')) => {
                if let Some(node) = self.selected_file().and_then(|f| self.tree.find_file(f)) {
                    self.select_node(node);
                    self.tab = Tab::Tree;
                }
                None
            }
            (Tab::Hotspots, KeyCode::Enter | KeyCode::Right | KeyCode::Char('l')) => {
                self.focus_preview();
                None
            }
            _ => None,
        }
    }

    fn on_preview_key(&mut self, code: KeyCode) -> Option<Action> {
        let preview = self.preview.as_mut()?;
        if let Some(delta) = movement(code) {
            move_list(&mut preview.state, preview.lines.len(), delta);
            return None;
        }
        match code {
            KeyCode::Enter | KeyCode::Char('e') => {
                let line = preview.state.selected().unwrap_or(0) + 1;
                self.edit_selected(line)
            }
            KeyCode::Esc | KeyCode::Left | KeyCode::Char('h') => {
                self.focus = Focus::List;
                None
            }
            _ => None,
        }
    }

    fn focus_preview(&mut self) {
        if self.selected_file().is_some() {
            self.focus = Focus::Preview;
        }
    }

    fn edit_selected(&self, line: usize) -> Option<Action> {
        let file = self.selected_file()?;
        Some(Action::Edit {
            path: self.root.join(&self.files[file].path),
            line,
        })
    }

    pub fn selected_node(&self) -> crate::tree::NodeId {
        let rows = self.tree.visible();
        let i = self.tree_state.selected().unwrap_or(0).min(rows.len() - 1);
        rows[i]
    }

    fn select_node(&mut self, id: crate::tree::NodeId) {
        self.tree.reveal(id);
        let index = self.tree.visible().iter().position(|&r| r == id);
        self.tree_state.select(index);
    }

    pub fn authors_under(&self, dir: &Path) -> Vec<(Arc<str>, usize)> {
        let Some(history) = &self.history else {
            return vec![];
        };
        let mut totals: HashMap<Arc<str>, usize> = HashMap::new();
        for f in self.files.iter().filter(|f| f.path.starts_with(dir)) {
            for (name, changed) in history.files.get(&f.path).map_or(&[][..], |h| &h.authors) {
                *totals.entry(name.clone()).or_default() += changed;
            }
        }
        let mut sorted: Vec<_> = totals.into_iter().collect();
        sorted.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        sorted
    }

    pub fn selected_file(&self) -> Option<usize> {
        match self.tab {
            Tab::Tree => self.tree[self.selected_node()].file,
            Tab::Hotspots => self
                .hotspots
                .get(self.hotspot_state.selected()?)
                .map(|h| h.file),
            Tab::Languages | Tab::Contributors => None,
        }
    }

    fn sync_preview(&mut self) {
        let wanted = self.selected_file();
        if self.preview.as_ref().map(|p| p.file) == wanted {
            return;
        }
        self.preview = wanted.map(|file| Preview {
            file,
            lines: read_lines(&self.root.join(&self.files[file].path)),
            state: ListState::default().with_selected(Some(0)),
        });
        if self.preview.is_none() {
            self.focus = Focus::List;
        }
    }
}

fn movement(code: KeyCode) -> Option<isize> {
    match code {
        KeyCode::Down | KeyCode::Char('j') => Some(1),
        KeyCode::Up | KeyCode::Char('k') => Some(-1),
        KeyCode::PageDown | KeyCode::Char('d') => Some(PAGE),
        KeyCode::PageUp | KeyCode::Char('u') => Some(-PAGE),
        KeyCode::Home | KeyCode::Char('g') => Some(isize::MIN),
        KeyCode::End | KeyCode::Char('G') => Some(isize::MAX),
        _ => None,
    }
}

fn move_list(state: &mut ListState, len: usize, delta: isize) {
    state.select(step(state.selected(), len, delta));
}

fn step(current: Option<usize>, len: usize, delta: isize) -> Option<usize> {
    let last = len.checked_sub(1)?;
    Some(current.unwrap_or(0).saturating_add_signed(delta).min(last))
}

fn read_lines(path: &Path) -> Vec<String> {
    let bytes = fs::read(path).unwrap_or_default();
    // Ratatui doesn't know how wide a tab will be, so real tabs would spill out of the box.
    String::from_utf8_lossy(&bytes)
        .lines()
        .map(|l| l.replace('\t', "    "))
        .collect()
}

fn languages(files: &[FileStats]) -> Vec<LangRow> {
    let mut by_name: BTreeMap<&'static str, LangRow> = BTreeMap::new();
    for f in files {
        let name = f.lang.map_or("Other", |l| l.name);
        let row = by_name.entry(name).or_insert(LangRow {
            name,
            files: 0,
            counts: Counts::default(),
        });
        row.files += 1;
        row.counts.add(f.counts);
    }
    let mut rows: Vec<LangRow> = by_name.into_values().collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.counts.total()));
    rows
}

// Big files that keep changing are usually where the bugs and merge conflicts are.
fn hotspots(files: &[FileStats], history: Option<&History>) -> Vec<Hotspot> {
    let mut spots: Vec<Hotspot> = files
        .iter()
        .enumerate()
        .map(|(file, f)| {
            let commits = history
                .and_then(|h| h.files.get(&f.path))
                .map_or(0, |fh| fh.commits);
            let lines = f.counts.total();
            let score = if history.is_some() {
                lines * commits
            } else {
                lines
            };
            Hotspot {
                file,
                commits,
                score,
            }
        })
        .filter(|h| h.score > 0)
        .collect();
    spots.sort_by_key(|h| std::cmp::Reverse(h.score));
    spots
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::file;

    fn app() -> App {
        let files = vec![
            file("src/a.rs", 10),
            file("src/b.rs", 30),
            file("README.md", 5),
        ];
        App::new(PathBuf::from("/nonexistent/proj"), files, None)
    }

    fn press(app: &mut App, code: KeyCode) -> Option<Action> {
        app.on_key(KeyEvent::from(code))
    }

    fn selected_name(app: &App) -> &str {
        &app.tree[app.selected_node()].name
    }

    #[test]
    fn navigates_tree_and_opens_editor_at_line() {
        let mut app = app();
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(selected_name(&app), "src");

        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(selected_name(&app), "b.rs");

        press(&mut app, KeyCode::Enter);
        assert_eq!(app.focus, Focus::Preview);
        assert_eq!(
            press(&mut app, KeyCode::Enter),
            Some(Action::Edit {
                path: PathBuf::from("/nonexistent/proj/src/b.rs"),
                line: 1
            })
        );

        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('h'));
        assert_eq!(selected_name(&app), "src");
    }

    #[test]
    fn cursor_is_clamped() {
        let mut app = app();
        press(&mut app, KeyCode::Char('G'));
        press(&mut app, KeyCode::Char('j'));
        assert_eq!(selected_name(&app), "README.md");
        press(&mut app, KeyCode::Char('g'));
        assert_eq!(selected_name(&app), "proj");
    }

    #[test]
    fn sorting_keeps_selection() {
        let mut app = app();
        press(&mut app, KeyCode::Char('G'));
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(selected_name(&app), "README.md");
    }

    #[test]
    fn tabs_wrap_around() {
        let mut app = app();
        press(&mut app, KeyCode::BackTab);
        assert_eq!(app.tab, Tab::Contributors);
        press(&mut app, KeyCode::Tab);
        assert_eq!(app.tab, Tab::Tree);
    }

    #[test]
    fn languages_and_hotspots_without_git() {
        let app = app();
        assert_eq!(app.languages[0].name, "Other");
        assert_eq!(app.languages[0].files, 3);
        assert_eq!(app.files[app.hotspots[0].file].path, Path::new("src/b.rs"));
    }

    #[test]
    fn hotspot_jumps_to_tree() {
        let mut app = app();
        press(&mut app, KeyCode::Char('2'));
        press(&mut app, KeyCode::Char('t'));
        assert_eq!(app.tab, Tab::Tree);
        assert_eq!(selected_name(&app), "b.rs");
    }
}
