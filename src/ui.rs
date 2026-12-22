// SPDX-FileCopyrightText: Copyright (c) 2026 Brandon "bakipingu" Saw Yew Lon <brandonsawyewlon@gmail.com>
// SPDX-License-Identifier: AGPL-3.0-or-later

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Cell, List, ListItem, Paragraph, Row, Table, Tabs};

use crate::app::{App, Focus, Tab};

const BAR_WIDTH: usize = 12;
const ACCENT: Color = Color::Cyan;

pub fn draw(frame: &mut Frame, app: &mut App) {
    let [header, body, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    draw_header(frame, app, header);
    match app.tab {
        Tab::Tree => {
            let [left, right] = split(body);
            draw_tree(frame, app, left);
            draw_preview(frame, app, right);
        }
        Tab::Hotspots => {
            let [left, right] = split(body);
            draw_hotspots(frame, app, left);
            draw_preview(frame, app, right);
        }
        Tab::Languages => draw_languages(frame, app, body),
        Tab::Contributors => draw_contributors(frame, app, body),
    }
    frame.render_widget(Paragraph::new(help(app)).dark_gray(), footer);
}

fn split(area: Rect) -> [Rect; 2] {
    Layout::horizontal([Constraint::Percentage(45), Constraint::Percentage(55)]).areas(area)
}

fn draw_header(frame: &mut Frame, app: &App, area: Rect) {
    let summary = format!(
        "{} files · {} lines ",
        app.files.len(),
        thousands(app.total_lines())
    );
    let [tabs_area, summary_area] =
        Layout::horizontal([Constraint::Min(0), Constraint::Length(summary.len() as u16)])
            .areas(area);

    let titles = Tab::ALL
        .iter()
        .enumerate()
        .map(|(i, t)| format!("{} {}", i + 1, t.title()));
    let selected = Tab::ALL.iter().position(|&t| t == app.tab);
    let tabs = Tabs::new(titles)
        .select(selected)
        .highlight_style(Style::new().fg(ACCENT).bold().reversed());
    frame.render_widget(tabs, tabs_area);
    frame.render_widget(Paragraph::new(summary).dark_gray(), summary_area);
}

fn draw_tree(frame: &mut Frame, app: &mut App, area: Rect) {
    let name_width = (area.width as usize).saturating_sub(2 + 8 + BAR_WIDTH + 3);
    let tree = &app.tree;
    let items: Vec<ListItem> = tree
        .visible()
        .into_iter()
        .map(|id| {
            let node = &tree[id];
            let icon = match (node.is_dir(), node.expanded) {
                (false, _) => "  ",
                (true, true) => "▾ ",
                (true, false) => "▸ ",
            };
            let label = fit(
                &format!("{}{icon}{}", "  ".repeat(node.depth), node.name),
                name_width,
            );
            // Compare with the parent, not the whole project, or every deeply nested file gets an empty bar.
            let parent_lines = node.parent.map_or(node.lines, |p| tree[p].lines);
            let name_style = if node.is_dir() {
                Style::new().fg(Color::Blue).bold()
            } else {
                Style::new()
            };
            ListItem::new(Line::from(vec![
                Span::styled(label, name_style),
                Span::raw(format!(" {:>8} ", thousands(node.lines))),
                Span::styled(bar(ratio(node.lines, parent_lines), BAR_WIDTH), ACCENT),
            ]))
        })
        .collect();

    let sort = match app.sort {
        crate::tree::SortBy::Lines => "by lines",
        crate::tree::SortBy::Name => "by name",
    };
    let list = List::new(items)
        .block(pane(&format!("Files ({sort})"), app.focus == Focus::List))
        .highlight_style(selection_style(app.focus == Focus::List));
    frame.render_stateful_widget(list, area, &mut app.tree_state);
}

fn draw_hotspots(frame: &mut Frame, app: &mut App, area: Rect) {
    let max = app.hotspots.first().map_or(1, |h| h.score);
    let path_width = (area.width as usize).saturating_sub(2 + BAR_WIDTH + 16);
    let items: Vec<ListItem> = app
        .hotspots
        .iter()
        .map(|h| {
            let f = &app.files[h.file];
            let commits = if app.history.is_some() {
                format!("{:>4}×", h.commits)
            } else {
                String::new()
            };
            ListItem::new(Line::from(vec![
                Span::styled(bar(ratio(h.score, max), BAR_WIDTH), Color::Red),
                Span::raw(format!(" {commits} {:>7} ", thousands(f.counts.total()))),
                Span::raw(fit(&f.path.display().to_string(), path_width)),
            ]))
        })
        .collect();

    let title = if app.history.is_some() {
        "Hotspots (commits × lines)"
    } else {
        "Biggest files (no git history)"
    };
    let list = List::new(items)
        .block(pane(title, app.focus == Focus::List))
        .highlight_style(selection_style(app.focus == Focus::List));
    frame.render_stateful_widget(list, area, &mut app.hotspot_state);
}

fn draw_preview(frame: &mut Frame, app: &mut App, area: Rect) {
    let focused = app.focus == Focus::Preview;
    let Some(preview) = app.preview.as_mut() else {
        draw_dir_summary(frame, app, area);
        return;
    };
    let file = &app.files[preview.file];

    let mut info = vec![Line::from(vec![
        Span::styled(file.lang.map_or("Other", |l| l.name), ACCENT),
        Span::raw(format!(
            "  {} code · {} comment · {} blank",
            thousands(file.counts.code),
            thousands(file.counts.comment),
            thousands(file.counts.blank)
        )),
    ])];
    if let Some(fh) = app.history.as_ref().and_then(|h| h.files.get(&file.path)) {
        info.push(
            Line::from(format!(
                "{} commits · {}",
                fh.commits,
                top_authors(&fh.authors, 3)
            ))
            .dark_gray(),
        );
    }

    let block = pane(&file.path.display().to_string(), focused);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [info_area, code_area] = Layout::vertical([
        Constraint::Length(info.len() as u16 + 1),
        Constraint::Min(0),
    ])
    .areas(inner);
    frame.render_widget(Paragraph::new(info), info_area);

    let number_width = preview.lines.len().max(1).to_string().len();
    let items: Vec<ListItem> = preview
        .lines
        .iter()
        .enumerate()
        .map(|(i, text)| {
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!("{:>number_width$} ", i + 1),
                    Style::new().dark_gray(),
                ),
                Span::raw(text.as_str()),
            ]))
        })
        .collect();
    let list = List::new(items).highlight_style(if focused {
        selection_style(true)
    } else {
        Style::new()
    });
    frame.render_stateful_widget(list, code_area, &mut preview.state);
}

fn draw_dir_summary(frame: &mut Frame, app: &App, area: Rect) {
    let (title, text) = match app.tab {
        Tab::Tree => {
            let id = app.selected_node();
            let node = &app.tree[id];
            let mut lines = vec![
                Line::from(format!(
                    "{} lines in {} entries",
                    thousands(node.lines),
                    node.children.len()
                )),
                Line::raw(""),
            ];
            let authors = app.authors_under(&app.tree.path(id));
            if !authors.is_empty() {
                lines.push(Line::from("Top contributors here, by lines changed").bold());
                let total: usize = authors.iter().map(|(_, n)| n).sum();
                for (name, changed) in authors.iter().take(8) {
                    lines.push(Line::from(vec![
                        Span::styled(bar(ratio(*changed, total), BAR_WIDTH), ACCENT),
                        Span::raw(format!(" {:>3}%  {name}", percent(*changed, total))),
                    ]));
                }
            }
            (node.name.clone(), lines)
        }
        _ => (
            String::new(),
            vec![Line::from("Nothing selected").dark_gray()],
        ),
    };
    frame.render_widget(Paragraph::new(text).block(pane(&title, false)), area);
}

fn draw_languages(frame: &mut Frame, app: &App, area: Rect) {
    let total = app.total_lines();
    let rows = app.languages.iter().map(|l| {
        Row::new(vec![
            Cell::from(l.name).fg(ACCENT),
            Cell::from(format!("{:>6}", thousands(l.files))),
            Cell::from(format!("{:>9}", thousands(l.counts.code))),
            Cell::from(format!("{:>9}", thousands(l.counts.comment))),
            Cell::from(format!("{:>9}", thousands(l.counts.blank))),
            Cell::from(format!("{:>9}", thousands(l.counts.total()))),
            Cell::from(Line::from(vec![
                Span::styled(bar(ratio(l.counts.total(), total), 24), ACCENT),
                Span::raw(format!(" {:>3}%", percent(l.counts.total(), total))),
            ])),
        ])
    });
    let header = Row::new([
        "Language",
        " Files",
        "     Code",
        "  Comment",
        "    Blank",
        "    Total",
        "Share",
    ])
    .bold();
    let widths = [
        Constraint::Length(14),
        Constraint::Length(7),
        Constraint::Length(10),
        Constraint::Length(10),
        Constraint::Length(10),
        Constraint::Length(10),
        Constraint::Min(30),
    ];
    let table = Table::new(rows, widths)
        .header(header)
        .block(pane("Languages", true));
    frame.render_widget(table, area);
}

fn draw_contributors(frame: &mut Frame, app: &mut App, area: Rect) {
    let Some(history) = &app.history else {
        let msg =
            Paragraph::new("Not a git repository, so there's no history to show.").dark_gray();
        frame.render_widget(msg.block(pane("Contributors", true)), area);
        return;
    };
    let total_commits: usize = history.authors.iter().map(|a| a.commits).sum();
    let rows = history.authors.iter().map(|a| {
        Row::new(vec![
            Cell::from(a.name.to_string()),
            Cell::from(format!("{:>7}", thousands(a.commits))),
            Cell::from(Line::from(vec![
                Span::styled(bar(ratio(a.commits, total_commits), 20), ACCENT),
                Span::raw(format!(" {:>3}%", percent(a.commits, total_commits))),
            ])),
            Cell::from(format!("+{}", thousands(a.added))).fg(Color::Green),
            Cell::from(format!("-{}", thousands(a.removed))).fg(Color::Red),
        ])
    });
    let header = Row::new(["Author", "Commits", "Share of commits", "Added", "Removed"]).bold();
    let widths = [
        Constraint::Min(20),
        Constraint::Length(8),
        Constraint::Length(26),
        Constraint::Length(12),
        Constraint::Length(12),
    ];
    let title = format!(
        "{} contributors · {} commits",
        history.authors.len(),
        thousands(total_commits)
    );
    let table = Table::new(rows, widths)
        .header(header)
        .block(pane(&title, true))
        .row_highlight_style(selection_style(true));
    frame.render_stateful_widget(table, area, &mut app.author_state);
}

fn help(app: &App) -> &'static str {
    match (app.focus, app.tab) {
        (Focus::Preview, _) => " ↑↓ line  ⏎/e open in $EDITOR at line  esc back  q quit",
        (_, Tab::Tree) => " ↑↓ move  ⏎ open  ←→ fold  s sort  e edit  tab/1-4 views  q quit",
        (_, Tab::Hotspots) => " ↑↓ move  ⏎ preview  t show in tree  e edit  tab/1-4 views  q quit",
        _ => " ↑↓ scroll  tab/1-4 views  q quit",
    }
}

fn pane(title: &str, focused: bool) -> Block<'static> {
    let style = if focused {
        Style::new().fg(ACCENT)
    } else {
        Style::new().dark_gray()
    };
    Block::bordered()
        .title(format!(" {title} "))
        .border_style(style)
}

fn selection_style(focused: bool) -> Style {
    if focused {
        Style::new().add_modifier(Modifier::REVERSED)
    } else {
        Style::new().bg(Color::DarkGray)
    }
}

fn top_authors(authors: &[(std::sync::Arc<str>, usize)], n: usize) -> String {
    let total: usize = authors.iter().map(|(_, c)| c).sum();
    authors
        .iter()
        .take(n)
        .map(|(name, c)| format!("{name} {}%", percent(*c, total)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn ratio(part: usize, whole: usize) -> f64 {
    if whole == 0 {
        0.0
    } else {
        part as f64 / whole as f64
    }
}

fn percent(part: usize, whole: usize) -> usize {
    (ratio(part, whole) * 100.0).round() as usize
}

fn bar(fraction: f64, width: usize) -> String {
    const PARTIAL: [&str; 8] = ["", "▏", "▎", "▍", "▌", "▋", "▊", "▉"];
    let eighths = (fraction.clamp(0.0, 1.0) * (width * 8) as f64).round() as usize;
    let full = eighths / 8;
    let mut s = "█".repeat(full);
    s.push_str(PARTIAL[eighths % 8]);
    let used = full + usize::from(eighths % 8 != 0);
    s.push_str(&" ".repeat(width - used));
    s
}

// This counts chars, not columns, so wide characters (Chinese, Japanese, Korean) can knock a row out of line.
fn fit(s: &str, width: usize) -> String {
    let len = s.chars().count();
    if len <= width {
        format!("{s}{}", " ".repeat(width - len))
    } else if width == 0 {
        String::new()
    } else {
        let mut cut: String = s.chars().take(width - 1).collect();
        cut.push('…');
        cut
    }
}

fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bar_is_always_exactly_width() {
        for f in [0.0, 0.01, 0.5, 0.99, 1.0, 2.0] {
            assert_eq!(bar(f, 10).chars().count(), 10, "fraction {f}");
        }
        assert_eq!(bar(1.0, 3), "███");
    }

    #[test]
    fn fit_pads_and_truncates() {
        assert_eq!(fit("ab", 4), "ab  ");
        assert_eq!(fit("abcdef", 4), "abc…");
        assert_eq!(fit("abc", 0), "");
    }

    #[test]
    fn thousands_separators() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_234_567), "1,234,567");
    }
}
