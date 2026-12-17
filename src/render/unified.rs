//! Unified diffs of raw values and changed manifests, for `--full`.

use crate::diff::unified::{manifest_text, sides, values_text};
use crate::diff::{Diff, Full, Op, Status};
use crate::snapshot::Snapshot;
use crate::term::color::Paint;
use crate::text::{code_block, terminal_lines};

/// `text`, a unified diff, for the terminal: each line in the color of its mark.
///
/// A line quotes a value or a manifest of Palette, so the text is [`terminal_lines`]. Each control
/// character in a line shows as a visible escape, and the line breaks of the diff stay.
fn colorize(text: &str, p: &Paint) -> String {
    terminal_lines(text)
        .split_inclusive('\n')
        .map(|line| {
            let l = line.strip_suffix('\n').unwrap_or(line);
            let painted = if l.starts_with("+++") || l.starts_with("---") {
                p.bold(l)
            } else if l.starts_with('+') {
                p.green(l)
            } else if l.starts_with('-') {
                p.red(l)
            } else if l.starts_with("@@") {
                p.cyan(l)
            } else {
                l.to_string()
            };
            painted + "\n"
        })
        .collect()
}

/// `text`, a unified diff, with a line break after each carriage return that has no line break
/// after it.
///
/// The diff library ends a line at such a carriage return too, so the next line of the diff comes
/// right after it. With the line break, the terminal and the markdown show each line of the diff
/// on its own line. [`terminal_lines`] writes the carriage return as `\r` at the end of the line.
fn break_lone_returns(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(c);
        if c == '\r' && chars.peek() != Some(&'\n') {
            out.push('\n');
        }
    }
    out
}

/// Unified diffs for every changed pack: raw values when they changed, and each changed manifest.
/// `full` gives the lines of each diff, and a diff with no line of `full` is not there. In markdown
/// mode each diff is in a `diff` code block, with a fence that no line of the diff ends. Otherwise
/// `p` colors it.
pub(crate) fn full_diffs(
    sa: &Snapshot,
    sb: &Snapshot,
    d: &Diff,
    p: &Paint,
    full: Full,
    markdown: bool,
) -> String {
    let mut o = String::new();
    let mut emit = |text: String| {
        if text.is_empty() {
            return;
        }
        let text = break_lone_returns(&text);
        if markdown {
            o.push_str(&code_block("diff", &text));
            o.push('\n');
        } else {
            o.push('\n');
            o.push_str(&colorize(&text, p));
        }
    };
    for pd in d.packs.iter().filter(|p| p.status == Status::Changed) {
        let Some((x, y)) = sides(sa, sb, pd) else {
            continue;
        };
        if pd.values.changed {
            emit(values_text(&pd.key, x, y, full));
        }
        for m in pd.manifests.iter().filter(|m| m.op == Op::Changed) {
            emit(manifest_text(&pd.key, &m.name, x, y, full));
        }
    }
    o
}
