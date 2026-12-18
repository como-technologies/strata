//! The frame and each view, as ratatui draws them.
//!
//! The frame is a header, the view, and a status line. The view is the table of a screen, the
//! lines of a detail, or the help of the keys. The styles are bold and reverse, so a terminal with
//! no color shows each one. A line of a diff whose two sides differ also has a color, and the mark
//! `~` shows it with no color.

use ratatui::Frame;
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Row, Table, TableState, Widget};
use strata::text::cut;

use crate::app::{App, Input, KEYS, View};
use crate::detail;
use crate::packs::Place;
use crate::table::{self, TableRow};

/// The hint of the status line when no message waits.
const HINT: &str = "? keys  : screen  / filter  Enter open  Esc back  Space mark  d diff  s record  c candidate  o report  a, R ask Palette  r read again  q quit";

/// The start of the status line while the person edits the path of a file that a key writes.
pub const WRITE_PROMPT: &str = "Enter writes, Esc does not: ";

/// The end of the status line that asks about a file that exists.
pub const REPLACE_PROMPT: &str = " exists: y writes over it, another key keeps it";

/// The lines of the header: where the reads go, then the roles of the key.
const HEADER_LINES: u16 = 2;

/// The label of the roles of the key, at the start of the second line of the header.
const ROLES_LABEL: &str = "roles: ";

/// The mark of a marked row, in the first column.
const MARK: &str = "*";

/// The mark of a line of a diff whose two sides differ, at the start of the line.
const DIFFERS: &str = "~";

/// The width of the start of a line of a diff: the mark, and one space.
const LEAD: usize = 2;

/// The text between the two sides of a line of a diff.
const BETWEEN: &str = " │ ";

/// The width of a line of a diff in the text of `--print`: the width of the terminal of the tests.
const PRINT_WIDTH: usize = 160;

/// Draw the whole frame of `app` on `frame`. `colors` is true when the terminal shows colors: a
/// line of a diff whose two sides differ then has a color.
pub fn frame(frame: &mut Frame, app: &App, colors: bool) {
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
        frame.render_widget(detail(app, body.width, colors), body);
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

/// The lines of the view of `app` that is no table, in the styles of the frame, in a line of
/// `width` characters. In the detail of a row, the selected pack line is in reverse. A line of a
/// diff gives side A and then side B, and a line whose sides differ has the mark `~`. With
/// `colors`, it also has a color.
fn styled(app: &App, width: usize, colors: bool) -> Vec<Line<'static>> {
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let reverse = Style::new().add_modifier(Modifier::REVERSED);
    let changed = if colors {
        Style::new().fg(Color::Yellow)
    } else {
        bold
    };
    let lines = app.lines();
    let side = side_width(&lines, width);
    // side B takes the rest of the line after the mark, side A, and the text between them
    let rest = width.saturating_sub(LEAD + side + BETWEEN.chars().count());
    let mut pack = 0;
    lines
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
            detail::Line::Sides { a, b, differs } => {
                let mark = if differs { DIFFERS } else { " " };
                let (a, b) = (cut(&a, side), cut(&b, rest));
                let line = Line::raw(format!("{mark} {a:<side$}{BETWEEN}{b}"));
                if differs { line.style(changed) } else { line }
            }
        })
        .collect()
}

/// The width of side A of the diffs in `lines`, in a line of `width` characters. It is the longest
/// text of side A, and at most one half of the line.
fn side_width(lines: &[detail::Line], width: usize) -> usize {
    let half = width.saturating_sub(LEAD + BETWEEN.chars().count()) / 2;
    let longest = lines
        .iter()
        .filter_map(|line| match line {
            detail::Line::Sides { a, .. } => Some(a.chars().count()),
            _ => None,
        })
        .max()
        .unwrap_or_default();
    longest.min(half)
}

/// The detail of the view, in a frame of `width` columns. It is the detail of a row, where a pack
/// version runs, a diff, or the answer of `same-release`. The title of the detail of a row is the
/// first cell of the row. `j` and `k` move the lines of a diff: see [`View::scrolls`]. `colors` is
/// as for [`frame`].
fn detail(app: &App, width: u16, colors: bool) -> Paragraph<'static> {
    let title = match app.view() {
        View::Row(screen, key) => {
            let mark = if app.marked(key) { " marked" } else { "" };
            format!(" {}{mark} ", app.row_name(*screen, key))
        }
        View::Packs(Place::Version(reference)) => format!(" {reference} "),
        view => format!(" {} ", view.command()),
    };
    // the frame takes one column on each side
    let lines = styled(app, usize::from(width.saturating_sub(2)), colors);
    let first = if app.view().scrolls() {
        u16::try_from(app.selected()).unwrap_or(u16::MAX)
    } else {
        0
    };
    Paragraph::new(lines)
        .block(Block::bordered().title(title))
        .scroll((first, 0))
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

/// The status line: the line that `:`, `/`, or a key that writes edits, the question of a file that
/// exists, the last message, or the hint of the keys.
fn status(app: &App) -> Paragraph<'static> {
    Paragraph::new(status_text(app).unwrap_or_else(|| HINT.to_string()))
}

/// The text of the status line of `app`, as the frame draws it. The line of a path shows the
/// command that writes the same file, with the path last. `None` when the status line shows the
/// hint of the keys. `--print` with `--keys` writes it to standard error.
pub fn status_text(app: &App) -> Option<String> {
    Some(match app.input() {
        Some(Input::Command(text)) => format!(":{text}"),
        Some(Input::Filter(text)) => format!("/{text}"),
        Some(Input::Path { pending, path }) => {
            format!("{WRITE_PROMPT}{}", app.command_of(pending, path))
        }
        Some(Input::Replace(write)) => format!("{}{REPLACE_PROMPT}", write.path),
        None if app.status_line().is_empty() => return None,
        None => app.status_line().to_string(),
    })
}

/// The text of the view of `app`, as the UI draws it with no frame: the table, or the lines of a
/// detail. Each row is one line, with no space at its end.
pub fn view_text(app: &App) -> String {
    let Some(table) = app.table() else {
        let mut text = String::new();
        for line in styled(app, PRINT_WIDTH, false) {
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
