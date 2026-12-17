//! The drawing of the frame and of each view, with ratatui.
//!
//! The frame is a header, the view, and a status line. The view is the table of a screen, the
//! detail of a row, or the help of the keys. The styles are bold and reverse only, so a terminal
//! with no color shows each one.

use ratatui::Frame;
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Row as TableRow, Table, TableState, Widget};

use crate::app::{App, Input, KEYS, View};
use crate::records::{self, COLUMNS, Row};
use crate::screen::Screen;

/// The hint of the status line when no message waits.
const HINT: &str =
    "? keys  : screen  / filter  Enter open  Esc back  Space mark  r read again  q quit";

/// The mark of a marked row, in the first column.
const MARK: &str = "*";

/// Draw the whole frame of `app` on `frame`.
pub fn frame(frame: &mut Frame, app: &App) {
    let [head, body, foot] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    frame.render_widget(header(app), head);
    if app.help() {
        frame.render_widget(help(), body);
    } else {
        match app.view() {
            View::Table(screen) => {
                let mut state = TableState::default().with_selected(Some(app.selected()));
                frame.render_stateful_widget(table(app, Some(*screen)), body, &mut state);
            }
            View::Row(path) => frame.render_widget(detail(app, path), body),
        }
    }
    frame.render_widget(status(app), foot);
}

/// The header: the tenant, the project, the glob, and what the reads show about the key.
fn header(app: &App) -> Paragraph<'static> {
    let h = app.header();
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let mut spans = vec![Span::styled(crate::TOOL_NAME, bold)];
    for (label, value) in [
        ("tenant", h.tenant.clone()),
        ("project", h.project.clone()),
        ("records", h.records.clone()),
        ("key", app.key_state().words()),
    ] {
        spans.push(Span::raw(format!("  {label}: ")));
        spans.push(Span::styled(value, bold));
    }
    Paragraph::new(Line::from(spans))
}

/// The table of the rows, with the frame of `screen`, or alone as `--print` writes it.
///
/// The frame names the screen, the count of the rows, and the filter. A table with a frame has a
/// first column with the mark of each row.
pub fn table(app: &App, screen: Option<Screen>) -> Table<'static> {
    let rows = app.rows();
    let cells: Vec<[String; 4]> = rows.iter().map(|r| r.cells(app.waiting())).collect();
    let mut widths = widths(&cells);
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let Some(screen) = screen else {
        let head = TableRow::new(COLUMNS).style(bold);
        return Table::new(cells.into_iter().map(TableRow::new), widths).header(head);
    };
    widths.insert(0, Constraint::Length(1));
    let lines = rows
        .iter()
        .zip(cells)
        .map(|(row, cells)| table_row(app, row, cells));
    let head = TableRow::new([""].into_iter().chain(COLUMNS)).style(bold);
    let mut title = format!(" {} ({}) ", screen.command(), rows.len());
    if !app.filter().is_empty() {
        title.push_str(&format!("/{} ", app.filter()));
    }
    Table::new(lines, widths)
        .header(head)
        .block(Block::bordered().title(title))
        .row_highlight_style(Style::new().add_modifier(Modifier::REVERSED))
}

/// One row of the table, with its mark.
fn table_row(app: &App, row: &Row<'_>, cells: [String; 4]) -> TableRow<'static> {
    let mark = if app.marked(row.path) { MARK } else { "" };
    TableRow::new([mark.to_string()].into_iter().chain(cells))
}

/// The count of characters of the longest text of `column` in `cells`, or of its heading.
fn longest(cells: &[[String; 4]], column: usize) -> u16 {
    let count = cells
        .iter()
        .map(|c| c[column].chars().count())
        .chain([COLUMNS[column].len()])
        .max()
        .unwrap_or_default();
    u16::try_from(count).unwrap_or(u16::MAX)
}

/// The width of each column: the longest text of each column of `cells` or its heading. The last
/// column takes the rest of the line.
fn widths(cells: &[[String; 4]]) -> Vec<Constraint> {
    let length = |column: usize| Constraint::Length(longest(cells, column));
    vec![length(0), length(1), length(2), Constraint::Fill(1)]
}

/// The detail of the row of `path`.
fn detail(app: &App, path: &str) -> Paragraph<'static> {
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let lines: Vec<Line<'static>> = match app.detail(path) {
        Some(detail) => detail
            .lines()
            .into_iter()
            .map(|line| match line {
                records::Line::Heading(text) => Line::styled(text, bold),
                records::Line::Text(text) => Line::raw(format!("  {text}")),
                records::Line::Failed(text) => Line::styled(format!("  {text}"), bold),
            })
            .collect(),
        None => vec![Line::raw("the glob no longer holds this record")],
    };
    let mark = if app.marked(path) { " marked" } else { "" };
    Paragraph::new(lines).block(Block::bordered().title(format!(" {path}{mark} ")))
}

/// The help: each key and what it does.
fn help() -> Paragraph<'static> {
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let lines: Vec<Line<'static>> = KEYS
        .iter()
        .map(|(key, does)| {
            Line::from(vec![
                Span::styled(format!("{key:<12}"), bold),
                Span::raw(*does),
            ])
        })
        .collect();
    Paragraph::new(lines).block(Block::bordered().title(" keys: Esc or ? goes back "))
}

/// The status line: the line that `:` or `/` edits, the last message, or the hint of the keys.
fn status(app: &App) -> Paragraph<'static> {
    let text = match app.input() {
        Some(Input::Command(text)) => format!(":{text}"),
        Some(Input::Filter(text)) => format!("/{text}"),
        None if app.status().is_empty() => HINT.to_string(),
        None => app.status().to_string(),
    };
    Paragraph::new(text)
}

/// The text of the table of `app`, as the UI draws it with no frame: one line for each row, with
/// no space at the end of a line.
pub fn table_text(app: &App) -> String {
    let rows = app.rows();
    let cells: Vec<[String; 4]> = rows.iter().map(|r| r.cells(app.waiting())).collect();
    // each column, and one space between two columns
    let width = (0..COLUMNS.len())
        .map(|column| longest(&cells, column))
        .fold(
            u16::try_from(COLUMNS.len() - 1).unwrap_or_default(),
            u16::saturating_add,
        );
    let height = u16::try_from(rows.len() + 1).unwrap_or(u16::MAX);
    let area = Rect::new(0, 0, width, height);
    let mut buffer = Buffer::empty(area);
    Widget::render(table(app, None), area, &mut buffer);
    lines_of(&buffer)
}

/// The lines of `buffer`, with no space at the end of a line.
pub fn lines_of(buffer: &Buffer) -> String {
    let area = buffer.area;
    let mut text = String::new();
    for y in area.top()..area.bottom() {
        let line: String = (area.left()..area.right())
            .filter_map(|x| buffer.cell((x, y)).map(Cell::symbol))
            .collect();
        text.push_str(line.trim_end());
        text.push('\n');
    }
    text
}
