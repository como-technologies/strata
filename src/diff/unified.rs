//! The unified text of the values and the manifests of a comparison: the field `unified` of the
//! document, and the text that `--full` prints.

use super::{Diff, PackDiff, Status};
use crate::snapshot::{Pack, Snapshot};
use crate::text::terminal_text;

/// The unified text that a report of a diff adds: `--full`, and `--no-comments` with it.
///
/// Without the unified text, the text reports cut each long value. With it, they show each value
/// whole.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Full {
    /// No unified text, and each long value cut: the report without `--full`.
    #[default]
    Off,
    /// The unified text of each line: `--full`.
    Lines,
    /// The unified text of each line that is not only a comment or only blanks: `--full
    /// --no-comments`.
    NoComments,
}

impl Full {
    /// The unified text of the flags `--full` and `--no-comments`. `--no-comments` needs `--full`,
    /// so `no_comments` alone gives [`Full::Off`].
    pub fn of_flags(full: bool, no_comments: bool) -> Full {
        match (full, no_comments) {
            (false, _) => Full::Off,
            (true, false) => Full::Lines,
            (true, true) => Full::NoComments,
        }
    }

    /// True when the report adds the unified text.
    pub fn is_on(self) -> bool {
        self != Full::Off
    }

    /// The lines of `text` that the unified text compares, each with a line break at its end.
    ///
    /// One side can end with a line break, and the other side not. Without the added line break,
    /// the diff then shows the last line as removed and added again. With [`Full::NoComments`], a
    /// line that is only a comment, `#` after blanks, or only blanks is not in the text. The rule
    /// reads each line as text, also a line of a block scalar.
    fn lines(self, text: &str) -> String {
        let kept = text.split_inclusive('\n').filter(|line| {
            let t = line.trim();
            self != Full::NoComments || !(t.is_empty() || t.starts_with('#'))
        });
        let mut out: String = kept.collect();
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out
    }
}

/// The unified diff of `old` and `new`, with three lines of context. `title_a` and `title_b` are
/// the two header lines, and `full` gives the lines that the diff compares: see [`Full::lines`].
///
/// Each title is [`terminal_text`], because it holds the key of a pack and the name of a manifest
/// as Palette gives them. So a line break or a carriage return of a name starts no new line in the
/// header. The text of each side stays as it is.
fn unified_text(title_a: &str, title_b: &str, old: &str, new: &str, full: Full) -> String {
    let (old, new) = (full.lines(old), full.lines(new));
    similar::TextDiff::from_lines(&old, &new)
        .unified_diff()
        .context_radius(3)
        .header(&terminal_text(title_a), &terminal_text(title_b))
        .to_string()
}

/// The unified diff of the values of the pack `key`: side A, then side B.
pub(crate) fn values_text(key: &str, x: &Pack, y: &Pack, full: Full) -> String {
    unified_text(
        &format!("a: {key} values"),
        &format!("b: {key} values"),
        &x.values,
        &y.values,
        full,
    )
}

/// The unified diff of the manifest `name` of the pack `key`. A manifest that one side lacks has
/// the empty text there.
pub(crate) fn manifest_text(key: &str, name: &str, x: &Pack, y: &Pack, full: Full) -> String {
    unified_text(
        &format!("a: {key} manifest {name}"),
        &format!("b: {key} manifest {name}"),
        content_of(x, name),
        content_of(y, name),
        full,
    )
}

/// The content of the manifest `name` of `pack`, or the empty text when the pack has none.
fn content_of<'a>(pack: &'a Pack, name: &str) -> &'a str {
    pack.manifests
        .iter()
        .find(|m| m.name == name)
        .map_or("", |m| m.content.as_str())
}

/// The pack of `pd` on each side, when both records hold it.
pub(crate) fn sides<'a>(
    sa: &'a Snapshot,
    sb: &'a Snapshot,
    pd: &PackDiff,
) -> Option<(&'a Pack, &'a Pack)> {
    Some((
        sa.packs.iter().find(|q| q.key == pd.key)?,
        sb.packs.iter().find(|q| q.key == pd.key)?,
    ))
}

impl Diff {
    /// Give the values and each manifest change of every changed pack the field `unified`: the text
    /// of `--full`, with no color. `sa` and `sb` are the records that the diff compares, and `full`
    /// gives the lines of the text. A manifest that one side added or removed has its text against
    /// an empty side. The text is the text of the records. So it holds the mask that Palette writes
    /// over a secret, and no value of a cluster variable.
    pub(crate) fn fill_unified(&mut self, sa: &Snapshot, sb: &Snapshot, full: Full) {
        for pd in self
            .packs
            .iter_mut()
            .filter(|p| p.status == Status::Changed)
        {
            let Some((x, y)) = sides(sa, sb, pd) else {
                continue;
            };
            if pd.values.changed {
                pd.values.unified = Some(values_text(&pd.key, x, y, full));
            }
            for m in &mut pd.manifests {
                m.unified = Some(manifest_text(&pd.key, &m.name, x, y, full));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_with_no_line_break_at_its_end_shows_no_change_of_its_last_line() {
        // one side ends with a line break, and the other does not
        let registry = "a: 1\nb: 2\nc: 3\n";
        let profile = "a: 0\nb: 2\nc: 3";
        let text = unified_text("a", "b", registry, profile, Full::Lines);
        assert!(!text.contains("No newline"), "{text}");
        assert!(text.contains("-a: 1\n+a: 0\n"), "{text}");
        assert!(text.contains(" c: 3\n"), "the last line is context: {text}");
        assert!(!text.contains("-c: 3"), "{text}");
        // only the line break differs: no hunk
        assert_eq!(
            unified_text("a", "b", registry, "a: 1\nb: 2\nc: 3", Full::Lines),
            ""
        );
    }

    #[test]
    fn no_comments_leaves_out_each_line_that_is_only_a_comment_or_only_blanks() {
        let old = "# the class\nclass: gp2\n\n  # the policy\npolicy: Delete # inline\n";
        let new = "# the storage class\nclass: gp3\n   \npolicy: Delete # inline\n";
        let text = unified_text("a", "b", old, new, Full::NoComments);
        assert!(text.contains("-class: gp2\n+class: gp3\n"), "{text}");
        // a comment after a value stays: the line is not only a comment
        assert!(text.contains(" policy: Delete # inline\n"), "{text}");
        assert!(
            !text.contains("the class") && !text.contains("the policy"),
            "{text}"
        );
        // each line stays without the option
        let lines = unified_text("a", "b", old, new, Full::Lines);
        assert!(lines.contains("-# the class\n"), "{lines}");
        assert_eq!(Full::NoComments.lines("# only\n\n"), "");
        assert_eq!(Full::Lines.lines(""), "");
    }
}
