//! The frame and each view, as ratatui draws them.
//!
//! The frame is a header, the view, and a status line. The view is the table of a screen, the
//! lines of a detail, or the help of the keys. The styles are bold and reverse only, so a terminal
//! with no color shows each one.

use ratatui::Frame;
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Row, Table, TableState, Widget};
use strata::text::cut;

use crate::app::{App, Input, KEYS, View};
use crate::detail;
use crate::packs::Place;
use crate::screen::Screen;
use crate::table::{self, TableRow};

/// The hint of the status line when no message waits.
const HINT: &str = "? keys  : screen  / filter  Enter open  Esc back  Space mark  d diff  a, R ask Palette  r read again  q quit";

/// The lines of the header: where the reads go, then the roles of the key.
const HEADER_LINES: u16 = 2;

/// The label of the roles of the key, at the start of the second line of the header.
const ROLES_LABEL: &str = "roles: ";

/// The mark of a marked row, in the first column.
const MARK: &str = "*";

/// Draw the whole frame of `app` on `frame`.
pub fn frame(frame: &mut Frame, app: &App) {
    let [head, body, foot] = Layout::vertical([
        Constraint::Length(HEADER_LINES),
        Constraint::Fill(1),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    frame.render_widget(header(app, head.width), head);
    if app.help() {
        frame.render_widget(help(), body);
    } else if let Some(table) = app.table() {
        let mut state = TableState::default().with_selected(Some(app.selected()));
        frame.render_stateful_widget(framed(app, table), body, &mut state);
    } else {
        frame.render_widget(detail(app), body);
    }
    frame.render_widget(status(app), foot);
}

/// The header: the tenant, the project, the glob, and what the reads show about the key. The
/// second line gives the roles of the key, cut with a mark to `width`, the width of the frame.
fn header(app: &App, width: u16) -> Paragraph<'static> {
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
    let roles = Line::from(vec![
        Span::raw(ROLES_LABEL),
        Span::styled(
            cut(
                &app.roles().words(),
                usize::from(width).saturating_sub(ROLES_LABEL.len()),
            ),
            bold,
        ),
    ]);
    Paragraph::new(vec![Line::from(spans), roles])
}

/// `table`, the table of the view of `app`, with its frame.
///
/// The frame names the view, the count of the rows, the filter, and `reading` while a read of the
/// view runs. The table holds the rows that the filter keeps, and has a first column with the mark
/// of each row.
fn framed(app: &App, table: table::Table) -> Table<'static> {
    let mut widths = widths(table.columns, &table.rows);
    let bold = Style::new().add_modifier(Modifier::BOLD);
    widths.insert(0, Constraint::Length(1));
    let mut title = format!(" {} ({}) ", app.view().command(), table.rows.len());
    if !app.filter().is_empty() {
        title.push_str(&format!("/{} ", app.filter()));
    }
    if app.waiting() {
        title.push_str(&format!("{} ", detail::READING));
    }
    let lines = table.rows.into_iter().map(|row| table_row(app, row));
    let head = Row::new([""].iter().chain(table.columns).copied()).style(bold);
    Table::new(lines, widths)
        .header(head)
        .block(Block::bordered().title(title))
        .row_highlight_style(Style::new().add_modifier(Modifier::REVERSED))
}

/// `table` alone, as `--print` writes it: no frame, and no column of marks.
fn bare(table: table::Table) -> Table<'static> {
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let widths = widths(table.columns, &table.rows);
    let head = Row::new(table.columns.iter().copied()).style(bold);
    Table::new(table.rows.into_iter().map(|r| Row::new(r.cells)), widths).header(head)
}

/// One row of the table, with its mark.
fn table_row(app: &App, row: TableRow) -> Row<'static> {
    let mark = if app.marked(&row.key) { MARK } else { "" };
    Row::new([mark.to_string()].into_iter().chain(row.cells))
}

/// The count of characters of the longest text of `column` in `rows`, or of its heading in
/// `headings`.
fn longest(headings: &[&str], rows: &[TableRow], column: usize) -> u16 {
    let heading = headings.get(column).map_or(0, |h| h.chars().count());
    let count = rows
        .iter()
        .filter_map(|r| r.cells.get(column))
        .map(|c| c.chars().count())
        .chain([heading])
        .max()
        .unwrap_or_default();
    u16::try_from(count).unwrap_or(u16::MAX)
}

/// The width of each column: the longest text of each column of `rows` or its heading. The last
/// column takes the rest of the line.
fn widths(headings: &[&str], rows: &[TableRow]) -> Vec<Constraint> {
    let last = headings.len().saturating_sub(1);
    (0..headings.len())
        .map(|column| {
            if column == last {
                Constraint::Fill(1)
            } else {
                Constraint::Length(longest(headings, rows, column))
            }
        })
        .collect()
}

/// The lines of the view of `app` that is no table, in the styles of the frame. In the detail of a
/// row, the selected pack line is in reverse.
fn styled(app: &App) -> Vec<Line<'static>> {
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let reverse = Style::new().add_modifier(Modifier::REVERSED);
    let mut pack = 0;
    app.lines()
        .into_iter()
        .map(|line| match line {
            detail::Line::Heading(text) => Line::styled(text, bold),
            detail::Line::Text(text) => Line::raw(format!("  {text}")),
            detail::Line::Failed(text) => Line::styled(format!("  {text}"), bold),
            detail::Line::Pack(text) => {
                let selected = pack == app.selected();
                pack += 1;
                let line = Line::raw(format!("  {text}"));
                if selected { line.style(reverse) } else { line }
            }
        })
        .collect()
}

/// The detail of the view: the detail of a row, where a pack version runs, or a diff. The title of
/// the detail of a row is the first cell of the row.
fn detail(app: &App) -> Paragraph<'static> {
    let title = match app.view() {
        View::Row(screen, key) => {
            let mark = if app.marked(key) { " marked" } else { "" };
            format!(" {}{mark} ", app.row_name(*screen, key))
        }
        View::Packs(Place::Version(reference)) => format!(" {reference} "),
        View::Packs(Place::Diff(..)) => format!(" {} diff ", Screen::Packs.command()),
        view => format!(" {} ", view.command()),
    };
    Paragraph::new(styled(app)).block(Block::bordered().title(title))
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
    Paragraph::new(lines).block(Block::bordered().title(" keys "))
}

/// The status line: the line that `:` or `/` edits, the last message, or the hint of the keys.
fn status(app: &App) -> Paragraph<'static> {
    let text = match app.input() {
        Some(Input::Command(text)) => format!(":{text}"),
        Some(Input::Filter(text)) => format!("/{text}"),
        None if app.status_line().is_empty() => HINT.to_string(),
        None => app.status_line().to_string(),
    };
    Paragraph::new(text)
}

/// The text of the view of `app`, as the UI draws it with no frame: the table, or the lines of a
/// detail. Each row is one line, with no space at its end.
pub fn view_text(app: &App) -> String {
    let Some(table) = app.table() else {
        let mut text = String::new();
        for line in styled(app) {
            text.push_str(line.to_string().trim_end());
            text.push('\n');
        }
        return text;
    };
    let (headings, rows) = (table.columns, &table.rows);
    // each column, and one space between two columns
    let width = (0..headings.len())
        .map(|column| longest(headings, rows, column))
        .fold(
            u16::try_from(headings.len().saturating_sub(1)).unwrap_or_default(),
            u16::saturating_add,
        );
    let height = u16::try_from(rows.len() + 1).unwrap_or(u16::MAX);
    let area = Rect::new(0, 0, width, height);
    let mut buffer = Buffer::empty(area);
    Widget::render(bare(table), area, &mut buffer);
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
